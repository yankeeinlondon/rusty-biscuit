#!/usr/bin/env python3
"""Calculate dependency-aware CI scope for the Rusty Biscuit workspace.

The package is the unit of selection, execution, and result identity; the area
is a grouping derived from the package's manifest directory, never stored as an
identity. Package policy lives in each package's own Cargo manifest under
`[package.metadata.ci]`; environment capabilities live in
`.github/ci/environments.json`. Both are validated here, loudly, before any
scope is emitted.

`calculate_scope` returns the canonical resolved plan that
`scripts/ci/schema.py` defines and validates. `apply_accepted_cells` overlays
verified evidence on a plan that already exists — the operation CI performs on
a matching scope receipt, which is never re-selected. `legacy_scope_document`
projects a plan into the `scope.json` outputs `ci.yml` publishes and the policy
and build-owner lists `ci-rollup` reads.
"""

from __future__ import annotations

import argparse
import contextlib
import copy
import json
import os
import re
import subprocess
import sys
from dataclasses import dataclass, replace
from datetime import date
from pathlib import Path, PurePosixPath
from collections.abc import Callable, Sequence
from typing import Any, Optional

sys.path.insert(0, str(Path(__file__).resolve().parent))

import build_key  # noqa: E402  (needs the path insert above when run as a script)
import schema  # noqa: E402
import test_inputs  # noqa: E402

try:  # Python 3.11+
    import tomllib
except ModuleNotFoundError:
    # IMPORTING this module must not require 3.11. `companion_suites.py` imports
    # it and runs on all three native environments, where `python3` can be a
    # 3.9 interpreter (macOS ships one at `/usr/bin/python3`); the PLANNER runs
    # only on the scope job's `ubuntu-latest` and on developer hosts. So the
    # parser is optional here and `load_skip_policy` refuses by name when it is
    # both absent and needed. The repository's Python helpers support 3.9.
    tomllib = None  # type: ignore[assignment]


ROOT = Path(__file__).resolve().parents[2]
ENVIRONMENTS_CONFIG = ROOT / ".github" / "ci" / "environments.json"

#: Version 2 added the per-environment `build` contract: the compile-affecting
#: inputs a native producer declares and the predicates an archive-only
#: environment is checked against. Version 3 added `events`, the GitHub events
#: that schedule the environment (fixes/2026-09-18-ci-cadence).
ENVIRONMENTS_SCHEMA_VERSION = 3

# The environment names the policy table declares, for argument validation.
ENVIRONMENTS = schema.ENVIRONMENTS

#: The GitHub events a run can carry, as `github.event_name` spells them. An
#: environment's `events` names the subset that schedules it; a planner run
#: without an event (a developer's `just ci-local --plan`, the test suites)
#: plans every environment.
EVENT_NAMES = schema.EVENTS

# The three verdicts CI can produce per package.
GATES = ("lint", "check", "test")

# The gate-input tables below live in `gate-input-policy.json` beside this
# file, because the Rust evidence client computes the gate-input identity from
# the same tables and binds the file's digest into its decisions. This module
# only loads them, under their historical names and types; edit the JSON, not
# these assignments.
GATE_INPUT_POLICY_PATH = Path(__file__).resolve().with_name("gate-input-policy.json")
_GATE_INPUT_POLICY: dict[str, Any] = json.loads(GATE_INPUT_POLICY_PATH.read_text(encoding="utf-8"))

# These input-analysis helpers remain covered for tooling diagnostics. Package
# scheduling itself is source-driven and does not consume global-input changes.
#
# `.github/workflows/_area-ci.yml` carries the dispatch row sets, so it decides
# what runs (ruling R11). It is paired with `ORCHESTRATION_PATHS` below: adding
# it to one table alone costs either a needless full-workspace pre-push or
# every published local cell.
GLOBAL_PATHS_ALL_GATES: set[str] = set(_GATE_INPUT_POLICY["global_paths_all_gates"])
GLOBAL_PREFIXES_ALL_GATES: tuple[str, ...] = tuple(_GATE_INPUT_POLICY["global_prefixes_all_gates"])
GLOBAL_PATHS_BY_GATE: dict[str, set[str]] = {
    gate: set(paths) for gate, paths in _GATE_INPUT_POLICY["global_paths_by_gate"].items()
}

# Just files are global by RECIPE, not by path. CI executes a closed set of
# recipes; a change to one of those, or to anything they reach through header
# dependencies or `just <name>` calls at command position, re-runs the gate
# that owns the entry recipe. A change to any other recipe — `pre-push`,
# `cross-check`, `doctest`, the whole of `just/plan.just` — reaches no gate
# and selects nothing. Text outside every recipe (settings, imports, variable
# assignments) is conservatively global to every gate.
JUST_PATHS = {"justfile"}
JUST_PREFIXES = ("just/",)

# `_expected_manifest` is a test-gate CI ENTRY recipe, not a helper: every test
# producer calls it and `completion.py` refuses the cell when its answer and
# the staged reports disagree. Editing the expected-set logic therefore changes
# what a test gate PROVES, so it must select the test gate and move the test
# cells' gate-input identity like any other entry (ruling R12).
CI_RECIPES_BY_GATE: dict[str, tuple[str, ...]] = {
    gate: tuple(recipes) for gate, recipes in _GATE_INPUT_POLICY["ci_recipes_by_gate"].items()
}
CI_RECIPES_ALL_GATES: tuple[str, ...] = tuple(_GATE_INPUT_POLICY["ci_recipes_all_gates"])

# Any path that MAY force workspace scope for some gate; the per-gate decision
# is `gate_triggers`.
GLOBAL_PATHS = (
    GLOBAL_PATHS_ALL_GATES | JUST_PATHS | set().union(*GLOBAL_PATHS_BY_GATE.values())
)
GLOBAL_PREFIXES = GLOBAL_PREFIXES_ALL_GATES + JUST_PREFIXES

# The global inputs that decide what CI RUNS and never what a local gate
# PRODUCES. `local_evidence.gate_global_inputs` leaves them out of a cell's
# gate-input identity, so editing a workflow no longer invalidates every
# published local cell (fixes/2026-09-18-ci-cadence, decision 5). The toolchain
# pin, Cargo config, the root manifest, the lockfile, `clippy.toml`, and
# `.config/nextest.toml` stay inputs: each changes what a local run compiles
# or executes. So do the Just recipes CI reaches — by recipe, through
# `local_evidence.just_gate_inputs`, with the same closure that decides
# selection above (fixes/2026-09-19-just-recipe-identity).
ORCHESTRATION_PATHS: set[str] = set(_GATE_INPUT_POLICY["orchestration_paths"])
ORCHESTRATION_PREFIXES: tuple[str, ...] = tuple(_GATE_INPUT_POLICY["orchestration_prefixes"])

# Deliberately NOT in GLOBAL_PATHS. Every dependency add or removal rewrites the
# lockfile, so treating the filename as global escalated the most routine change
# in the repo to a full-workspace run: measured on PR #39, dropping one
# dev-dependency from one crate scheduled every package on every OS.
#
# The lockfile is the one global path whose blast radius is *derivable* — it
# names the resolved graph, so the packages a change can reach can be read out
# of the diff rather than assumed to be all of them. `Cargo.toml` stays global:
# it carries workspace membership and shared dependency tables whose effects are
# not recoverable from the file alone.
LOCKFILE_PATH: str = _GATE_INPUT_POLICY["lockfile_path"]

# The repository's internal prompt folders. They are tools, may hold drafts or
# deliberately broken prompts, and are never tested in CI, so a change under one
# is never a test input. Their tests are opt-in (`just test-prompts`).
INTERNAL_PROMPT_PREFIXES = ("prompts/", "darkmatter/prompts/", "claudine/prompts/")

# The two execution models a registered suite can have. A `cargo` suite runs
# inside its owner's ordinary Nextest cells, so no single environment hosts it.
# A `companion` suite is a non-Cargo suite the owner's package job runs beside
# them, on exactly one declared environment.
SUITE_KINDS = ("cargo", "companion")

# What a `cargo` suite declares instead of an environment: its owner's
# `[package.metadata.ci.tests]` environment set governs, and duplicating that
# here would be a second, driftable answer.
EVERY_DECLARED_ENVIRONMENT = "*"

# How a companion suite's runner obtains machine-readable counts. `json` is
# this repository's own counts document, written by `scripts/ci/suite_runner.py`;
# `vitest` is Vitest's `--reporter=json` output. A suite with no strategy
# declares WHY in `counts_reason`, because AC13 requires an unmeasured suite to
# render `not recorded` with a reason rather than a `0` that reads as evidence.
COUNTS_STRATEGIES = ("json", "vitest")

# The substitution the runner makes in `counts_args` before invoking a suite.
COUNTS_OUT_PLACEHOLDER = "{out}"

# Every test suite CI runs that is not reached by `just _test <pkg>` alone,
# plus the two Cargo suites that verify CI itself. One owner, one canonical
# recipe, one environment each (R7, spec section 2). This is a declared table
# in the planner, never a persistent store (spec D9).
#
# `repo-deps` (`scripts/`) owns the planner's Python contracts and the
# rollup/plan Rust suites; `test-toolkit` (`tools/test-toolkit/`) owns the
# workflow contracts and the `tools/test-audit` typecheck/Vitest pair;
# `homelab-server` owns the frontend suite that predates the registry.
#
# `just` is present only where a canonical recipe IS a Just recipe: each
# `(directory, recipe)` pair is what `validate_package_ci` checks still exists,
# so a renamed recipe fails here rather than silently never running.
#
# `lint_recipe` is the suite's half of the owner's LINT cell, present only for
# a suite that has one. A suite without it is absent from the lint cell
# entirely rather than expected there and never run.
#
# `counts`/`counts_args` are how `scripts/ci/companion_suites.py` obtains
# machine-readable counts; `counts_reason` replaces them for a gate with no
# test cardinality to report (S3: `tsc --noEmit` has none, and no flag can
# invent one). `node` marks the suites that need the Node + pnpm toolchain, so
# a Python-only owner does not provision one.
SUITE_REGISTRY: dict[str, dict[str, Any]] = {
    "repo-deps-l1": {
        "owner": "repo-deps",
        "kind": "cargo",
        "environment": EVERY_DECLARED_ENVIRONMENT,
        "recipe": "just _test repo-deps",
    },
    "test-toolkit-l1": {
        "owner": "test-toolkit",
        "kind": "cargo",
        "environment": EVERY_DECLARED_ENVIRONMENT,
        "recipe": "just _test test-toolkit",
    },
    "homelab-frontend": {
        "owner": "homelab-server",
        "kind": "companion",
        "environment": "ubuntu-latest",
        "recipe": "cd homelab && just test-frontend",
        "lint_recipe": "cd homelab && just lint-frontend",
        "just": (("homelab", "test-frontend"), ("homelab", "lint-frontend")),
        "node": True,
        "counts": "vitest",
        "counts_args": f"--reporter=json --outputFile={COUNTS_OUT_PLACEHOLDER}",
    },
    "test-audit-typecheck": {
        "owner": "test-toolkit",
        "kind": "companion",
        "environment": "ubuntu-latest",
        "recipe": "pnpm --dir tools/test-audit typecheck",
        "node": True,
        "counts": None,
        "counts_reason": "typecheck gate reports no test counts",
    },
    "test-audit-vitest": {
        "owner": "test-toolkit",
        "kind": "companion",
        "environment": "ubuntu-latest",
        "recipe": "pnpm --dir tools/test-audit test",
        "node": True,
        "counts": "vitest",
        "counts_args": f"--reporter=json --outputFile={COUNTS_OUT_PLACEHOLDER}",
    },
    **{
        suite: {
            "owner": "repo-deps",
            "kind": "companion",
            "environment": "ubuntu-latest",
            # The wrapper, not the bare module: it is what CI runs, and a
            # recipe that names something else is a recipe nobody can
            # reproduce. `python3 scripts/ci/<suite>` still runs the same
            # tests; it just reports no counts.
            "recipe": f"python3 scripts/ci/suite_runner.py {suite}",
            "counts": "json",
            "counts_args": f"--counts-out {COUNTS_OUT_PLACEHOLDER}",
        }
        for suite in (
            "test_affected_scope.py",
            "test_artifact_binding.py",
            "test_artifact_dirs.py",
            "test_build_key.py",
            "test_build_status.py",
            "test_ci_local.py",
            "test_ci_planner_launcher.py",
            "test_completion.py",
            "test_constraints.py",
            "test_cross_check.py",
            "test_evidence_client.py",
            "test_evidence_cutover.py",
            "test_evidence_retirement.py",
            "test_evidence_reuse.py",
            "test_hosted_observations.py",
            "test_local_evidence.py",
            "test_permission_scope.py",
            "test_post_merge_report.py",
            "test_publish_gaps.py",
            "test_release_path.py",
            "test_resolved_plan.py",
            "test_reuse_validation.py",
            "test_runner_loss.py",
            "test_schema.py",
            "test_seed.py",
            "test_setup_ci_planner.py",
            "test_setup_evidence_client.py",
            "test_storage_sample.py",
        )
    },
    # Lint-only on purpose, and the one entry with no `recipe`: a source-policy
    # scan has no test half to attach to an L1 cell. Without that omission the
    # guard would run twice on Linux — once as `test-toolkit`'s L1 companion and
    # once in its lint cell — and the scan would run in a cell whose evidence
    # rules are the package's, not the scan's.
    "archive-path-guard": {
        "owner": "test-toolkit",
        "kind": "companion",
        "environment": "ubuntu-latest",
        "lint_recipe": "cd tools/test-toolkit && just archive-path-guard",
        "just": (("tools/test-toolkit", "archive-path-guard"),),
        "counts": None,
        "counts_reason": (
            "the guard answers a source-policy question over files, not a test "
            "cardinality; its two driver assertions are not the measurement"
        ),
    },
    # The binary distribution suites (`scripts/ci/test_distribution.py` and
    # `scripts/distribution/test_*.py`). They need PyYAML and semver at the
    # versions `scripts/ci/requirements-distribution.txt` pins, which the
    # companion step's host Python does not carry, so the canonical recipe
    # provisions a temporary pinned environment and fails on any skipped test.
    "distribution": {
        "owner": "repo-deps",
        "kind": "companion",
        "environment": "ubuntu-latest",
        "recipe": "just distribution-test",
        "just": ((".", "distribution-test"),),
        "counts": "json",
        "counts_args": f"--counts-out {COUNTS_OUT_PLACEHOLDER}",
    },
    # The build owner's artifact publisher: no Cargo package and no pnpm
    # workspace entry selects it, so this registration is the only thing that
    # schedules its suite. The glob stays quoted -- given a bare directory
    # `node --test` resolves it as a module and exits without having run a
    # test (measured on Node 22.20).
    "artifact-publisher": {
        "owner": "repo-deps",
        "kind": "companion",
        "environment": "ubuntu-latest",
        "recipe": "node --test 'scripts/ci/artifacts/*.test.cjs'",
        "node": True,
        "counts": None,
        "counts_reason": "node --test emits TAP, which no counts strategy reads",
    },
}

# Inputs a registered suite verifies that ordinary source ownership does not
# select. `scripts/**` and `tools/test-toolkit/**` need no entry: they are their
# owners' package directories, so `source_paths_by_package` already selects them
# (R13.4). What is left is everything outside a member directory — and the two
# owners' own manifests, which `changed_package_ids` deliberately excludes
# repository-wide.
#
# The manifest exception is NOT general (R13 amendment). These two packages
# exist only to verify CI, and their `[package.metadata.ci.tests]` blocks are
# where the suites above are declared to run at all; a manifest edit that
# selected nothing would ship a change to CI's own scheduling unverified. Every
# other package's manifest keeps the repository-wide rule, because the next
# source edit exercises the resulting package graph.
#
# A path MAY name more than one owner when both owners' suites consume it.
SUITE_OWNER_PREFIXES: tuple[tuple[str, tuple[str, ...]], ...] = (
    (".github/ci/", ("repo-deps",)),
    (".github/workflows/", ("test-toolkit",)),
    ("tools/test-audit/", ("test-toolkit",)),
)
SUITE_OWNER_PATHS: dict[str, tuple[str, ...]] = {
    # Cross-language by construction: `test_schema.py` and
    # `tools/test-toolkit/tests/ci_workflow_contracts.rs` read the same bytes,
    # which is the only reason this document is shipped at all. A change that
    # selected the Python half alone would let the two readers disagree
    # unobserved. Named exactly, not by a `schemas/` prefix: that directory
    # also holds documentation and is where an unrelated future schema would
    # land, and neither is an input the Rust suite reads. Those keep the
    # `.github/ci/` prefix's `repo-deps` selection.
    ".github/ci/schemas/contract.json": ("repo-deps", "test-toolkit"),
    "pnpm-lock.yaml": ("test-toolkit",),
    "pnpm-workspace.yaml": ("test-toolkit",),
    "scripts/Cargo.toml": ("repo-deps",),
    # The gate-input tables this module loads. As JSON it is configuration,
    # so without this entry an edit would schedule only `evidence-client`
    # (which embeds it) and never the planner suites that read it here.
    "scripts/ci/gate-input-policy.json": ("repo-deps",),
    "tools/test-toolkit/Cargo.toml": ("test-toolkit",),
    # The binary distribution configuration. No compiled code reads these; the
    # `distribution` companion suite validates the real files (the policy as
    # an all-disabled control, the reviewed dist base, the license targets,
    # and the pinned build images), so an edit to one schedules that suite.
    "docs/deployment.yaml": ("repo-deps",),
    "dist-workspace.toml": ("repo-deps",),
    "about.toml": ("repo-deps",),
    ".github/distribution/build-images.json": ("repo-deps",),
    # The rollout ledger: the suite checks it against the real policy.
    ".github/distribution/rollout.json": ("repo-deps",),
    # Defines `distribution-test`, the `distribution` suite's canonical recipe.
    "just/distribution.just": ("repo-deps",),
    # The release-readiness plan fixture: `test_affected_scope.py` compares
    # these bytes with what the planner resolves, from outside any member.
    "evidence-client/tests/fixtures/release-plan/plan.json": ("repo-deps",),
    "evidence-client/tests/fixtures/release-plan/release-packages.json": ("repo-deps",),
}

# AC15 makes `sniff` the authority on package areas: this planner replicates
# sniff's rule and owns no mapping of its own. Nothing but the contracts in
# `test_resolved_plan.py::AreaGroupingTests` notices when the two diverge — a
# stale rule fans work out to the wrong area and every other check stays green
# — and those contracts need the real binary, which only `ci.yml`'s
# `area-drift` job provisions. This flag is what schedules that job, so it must
# cover every change that can move either side of the equivalence.
#
# Suite ownership cannot serve: `SUITE_OWNER_PREFIXES` / `SUITE_OWNER_PATHS`
# select the package that owns a changed CI input, so a change to sniff's own
# detection rule would schedule the contracts nowhere.
#
# The Rust planner's copy of the rule is `package_area` in
# `ci-planner/lib/src/policy/toolchain.rs`; the contracts run that planner, so
# a change to it schedules them too.
AREA_DRIFT_PREFIXES = ("sniff/",)
AREA_DRIFT_PATHS = {
    "ci-planner/lib/src/policy/toolchain.rs",
    "scripts/ci/affected_scope.py",
    "scripts/ci/test_resolved_plan.py",
}

# A package's area is a function of WHERE its manifest sits, so a manifest that
# appears, moves, or disappears re-maps areas without touching sniff or this
# file — the case a path list keyed on the two implementations structurally
# cannot see. Every `Cargo.toml` at every depth therefore counts, fixture
# manifests included: `sniff repo package-area` answers per directory, so a
# manifest in an unusual location is precisely the input that separates the two
# rules, and nothing distinguishes a fixture manifest from a real one without
# reading it. The change list is `git diff --name-only`, which carries no
# add/modify/delete status, so "a manifest moved" is not separable from "a
# dependency was bumped" either. The over-approximation costs one parallel job
# that `ci-gate` folds; the miss it prevents is silent.
AREA_DRIFT_MANIFEST = "Cargo.toml"

# The archive-path guard (fixes/2026-09-19-less-brittle). It scans every
# eligible Rust file in the checkout for compile-time paths that do not survive
# an archived run, so the files that make it worth running are almost never its
# owner's: package ownership alone would select it only when an unrelated
# change happened to select `test-toolkit`. Selection follows changes to
# eligible source and to the guard's own inputs instead; what it scans is
# always the whole tree, and the plan records no scan scope.
ARCHIVE_GUARD_SUITE = "archive-path-guard"

# Mirrors `test_toolkit::archive_guard::SKIPPED_DIRS`. The two are one policy —
# a file the scanner checks but whose change selects no scan lets a violation
# land unchecked, and one the scanner skips selects a scan with nothing new to
# check — and `tools/test-toolkit/tests/ci_workflow_contracts.rs` asserts the
# agreement across the language boundary. Matched against any path component,
# so `examples` excludes every package's.
ARCHIVE_GUARD_SKIPPED_DIRS = frozenset({
    "target", ".git", "node_modules", ".gitnexus", "scripts", "examples", "fuzz",
    "features", "fixes",
})

# The guard's own inputs, by exact path: the matcher, its fixture corpus, the
# driver, the exemption list, the canonical recipe, this selection rule, and
# the registry and execution configuration that decide whether the scan runs.
#
# The admission rule is ownership, not topic: a file belongs here when it
# carries configuration whose ONLY consumer is this guard, so a change to it
# can silently alter whether the guard runs or what it reports while every other
# check stays green. That is what keeps this a narrow list rather than a rule
# that every workflow, manifest, or lockfile edit selects the guard.
#
# - `archive_guard.rs` (which also holds `ALLOWED`), `matcher_tests.rs`, and
#   `archive_path_guard.rs` are excluded from SCANNING by `GUARD_OWN_SOURCES`
#   — they must be free to spell the forbidden forms — and are owned here.
# - `affected_scope.py` needs its own entry because `scripts/` is a skipped
#   scan directory.
# - `ci-planner/lib/src/tables/suite_registry.json` is the Rust planner's copy
#   of the guard's `SUITE_REGISTRY` entry (its recipe and lint recipe). The
#   planner's `.rs` sources are scanned, and so already select the guard; this
#   JSON is not.
# - `tools/test-toolkit/Cargo.toml` is the REGISTRY BINDING: its
#   `[package.metadata.ci.tests] companion-suites` is the only declaration that
#   attaches `archive-path-guard` to an owner. Drop the entry and every other
#   gate stays green while the scan never runs again.
# - `_package-ci.yml` holds the guard's execution control: the
#   companions-only status fold that makes a guard-only cell's verdict its
#   companion's. It already selects `test-toolkit` through
#   `SUITE_OWNER_PREFIXES`, so its lint cell and the attached companion exist
#   either way; what the entry buys is a cell whose selection reason says the
#   guard was selected, instead of a scan running incidentally.
# - `cell_contract.py` is the sole conduit for a cell's `companions_only`: the
#   lint job reads it from `steps.cell.outputs`, never from a workflow input.
#   Like `affected_scope.py` it lives under the skipped `scripts/` directory.
#
# Deliberately NOT owned inputs:
#
# - `.github/workflows/ci.yml` carries no guard-specific configuration. The
#   resolved-plan artifact it uploads is read by the coverage audits, the gap
#   publisher, and every area, so losing it is loud and general rather than a
#   guard-shaped silence.
# - `.github/ci/environments.json` decides whether Linux is scheduled at all.
#   When it is not, the guard cannot run anywhere, so selecting it from that
#   change would schedule nothing.
# - `scripts/ci/schema.py` and its generated `contract.json` validate the
#   cells and companions the guard's selection is recorded in, but no
#   guard-specific field; the selection rule is
#   `archive_guard_selection_reason` in this file, already owned. A
#   validator-only change the planner does not follow fails the planner and
#   `test_schema.py` / `test_resolved_plan.py`, which `scripts/` ownership
#   already selects.
# - `just/ci-local.just` drives the guard locally. No CI guard execution runs
#   it, so scheduling one answers nothing about it; `ci_workflow_contracts` and
#   `test_ci_local.py` are what cover that path.
ARCHIVE_GUARD_OWN_INPUTS = frozenset({
    ".github/workflows/_package-ci.yml",
    "ci-planner/lib/src/tables/suite_registry.json",
    "scripts/ci/affected_scope.py",
    "scripts/ci/cell_contract.py",
    "tools/test-toolkit/Cargo.toml",
    "tools/test-toolkit/justfile",
    "tools/test-toolkit/src/archive_guard.rs",
    "tools/test-toolkit/src/archive_guard/matcher_tests.rs",
    "tools/test-toolkit/tests/archive_path_guard.rs",
})

# Test inputs (fixes/2026-09-22-test-input-blind-spot). A non-source file that
# compiled code reads selects the code that reads it: embedded into shipped code
# (`include_str!` outside tests), it is source of that package; read by a test,
# it selects ONE L1 cell narrowed to exactly those tests, on this environment
# alone. Whether a document's wording still satisfies the test that asserts it
# does not depend on the OS, and Linux is where lint and check already live.
TEST_INPUT_ENVIRONMENT = "ubuntu-latest"

# Bootstrap-preflight breadth (D3). A full-scope run validates every runner OS
# the plan's environments land on before fan-out; a package-local change
# validates only the scope host plus the runner OSes its selected packages'
# environments actually land on.
SCOPE_HOST_OS = "ubuntu-latest"

KNOWN_L2_BACKENDS = {"tmux", "wezterm", "kitty", "apple-terminal"}
KNOWN_TIERS = {"L1", "L2", "browser"}
EXCLUSION_CLASSES = {"capability", "promotion-pending", "time-bounded"}

# `runner-tools` is a CLOSED vocabulary implemented by the reusable workflow,
# not an arbitrary command surface. Everything left here is a RUNTIME facility
# the consumer provisions for itself; the compile-time entries moved to
# `sidecars` (see [`SIDECAR_TABLE`]) because a consumer with no Cargo cannot
# build one.
KNOWN_RUNNER_TOOLS = {
    "ai-provider-stubs",
    "node-22",
    "pnpm-10",
    "l2-serial",
    "neovim",
    "zed-extension",
}

# The named build sidecars, declared as data rather than as a shell command a
# package could spell any way it liked. `ci-build produce` reads the same file
# to learn which package and binaries each name compiles.
SIDECAR_TABLE = ".github/ci/sidecars.json"
SIDECAR_SCHEMA_VERSION = 1

# The one L2 backend a CI runner provides. A package whose L2 declares only GUI
# terminal emulators renders a governed capability gap and never executes the
# tier there.
CI_HOSTABLE_L2_BACKEND = "tmux"

# What `just _test_l2` needs on a consumer that has no Cargo: the broker that
# owns the shared terminal pane, and the proof that a required backend actually
# drove a test. Both were recipe-time `cargo` invocations before the cutover.
HOSTABLE_L2_SIDECARS = ("backend-proof", "harness-broker")

# The only substitutions an `archive-includes` entry may carry. A dynamic
# library is `libfoo.so`, `libfoo.dylib`, and `foo.dll` on the three producers,
# and making a package spell all three is three chances to get one wrong.
INCLUDE_PLACEHOLDERS = ("{DLL_PREFIX}", "{DLL_SUFFIX}", "{EXE_SUFFIX}")

# `[package.metadata.ci]` field vocabulary. Unknown fields fail loudly — a typo
# here silently mis-scopes CI otherwise.
CI_FIELDS = {"gates", "exclusion-class", "owner", "reason", "expiry", "native", "tests"}
CI_TEST_FIELDS = {
    "tiers",
    "l2-backends",
    "features",
    "local-features",
    "all-features",
    "l1-include-slow",
    "runner-tools",
    "companion-suites",
    "requires-toolchain",
    #: Build outputs the package's archive must carry, relative to the profile
    #: output directory (`examples/discovery_probe`, not
    #: `target/debug/examples/discovery_probe`) — the producer supplies the
    #: `<triple>/<profile>` prefix its own invocation created.
    "archive-includes",
    #: Named build sidecars from [`SIDECAR_TABLE`]: another package's binaries,
    #: compiled by the producer and shipped beside the archive.
    "sidecars",
    #: Another package's source files this package's tests execute or read,
    #: by exact repository path. A change to one is scanned like a changed test
    #: input, for this package's references alone: source is otherwise left
    #: out of that scan, so such a test runs only when its own package changes
    #: (see `test_input_references`).
    "source-inputs",
    #: Why a package that is not built yet has no tests. While its source
    #: holds none, it gets no test cell; the first test found schedules it
    #: normally and reports the marker as stale (`package_has_tests`).
    "unimplemented",
    #: Why the package's L2 tier cannot run in parallel. Required with the
    #: `l2-serial` runner tool and rejected without it: L2 runs in parallel
    #: unless a package states why it must not.
    "l2-serial-reason",
}
EXCLUSION_FIELDS = {"exclusion-class", "owner", "reason", "expiry"}

# Where `_package-ci.yml` runs clippy. A cell carries it so the lint gate's
# environment is visible in the matrix (AC10) instead of being implied.
LINT_ENVIRONMENT = "ubuntu-latest"

# Where the `example` and `bench` kinds are compiled. One environment, like
# lint: compiling them once is the coverage, compiling them per operating
# system was cost (fixes/2026-09-18-ci-cadence, decision 3). The archive-only
# guest this host builds for is stood for here as before.
CHECK_ENVIRONMENT = "ubuntu-latest"

# The gates the L1 build itself compiles. A separate check cell is scheduled
# only for required kinds outside this set (spec section 1.7).
L1_TARGET_KINDS = ("lib", "bin", "test")

# Cargo's explicit selector for each kind outside `L1_TARGET_KINDS`. The check
# command is built from these and nothing else: `--all-targets` would recompile
# the L1 kinds and make the cell's `target_kinds` a label rather than a fact.
CHECK_SELECTORS = {"example": "--examples", "bench": "--benches"}

# Cargo's explicit selector for each L1 kind of an UNCHANGED direct dependent
# compiled inside a changed package's own check cell (Open Question 1, ruled
# Option B on 2026-09-12). The seam under test is the changed package's public
# API, and a consumer's `lib`, `bin`, and `test` targets are what consume it —
# the same kinds its own L1 build would compile were it selected. Its
# `example`/`bench` kinds are deliberately not selected: they would need a
# check cell of their own if the dependent were selected, and that cost is not
# in the ruling. Selected by the dependent's DECLARED kinds, never
# `--all-targets`, for the same reason as `CHECK_SELECTORS`.
DEPENDENT_SELECTORS = {"lib": "--lib", "bin": "--bins", "test": "--tests"}

# The one environment on which dependents are compiled (the ruling: Linux
# only). `_package-ci.yml` spells the same label in its step condition;
# `ci_workflow_contracts.rs` asserts the two agree.
DEPENDENTS_ENVIRONMENT = "ubuntu-latest"

# Cargo target kinds this planner schedules for, in `schema.TARGET_KINDS`
# order. `custom-build` (build.rs) is deliberately absent: it is compiled as
# part of every other kind and is never independently selectable.
TARGET_KINDS = ("lib", "bin", "test", "example", "bench")

# Cargo spells a library target by its flavour (`lib`, `rlib`, `proc-macro`,
# `cdylib`, ...). All of them are the package's library for scheduling.
LIBRARY_TARGET_KINDS = {"lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"}

# The area a workspace member directly under the repository root belongs to.
#
# The one name the planner owns. `sniff repo package-area` answers the empty
# string there (it dropped its own `root` sentinel so a real area may carry that
# name), and an area is a GitHub matrix key and a required workflow input, which
# cannot be empty. Every other area is sniff's answer verbatim; `package_area`
# refuses a directory that would collide with this name.
ROOT_AREA = "root"

# GitHub Actions ceiling for a single matrix. The area matrix and every area's
# package matrix must stay under it even on a full-scope run.
MATRIX_LIMIT = 256

#: Byte ceiling on one area's serialized row-set document. Row sets travel as
#: `scope`-job outputs indexed per area, exactly as `area_matrix` does today,
#: and a job output that outgrows GitHub's limit fails the run after the work
#: was already planned. Measured headroom on this workspace: the largest area
#: serializes to ~2.2 KB (`spikes/s3-capacity.md`), so 16 KB is a guard against
#: future growth rather than a constraint on today's plan. Ruling R7: the
#: planner is the only place this is enforced, and it refuses rather than
#: truncating.
AREA_ROW_SET_BUDGET = 16 * 1024

#: Byte ceiling on every area's row sets together. `ci.yml`'s `scope` job
#: carries them as ONE output (`area_rows`) that each area call indexes, and
#: GitHub caps a single output at 1 MB; half that leaves the refusal here
#: rather than at output time. The full-workspace plan's rows measure ~22 KB
#: (`spikes/s3-capacity.md`).
TOTAL_ROW_SET_BUDGET = 512 * 1024

#: The hand-edited exact-skip policy, snapshotted into every plan (ruling R8).
BASELINE_POLICY_PATH = ".github/ci/ci-baseline.toml"

#: The only dispatch form the shipped workflows implement (ruling R9 as
#: amended in Phase 7 of `2026-09-19-direct-cell-execution`: every area moved
#: together, and rollback is a revert rather than a per-area allowlist).
EXECUTION_PATH = "rows"

# Package CI is source-driven. Configuration, documentation, generated reports,
# fixtures, and CI plumbing validate through their own contract suites; they do
# not make unchanged Cargo packages rebuild. Keep this vocabulary aligned with
# Sniff's source-code classification when either side learns a new language.
SOURCE_SUFFIXES = {
    ".c", ".cc", ".cpp", ".cxx", ".css", ".go", ".h", ".hh", ".hpp",
    ".html", ".htm", ".java", ".js", ".jsx", ".m", ".mm", ".proto",
    ".py", ".rs", ".scss", ".sh", ".svelte", ".swift", ".ts", ".tsx",
    ".vue",
}


def load_metadata(root: Path) -> dict[str, Any]:
    """The workspace's package records, read without resolving dependencies.

    `--no-deps` returns `"resolve": null`, so no caller may read `resolve`; the
    member-to-member edges come from `member_dependency_graph`. `--offline`
    turns any accidental registry or network access into an error instead of a
    silent download. There is deliberately no fallback to a full resolve.
    """
    result = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--offline", "--format-version", "1"],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
        # Cargo emits UTF-8; without this, Windows decodes with the locale
        # codec (cp1252), the reader thread dies on the first non-cp1252 byte,
        # and `result.stdout` is None.
        encoding="utf-8",
    )
    return json.loads(result.stdout)


def validate_expiry(label: str, field: str, value: Any, today: date) -> None:
    """Validate a time-bounded policy date.

    An exclusion or capability gap without an end date is a permanent one
    wearing a temporary label. A *past* end date must fail the scope calculation
    loudly rather than lapse quietly, which is the whole point of bounding it.

    ## Errors

    Raises ``RuntimeError`` naming the record and the date.
    """
    if not isinstance(value, str):
        raise RuntimeError(f"{label} field '{field}' must be an ISO date string (YYYY-MM-DD)")
    try:
        expiry = date.fromisoformat(value)
    except ValueError as error:
        raise RuntimeError(
            f"{label} field '{field}' must be an ISO date (YYYY-MM-DD), got '{value}'"
        ) from error
    if expiry < today:
        raise RuntimeError(
            f"{label} field '{field}' expired on {value}. Close the item, or move the "
            "date out with a fresh justification — a lapsed bound is a permanent "
            "exclusion wearing a temporary label."
        )


# ---------------------------------------------------------------------------
# Environment capabilities — .github/ci/environments.json
# ---------------------------------------------------------------------------

# Every L2 backend is a capability under its own name, so a package whose
# suite drives only GUI emulators renders a governed POLICY GAP instead of an
# ungoverned block.
KNOWN_CAPABILITIES = {
    "tmux",
    "wezterm",
    "kitty",
    "apple-terminal",
    "headless_browser",
    "node_pnpm",
    # A runnable Cargo/rustc toolchain, for the minority of L1 suites that
    # SHELL OUT to one. Distinct from `archive_only`, which says how a cell is
    # executed: the two coincide today only because the archive design is what
    # leaves its guest without a toolchain.
    "cargo_toolchain",
    "archive_only",
}

#: The compile-affecting inputs a native producer declares. Every one of them
#: enters the planned build key, so adding a field here changes every key — a
#: field that describes the WORKFLOW rather than the compilation does not belong
#: in this table at all. `archive_cutover` was the one exception, and Task 6.5
#: removed it with the compile-in-place paths it guarded.
PRODUCER_BUILD_FIELDS = {
    "host",
    "target",
    "profile",
    "rustflags",
    "cargo_config",
    "linker",
    "archive_format",
    "nextest",
    "executes",
    "runtime",
}

#: What an archive-only environment declares. It compiles nothing, so it has no
#: compiler host, target, profile, or `executes` list — only the predicates a
#: producer's archive is checked against and the tool it runs that archive with.
CONSUMER_BUILD_FIELDS = {"nextest", "runtime"}

#: The predicates that decide whether one environment may execute another's
#: archive. Spec section 5: a runner-image, architecture, distribution, or
#: native-dependency change that breaks the predicate must create another build
#: key or fail planning, never move compilation into a toolchain-free guest.
RUNTIME_PREDICATE_FIELDS = {"arch", "abi", "libc", "native_libraries"}

#: The predicates that must be *equal* for a cross-environment edge. ABI and
#: libc together are what make native Windows and WSL2 structurally unpairable
#: even before the hosting rule below is applied.
RUNTIME_EQUAL_PREDICATES = ("arch", "abi", "libc")


#: Version of `.github/ci/ci-baseline.toml`, mirrored from
#: `ci-rollup.rs::BASELINE_SCHEMA_VERSION`. The planner reads the same file the
#: audit does and must refuse the same generations.
BASELINE_SCHEMA_VERSION = 3


def load_skip_policy(root: Path, today: date | None = None) -> dict[str, Any]:
    """Snapshot the approved exact-skip budget for the plan (ruling R8).

    `.github/ci/ci-baseline.toml` stays the hand-edited source of truth. The
    planner reads it once and writes what it read — provenance plus the
    entries — into the plan, so a producer and the area audit apply the policy
    the run was PLANNED with rather than whatever the file says by the time
    they read it. A missing file and an empty one snapshot identically: both
    approve nothing, and both hash the empty byte string.

    The returned entries are not yet bound to cells; `applicable_skip_entries`
    narrows them to the plan's own cells once those exist.

    ## Errors

    Raises ``RuntimeError`` for an unreadable or unparseable file, a schema
    generation this planner does not read, an entry missing its governance, or
    an entry whose expiry has passed. An expired approval is a planning error
    rather than a producer-time surprise, because the plan is the artifact a
    carried scope receipt reuses.
    """
    today = today or date.today()
    path = root / BASELINE_POLICY_PATH
    try:
        content = path.read_bytes()
    except OSError:
        content = b""
    if content and tomllib is None:
        raise RuntimeError(
            f"{BASELINE_POLICY_PATH} carries policy but this interpreter has no "
            f"`tomllib` (Python {sys.version_info.major}.{sys.version_info.minor}); "
            "resolving a plan needs Python 3.11 or newer. There is deliberately no "
            "second TOML reader to fall back to."
        )
    try:
        document = tomllib.loads(content.decode("utf-8")) if content else {}
    except (tomllib.TOMLDecodeError, UnicodeDecodeError) as error:
        raise RuntimeError(f"{BASELINE_POLICY_PATH}: cannot be parsed: {error}") from error
    if document and document.get("schema_version") != BASELINE_SCHEMA_VERSION:
        raise RuntimeError(
            f"{BASELINE_POLICY_PATH}: schema_version must be "
            f"{BASELINE_SCHEMA_VERSION}, got {document.get('schema_version')!r}"
        )

    entries: list[dict[str, Any]] = []
    for index, entry in enumerate(document.get("skip", [])):
        label = f"{BASELINE_POLICY_PATH} [[skip]] #{index}"
        if not isinstance(entry, dict):
            raise RuntimeError(f"{label}: must be a table")
        missing = [
            field
            for field in ("package", "environment", "tier", "owner", "reason", "source_run")
            if not entry.get(field)
        ]
        if missing:
            raise RuntimeError(f"{label}: missing {', '.join(missing)}")
        if entry["environment"] not in ENVIRONMENTS:
            raise RuntimeError(
                f"{label}: names environment {entry['environment']!r}, which is not "
                f"one of {list(ENVIRONMENTS)}"
            )
        if entry["tier"] not in schema.GATES:
            raise RuntimeError(
                f"{label}: names tier {entry['tier']!r}, which is not one of "
                f"{list(schema.GATES)}"
            )
        if "expiry" in entry:
            validate_expiry(label, "expiry", str(entry["expiry"]), today)
        # `tier` is the file's spelling of the same dimension the plan calls
        # `gate`; the snapshot uses the plan's word so a reader of the plan
        # never has to learn both.
        record = {
            "package": str(entry["package"]),
            "environment": str(entry["environment"]),
            "gate": str(entry["tier"]),
            "owner": str(entry["owner"]),
            "reason": str(entry["reason"]),
            "source_run": str(entry["source_run"]),
        }
        if entry.get("tests") is not None:
            record["tests"] = [str(name) for name in entry["tests"]]
        if entry.get("backend"):
            record["backend"] = str(entry["backend"])
        if entry.get("expiry"):
            record["expiry"] = str(entry["expiry"])
        entries.append(record)

    return {
        "source": BASELINE_POLICY_PATH,
        "content_hash": build_key.planned_keys([content.decode("utf-8", "replace")])[0],
        "entries": entries,
    }


def applicable_skip_entries(
    policy: dict[str, Any], cells: Sequence[dict[str, Any]]
) -> dict[str, Any]:
    """`policy` narrowed to the cells this plan carries.

    Applicability is what makes the snapshot usable: a repository-wide policy
    file names cells no single plan selects, and an approval a plan cannot bind
    to a cell is one the audit would never apply. The provenance still names
    the whole file and its hash, so narrowing is visible rather than silent.
    """
    keys = {
        (cell["package"], cell["environment"], cell["gate"]) for cell in cells
    }
    return {
        **policy,
        "entries": [
            entry
            for entry in policy["entries"]
            if (entry["package"], entry["environment"], entry["gate"]) in keys
        ],
    }


def load_environments(path: Path, today: date | None = None) -> list[dict[str, Any]]:
    """Load and validate the environment capability table.

    One versioned, schema-validated table: runner labels, native-package
    installer keys, and whether an environment can host tmux, a headless
    browser, Node/pnpm, or archive-only execution. Capability only — package
    policy decides which tiers are expected, so an unsupported required tier is
    an explicit POLICY GAP downstream, never a silent absence.

    A capability value is either a boolean or, for a governed unavailability,
    an object carrying `available: false` plus `reason`, `owner`, and `expiry`
    — the two facts the eight per-area `policy_gaps` records used to restate
    (Windows has no tmux; the WSL2 leg is archive-only), declared once.

    ## Errors

    Raises ``RuntimeError`` naming the offending environment and field.
    """
    today = today or date.today()
    with path.open(encoding="utf-8") as config_file:
        document = json.load(config_file)

    if not isinstance(document, dict) or not isinstance(document.get("environments"), list):
        raise RuntimeError(f"{path}: must be an object with an 'environments' list")
    if document.get("schema_version") != ENVIRONMENTS_SCHEMA_VERSION:
        raise RuntimeError(
            f"{path}: schema_version must be {ENVIRONMENTS_SCHEMA_VERSION}"
        )

    environments = document["environments"]
    names: set[str] = set()
    for index, environment in enumerate(environments):
        label = environment.get("name", f"<record {index}>") if isinstance(environment, dict) else f"<record {index}>"
        if not isinstance(environment, dict):
            raise RuntimeError(f"environments[{index}] must be an object")
        unknown = environment.keys() - {"name", "runner", "native_key", "events", "capabilities", "build"}
        if unknown:
            raise RuntimeError(f"environment '{label}' has unknown field(s): {sorted(unknown)}")
        for field in ("name", "runner", "native_key"):
            if not isinstance(environment.get(field), str) or not environment[field].strip():
                raise RuntimeError(f"environment '{label}' must give a non-empty '{field}'")
        events = environment.get("events")
        if (
            not isinstance(events, list)
            or not events
            or any(event not in EVENT_NAMES for event in events)
            or len(set(events)) != len(events)
        ):
            raise RuntimeError(
                f"environment '{label}' must give a non-empty 'events' list drawn from "
                f"{list(EVENT_NAMES)} without repeats"
            )
        if environment["name"] in names:
            raise RuntimeError(f"duplicate environment '{environment['name']}'")
        names.add(environment["name"])

        capabilities = environment.get("capabilities")
        if not isinstance(capabilities, dict):
            raise RuntimeError(f"environment '{label}' must define a 'capabilities' object")
        unknown_caps = capabilities.keys() - KNOWN_CAPABILITIES
        if unknown_caps:
            raise RuntimeError(
                f"environment '{label}' has unknown capabilities: {sorted(unknown_caps)}; "
                f"known: {sorted(KNOWN_CAPABILITIES)}"
            )
        missing_caps = KNOWN_CAPABILITIES - capabilities.keys()
        if missing_caps:
            raise RuntimeError(
                f"environment '{label}' must declare every capability; missing: "
                f"{sorted(missing_caps)}"
            )
        for capability, value in capabilities.items():
            cap_label = f"environment '{label}' capability '{capability}'"
            if isinstance(value, bool):
                continue
            if capability == "archive_only":
                raise RuntimeError(f"{cap_label} must be a boolean")
            if not isinstance(value, dict) or value.get("available") is not False:
                raise RuntimeError(
                    f"{cap_label} must be a boolean or an object with 'available': false"
                )
            unknown_gap = value.keys() - {"available", "reason", "owner", "expiry", "closes"}
            if unknown_gap:
                raise RuntimeError(f"{cap_label} has unknown field(s): {sorted(unknown_gap)}")
            for field in ("reason", "owner"):
                if not isinstance(value.get(field), str) or not value[field].strip():
                    raise RuntimeError(
                        f"{cap_label} is a governed unavailability and must give a "
                        f"non-empty '{field}'"
                    )
            validate_expiry(cap_label, "expiry", value.get("expiry"), today)

    runner_labels = {environment["runner"] for environment in environments}
    for environment in environments:
        if environment["native_key"] not in runner_labels:
            raise RuntimeError(
                f"environment '{environment['name']}' native_key "
                f"'{environment['native_key']}' is not a runner label "
                f"({sorted(runner_labels)})"
            )
        if environment["capabilities"]["archive_only"] is True and environment["runner"] == environment["name"]:
            raise RuntimeError(
                f"environment '{environment['name']}' is archive-only but names itself as "
                "its runner; an archive-only environment is hosted by another runner"
            )

    validate_build_contracts(environments)
    return environments


def validate_build_contracts(environments: list[dict[str, Any]]) -> None:
    """Validate every environment's compile contract and compatibility edges.

    Each native producer declares the compile-affecting inputs the planned
    build key is computed from; each archive-only environment declares only the
    predicates its producer's archive is checked against.

    Compatibility is declared, never inferred from an OS name. A producer may
    name itself and, beyond that, only an archive-only environment it is
    already the `native_key` of — so `ubuntu-latest -> wsl2-ubuntu` is the sole
    cross-environment edge this table can express and native Windows cannot
    reach the WSL2 guest at all, independently of the ABI and libc comparison
    that would also refuse it.

    ## Errors

    Raises ``RuntimeError`` naming the offending environment and field.
    """
    by_name = {environment["name"]: environment for environment in environments}
    producers = {
        environment["name"] for environment in native_environments(environments)
    }
    for environment in environments:
        name = environment["name"]
        contract = environment.get("build")
        if not isinstance(contract, dict):
            raise RuntimeError(f"environment '{name}' must declare a 'build' contract")
        expected = PRODUCER_BUILD_FIELDS if name in producers else CONSUMER_BUILD_FIELDS
        if contract.keys() != expected:
            raise RuntimeError(
                f"environment '{name}' build contract must declare exactly "
                f"{sorted(expected)}; got {sorted(contract)}"
            )
        _validate_runtime_predicates(name, contract.get("runtime"))
        if not isinstance(contract.get("nextest"), str) or not contract["nextest"].strip():
            raise RuntimeError(
                f"environment '{name}' build contract must give a non-empty 'nextest' "
                "version specifier"
            )
        if name in producers:
            _validate_producer_contract(name, contract)

    for environment in environments:
        name = environment["name"]
        if name not in producers:
            continue
        for executed in environment["build"]["executes"]:
            if executed == name:
                continue
            guest = by_name.get(executed)
            if guest is None:
                raise RuntimeError(
                    f"environment '{name}' declares it executes '{executed}', which is "
                    "not an environment in this table"
                )
            if not capability(guest, "archive_only") or guest["native_key"] != name:
                raise RuntimeError(
                    f"environment '{name}' declares it executes '{executed}', but a "
                    "producer may only serve an archive-only environment it hosts "
                    f"(native_key '{name}'); '{executed}' names "
                    f"'{guest['native_key']}'"
                )
            _validate_compatibility(name, environment["build"], executed, guest["build"])

    for environment in environments:
        name = environment["name"]
        if name in producers:
            continue
        owners = [
            producer
            for producer in producers
            if name in by_name[producer]["build"]["executes"]
        ]
        if owners != [environment["native_key"]]:
            raise RuntimeError(
                f"archive-only environment '{name}' must be executed by exactly its "
                f"native_key '{environment['native_key']}'; the table says "
                f"{owners or 'no producer'}"
            )


def _validate_runtime_predicates(label: str, runtime: Any) -> None:
    if not isinstance(runtime, dict) or runtime.keys() != RUNTIME_PREDICATE_FIELDS:
        raise RuntimeError(
            f"environment '{label}' build.runtime must declare exactly "
            f"{sorted(RUNTIME_PREDICATE_FIELDS)}"
        )
    for field in RUNTIME_EQUAL_PREDICATES:
        if not isinstance(runtime[field], str) or not runtime[field].strip():
            raise RuntimeError(
                f"environment '{label}' build.runtime '{field}' must be a non-empty string"
            )
    libraries = runtime["native_libraries"]
    if not isinstance(libraries, list) or not all(
        isinstance(item, str) for item in libraries
    ):
        raise RuntimeError(
            f"environment '{label}' build.runtime native_libraries must be a list of strings"
        )
    if libraries != sorted(libraries):
        raise RuntimeError(
            f"environment '{label}' build.runtime native_libraries must be sorted"
        )


def _validate_producer_contract(label: str, contract: dict[str, Any]) -> None:
    for field in ("host", "target", "profile", "linker", "archive_format"):
        if not isinstance(contract[field], str) or not contract[field].strip():
            raise RuntimeError(
                f"environment '{label}' build '{field}' must be a non-empty string"
            )
    if not isinstance(contract["rustflags"], str):
        raise RuntimeError(
            f"environment '{label}' build rustflags must be a string; declare '' for none"
        )
    config = contract["cargo_config"]
    if not isinstance(config, list) or not all(isinstance(item, str) for item in config):
        raise RuntimeError(
            f"environment '{label}' build cargo_config must be a list of "
            "repository-relative paths"
        )
    if config != sorted(config):
        raise RuntimeError(f"environment '{label}' build cargo_config must be sorted")
    executes = contract["executes"]
    if not isinstance(executes, list) or not all(isinstance(item, str) for item in executes):
        raise RuntimeError(
            f"environment '{label}' build executes must be a list of environment names"
        )
    if len(set(executes)) != len(executes) or executes != sorted(executes):
        raise RuntimeError(
            f"environment '{label}' build executes must be sorted and free of duplicates"
        )
    if label not in executes:
        raise RuntimeError(
            f"environment '{label}' build executes must include '{label}': a producer "
            "always executes what it compiles"
        )


def _validate_compatibility(
    producer: str,
    producer_build: dict[str, Any],
    guest: str,
    guest_build: dict[str, Any],
) -> None:
    for field in RUNTIME_EQUAL_PREDICATES:
        if producer_build["runtime"][field] != guest_build["runtime"][field]:
            raise RuntimeError(
                f"environment '{producer}' cannot execute in '{guest}': {field} is "
                f"{producer_build['runtime'][field]!r} on the producer and "
                f"{guest_build['runtime'][field]!r} on the consumer"
            )
    missing = set(producer_build["runtime"]["native_libraries"]) - set(
        guest_build["runtime"]["native_libraries"]
    )
    if missing:
        raise RuntimeError(
            f"environment '{producer}' cannot execute in '{guest}': the consumer does "
            f"not provide {sorted(missing)}"
        )
    if producer_build["nextest"] != guest_build["nextest"]:
        raise RuntimeError(
            f"environment '{producer}' cannot execute in '{guest}': the archive is "
            f"produced with nextest {producer_build['nextest']!r} and run with "
            f"{guest_build['nextest']!r}"
        )


def build_contract(environments: list[dict[str, Any]], producer: str) -> dict[str, Any]:
    """The producer contract of one native environment.

    ## Errors

    Raises ``RuntimeError`` when `producer` is absent or is not a producer.
    """
    for environment in environments:
        if environment["name"] == producer and "executes" in environment.get("build", {}):
            return environment["build"]
    raise RuntimeError(
        f"'{producer}' declares no producer build contract in the plan's environment table"
    )


def archive_producers(environments: list[dict[str, Any]]) -> set[str]:
    """Every environment that produces an archive its consumers execute.

    That is every native producer: the plan derives a build record for every
    executing L1, L2, or browser cell, and since
    `fixes/2026-09-12-single-os-compile` Task 6.5 there is no environment whose
    consumers compile in place. The function remains because the two
    workflow-facing projections — the owner matrix and a package's
    per-environment build references — are defined over producers rather than
    over records, and an environment that declares no `executes` list (the WSL2
    guest) owns nothing.
    """
    return {
        environment["name"]
        for environment in environments
        if "executes" in environment.get("build", {})
    }


def producer_of(environments: list[dict[str, Any]], execution: str) -> str:
    """The environment that compiles for `execution`.

    An environment that holds a toolchain compiles for itself; an archive-only
    guest is compiled for by the producer that declares it in `executes`.

    ## Errors

    Raises ``RuntimeError`` when no producer claims `execution`.
    """
    for environment in environments:
        if "executes" in environment.get("build", {}) and execution in environment["build"]["executes"]:
            return environment["name"]
    raise RuntimeError(
        f"no environment in the plan's table declares it executes '{execution}'"
    )


def native_environments(environments: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """The environments that are their own runner and hold a toolchain.

    An archive-only environment (the WSL2 guest) is hosted by another runner and
    compiles nothing, so it can neither be a `runs-on` label nor host a check.
    """
    return [
        environment
        for environment in environments
        if not capability(environment, "archive_only")
        and environment["runner"] == environment["name"]
    ]


def capability(environment: dict[str, Any], name: str) -> bool:
    """Whether an environment can host a capability, boolean or governed object."""
    value = environment["capabilities"][name]
    if isinstance(value, bool):
        return value
    return bool(value.get("available"))


def capability_gap(environment: dict[str, Any], name: str) -> dict[str, str] | None:
    """The governance record for a governed unavailability, if one exists.

    `closes` names the tracked work that ends the gap. Spec section 6 requires
    it in the visible description of an accepted gap, so it travels with the
    record rather than being looked up again downstream. Absent when the policy
    entry declares none.
    """
    value = environment["capabilities"][name]
    if isinstance(value, dict) and value.get("available") is False:
        record = {
            "owner": value["owner"],
            "reason": value["reason"],
            "expiry": value["expiry"],
        }
        if value.get("closes"):
            record["closes"] = value["closes"]
        return record
    return None


def backend_hostable(environment: dict[str, Any], backend: str) -> bool:
    """Whether an environment can host an L2 backend.

    The capability is looked up under the backend's own name (`tmux`,
    `wezterm`, `kitty`, `apple-terminal`), giving every declared backend an
    environment axis rather than hardcoding `tmux`. A backend with no
    capability entry is not hostable there.
    """
    value = environment["capabilities"].get(backend)
    if value is None:
        return False
    if isinstance(value, bool):
        return value
    return bool(value.get("available"))


# ---------------------------------------------------------------------------
# Package CI policy — [package.metadata.ci] in each Cargo manifest
# ---------------------------------------------------------------------------


def companion_counts_problems(name: str, entry: dict[str, Any]) -> list[str]:
    """Defects in one companion entry's counts declaration (AC13).

    Every companion resolves to exactly one of two states: it reports counts
    through a known strategy, or it says why it cannot. The state in between —
    no strategy and no reason — is what renders an unmeasured suite as `0`.
    """
    strategy = entry.get("counts")
    if strategy is None:
        if not str(entry.get("counts_reason", "")).strip():
            return [
                f"companion suite '{name}' reports no counts and gives no "
                "reason; an unmeasured suite renders `not recorded` WITH a "
                "reason, never `0`"
            ]
        return []
    problems: list[str] = []
    if strategy not in COUNTS_STRATEGIES:
        problems.append(
            f"companion suite '{name}' declares counts strategy {strategy!r}; "
            f"the vocabulary is closed: {list(COUNTS_STRATEGIES)}"
        )
    if COUNTS_OUT_PLACEHOLDER not in str(entry.get("counts_args", "")):
        problems.append(
            f"companion suite '{name}' declares a counts strategy but no "
            f"`counts_args` naming {COUNTS_OUT_PLACEHOLDER}, so its runner has "
            "nowhere to read counts from"
        )
    return problems


def validate_suite_registry(
    registry: dict[str, dict[str, Any]],
    declarations: dict[str, list[str]],
) -> list[str]:
    """Defects in a suite registry and the declarations that claim its entries.

    `declarations` maps a package name to the suite names its
    `[package.metadata.ci.tests].companion-suites` claims. The two documents
    are checked against each other because neither alone can catch the failure
    this registry exists to prevent: a suite that is declared and never runs,
    or runs and is attributed to nobody.

    ## Returns

    One problem per defect, each naming the offending suite. An empty list
    means every registered suite has exactly one owner, one canonical recipe,
    one declared environment, and exactly one package claiming it.
    """
    problems: list[str] = []

    for name, entry in sorted(registry.items()):
        if entry.get("kind") not in SUITE_KINDS:
            problems.append(
                f"suite '{name}' declares kind {entry.get('kind')!r}; the "
                f"vocabulary is closed: {list(SUITE_KINDS)}"
            )
        if not str(entry.get("owner", "")).strip():
            problems.append(f"suite '{name}' declares no owning package")
        # A LINT-ONLY companion is a deliberate shape, not a missing recipe: a
        # source-policy scan has no test half, and giving it one would attach it
        # to its owner's L1 cell as well. Either half satisfies the rule this
        # check exists for — that no suite is registered and silently never run.
        if not str(entry.get("recipe", "")).strip() and not str(
            entry.get("lint_recipe", "")
        ).strip():
            problems.append(
                f"suite '{name}' declares no canonical recipe, so it would be "
                "registered and silently never run"
            )
        environment = entry.get("environment", "")
        if entry.get("kind") == "companion":
            if environment not in schema.ENVIRONMENTS:
                problems.append(
                    f"companion suite '{name}' declares environment "
                    f"{environment!r}, which is not a policy environment: "
                    f"{sorted(schema.ENVIRONMENTS)}"
                )
            problems += companion_counts_problems(name, entry)
        elif environment != EVERY_DECLARED_ENVIRONMENT:
            problems.append(
                f"cargo suite '{name}' declares environment {environment!r}; a "
                f"cargo suite runs wherever its owner's policy places its "
                f"cells, spelled {EVERY_DECLARED_ENVIRONMENT!r}"
            )

    claimants: dict[str, list[str]] = {}
    for package, claimed in sorted(declarations.items()):
        for name in claimed:
            claimants.setdefault(name, []).append(package)

    for name, packages in sorted(claimants.items()):
        entry = registry.get(name, {})
        if not entry:
            problems.append(
                f"package(s) {sorted(packages)} declare suite '{name}', which "
                f"is not registered; registered: {sorted(registry)}"
            )
            continue
        if len(packages) > 1:
            problems.append(
                f"suite '{name}' is declared by {sorted(packages)}; a suite has "
                "exactly one owner, or one owner's success hides another's skip"
            )
        elif packages[0] != entry.get("owner"):
            problems.append(
                f"suite '{name}' is declared by '{packages[0]}' but registered "
                f"to '{entry.get('owner')}'"
            )

    for name, entry in sorted(registry.items()):
        if entry.get("kind") == "companion" and name not in claimants:
            problems.append(
                f"companion suite '{name}' is registered to "
                f"'{entry.get('owner')}' but no package declares it, so nothing "
                "schedules it"
            )

    return problems


def validate_native_map(label: str, native: Any, runner_labels: set[str]) -> None:
    """Validate a `native` OS -> system-package declaration.

    ## Errors

    Raises ``RuntimeError`` naming the offending declaration.
    """
    if not isinstance(native, dict):
        raise RuntimeError(f"{label} field 'native' must be an OS->packages map")
    for os_name, packages in native.items():
        if os_name not in runner_labels:
            raise RuntimeError(
                f"{label} field 'native' names unsupported OS '{os_name}'; "
                f"runner labels: {sorted(runner_labels)}"
            )
        if not isinstance(packages, list) or not all(isinstance(p, str) for p in packages):
            raise RuntimeError(
                f"{label} field 'native.{os_name}' must be a list of package names"
            )


def validate_package_ci(
    name: str,
    ci: dict[str, Any],
    runner_labels: set[str],
    root: Path,
    today: date,
) -> None:
    """Validate one package's `[package.metadata.ci]` block.

    ## Errors

    Raises ``RuntimeError`` on an unknown field, an invalid tier or tool name,
    conflicting `features`/`all-features`, an expired or unowned exclusion, an
    L2 tier without backends, or a companion suite that is unregistered or
    missing its registered canonical recipe.
    """
    label = f"package '{name}' [package.metadata.ci]"
    unknown = ci.keys() - CI_FIELDS
    if unknown:
        raise RuntimeError(
            f"{label} has unknown field(s): {sorted(unknown)}; allowed: {sorted(CI_FIELDS)}"
        )

    gates = ci.get("gates", True)
    if not isinstance(gates, bool):
        raise RuntimeError(f"{label} field 'gates' must be a boolean")

    declared_exclusion = EXCLUSION_FIELDS & ci.keys()
    if gates and declared_exclusion:
        raise RuntimeError(
            f"{label} sets exclusion field(s) {sorted(declared_exclusion)} while "
            "'gates' is true; exclusion governance only exists for a non-gating package"
        )
    if not gates:
        for field in ("reason", "owner"):
            if not isinstance(ci.get(field), str) or not ci[field].strip():
                raise RuntimeError(
                    f"{label} sets 'gates = false' and must give a non-empty '{field}'"
                )
        exclusion_class = ci.get("exclusion-class", "")
        if exclusion_class not in EXCLUSION_CLASSES:
            raise RuntimeError(
                f"{label} sets 'gates = false' and must give an 'exclusion-class' "
                f"from {sorted(EXCLUSION_CLASSES)}"
            )
        # Only a `time-bounded` exclusion is about a date. A capability
        # exclusion (physical hardware, say) is permanent, and a
        # promotion-pending one lasts until someone works on the package: a
        # deadline on a package nobody is touching only breaks every
        # package's plan when it lapses.
        if exclusion_class in ("capability", "promotion-pending"):
            if "expiry" in ci:
                raise RuntimeError(
                    f"{label} is excluded as '{exclusion_class}', which has no end date; "
                    "drop 'expiry' or choose exclusion-class 'time-bounded'"
                )
        elif "expiry" not in ci:
            raise RuntimeError(
                f"{label} sets 'gates = false' with exclusion-class '{exclusion_class}' "
                "and must give an 'expiry' date"
            )
    if "expiry" in ci:
        validate_expiry(label, "expiry", ci["expiry"], today)

    validate_native_map(label, ci.get("native", {}), runner_labels)

    tests = ci.get("tests", {})
    if not isinstance(tests, dict):
        raise RuntimeError(f"{label} field 'tests' must be an object")
    unknown_tests = tests.keys() - CI_TEST_FIELDS
    if unknown_tests:
        raise RuntimeError(
            f"{label}.tests has unknown field(s): {sorted(unknown_tests)}; "
            f"allowed: {sorted(CI_TEST_FIELDS)}"
        )

    unimplemented = tests.get("unimplemented")
    if unimplemented is not None and (
        not isinstance(unimplemented, str) or not unimplemented.strip()
    ):
        raise RuntimeError(
            f"{label}.tests field 'unimplemented' must be a non-empty reason"
        )

    tiers = tests.get("tiers", ["L1"])
    if not isinstance(tiers, list) or not all(isinstance(t, str) for t in tiers):
        raise RuntimeError(f"{label}.tests field 'tiers' must be a list of tier names")
    invalid_tiers = [tier for tier in tiers if tier not in KNOWN_TIERS]
    if invalid_tiers:
        raise RuntimeError(
            f"{label}.tests names unknown tier(s) {invalid_tiers}; known: "
            f"{sorted(KNOWN_TIERS)}. L3 and 'real' are opt-in local tiers, not CI tiers."
        )
    if len(set(tiers)) != len(tiers):
        raise RuntimeError(f"{label}.tests field 'tiers' has duplicates: {tiers}")
    if "L1" not in tiers:
        raise RuntimeError(
            f"{label}.tests declares {tiers} without L1; a gating package always runs "
            "L1 — 'gates = false' is how a package opts out"
        )

    backends = tests.get("l2-backends", [])
    if not isinstance(backends, list) or not all(isinstance(b, str) for b in backends):
        raise RuntimeError(f"{label}.tests field 'l2-backends' must be a list of backend names")
    invalid_backends = [b for b in backends if b not in KNOWN_L2_BACKENDS]
    if invalid_backends:
        raise RuntimeError(
            f"{label}.tests requires unknown L2 backend(s) {invalid_backends}; "
            f"known: {sorted(KNOWN_L2_BACKENDS)}"
        )
    if "L2" in tiers and not backends:
        raise RuntimeError(
            f"{label}.tests declares the L2 tier without 'l2-backends'; name the "
            "terminal backends its tests require"
        )
    if "L2" not in tiers and backends:
        raise RuntimeError(
            f"{label}.tests declares 'l2-backends' without the L2 tier"
        )

    features = tests.get("features", [])
    local_features = tests.get("local-features", features)
    all_features = tests.get("all-features", False)
    if not isinstance(features, list) or not all(isinstance(f, str) for f in features):
        raise RuntimeError(f"{label}.tests field 'features' must be a list of feature names")
    if not isinstance(local_features, list) or not all(
        isinstance(f, str) for f in local_features
    ):
        raise RuntimeError(
            f"{label}.tests field 'local-features' must be a list of feature names"
        )
    if not isinstance(all_features, bool):
        raise RuntimeError(f"{label}.tests field 'all-features' must be a boolean")
    if features and all_features:
        raise RuntimeError(
            f"{label}.tests sets both 'features' and 'all-features'; they conflict — "
            "pick one feature contract for check, archive, and test"
        )
    if not isinstance(tests.get("l1-include-slow", False), bool):
        raise RuntimeError(f"{label}.tests field 'l1-include-slow' must be a boolean")
    if not isinstance(tests.get("requires-toolchain", False), bool):
        raise RuntimeError(f"{label}.tests field 'requires-toolchain' must be a boolean")

    tools = tests.get("runner-tools", [])
    if not isinstance(tools, list) or not all(isinstance(t, str) for t in tools):
        raise RuntimeError(f"{label}.tests field 'runner-tools' must be a list of tool names")
    invalid_tools = [t for t in tools if t not in KNOWN_RUNNER_TOOLS]
    if invalid_tools:
        raise RuntimeError(
            f"{label}.tests names unknown runner tool(s) {invalid_tools}; the "
            f"vocabulary is closed: {sorted(KNOWN_RUNNER_TOOLS)}"
        )

    serial_reason = tests.get("l2-serial-reason")
    if "l2-serial" in tools:
        if "L2" not in tiers:
            raise RuntimeError(f"{label}.tests names the 'l2-serial' runner tool without the L2 tier")
        if not isinstance(serial_reason, str) or not serial_reason.strip():
            raise RuntimeError(
                f"{label}.tests names the 'l2-serial' runner tool without 'l2-serial-reason'; "
                "L2 runs in parallel unless the package states why it cannot"
            )
    elif serial_reason is not None:
        raise RuntimeError(
            f"{label}.tests sets 'l2-serial-reason' without the 'l2-serial' runner tool"
        )

    validate_archive_includes(label, tests.get("archive-includes", []))
    validate_sidecars(label, tests.get("sidecars", []), root)
    validate_source_inputs(label, tests.get("source-inputs", []), root)

    suites = tests.get("companion-suites", [])
    if not isinstance(suites, list) or not all(isinstance(s, str) for s in suites):
        raise RuntimeError(
            f"{label}.tests field 'companion-suites' must be a list of suite names"
        )
    companions = {
        suite_name: entry
        for suite_name, entry in SUITE_REGISTRY.items()
        if entry["kind"] == "companion"
    }
    # Registration and recipe existence only. Whether the DECLARER is the
    # registered owner is a property of the whole declaration set — one manifest
    # cannot tell a wrong owner from a second one — so `validate_suite_registry`
    # owns that check.
    for suite in suites:
        registered = companions.get(suite)
        if registered is None:
            raise RuntimeError(
                f"{label}.tests names unknown companion suite '{suite}'; registered: "
                f"{sorted(companions)}"
            )
        # Every Just recipe the suite names, test half and lint half alike: a
        # renamed `lint-frontend` would otherwise leave the lint cell expecting
        # a companion nothing can run.
        for directory, recipe in registered.get("just", ()):
            justfile = root / directory / "justfile"
            # The root justfile's recipes also live in the `just/*.just` files
            # it imports.
            if directory == ".":
                texts = list(just_sources(root).values())
            else:
                texts = [justfile.read_text(encoding="utf-8")] if justfile.is_file() else []
            # A recipe DEFINITION, not a substring: `test-frontend-watch:` must
            # not satisfy the check for `test-frontend`.
            recipe_defined = any(
                re.search(rf"^{re.escape(recipe)}(?::|\s)", text, re.MULTILINE)
                for text in texts
            )
            if not recipe_defined:
                raise RuntimeError(
                    f"companion suite '{suite}' expects the canonical recipe '{recipe}' in "
                    f"{directory}/justfile, which does not exist"
                )


def load_sidecars(root: Path) -> dict[str, dict[str, Any]]:
    """The closed build-sidecar vocabulary, from the one file that owns it.

    Read rather than restated so the planner and `ci-build produce` cannot
    disagree about which names exist.

    ## Errors

    Raises ``RuntimeError`` when the table is absent, unreadable, or written to
    a generation this planner does not understand.
    """
    path = root / SIDECAR_TABLE
    try:
        document = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as error:
        raise RuntimeError(f"cannot read the build-sidecar table {path}: {error}") from error
    version = document.get("schema_version")
    if version != SIDECAR_SCHEMA_VERSION:
        raise RuntimeError(
            f"{path} is sidecar schema version {version}, this planner reads "
            f"{SIDECAR_SCHEMA_VERSION}"
        )
    sidecars = document.get("sidecars")
    if not isinstance(sidecars, dict):
        raise RuntimeError(f"{path} field 'sidecars' must be an object")
    return sidecars


def validate_archive_includes(label: str, entries: Any) -> None:
    """Validate a package's declared archive includes.

    Each entry names a build output relative to the profile directory. The
    shape is checked here rather than at produce time because a malformed path
    is a scheduling-time mistake: it would otherwise surface as a failed
    producer minutes into a CI run.

    ## Errors

    Raises ``RuntimeError`` naming the offending entry.
    """
    if not isinstance(entries, list) or not all(isinstance(entry, str) for entry in entries):
        raise RuntimeError(
            f"{label}.tests field 'archive-includes' must be a list of paths"
        )
    for entry in entries:
        residue = entry
        for placeholder in INCLUDE_PLACEHOLDERS:
            residue = residue.replace(placeholder, "")
        if not entry or entry != entry.strip():
            raise RuntimeError(
                f"{label}.tests archive include {entry!r} is empty or padded with whitespace"
            )
        if "{" in residue or "}" in residue:
            raise RuntimeError(
                f"{label}.tests archive include {entry!r} uses an unknown placeholder; "
                f"known: {list(INCLUDE_PLACEHOLDERS)}"
            )
        if "\\" in entry:
            raise RuntimeError(
                f"{label}.tests archive include {entry!r} must use forward slashes; one "
                "spelling has to travel between a Windows producer and its consumer"
            )
        if entry.startswith("/") or (len(entry) > 1 and entry[1] == ":"):
            raise RuntimeError(
                f"{label}.tests archive include {entry!r} must be relative to the profile "
                "output directory, not absolute"
            )
        if ".." in entry.split("/"):
            raise RuntimeError(
                f"{label}.tests archive include {entry!r} escapes the target directory"
            )
        if entry.split("/")[0] in {"debug", "release", "target"}:
            raise RuntimeError(
                f"{label}.tests archive include {entry!r} names its own profile directory; "
                "entries are relative to it, and the producer supplies the "
                "<triple>/<profile> prefix its invocation created"
            )


def missing_tier_sidecars(record: dict[str, Any]) -> list[str]:
    """The sidecars a package's CI-hostable L2 tier needs and does not declare.

    `just _test_l2` spawns the harness broker and runs the backend proof. Both
    were `cargo` invocations at recipe time; an archive consumer has no Cargo,
    so a package that executes L2 on a runner and declares neither would reach
    a compiler it does not have — the one repair the specification forbids,
    discovered inside a tier rather than before the run.

    Scoped to `tmux` because it is the only L2 backend a runner provides: a
    package whose L2 declares GUI emulators alone renders a governed capability
    gap, never executes the tier, and declaring the sidecars there would compile
    two binaries for no reader and change its build key for nothing.

    Answered rather than raised, because this is a property of the REAL
    workspace: a synthetic L2 fixture models scheduling, has no recipe to run,
    and must not be made to carry a declaration it has no use for.
    """
    if "L2" not in record.get("tiers", []):
        return []
    if CI_HOSTABLE_L2_BACKEND not in record.get("l2_backends", []):
        return []
    declared = record.get("sidecars", [])
    return [name for name in HOSTABLE_L2_SIDECARS if name not in declared]


def validate_sidecars(label: str, names: Any, root: Path) -> None:
    """Validate a package's declared build sidecars against the closed table.

    ## Errors

    Raises ``RuntimeError`` naming the unknown or duplicated sidecar.
    """
    if not isinstance(names, list) or not all(isinstance(name, str) for name in names):
        raise RuntimeError(f"{label}.tests field 'sidecars' must be a list of sidecar names")
    if len(set(names)) != len(names):
        raise RuntimeError(f"{label}.tests field 'sidecars' has duplicates: {names}")
    if not names:
        # The table is read only by a package that names something in it, so a
        # workspace with no sidecars at all — every synthetic fixture, and most
        # real packages — never has to carry one.
        return
    known = load_sidecars(root)
    unknown = [name for name in names if name not in known]
    if unknown:
        raise RuntimeError(
            f"{label}.tests names unknown build sidecar(s) {unknown}; the vocabulary is "
            f"closed by {SIDECAR_TABLE}: {sorted(known)}"
        )


def validate_source_inputs(label: str, paths: Any, root: Path) -> None:
    """Validate a package's declared `source-inputs`.

    Each entry must be a tracked-style repository path (forward slashes, no
    `.`/`..`) to an existing source file. A non-source path needs no
    declaration — the test-input scan already covers it — and a missing one is
    a stale declaration, which would otherwise schedule nothing silently.
    Whether the path lies outside the declaring package is checked by
    `package_ci_policy`, which knows the manifest directory.

    ## Errors

    Raises ``RuntimeError`` naming the malformed, duplicated, non-source, or
    missing entry.
    """
    if not isinstance(paths, list) or not all(isinstance(path, str) for path in paths):
        raise RuntimeError(
            f"{label}.tests field 'source-inputs' must be a list of repository paths"
        )
    if len(set(paths)) != len(paths):
        raise RuntimeError(f"{label}.tests field 'source-inputs' has duplicates: {paths}")
    for path in paths:
        if test_inputs.normalize(path) != path:
            raise RuntimeError(
                f"{label}.tests source input {path!r} must be a repository-relative "
                "path spelled with '/' and no '.' or '..' components"
            )
        if not is_package_source_path(PurePosixPath(path)):
            raise RuntimeError(
                f"{label}.tests source input {path!r} is not source; a non-source "
                "file a test reads is found without a declaration"
            )
        if not (root / path).is_file():
            raise RuntimeError(
                f"{label}.tests source input {path!r} does not exist; drop or "
                "rename the stale declaration"
            )


def package_ci_policy(
    packages: dict[str, dict[str, Any]],
    runner_labels: set[str],
    root: Path,
    today: date | None = None,
) -> dict[str, dict[str, Any]]:
    """Resolve every workspace package's CI policy from its own manifest.

    A package with no `[package.metadata.ci]` defaults to `gates = true` and
    the L1 tier. Non-gating is never inferred from zero observed tests.
    """
    today = today or date.today()
    policy: dict[str, dict[str, Any]] = {}
    for package in packages.values():
        name = package["name"]
        ci = (package.get("metadata") or {}).get("ci") or {}
        if not isinstance(ci, dict):
            raise RuntimeError(f"package '{name}' [package.metadata.ci] must be an object")
        validate_package_ci(name, ci, runner_labels, root, today)

        tests = ci.get("tests", {})
        record: dict[str, Any] = {
            "package": name,
            "gates": ci.get("gates", True),
            "tiers": tests.get("tiers", ["L1"]),
            "l2_backends": tests.get("l2-backends", []),
            "features": tests.get("features", []),
            "all_features": tests.get("all-features", False),
            "l1_include_slow": tests.get("l1-include-slow", False),
            "companion_suites": tests.get("companion-suites", []),
            "requires_toolchain": tests.get("requires-toolchain", False),
            "native": ci.get("native", {}),
            "archive_includes": tests.get("archive-includes", []),
            "sidecars": tests.get("sidecars", []),
            "source_inputs": tests.get("source-inputs", []),
            "unimplemented": tests.get("unimplemented"),
        }
        for path in record["source_inputs"]:
            own = manifest_directory(root, package).as_posix()
            if own in (".", "") or path.startswith(own + "/"):
                raise RuntimeError(
                    f"package '{name}' [package.metadata.ci].tests source input "
                    f"{path!r} is its own source, which already selects its tests"
                )
        record["runner_tools"] = sorted(tests.get("runner-tools", []))
        if not record["gates"]:
            record["exclusion"] = {
                "exclusion_class": ci["exclusion-class"],
                "owner": ci["owner"],
                "reason": ci["reason"],
                "expiry": ci.get("expiry"),
            }
        policy[name] = record
    return policy


# ---------------------------------------------------------------------------
# Workspace graph
# ---------------------------------------------------------------------------


def workspace_packages(metadata: dict[str, Any]) -> dict[str, dict[str, Any]]:
    members = set(_expect_strings(metadata.get("workspace_members"), "metadata", "workspace_members"))
    return {
        package["id"]: package
        for package in _expect(metadata.get("packages"), list, "metadata", "packages")
        if package["id"] in members
    }


def package_area(relative_manifest_directory: PurePosixPath | str) -> str:
    """The package area a workspace member belongs to.

    Replicates `sniff repo package-area`, whose rule is the directory path
    between the repository root and the package directory, or `root` when the
    package sits directly under it (`make_package_area` in
    `sniff/lib/src/filesystem/repo/detection.rs`). Nested areas fall out of the
    same rule: `claudine/rendezvous/core` belongs to `claudine/rendezvous`.

    The mapping is derived rather than committed on purpose (Design Decision
    3). A committed table would be a second policy store, free to drift from
    sniff without anything failing.

    ## Examples

    ```python
    assert package_area("claudine/lib") == "claudine"
    assert package_area("claudine/rendezvous/core") == "claudine/rendezvous"
    assert package_area("renderable") == "root"
    ```
    """
    parent = PurePosixPath(relative_manifest_directory).parent
    if parent.as_posix() in (".", ""):
        return ROOT_AREA
    if parent.as_posix() == ROOT_AREA:
        raise RuntimeError(
            f"{relative_manifest_directory!r} sits in a directory named "
            f"{ROOT_AREA!r}, the planner's name for the repository-root area; "
            "the two would share one area"
        )
    return parent.as_posix()


def area_slug(area: str) -> str:
    """A nested area name, spelled so it can be a GitHub artifact name.

    `/` is rejected in artifact names, so `claudine/rendezvous` would silently
    fail its upload. The slug is presentation only: `--area` and every stored
    record still carry the real area name.

    ## Examples

    ```python
    assert area_slug("claudine/rendezvous") == "claudine--rendezvous"
    ```
    """
    return area.replace("/", "--")


#: A test the harness would run: `#[test]` and its path-qualified forms
#: (`#[tokio::test]`), the attribute macros of `rstest`, `test-case`, and
#: `wasm-bindgen-test`, and `proptest!` blocks.
_TEST_MARKER = re.compile(
    r"#\[\s*(?:[A-Za-z_][\w]*::)*(?:test|rstest|test_case|wasm_bindgen_test)\b"
    r"|\bproptest!"
)


def package_has_tests(root: Path, package: dict[str, Any]) -> bool:
    """Whether a package's own source declares any test.

    Read only for a package declaring `unimplemented`, so a test this scan
    cannot recognize never drops coverage from a package that made no such
    declaration. Any Rust file under `tests/` counts as a test.
    """
    directory = root / manifest_directory(root, package)
    for path in directory.rglob("*.rs"):
        relative = path.relative_to(directory).parts
        if "target" in relative:
            continue
        if relative[0] == "tests":
            return True
        try:
            if _TEST_MARKER.search(path.read_text(encoding="utf-8", errors="replace")):
                return True
        except OSError:
            # Unreadable source is assumed to hold tests: the safe direction
            # schedules the cell rather than dropping it.
            return True
    return False


def manifest_directory(root: Path, package: dict[str, Any]) -> PurePosixPath:
    """A package's manifest directory, relative to the repository root."""
    relative = Path(package["manifest_path"]).resolve().parent.relative_to(root.resolve())
    return PurePosixPath(relative.as_posix())


def declared_target_kinds(package: dict[str, Any]) -> list[str]:
    """The Cargo target kinds a package actually declares.

    Read from `cargo metadata` rather than assumed, so "does this package have
    benches to compile?" is answered by the manifest instead of by a blanket
    `--all-targets`. A package with no `targets` key at all (the synthetic
    metadata the unit tests build) is treated as a plain library, which is the
    narrowest honest default.
    """
    targets = package.get("targets")
    if not targets:
        return ["lib"]
    kinds: set[str] = set()
    for target in targets:
        for kind in target.get("kind", []):
            if kind in LIBRARY_TARGET_KINDS:
                kinds.add("lib")
            elif kind in TARGET_KINDS:
                kinds.add(kind)
    return [kind for kind in TARGET_KINDS if kind in kinds]


def uncovered_target_kinds(target_kinds: Sequence[str]) -> list[str]:
    """The declared kinds no test gate compiles, in `TARGET_KINDS` order."""
    return [kind for kind in TARGET_KINDS if kind in target_kinds and kind not in L1_TARGET_KINDS]


def check_arguments(package: str, target_kinds: Sequence[str], features: str) -> str:
    """The `cargo check` arguments for a package's uncovered target kinds.

    Explicit selectors only (`--examples`, `--benches`): the L1 build already
    compiled `lib`, `bin`, and `test`, so a check that re-selects them claims
    nothing new and costs a second compile. A package with no uncovered kind
    owns no check cell, and its arguments are just the selector and features.
    """
    selectors = [CHECK_SELECTORS[kind] for kind in uncovered_target_kinds(target_kinds)]
    return " ".join(part for part in ["-p", package, *selectors, features] if part)


def dependent_seam(
    dependents: Sequence[str], packages_by_name: dict[str, dict[str, Any]]
) -> dict[str, Any] | None:
    """The unchanged dependents a changed package compiles in its own check.

    One `cargo check` for all of them: every `-p`, then the union of the
    `DEPENDENT_SELECTORS` their declared kinds need. A selector appears only
    when at least one listed dependent declares that kind, so no flag is a
    no-op. No feature flags: the seam is the public API under each dependent's
    default features, and declared-feature coverage is the dependent's own L1
    when it is itself selected.

    ## Returns

    `{"dependents": [...], "check_args": "..."}`, or `None` when there is
    nothing to compile — the record then carries no `dependent_seam` at all.
    """
    names = sorted(dependents)
    if not names:
        return None
    kinds: set[str] = set()
    for name in names:
        kinds.update(declared_target_kinds(packages_by_name[name]))
    selectors = [
        DEPENDENT_SELECTORS[kind] for kind in TARGET_KINDS if kind in kinds and kind in DEPENDENT_SELECTORS
    ]
    parts = [part for name in names for part in ("-p", name)] + selectors
    return {"dependents": names, "check_args": " ".join(parts)}


def package_directories(
    root: Path, packages: dict[str, dict[str, Any]]
) -> list[tuple[PurePosixPath, str]]:
    directories = []
    for package_id, package in packages.items():
        manifest = Path(package["manifest_path"]).resolve()
        relative = manifest.parent.relative_to(root.resolve())
        directories.append((PurePosixPath(relative.as_posix()), package_id))
    return sorted(directories, key=lambda item: len(item[0].parts), reverse=True)


#: A member's active edges to other members: target package id -> dependency
#: kinds (`None` normal, `"dev"`, `"build"`).
MemberGraph = dict[str, dict[str, set[Optional[str]]]]

_DEPENDENCY_KINDS = (None, "dev", "build")


@dataclass
class _GraphEntry:
    """One dependency declaration, in the shape `cargo metadata --no-deps` reports."""

    key: str
    kind: str | None
    optional: bool
    default: bool
    features: list[str]
    target: str | None


@dataclass
class _GraphNode:
    """A package whose features the solver tracks: a member or a reachable local path package."""

    label: str
    member: bool
    features: dict[str, list[str]]
    entries: list[_GraphEntry]


def _graph_error(label: str, message: str) -> RuntimeError:
    return RuntimeError(f"member dependency graph: {label}: {message}")


def _expect(value: Any, kind: type, label: str, field: str) -> Any:
    if not isinstance(value, kind) or (kind is int and isinstance(value, bool)):
        raise _graph_error(
            label, f"'{field}' must be {kind.__name__}, got {type(value).__name__}: {value!r}"
        )
    return value


def _expect_strings(value: Any, label: str, field: str) -> list[str]:
    _expect(value, list, label, field)
    for item in value:
        _expect(item, str, label, f"{field} item")
    return value


class _MemberGraphBuilder:
    """Reads member records and reachable local manifests into solver nodes.

    Only *member* records come from `cargo metadata`. A local path package
    outside the member set has no record under `--no-deps`, yet it can request
    features on members, so each reachable one is read once from its own
    manifest (`tomllib`, with `workspace = true` inheritance for its dependency
    entries). Its dev-dependencies are ignored, as Cargo ignores them for a
    dependency.
    """

    def __init__(self, member_dirs: dict[str, str]) -> None:
        self.member_by_dir = member_dirs
        self.nodes: dict[str, _GraphNode] = {}
        self._real: dict[str, str] = {}
        self._documents: dict[str, dict[str, Any]] = {}

    def real_path(self, path: str) -> str:
        """One host-native spelling per directory: symlinks resolved, case per OS."""
        spelled = self._real.get(path)
        if spelled is None:
            spelled = self._real[path] = os.path.normcase(os.path.realpath(path))
        return spelled

    def target_for(self, directory: str, label: str) -> str:
        spelled = self.real_path(directory)
        member = self.member_by_dir.get(spelled)
        if member is not None:
            return member
        return self.outside_node(spelled, label)

    def document(self, manifest: Path, label: str) -> dict[str, Any]:
        cached = self._documents.get(str(manifest))
        if cached is not None:
            return cached
        if tomllib is None:
            raise _graph_error(
                label,
                f"depends on the local package {manifest.parent}, outside the workspace, "
                f"whose features need its manifest read but this interpreter has no "
                f"`tomllib` (Python {sys.version_info.major}.{sys.version_info.minor}); "
                "resolving a plan needs Python 3.11 or newer",
            )
        try:
            document = tomllib.loads(manifest.read_text(encoding="utf-8"))
        except (OSError, tomllib.TOMLDecodeError, UnicodeDecodeError) as error:
            raise _graph_error(label, f"cannot read {manifest}: {error}") from error
        self._documents[str(manifest)] = document
        return document

    def workspace_dependencies(self, directory: Path, label: str) -> tuple[Path, dict[str, Any]]:
        for candidate in (directory, *directory.parents):
            manifest = candidate / "Cargo.toml"
            if not manifest.is_file():
                continue
            workspace = self.document(manifest, label).get("workspace")
            if workspace is not None:
                dependencies = _expect(
                    workspace.get("dependencies", {}), dict, str(manifest), "workspace.dependencies"
                )
                return candidate, dependencies
        raise _graph_error(label, f"`workspace = true` but no workspace root above {directory}")

    def outside_node(self, spelled: str, label: str) -> str:
        node_id = f"outside:{spelled}"
        if node_id in self.nodes:
            return node_id
        directory = Path(spelled)
        manifest = directory / "Cargo.toml"
        if not manifest.is_file():
            raise _graph_error(label, f"path dependency {spelled} has no Cargo.toml")
        document = self.document(manifest, label)
        manifest_label = str(manifest)
        features = {
            name: list(_expect_strings(items, manifest_label, f"features.{name}"))
            for name, items in _expect(
                document.get("features", {}), dict, manifest_label, "features"
            ).items()
        }
        node = self.nodes[node_id] = _GraphNode(manifest_label, False, features, [])
        sources: list[tuple[Any, str | None]] = [
            (document.get("dependencies"), None),
            (document.get("build-dependencies"), "build"),
        ]
        for platform in _expect(document.get("target", {}), dict, manifest_label, "target").values():
            sources.append((platform.get("dependencies"), None))
            sources.append((platform.get("build-dependencies"), "build"))
        for table, kind in sources:
            if table is None:
                continue
            _expect(table, dict, manifest_label, "dependencies")
            for key, spec in table.items():
                node.entries.append(self.outside_entry(directory, key, spec, kind, manifest_label))
        for entry in node.entries:
            if entry.optional and not any(
                f"dep:{entry.key}" in items for items in features.values()
            ):
                features.setdefault(entry.key, [f"dep:{entry.key}"])
        return node_id

    def outside_entry(
        self, directory: Path, key: str, spec: Any, kind: str | None, label: str
    ) -> _GraphEntry:
        if isinstance(spec, str):
            spec = {"version": spec}
        _expect(spec, dict, label, f"dependency '{key}'")
        base: dict[str, Any] = spec
        base_directory = directory
        features = list(_expect_strings(spec.get("features", []), label, f"{key}.features"))
        if spec.get("workspace") is True:
            base_directory, workspace_table = self.workspace_dependencies(directory, label)
            if key not in workspace_table:
                raise _graph_error(label, f"`{key}` uses `workspace = true` but the workspace has no such dependency")
            base = workspace_table[key]
            if isinstance(base, str):
                base = {"version": base}
            _expect(base, dict, label, f"workspace dependency '{key}'")
            features = list(_expect_strings(base.get("features", []), label, f"{key}.features")) + features
        path = base.get("path")
        target = None
        if path is not None:
            _expect(path, str, label, f"{key}.path")
            target = self.target_for(str(base_directory / path), f"{label} dependency '{key}'")
        default = base.get("default-features", base.get("default_features", True))
        return _GraphEntry(
            key=key,
            kind=kind,
            optional=bool(spec.get("optional", False)),
            default=bool(default),
            features=features,
            target=target,
        )

    def member_node(self, package: dict[str, Any]) -> None:
        label = f"package '{package.get('name', package['id'])}'"
        features = {
            name: list(_expect_strings(items, label, f"features.{name}"))
            for name, items in _expect(package.get("features"), dict, label, "features").items()
        }
        node = self.nodes[package["id"]] = _GraphNode(label, True, features, [])
        for raw in _expect(package.get("dependencies"), list, label, "dependencies"):
            _expect(raw, dict, label, "dependencies item")
            name = _expect(raw.get("name"), str, label, "dependency name")
            entry_label = f"{label} dependency '{name}'"
            kind = raw.get("kind")
            if kind not in _DEPENDENCY_KINDS:
                raise _graph_error(entry_label, f"unsupported dependency kind {kind!r}")
            rename = raw.get("rename")
            if rename is not None:
                _expect(rename, str, entry_label, "rename")
            path = raw.get("path")
            target = None
            if path is not None:
                _expect(path, str, entry_label, "path")
                if path == "":
                    raise _graph_error(entry_label, "'path' is empty")
                target = self.target_for(path, entry_label)
            node.entries.append(
                _GraphEntry(
                    key=rename or name,
                    kind=kind,
                    optional=_expect(raw.get("optional"), bool, entry_label, "optional"),
                    default=_expect(
                        raw.get("uses_default_features"), bool, entry_label, "uses_default_features"
                    ),
                    features=list(_expect_strings(raw.get("features"), entry_label, "features")),
                    target=target,
                )
            )


def _reject_member_replacements(
    metadata: dict[str, Any], member_names: set[str], member_dirs: dict[str, str], builder: _MemberGraphBuilder
) -> None:
    """Refuse a `[patch]`, `[replace]` or config override that could name a member.

    A replacement can map a registry dependency onto a member, which path
    matching cannot see; a missing edge there would under-select silently.
    """
    workspace_root = metadata.get("workspace_root")
    if workspace_root is None:
        return
    root = Path(_expect(workspace_root, str, "metadata", "workspace_root"))
    candidates = [root / "Cargo.toml"]
    for directory in (root, *root.parents):
        candidates += [directory / ".cargo" / "config.toml", directory / ".cargo" / "config"]
    cargo_home = os.environ.get("CARGO_HOME") or str(Path.home() / ".cargo")
    candidates += [Path(cargo_home) / "config.toml", Path(cargo_home) / "config"]
    for candidate in candidates:
        try:
            text = candidate.read_text(encoding="utf-8")
        except OSError:
            continue
        if "[patch" not in text and "[replace" not in text and "patch." not in text:
            continue
        document = builder.document(candidate, "workspace replacements")
        patched: list[tuple[str, Any]] = []
        for source in (document.get("patch") or {}).values():
            patched.extend(source.items())
        patched.extend(
            (spec.split(":")[0], value) for spec, value in (document.get("replace") or {}).items()
        )
        for name, value in patched:
            path = value.get("path") if isinstance(value, dict) else None
            if name in member_names or (
                isinstance(path, str)
                and builder.real_path(str(candidate.parent / path)) in member_dirs
            ):
                raise _graph_error(
                    str(candidate),
                    f"[patch]/[replace] of '{name}' could map a dependency onto a workspace "
                    "member, which the planner's path matching cannot see",
                )


def member_dependency_graph(metadata: dict[str, Any]) -> MemberGraph:
    """The workspace-wide active member-to-member dependency graph.

    Reproduces the member edges of a full `cargo metadata` resolve from the
    members' own `--no-deps` records, so no registry or network is needed. The
    view is the planner's existing one: every member starts with its `default`
    feature, feature requests unify across the workspace, and `target` cfgs are
    not evaluated. Nothing here reads `resolve`.

    Features and activated dependency keys only accumulate, so the fixpoint
    terminates for dependency and feature cycles alike.

    ## Returns

    A key for every member (empty when it has no active member dependency),
    mapping each target member id to the union of kinds over the source's
    *active* entries. Packages outside the workspace feed feature requests into
    the solution but never appear in it, so no `a -> outside -> b` edge is
    bridged.

    ## Errors

    Raises ``RuntimeError`` naming the package and entry for a malformed record,
    an unknown feature request on a member, an ambiguous member path, an
    unsupported dependency kind, or a `[patch]`/`[replace]` that could map onto
    a member.
    """
    members = _expect_strings(metadata.get("workspace_members"), "metadata", "workspace_members")
    records = _expect(metadata.get("packages"), list, "metadata", "packages")
    member_ids = set(members)
    by_id = {record["id"]: record for record in records if record["id"] in member_ids}
    member_dirs: dict[str, str] = {}
    builder = _MemberGraphBuilder(member_dirs)
    for package_id, record in by_id.items():
        spelled = builder.real_path(str(Path(record["manifest_path"]).parent))
        if spelled in member_dirs:
            raise _graph_error(
                f"package '{record['name']}'",
                f"shares manifest directory {spelled} with member {member_dirs[spelled]!r}",
            )
        member_dirs[spelled] = package_id
    for record in by_id.values():
        builder.member_node(record)
    _reject_member_replacements(
        metadata, {record["name"] for record in by_id.values()}, member_dirs, builder
    )
    return _solve_member_graph(builder.nodes, list(by_id))


def _solve_member_graph(nodes: dict[str, _GraphNode], members: list[str]) -> MemberGraph:
    graph: MemberGraph = {package_id: {} for package_id in members}
    features_on: set[tuple[str, str]] = set()
    deps_on: set[tuple[str, str]] = set()
    entries_on: set[tuple[str, int]] = set()
    reached: set[str] = set()
    requests: dict[tuple[str, str], set[str]] = {}
    queue: list[tuple[Any, ...]] = []

    def reach(node_id: str) -> None:
        if node_id in reached:
            return
        reached.add(node_id)
        for index, entry in enumerate(nodes[node_id].entries):
            if not entry.optional:
                queue.append(("entry", node_id, index))

    def keyed(node_id: str, key: str) -> list[int]:
        return [i for i, entry in enumerate(nodes[node_id].entries) if entry.key == key]

    for package_id in members:
        reach(package_id)
        if "default" in nodes[package_id].features:
            queue.append(("feature", package_id, "default", "root"))

    while queue:
        step = queue.pop()
        node_id = step[1]
        node = nodes[node_id]
        if step[0] == "feature":
            feature, why = step[2], step[3]
            if (node_id, feature) in features_on:
                continue
            if feature not in node.features:
                raise _graph_error(node.label, f"unknown feature '{feature}' ({why})")
            features_on.add((node_id, feature))
            for item in node.features[feature]:
                origin = f"listed in feature '{feature}'"
                if item.startswith("dep:"):
                    queue.append(("dep", node_id, item[4:], origin))
                elif "/" in item:
                    key, requested = item.split("/", 1)
                    weak = key.endswith("?")
                    key = key.rstrip("?")
                    indexes = keyed(node_id, key)
                    if not indexes:
                        raise _graph_error(node.label, f"feature '{feature}' names unknown dependency '{key}'")
                    # Cargo's dependency resolver, which `cargo metadata` reports,
                    # activates `k` for the weak form too; only the same-named
                    # feature stays off. The feature resolver that decides what
                    # compiles is stricter, but it is not what the planner read.
                    queue.append(("dep", node_id, key, origin))
                    if not weak and key in node.features and any(node.entries[i].optional for i in indexes):
                        queue.append(("feature", node_id, key, origin))
                    requests.setdefault((node_id, key), set()).add(requested)
                    for index in indexes:
                        if (node_id, index) in entries_on and node.entries[index].target:
                            queue.append(
                                ("feature", node.entries[index].target, requested, f"requested by {node.label} via '{item}'")
                            )
                else:
                    queue.append(("feature", node_id, item, origin))
        elif step[0] == "dep":
            key = step[2]
            if (node_id, key) in deps_on:
                continue
            indexes = keyed(node_id, key)
            if not indexes:
                raise _graph_error(node.label, f"unknown dependency '{key}' ({step[3]})")
            deps_on.add((node_id, key))
            queue.extend(("entry", node_id, index) for index in indexes)
        else:
            index = step[2]
            if (node_id, index) in entries_on:
                continue
            entries_on.add((node_id, index))
            entry = node.entries[index]
            if entry.target is None:
                continue
            if node.member and nodes[entry.target].member:
                graph[node_id].setdefault(entry.target, set()).add(entry.kind)
            reach(entry.target)
            why = f"requested by {node.label} dependency '{entry.key}'"
            for feature in entry.features:
                queue.append(("feature", entry.target, feature, why))
            if entry.default and "default" in nodes[entry.target].features:
                queue.append(("feature", entry.target, "default", why))
            for feature in sorted(requests.get((node_id, entry.key), ())):
                queue.append(("feature", entry.target, feature, why))
    return graph


def reverse_dependency_map(
    graph: MemberGraph, packages: dict[str, dict[str, Any]]
) -> dict[str, set[str]]:
    """Each workspace member's DIRECT reverse dependencies among the members."""
    reverse_dependencies: dict[str, set[str]] = {
        package_id: set() for package_id in packages
    }
    for package_id, targets in graph.items():
        if package_id not in packages:
            continue
        for dependency_id in targets:
            if dependency_id in reverse_dependencies:
                reverse_dependencies[dependency_id].add(package_id)
    return reverse_dependencies


def direct_dependents(
    seeds: set[str], graph: MemberGraph, packages: dict[str, dict[str, Any]]
) -> set[str]:
    """The changed packages plus their DIRECT reverse Cargo dependencies.

    Deliberately not transitive (decided 2026-08-13, cost): a change two hops
    away is not re-tested here. The accepted trade-off is that a regression
    observable only through an intermediate package lands silently and
    surfaces the next time the intermediate itself is touched (or on a
    `workflow_dispatch` full run).
    """
    reverse_dependencies = reverse_dependency_map(graph, packages)

    affected = set(seeds)
    for package_id in seeds:
        affected.update(reverse_dependencies.get(package_id, set()))
    return affected


def is_package_source_path(path: PurePosixPath) -> bool:
    """Whether a package-owned path can change compiled or executed behavior."""
    return path.name == "build.rs" or path.suffix.lower() in SOURCE_SUFFIXES


def build_closure(
    seed: str, graph: MemberGraph, packages: dict[str, dict[str, Any]]
) -> set[str]:
    """Forward dependency closure for build provisioning.

    Testing a package compiles its own dev-dependencies and, transitively, the
    normal and build dependencies of everything reached. Dev-dependencies of
    *dependencies* are never built, so they do not propagate. Target
    restrictions are deliberately not evaluated: a library needed on one
    platform is installed on all, which is the safe direction and matches how
    the declarations were consumed before.

    The closure comes from the workspace-unified member graph
    (`member_dependency_graph`), not from any job's declared feature set: an
    OPTIONAL edge (e.g. biscuit-speaks -> playa) is present here only because
    some member enables it. If every enabling edge disappears, the union
    silently loses the optional package's native requirements.
    `test_affected_scope.py` pins the known instance (biscuit-speaks -> playa)
    against the real workspace so the coupling fails loudly instead of silently.
    """

    def edges(package_id: str, include_dev: bool) -> list[str]:
        return [
            dependency
            for dependency, kinds in graph.get(package_id, {}).items()
            if include_dev or kinds != {"dev"}
        ]

    closure = {seed}
    pending = [seed]
    first = True
    while pending:
        current = pending.pop()
        for dependency in edges(current, include_dev=first and current == seed):
            if dependency in packages and dependency not in closure:
                closure.add(dependency)
                pending.append(dependency)
        if current == seed:
            first = False
    return closure


def validate_no_shadow_workspaces(metadata: dict[str, Any], root: Path) -> None:
    """No directory may re-declare a root workspace member in its own workspace.

    A nested ``[workspace]`` whose members are also root members makes the same
    package resolve into two different workspaces depending on the current
    directory. Cargo picks the nearest ancestor workspace root, so ``cd <dir> &&
    cargo test`` then gets a different target directory, a different lockfile
    (hence different dependency versions than the root build ships), and
    different config discovery — which is how ``.config/nextest.toml``'s ``ci``
    profile became invisible to three areas.

    A genuinely standalone workspace is fine; it is only a shadow when its
    members overlap the root workspace.

    ## Errors

    Raises ``RuntimeError`` naming each shadowing manifest.
    """
    member_dirs = {
        Path(package["manifest_path"]).parent.resolve()
        for package in workspace_packages(metadata).values()
    }

    shadows: list[str] = []
    for manifest in sorted(root.glob("*/Cargo.toml")):
        if manifest.parent.resolve() == root.resolve():
            continue
        text = manifest.read_text(encoding="utf-8")
        if "[workspace]" not in text:
            continue
        nested_root = manifest.parent.resolve()
        if any(
            member == nested_root or nested_root in member.parents
            for member in member_dirs
        ):
            # POSIX separators so the message is identical on every runner
            # OS and stays copy-pasteable (`global_trigger` normalizes likewise).
            shadows.append(manifest.relative_to(root).as_posix())

    if shadows:
        raise RuntimeError(
            "nested [workspace] manifests shadow root workspace members: "
            f"{shadows}. Delete the nested [workspace] so the package resolves "
            "to one workspace, one target directory, one lockfile, and one "
            "`.config/nextest.toml`, regardless of the working directory."
        )


def normalized_path(raw_file: str) -> str:
    """One spelling for a changed path, whatever the caller's OS produced.

    Every path comparison here — ownership, global triggers, the change
    inventory — is defined over this form, so a Windows-spelled diff and a
    POSIX-spelled one select the same packages and inventory the same paths.
    """
    return raw_file.replace("\\", "/").removeprefix("./")


def is_global_path(raw_file: str) -> bool:
    normalized = normalized_path(raw_file)
    return normalized in GLOBAL_PATHS or normalized.startswith(GLOBAL_PREFIXES)


def diff_against(base_ref: str, path: str, *, root: Path = ROOT) -> str | None:
    """Unified diff of `path` between `base_ref` and the working tree.

    `None` when Git cannot produce it (unknown ref, shallow clone, no Git),
    which callers must treat as "undecidable": the global trigger then stands.
    """
    try:
        result = subprocess.run(
            ["git", "diff", "--no-color", "--unified=0", base_ref, "--", path],
            capture_output=True,
            text=True,
            check=False,
            cwd=root,
        )
    except OSError:
        return None
    if result.returncode != 0:
        return None
    return result.stdout


def diff_changes_more_than_comments(diff_text: str) -> bool:
    """True when a unified diff adds or removes a line that is not a `#` comment
    or blank.

    Every global input — justfiles, TOML, workflow YAML, this script — uses `#`
    line comments, so one rule covers them all. It is deliberately naive about
    context: a changed `#` line inside a shell heredoc is still ignored, which
    can only ever make CI *smaller* by not noticing text no build executes.
    """
    for line in diff_text.splitlines():
        if line.startswith(("+++", "---")):
            continue
        if not line.startswith(("+", "-")):
            continue
        body = line[1:].strip()
        if body and not body.startswith("#"):
            return True
    return False


def read_at_ref(base_ref: str, path: str, *, root: Path = ROOT) -> str | None:
    """The content of `path` at `base_ref`, or `None` when Git cannot produce
    it (unknown ref, path absent there, no Git) — undecidable, so callers widen.
    """
    try:
        result = subprocess.run(
            ["git", "show", f"{base_ref}:{path}"],
            capture_output=True,
            text=True,
            check=False,
            cwd=root,
        )
    except OSError:
        return None
    if result.returncode != 0:
        return None
    return result.stdout


def is_just_path(normalized: str) -> bool:
    return normalized in JUST_PATHS or normalized.startswith(JUST_PREFIXES)


# A recipe header: a name at column 0 followed by optional parameters and a
# `:` that is not the `:=` of an assignment. Quiet recipes (`@name:`) are
# matched after their `@` is stripped.
JUST_HEADER = re.compile(r"^(?P<name>[A-Za-z_][\w-]*)(?:\s+[^:]*?)?\s*:(?!=)(?P<deps>.*)$")

# `just <name>` at COMMAND position: the start of a command, or after a shell
# operator or keyword. Not inside prose — "then re-run just init." in an echo
# string is not a call, and treating it as one pulled `init` and every
# `_ensure-*` helper into the lint closure.
JUST_CALL = re.compile(
    r"(?:^|&&|\|\||;|\||\(|`|\bif\b|\bthen\b|\belse\b|\bdo\b|!|--)"
    r"\s*[@-]*just\s+(?P<name>[A-Za-z_][\w-]*)"
)


def parse_just_recipes(text: str) -> tuple[dict[str, dict[str, Any]], list[str]]:
    """Split a justfile into recipes and the text outside them.

    ## Returns

    ``(recipes, other)``: ``recipes`` maps a name to ``{"lines", "deps",
    "calls"}`` — its attribute, header, and body lines with comments and blank
    lines dropped, the recipe names in its header dependencies, and the
    recipe names it invokes at command position. ``other`` is every remaining
    non-comment line (settings, imports, assignments), in order.
    """
    recipes: dict[str, dict[str, Any]] = {}
    other: list[str] = []
    pending_attributes: list[str] = []
    current: dict[str, Any] | None = None

    for raw in text.splitlines():
        stripped = raw.strip()
        if not stripped or stripped.startswith("#"):
            continue
        if raw[0] in " \t":
            if current is None:
                other.append(stripped)
            else:
                current["lines"].append(stripped)
                current["calls"].extend(match.group("name") for match in JUST_CALL.finditer(stripped))
            continue

        current = None
        if stripped.startswith("["):
            pending_attributes.append(stripped)
            continue
        header = JUST_HEADER.match(stripped.lstrip("@"))
        if header is None:
            other.extend(pending_attributes)
            pending_attributes = []
            other.append(stripped)
            continue
        deps = [
            match.group(1)
            for match in re.finditer(r"(?:^|[\s(])([A-Za-z_][\w-]*)", header.group("deps"))
        ]
        current = {
            "lines": [*pending_attributes, stripped],
            "deps": deps,
            "calls": [],
        }
        pending_attributes = []
        recipes[header.group("name")] = current

    other.extend(pending_attributes)
    return recipes, other


def just_recipe_closure(recipes: dict[str, dict[str, Any]], entries: tuple[str, ...]) -> set[str]:
    """Every recipe reachable from `entries` through dependencies and calls."""
    reachable: set[str] = set()
    queue = list(entries)
    while queue:
        name = queue.pop()
        if name in reachable:
            continue
        reachable.add(name)
        recipe = recipes.get(name)
        if recipe is not None:
            queue.extend(recipe["deps"])
            queue.extend(recipe["calls"])
    return reachable


def just_sources(root: Path) -> dict[str, str]:
    """The root justfile and everything under `just/`, as they are on disk."""
    sources: dict[str, str] = {}
    for candidate in sorted([root / "justfile", *(root / "just").glob("*.just")]):
        if candidate.is_file():
            sources[candidate.relative_to(root).as_posix()] = candidate.read_text(encoding="utf-8")
    return sources


def just_change_gates(
    normalized: str,
    base_ref: str,
    root: Path,
    reader: Callable[[str, str], str | None] = read_at_ref,
) -> set[str] | None:
    """The gates a changed just file can affect.

    Compares the file recipe by recipe against `base_ref`: a recipe that
    differs (or exists on one side only) is a trigger for every gate whose CI
    entry recipes reach it, on either side's recipe graph. Any change outside
    a recipe triggers every gate. `None` means the base content was
    unobtainable — undecidable, widen.
    """
    old_text = reader(base_ref, normalized)
    if old_text is None:
        return None
    new_sources = just_sources(root)
    new_text = new_sources.get(normalized, "")

    new_recipes, new_other = parse_just_recipes(new_text)
    old_recipes, old_other = parse_just_recipes(old_text)
    if new_other != old_other:
        return set(GATES)
    changed = {
        name
        for name in set(new_recipes) | set(old_recipes)
        if (new_recipes.get(name) or {}).get("lines") != (old_recipes.get(name) or {}).get("lines")
    }
    if not changed:
        return set()

    old_sources = {**new_sources, normalized: old_text}
    gates: set[str] = set()
    for sources in (new_sources, old_sources):
        graph: dict[str, dict[str, Any]] = {}
        for text in sources.values():
            graph.update(parse_just_recipes(text)[0])
        if changed & just_recipe_closure(graph, CI_RECIPES_ALL_GATES):
            return set(GATES)
        for gate, entries in CI_RECIPES_BY_GATE.items():
            if changed & just_recipe_closure(graph, entries):
                gates.add(gate)
    return gates


def gate_triggers(
    files: list[str],
    root: Path = ROOT,
    base_ref: str | None = None,
    differ: Callable[[str, str], str | None] = diff_against,
    reader: Callable[[str, str], str | None] = read_at_ref,
) -> dict[str, str | None]:
    """For each gate, the first changed path that forces workspace scope for it.

    With `base_ref`, a global path whose diff touches only comments and blank
    lines is not a trigger for any gate: nine comment lines in the root
    justfile once scheduled all 72 packages (PR #59). Without `base_ref`, or
    when the diff or base content is unobtainable, the path triggers every
    gate — the fallback is always wider.
    """
    triggers: dict[str, str | None] = {gate: None for gate in GATES}
    for raw_file in files:
        if not is_global_path(raw_file):
            continue
        normalized = normalized_path(raw_file)
        diff = differ(base_ref, normalized) if base_ref is not None else None
        if diff is not None and not diff_changes_more_than_comments(diff):
            continue
        gates: set[str]
        if is_just_path(normalized):
            # Which gate a just file reaches is a property of its content, so
            # without a readable base it reaches every gate.
            decided = just_change_gates(normalized, base_ref, root, reader) if diff is not None else None
            gates = set(GATES) if decided is None else decided
        elif normalized in GLOBAL_PATHS_ALL_GATES or normalized.startswith(
            GLOBAL_PREFIXES_ALL_GATES
        ):
            gates = set(GATES)
        else:
            # A named input's gate is known from the name alone; a base ref
            # only adds the comment-only exemption above.
            gates = {gate for gate in GATES if normalized in GLOBAL_PATHS_BY_GATE[gate]}
        for gate in gates:
            if triggers[gate] is None:
                triggers[gate] = normalized
    return triggers


def global_trigger(
    files: list[str],
    base_ref: str | None = None,
    differ: Callable[[str, str], str | None] = diff_against,
    root: Path = ROOT,
    reader: Callable[[str, str], str | None] = read_at_ref,
) -> str | None:
    """The first changed path that forces workspace scope for ANY gate."""
    triggers = gate_triggers(files, root, base_ref, differ, reader)
    return next((path for path in triggers.values() if path is not None), None)


def parse_lockfile(text: str) -> dict[tuple[str, str], frozenset[str]] | None:
    """Read `Cargo.lock` into `{(name, version): dependency crate names}`.

    Hand-parsed rather than run through a TOML library: the lockfile grammar is
    a fixed shape Cargo emits, and this runs before any dependency is available
    to install. Returns `None` when nothing parsed, which callers must treat as
    "undecidable" rather than "no dependencies changed".

    Dependency entries are reduced to the crate name, dropping the version and
    source that Cargo appends when a name is ambiguous. That merges two major
    versions of one crate into a single node, which over-approximates the
    impacted set — the safe direction.
    """
    entries: dict[tuple[str, str], frozenset[str]] = {}
    name: str | None = None
    version: str | None = None
    dependencies: set[str] = set()
    in_dependencies = False

    def flush() -> None:
        nonlocal name, version, dependencies
        if name is not None and version is not None:
            entries[(name, version)] = frozenset(dependencies)
        name = None
        version = None
        dependencies = set()

    for raw_line in text.splitlines():
        line = raw_line.strip()

        if line.startswith("["):
            flush()
            in_dependencies = False
            continue

        if in_dependencies:
            if line.startswith("]"):
                in_dependencies = False
                continue
            candidate = line.rstrip(",").strip('"').strip()
            if candidate:
                dependencies.add(candidate.split()[0])
            continue

        if line.startswith("dependencies = ["):
            # `dependencies = []` closes on its own line.
            in_dependencies = not line.rstrip().endswith("]")
            continue
        if line.startswith("name = "):
            name = line.split("=", 1)[1].strip().strip('"')
        elif line.startswith("version = "):
            version = line.split("=", 1)[1].strip().strip('"')

    flush()
    return entries or None


def lockfile_impacted_names(
    base_text: str | None, head_text: str | None, workspace_names: set[str]
) -> set[str] | None:
    """Workspace crates a lockfile change can reach, or `None` if undecidable.

    `None` means the caller must fall back to full scope. That is the outcome
    whenever the base revision's lockfile is unavailable or either side fails to
    parse: an unreadable diff is not evidence that nothing changed.
    """
    if base_text is None or head_text is None:
        return None

    base = parse_lockfile(base_text)
    head = parse_lockfile(head_text)
    if base is None or head is None:
        return None

    changed = {
        name
        for (name, version) in set(base) | set(head)
        if base.get((name, version)) != head.get((name, version))
    }

    # Reverse edges from BOTH revisions. A crate deleted outright has no
    # dependents left in the head graph, but the packages that depended on it in
    # the base are exactly the ones its removal affects.
    dependents: dict[str, set[str]] = {}
    for graph in (base, head):
        for (name, _version), dependencies in graph.items():
            for dependency in dependencies:
                dependents.setdefault(dependency, set()).add(name)

    impacted = set(changed)
    pending = list(changed)
    while pending:
        current = pending.pop()
        for dependent in dependents.get(current, ()):
            if dependent not in impacted:
                impacted.add(dependent)
                pending.append(dependent)

    return impacted & workspace_names


def source_paths_by_package(
    files: list[str], root: Path, packages: dict[str, dict[str, Any]]
) -> dict[str, list[str]]:
    """The changed source paths each package owns, in the order given.

    The paths themselves, not just the package identities, because every
    package record in the resolved plan must state a concrete selection reason
    and "a source change" is not one.
    """
    directories = package_directories(root, packages)
    owned: dict[str, list[str]] = {}

    for raw_file in files:
        normalized = normalized_path(raw_file)
        changed = PurePosixPath(normalized)
        if not is_package_source_path(changed):
            continue
        for directory, package_id in directories:
            if changed == directory or directory in changed.parents:
                owned.setdefault(package_id, []).append(normalized)
                break

    return owned


def suite_owner_paths(
    files: list[str], packages: dict[str, dict[str, Any]]
) -> dict[str, list[str]]:
    """The changed suite inputs each package owns, in the order given.

    `SUITE_OWNER_PREFIXES` / `SUITE_OWNER_PATHS` name the inputs a registered
    suite verifies that lie outside its owner's package directory, so ordinary
    source ownership cannot select them. An owner the workspace does not
    contain selects nothing: the table is repository policy and the metadata is
    the authority on membership.

    ## Returns

    Package id -> the paths that selected it. Paths, not identities, for the
    same reason as [`source_paths_by_package`]: the record must state a
    concrete reason.
    """
    ids_by_name = {entry["name"]: package_id for package_id, entry in packages.items()}
    owned: dict[str, list[str]] = {}

    for raw_file in files:
        normalized = normalized_path(raw_file)
        owners = SUITE_OWNER_PATHS.get(normalized, ())
        if not owners:
            for prefix, prefix_owners in SUITE_OWNER_PREFIXES:
                if normalized.startswith(prefix):
                    owners = prefix_owners
                    break
        for owner in owners:
            package_id = ids_by_name.get(owner)
            if package_id is not None:
                owned.setdefault(package_id, []).append(normalized)

    return owned


def changed_package_ids(
    files: list[str],
    root: Path,
    packages: dict[str, dict[str, Any]],
    lock_impacted: set[str] | None = None,
) -> tuple[set[str], bool]:
    """Map package-owned source paths to their packages.

    Non-source inputs have dedicated validation and never fan out unchanged
    packages. ``Cargo.toml`` and lockfile edits therefore select no package by
    themselves; the next source edit exercises the resulting package graph. The
    two CI-tooling owners' manifests are the one exception, taken through
    [`suite_owner_paths`] rather than here (see `SUITE_OWNER_PATHS`).
    """
    return set(source_paths_by_package(files, root, packages)), False


# ---------------------------------------------------------------------------
# Scope assembly
# ---------------------------------------------------------------------------


def feature_args(record: dict[str, Any], package: str) -> str:
    """The Cargo feature flags a package's check/test/archive invocations share.

    One feature contract, forwarded consistently to compile-check, archive
    construction, and the canonical test recipe — a package must not
    compile-check one feature set and test another.
    """
    if record["all_features"]:
        return "--all-features"
    if record["features"]:
        return f"--features {','.join(record['features'])}"
    return ""


# Where a governed policy gap is declared, linked from every gap the plan
# emits so a reader can reach the owner and expiry without being told them.
POLICY_LINK = ".github/ci/environments.json"

# `git` spells "no such object" as the all-zero ID. Used as the plan's base and
# head when the caller resolved no revision pair, so the field is always a
# well-formed object ID rather than a null a reader has to special-case.
NULL_OID = "0" * 40


def gap_record(environment: dict[str, Any], capabilities: list[str]) -> dict[str, Any]:
    """Why an environment cannot host a tier, and whether that is governed.

    ## Returns

    The first governed unavailability among `capabilities`, carrying its owner,
    reason, and expiry; otherwise an ungoverned record. An ungoverned gap is
    never an accepted gap — it blocks its area — so the distinction is carried
    in the document rather than inferred later.
    """
    for name in capabilities:
        governed = capability_gap(environment, name)
        if governed is not None:
            return {
                "capability": name,
                "governed": True,
                "policy": POLICY_LINK,
                **governed,
            }
    return {
        "capability": capabilities[0] if capabilities else "",
        "governed": False,
        "policy": POLICY_LINK,
    }


def whole_environment_evidence(
    environments: list[str] | None,
) -> dict[str, dict[str, Any]]:
    """Accept every cell of an environment on one whole-environment receipt.

    This is the version-1 migration path of spec section 3.6, not the normal
    one: a v1 note predates per-cell outcomes, so its only honest reuse grain
    is the whole environment, on exact tree identity, pass-only. Every live
    caller passes `--accepted-cells` instead. Repeatable rather than singular,
    and each cell still carries its own origin and evidence — which is what the
    retired `excluded_environment` could not express.
    """
    return {
        name: {"origin": "local", "evidence": f"refs/notes/ci-local/{name}"}
        for name in environments or []
    }


def direct_command_evidence(generation: int) -> bool:
    """Whether plans of `generation` take lint and check results from the verifier.

    From the reporting generation on, the verifier decides a command gate
    itself, including the L1-for-check substitution, and the planner only
    applies its per-cell answer. Older generations keep the substitution here
    (`check_evidence`), because their verifier never states a check.
    """
    return generation >= schema.REPORTING_PLAN_SCHEMA_VERSION


def dependent_seam_reason(package: str, dependents: Sequence[str]) -> str:
    """The clause a check cell's selection reason carries for its compiled seam.

    `reconcile_selected_dependents` finds and rewrites this exact clause when
    it takes a dependent out of the seam, so both build it here.
    """
    return (
        f"also compiles {len(dependents)} unchanged dependent(s) against {package}'s "
        f"public API: {', '.join(dependents)}"
    )


def seam_native(
    dependents: Sequence[str],
    packages_by_name: dict[str, dict[str, Any]],
    graph: MemberGraph,
    packages: dict[str, dict[str, Any]],
    policy: dict[str, dict[str, Any]],
) -> list[str]:
    """The native prerequisites `DEPENDENTS_ENVIRONMENT` needs to compile `dependents`."""
    return sorted({
        prerequisite
        for dependent in dependents
        for prerequisite in native_closure(
            packages_by_name[dependent]["id"], graph, packages, policy
        ).get(DEPENDENTS_ENVIRONMENT, [])
    })


def never_reusable(cell: dict[str, Any]) -> bool:
    """A cell whose required work no attempt elsewhere can prove.

    A check that compiles unchanged dependents proves their consumer closure,
    which is not the package cell's reuse identity; a cell carrying the
    archive-path guard proves a scan of the whole checkout, which no evidence
    identity covers. Both keep executing in every generation.
    """
    if cell["gate"] == "check" and cell.get("dependents"):
        return True
    return any(entry["name"] == ARCHIVE_GUARD_SUITE for entry in cell.get("companions", []))


def cell_evidence(
    cell: dict[str, Any],
    accepted: dict[tuple[str, str, str], dict[str, Any]],
    accepted_environments: dict[str, dict[str, Any]] | None,
    generation: int = schema.RESOLVED_PLAN_SCHEMA_VERSION,
) -> dict[str, Any] | None:
    """The verified evidence that satisfies `cell`, or None.

    A per-cell acceptance wins over the version-1 whole-environment form so a
    reused cell always carries the most specific measurement available. Before
    the reporting generation a `check` cell has no receipt of its own (see
    `check_evidence`); from it on, lint and check accept only the verifier's
    own per-cell result, never a whole-environment note.
    """
    if never_reusable(cell):
        return None
    key = (cell["package"], cell["environment"], cell["gate"])
    if direct_command_evidence(generation) and cell["gate"] in ("lint", "check"):
        evidence = accepted.get(key)
    elif cell["gate"] == "check":
        return check_evidence(cell, accepted)
    else:
        evidence = accepted.get(key) or (accepted_environments or {}).get(cell["environment"])
    if evidence is None:
        return None
    # A narrowed test-input cell and its evidence must name the same tests, and
    # the evidence must be the head's exact tree: the file that changed is not
    # a gate input, so no equivalence rule can vouch for an older run. The
    # host may be any environment (docs/cicd/test-inputs.md).
    narrow = cell.get("test_filter")
    if narrow:
        if evidence.get("test_filter") != narrow or evidence.get("origin") != "local":
            return None
    elif evidence.get("test_filter"):
        return None
    return evidence


def check_evidence(
    cell: dict[str, Any],
    accepted: dict[tuple[str, str, str], dict[str, Any]],
) -> dict[str, Any] | None:
    """The package's passing L1 on the same environment, standing in for its check.

    A receipt records no `check` gate, and the L1 run it does record never
    compiled the `example`/`bench` targets a check cell exists for. The ruling
    that replaced "check cells are never reusable" accepts that gap on the host
    that just ran the package's L1: a compile-only rerun there answers nothing
    the host's own build did not. Only a per-cell L1 acceptance qualifies — a
    version-1 whole-environment note proves no package was built.

    ## Returns

    Evidence that links the L1 receipt but carries none of its counts, so the
    rollup cannot present test counts as a check measurement.
    """
    l1 = accepted.get((cell["package"], cell["environment"], "L1"))
    if l1 is None or l1.get("test_filter"):
        return None
    evidence = {
        "package": cell["package"],
        "environment": cell["environment"],
        "gate": "check",
        "origin": l1.get("origin", "local"),
        "outcome": "pass",
        "covered_by": "L1",
        "measurements": f"compile-only; covered by the passing L1 on {cell['environment']}",
    }
    if l1.get("evidence") is not None:
        evidence["evidence"] = l1["evidence"]
    return evidence


def mark_reused(cell: dict[str, Any], evidence: dict[str, Any]) -> None:
    """Resolve `cell` to reuse of `evidence`, in place.

    The one place a reused cell's shape is decided: `package_cells` reaches it
    while resolving from scratch and `apply_accepted_cells` while overlaying
    evidence on a carried plan, so the two cannot drift. A prohibition is
    dropped because a constraint stops an EXECUTION, and a reused cell
    consumes none of the host the constraint protects.
    """
    cell["execution"] = "reuse"
    cell["origin"] = evidence.get("origin", "local")
    cell["state"] = "reused"
    cell["evidence"] = evidence
    cell.pop("prohibition", None)
    # The execution inputs go with the execution, exactly as the build
    # reference does: a cell nothing will run selects no nextest profile,
    # provisions no Node, and has no producer to prove a backend.
    cell.pop("profile", None)
    cell.pop("requires_node", None)
    cell.pop("backends", None)


def mark_known_failure(cell: dict[str, Any], blocking: dict[str, Any]) -> None:
    """Omit `cell` as a known failure the verifier's `blocking` names, in place.

    The typed sibling of the legacy decision path: the cell carries the
    disposition instead of an `evidence` locator, and sheds the execution
    inputs as `mark_reused` does. Its origin is `local` because the failure
    was observed off this run and `_cell_consistency` admits no other origin
    for an omitted, evidence-backed cell.
    """
    cell["execution"] = "omit"
    cell["origin"] = "local"
    cell["state"] = "known-failure"
    cell["failure_reason"] = blocking["reason"]
    cell["blocking_evidence"] = blocking
    for name in ("evidence", "prohibition", "profile", "requires_node", "backends"):
        cell.pop(name, None)


def project_cell(
    cell: dict[str, Any],
    accepted: dict[tuple[str, str, str], dict[str, Any]],
    accepted_environments: dict[str, dict[str, Any]] | None,
    prohibitions: dict[str, dict[str, Any]] | None,
    generation: int = schema.RESOLVED_PLAN_SCHEMA_VERSION,
) -> None:
    """Resolve one selected cell's execution against evidence and constraints, in place.

    Selection decides that a cell exists and what covering it takes; this
    decides only whether this run executes it. Evidence comes first because a
    recorded constraint stops an EXECUTION, never a satisfied cell: a reused
    cell consumes none of the host the constraint protects. A prohibited cell
    stays a cell, so `--plan` can name the coverage the constraint leaves
    unsatisfied, and it sheds the execution inputs nothing will use.
    """
    if cell["execution"] == "execute" and cell["reusable"]:
        evidence = cell_evidence(cell, accepted, accepted_environments, generation)
        if evidence is not None:
            mark_reused(cell, evidence)
    constraint = (prohibitions or {}).get(cell["environment"])
    if constraint is not None and cell["execution"] == "execute":
        cell["execution"] = "omit"
        cell["origin"] = "none"
        cell["state"] = "prohibited"
        cell["prohibition"] = constraint
        for name in ("profile", "requires_node", "backends", "test_filter"):
            cell.pop(name, None)


def companion_records(
    names: Sequence[str], environment: str, gate: str
) -> list[dict[str, Any]]:
    """The registry records one `{environment, gate}` cell must run.

    R7: a companion attaches to the ONE environment it declares, so only that
    cell carries it — and only that cell loses its reuse. A suite attaches to
    the lint gate only when it declares a `lint_recipe`; a Python contract
    suite has no lint half and must not leave the lint cell expecting evidence
    nothing produces.

    ## Returns

    One record per attached suite, sorted by name, carrying the name, the
    command that runs it, its environment, and whether counts are expected —
    everything a producer needs to run it and a reader needs to judge a
    missing measurement.
    """
    command_field = "lint_recipe" if gate == "lint" else "recipe"
    records: list[dict[str, Any]] = []
    for name in sorted(set(names)):
        entry = SUITE_REGISTRY.get(name)
        if entry is None or entry.get("kind") != "companion":
            continue
        if entry.get("environment") != environment:
            continue
        command = entry.get(command_field)
        if not command:
            continue
        # The counts strategy describes the suite's TESTS. Its lint half runs a
        # linter, which has no test cardinality at all and would reject the
        # test reporter's flags.
        strategy = entry.get("counts") if gate != "lint" else None
        record: dict[str, Any] = {
            "name": name,
            "recipe": command,
            "environment": entry["environment"],
            "counts": strategy,
        }
        if strategy is None:
            record["counts_reason"] = (
                "a lint gate reports no test counts"
                if gate == "lint"
                else entry.get("counts_reason", "")
            )
        else:
            record["counts_args"] = entry["counts_args"]
        records.append(record)
    return records


def package_cells(
    record: dict[str, Any],
    area: str,
    target_kinds: list[str],
    environments: list[dict[str, Any]],
    accepted: dict[tuple[str, str, str], dict[str, Any]],
    accepted_environments: dict[str, dict[str, Any]] | None = None,
    prohibitions: dict[str, dict[str, Any]] | None = None,
    dependents: Sequence[str] = (),
    generation: int = schema.RESOLVED_PLAN_SCHEMA_VERSION,
) -> list[dict[str, Any]]:
    """Every result cell one gating package owns, with its execution decided.

    A cell exists for each `{environment, gate}` the package's declared policy
    requires, whether or not CI will run it. Reuse, an accepted policy gap, and
    hosted execution are states of the same cell rather than reasons to drop
    it. That is what makes the PR #76 regression unrepresentable: omitting an
    *execution* no longer omits the *cell*, so the rollup still expects a
    result for it instead of reporting MISSING.

    Each cell records whether local evidence may ever satisfy it (`reusable`),
    so evidence verified after the plan was resolved can be applied to the
    carried document without re-deriving the policy that decided it. The cells
    are selected first and projected through `project_cell` afterwards; with
    no evidence and no constraint the result is the pre-overlay selection.
    From the reporting `generation` on, lint and companion cells are reusable
    unless `never_reusable`: the verifier proves the command and every planned
    companion activity before it accepts one.

    `dependents` are the unchanged direct reverse dependencies this package
    compiles inside its `DEPENDENTS_ENVIRONMENT` check cell (Open Question 1,
    Option B). When no target kind of its own needs a check, they give the
    package a dependents-only check cell, but only if `environments` schedules
    `DEPENDENTS_ENVIRONMENT`: an event that does not (a push its pull request
    already proved) plans no such cell. The other native environments' check
    cells exist only for uncovered kinds.
    """
    package = record["package"]
    cells: list[dict[str, Any]] = []
    table = {entry["name"]: entry for entry in environments}
    # Only the suites that actually need the Node toolchain provision one: a
    # package whose companions are Python contract suites would otherwise
    # install pnpm on every capable runner.
    wants_node = any(
        SUITE_REGISTRY.get(suite, {}).get("node") for suite in record["companion_suites"]
    ) or bool({"node-22", "pnpm-10"} & set(record["runner_tools"]))

    def needs_node(environment: str) -> bool:
        return wants_node and capability(table[environment], "node_pnpm")

    def add(
        environment: str,
        gate: str,
        kinds: list[str],
        coverage: str,
        reason: str,
        *,
        gap: dict[str, Any] | None = None,
        reusable: bool = True,
        compiled_dependents: Sequence[str] = (),
        companions: Sequence[dict[str, Any]] = (),
        backends: Sequence[str] = (),
    ) -> None:
        cell: dict[str, Any] = {
            "package": package,
            "area": area,
            "environment": environment,
            "gate": gate,
            "execution": "execute",
            "origin": "ci",
            "state": "pending",
            "reusable": reusable and gap is None,
            "target_kinds": kinds,
            "compile_coverage_from": coverage,
            "selection_reason": reason,
        }
        if compiled_dependents:
            cell["dependents"] = list(compiled_dependents)
        if companions:
            cell["companions"] = list(companions)
        if direct_command_evidence(generation) and gap is None:
            cell["reusable"] = not never_reusable(cell)
        if gap is not None:
            cell["execution"] = "omit"
            cell["origin"] = "none"
            cell["gap"] = gap
            if gap["governed"]:
                cell["state"] = "accepted-gap"
        # The execution inputs go only on a cell that will run one: a governed
        # cell resolves no profile and provisions no toolchain. Projection
        # sheds them again from a cell evidence or a constraint omits.
        if cell["execution"] == "execute" and gate in schema.BUILD_GATES:
            cell["profile"] = schema.CI_PROFILE
            if needs_node(environment):
                cell["requires_node"] = True
        # The backends THIS cell must prove, not the package's declaration:
        # `completion.py` compares the producer's `BISCUIT_TEST_REQUIRED_BACKENDS`
        # against this list. A gap, reused, or prohibited cell requires nothing
        # because it runs nothing, and the schema refuses the field there.
        if cell["execution"] == "execute" and backends:
            cell["backends"] = sorted(backends)
        project_cell(cell, accepted, accepted_environments, prohibitions, generation)
        cells.append(cell)

    # Lint, like check, lives on one environment; a plan that does not carry
    # it (a push whose pull request validation proved Linux) lints nowhere,
    # because that validation already did.
    if any(environment["name"] == LINT_ENVIRONMENT for environment in environments):
        add(
            LINT_ENVIRONMENT,
            "lint",
            target_kinds,
            # Clippy builds the package, but the check contract is about target
            # coverage and clippy's target selection is the lint recipe's, not
            # the plan's. Crediting it here would claim coverage nothing asserts.
            "",
            f"lint gate for {package}, hosted on {LINT_ENVIRONMENT}",
            reusable=False,
            companions=companion_records(
                record["companion_suites"], LINT_ENVIRONMENT, "lint"
            ),
        )

    unchecked = uncovered_target_kinds(target_kinds)
    seam = sorted(dependents)
    seam_reason = dependent_seam_reason(package, seam)
    if unchecked:
        # One environment, whichever the event scheduled: a plan that does not
        # carry the check host (a run scheduling only deferred environments)
        # checks nowhere, and its L1 builds still compile the L1 kinds.
        for environment in native_environments(environments):
            name = environment["name"]
            if name != CHECK_ENVIRONMENT:
                continue
            # The guest whose archive this runner builds never compiles, so
            # this cell is the only compile coverage those kinds get there.
            stands_for = [
                guest["name"]
                for guest in environments
                if capability(guest, "archive_only") and guest["native_key"] == name
            ]
            hosts_seam = name == DEPENDENTS_ENVIRONMENT and bool(seam)
            add(
                name,
                "check",
                unchecked,
                "check",
                f"{', '.join(unchecked)} target(s) are compiled by no test gate; "
                f"checked on {name} only"
                + (
                    f", which also stands for {', '.join(stands_for)} "
                    "(archive built here, never compiles)"
                    if stands_for
                    else ""
                )
                + (f"; {seam_reason}" if hosts_seam else ""),
                # The package's passing L1 on this environment stands in for
                # the check (`check_evidence`) — except where the cell also
                # compiles unchanged dependents, which no local run builds.
                reusable=not hosts_seam,
                compiled_dependents=seam if hosts_seam else (),
            )
    elif seam and any(
        environment["name"] == DEPENDENTS_ENVIRONMENT for environment in environments
    ):
        # No kind of its own needs a check, so this cell compiles nothing of
        # the package (`target_kinds` is empty) and exists for the seam alone.
        # It exists only where the event schedules its host; a proven or
        # producer-only environment is absent from `environments`.
        add(
            DEPENDENTS_ENVIRONMENT,
            "check",
            [],
            "check",
            f"no target kind of {package} needs a check; {seam_reason}; "
            f"checked on {DEPENDENTS_ENVIRONMENT} only",
            reusable=False,
            compiled_dependents=seam,
        )

    l1_kinds = [kind for kind in target_kinds if kind in L1_TARGET_KINDS]
    for environment in environments:
        name = environment["name"]
        archive_only = capability(environment, "archive_only")
        for tier in record["tiers"]:
            if tier == "L1":
                companions = companion_records(record["companion_suites"], name, "L1")
                # A suite that shells out to `cargo`, `just`, or a script that
                # calls either cannot run where no toolchain exists, however
                # the binaries got there. It is a GOVERNED GAP rather than a
                # silent omission: the coverage is genuinely absent on that
                # environment, and the area audit must say so out loud.
                toolchain_gap = (
                    gap_record(environment, ["cargo_toolchain"])
                    if record["requires_toolchain"]
                    and not capability(environment, "cargo_toolchain")
                    else None
                )
                add(
                    name,
                    "L1",
                    l1_kinds,
                    # The archive-only guest holds no toolchain: its binaries
                    # were compiled on the runner that built the archive, and
                    # saying otherwise would claim compile coverage that
                    # environment never produced.
                    f"{environment['native_key']} archive build"
                    if archive_only
                    else "L1",
                    f"{package} declares the L1 tier; {name} is a required environment",
                    # A companion suite is not in any local receipt, so its CI
                    # host must still run even when the Rust half was validated
                    # locally. Only the environment a companion DECLARES loses
                    # its reuse (R7): deriving this from a runner capability
                    # made every L1 cell of a companion-owning package hostage
                    # to which environments happen to carry `node_pnpm`.
                    reusable=not companions,
                    companions=companions,
                    gap=toolchain_gap,
                )
            elif tier == "L2":
                hostable = sorted(
                    backend
                    for backend in record["l2_backends"]
                    if backend_hostable(environment, backend)
                )
                add(
                    name,
                    "L2",
                    [],
                    "",
                    f"{package} declares the L2 tier with backend(s) "
                    f"{', '.join(record['l2_backends'])}",
                    gap=None if hostable else gap_record(environment, record["l2_backends"]),
                    backends=hostable,
                )
            elif tier == "browser":
                hostable = capability(environment, "headless_browser")
                add(
                    name,
                    "browser",
                    [],
                    "",
                    f"{package} declares the browser tier",
                    gap=None if hostable else gap_record(environment, ["headless_browser"]),
                )
    return cells


def estimate_jobs(
    cells: list[dict[str, Any]], environments: list[dict[str, Any]]
) -> int:
    """The expanded job-count estimate for the package fan-out.

    An estimate, not an exact count: an archive-only cell spawns two jobs (the
    Linux archive builder plus the Windows-hosted guest), and the reusable
    workflows may add legs this does not model. The enforced limit is the
    package count (checked against MATRIX_LIMIT), not this number.
    """
    archive_only = {
        environment["name"]
        for environment in environments
        if capability(environment, "archive_only")
    }
    return sum(
        2 if cell["environment"] in archive_only else 1
        for cell in cells
        if cell["execution"] == "execute"
    )


def policy_record(
    record: dict[str, Any],
    gates: set[str] | frozenset[str] = frozenset(GATES),
) -> dict[str, Any]:
    """The rollup-facing shape of one impacted package's plan record.

    The rollup expects one evidence cell per declared test tier, so a package
    selected without its test gate declares no tiers here — otherwise the
    L1 evidence its skipped test job never produced would roll up as MISSING.
    The package stays in `packages` (the rollup's `--scope`) because its lint
    and check status cells are only admitted for in-scope packages.

    The rollup records the scheduled cells alongside its scope, so a
    `.github/ci/ci-baseline.toml` entry naming a tier this run did not
    schedule is reported `baseline-unscheduled` (a note), not
    `baseline-no-result` (a block).
    """
    testing = "test" in gates
    shaped = {
        "package": record["package"],
        "area": record["area"],
        # Only a `gates = false` package carries an exclusion. A gating one
        # can gate nothing this run (a fully proven push, or an
        # `unimplemented` package off Linux), and the plan's cells, not this
        # flag, then say it is expected to produce nothing.
        "gates": "exclusion" not in record,
        "tiers": record["tiers"] if testing else [],
        "l2_backends": record["l2_backends"],
        # The rollup needs to know a companion suite was DECLARED: a green
        # Rust JUnit report must not hide a companion that never ran (R12).
        "companion_suites": record["companion_suites"] if testing else [],
        # The lint half separately, because only a suite declaring a
        # `lint_recipe` runs in the lint job. Expecting the others there would
        # fail the lint cell of every package whose companions are test-only.
        "lint_companion_suites": [
            entry["name"]
            for entry in companion_records(
                record["companion_suites"], LINT_ENVIRONMENT, "lint"
            )
        ],
    }
    if "exclusion" in record:
        shaped["exclusion"] = record["exclusion"]
    return shaped


# ---------------------------------------------------------------------------
# Build records — fixes/2026-09-12-single-os-compile
# ---------------------------------------------------------------------------

_TOOLCHAIN_CHANNEL = re.compile(r'^\s*channel\s*=\s*"([^"]+)"', re.MULTILINE)

#: Keyed by the lockfile's own bytes, so a fixture that rewrites `Cargo.lock`
#: gets a fresh digest while a suite resolving forty plans pays for one helper
#: invocation.
_LOCKFILE_DIGESTS: dict[str, str] = {}


def rust_channel(root: Path) -> str:
    """The pinned toolchain, read from the one file that owns it.

    `rust-toolchain.toml` is the repository's single toolchain authority, so the
    build key reads it rather than letting `environments.json` carry a second
    copy that could disagree with what CI actually installs.

    ## Errors

    Raises ``RuntimeError`` when the file is missing or names no channel.
    """
    path = root / "rust-toolchain.toml"
    try:
        text = path.read_text(encoding="utf-8")
    except OSError as error:
        raise RuntimeError(f"cannot read the pinned toolchain from {path}: {error}") from error
    found = _TOOLCHAIN_CHANNEL.search(text)
    if not found:
        raise RuntimeError(f"{path} declares no [toolchain] channel")
    return found.group(1)


def lockfile_digest(root: Path) -> str:
    """The build key's stand-in for the resolved dependency graph.

    Digested through the same `ci-build` boundary as the key itself: a second
    hashing implementation inside one contract is how two "identical" digests
    silently diverge.
    """
    text = (root / LOCKFILE_PATH).read_text(encoding="utf-8")
    cached = _LOCKFILE_DIGESTS.get(text)
    if cached is None:
        cached = build_key.planned_keys([text])[0]
        _LOCKFILE_DIGESTS[text] = cached
    return cached


def build_identity(
    record: dict[str, Any],
    contract: dict[str, Any],
    target_kinds: Sequence[str],
    *,
    producer: str,
    source_commit: str,
    lockfile: str,
    rust: str,
) -> dict[str, Any]:
    """Every plan-known compile-affecting input of one package's archive.

    Discovered inputs — the linker's actual version, the native libraries the
    binaries turned out to link, the archive checksums — are the producer's
    realized manifest, not this. What is here is exactly what the planner can
    assert before anything compiles.
    """
    return {
        "source_commit": source_commit,
        "lockfile": lockfile,
        "rust": rust,
        "nextest": contract["nextest"],
        "host": contract["host"],
        "target": contract["target"],
        "profile": contract["profile"],
        "rustflags": contract["rustflags"],
        "cargo_config": list(contract["cargo_config"]),
        "linker": contract["linker"],
        "archive_format": contract["archive_format"],
        "package": record["package"],
        "target_kinds": [kind for kind in target_kinds if kind in L1_TARGET_KINDS],
        "features": record["test_args"],
        # `native` is declared per runner label, and a producer's label is its
        # own name; the archive-only guest installs the same list but compiles
        # nothing, so the producer's entry is the one that shaped the build.
        "native": sorted(record["native"].get(producer, [])),
        # Declared by the package, and in the key because changing either set
        # changes what the producer emits and therefore what a consumer must
        # find. Sorted so two packages that declare the same set in a different
        # order do not split a key over nothing.
        "archive_includes": sorted(record["archive_includes"]),
        "sidecars": sorted(record["sidecars"]),
    }


def compatibility_reason(
    producer: str, contract: dict[str, Any], guests: Sequence[str]
) -> str:
    """Why this archive may run where the plan says it may."""
    predicates = contract["runtime"]
    base = (
        f"{contract['target']} archive produced on {producer} "
        f"({predicates['arch']}/{predicates['abi']}/{predicates['libc']})"
    )
    if not guests:
        return f"{base}; consumed only by its own producer environment"
    return (
        f"{base}; also executable in {', '.join(guests)} — same architecture, ABI, and "
        f"libc, hosted by {producer}"
    )


def derive_build_records(
    cells: list[dict[str, Any]],
    package_records: list[dict[str, Any]],
    environments: list[dict[str, Any]],
    root: Path,
    head: str,
) -> list[dict[str, Any]]:
    """One build record per distinct planned key, with its cells attached.

    Derivation happens *after* evidence has been applied to the cells, which is
    what makes "an all-reused plan schedules no owner" a property of the
    document rather than of a workflow condition. It reopens nothing: affected
    scope, package policy, tier policy, and gap policy are already decided, and
    this reads only the cells they produced.

    Cells are mutated in place to carry their `build` reference.

    ## Returns

    The records, sorted by `{package, producer, key}`.
    """
    demand = archive_demand(cells, environments)
    for cell in cells:
        cell.pop("build", None)
    if not demand:
        return []

    by_package = {entry["package"]: entry for entry in package_records}
    rust = rust_channel(root)
    lockfile = lockfile_digest(root)

    identities: dict[tuple[str, str], dict[str, Any]] = {}
    for cell, producer in demand:
        slot = (cell["package"], producer)
        if slot in identities:
            continue
        record = by_package[cell["package"]]
        identities[slot] = build_identity(
            record,
            build_contract(environments, producer),
            record["targets"],
            producer=producer,
            source_commit=head,
            lockfile=lockfile,
            rust=rust,
        )

    slots = sorted(identities)
    keys = build_key.planned_keys(
        [schema.canonical(identities[slot]) for slot in slots]
    )
    key_of = dict(zip(slots, keys))

    builds: dict[str, dict[str, Any]] = {}
    for cell, producer in demand:
        slot = (cell["package"], producer)
        key = key_of[slot]
        cell["build"] = key
        record = builds.get(key)
        if record is None:
            contract = build_contract(environments, producer)
            guests = [name for name in contract["executes"] if name != producer]
            record = {
                "key": key,
                "package": cell["package"],
                "producer": producer,
                "artifact": f"build-{cell['package']}-{producer}-{key}",
                "compatible_environments": sorted(contract["executes"]),
                "compatibility_reason": compatibility_reason(producer, contract, guests),
                "consumers": [],
                "identity": identities[slot],
            }
            builds[key] = record
        record["consumers"].append(
            {"environment": cell["environment"], "gate": cell["gate"]}
        )

    for record in builds.values():
        record["consumers"].sort(key=lambda entry: (entry["environment"], entry["gate"]))
    return sorted(
        builds.values(),
        key=lambda record: (record["package"], record["producer"], record["key"]),
    )


def archive_demand(
    cells: list[dict[str, Any]], environments: list[dict[str, Any]]
) -> list[tuple[dict[str, Any], str]]:
    """`(cell, producer)` for every cell that consumes an archive, in cell order.

    The one producer selection: build derivation reads it after evidence is
    applied, and the fresh-output guards read it before, over the selected
    cells. An executing test-gate cell consumes the archive of the producer
    that declares its environment in `executes`.
    """
    return [
        (cell, producer_of(environments, cell["environment"]))
        for cell in cells
        if cell["execution"] == "execute" and cell["gate"] in schema.BUILD_GATES
    ]


def fresh_output_guards(
    cells: list[dict[str, Any]],
    package_records: list[dict[str, Any]],
    environments: list[dict[str, Any]],
) -> list[dict[str, Any]]:
    """The `fresh_output_guards` a reporting-generation plan carries.

    `cells` are the dispatch cells before evidence and constraints: Schematic's
    fresh-output check is excluded from the archive's test listing, so no test
    reuse can stand in for it, and it runs once on each producer that would
    compile `schematic-gen` for an environment this event schedules. A
    deferred environment's cells are never passed here, so they select none.
    """
    record = next(
        (entry for entry in package_records if entry["package"] == schema.FRESH_OUTPUT_PACKAGE),
        None,
    )
    if record is None:
        return []
    producers = sorted({
        producer
        for cell, producer in archive_demand(cells, environments)
        if cell["package"] == schema.FRESH_OUTPUT_PACKAGE
    })
    return [
        {"producer": producer, "native": sorted(record["native"].get(producer, []))}
        for producer in producers
    ]


def requirement_row(
    cell: dict[str, Any], package: dict[str, Any], environment: dict[str, Any]
) -> dict[str, Any]:
    """One `reporting_requirements` row: what covering a selected cell takes.

    Read from the cell before evidence or a constraint shed its execution
    inputs, so the row keeps its profile, backends, and filter whether or not
    this run executes the cell. Build keys, execution, origin, state, and
    selection reasons are dispatch facts and are left out.
    """
    gate = cell["gate"]
    coverage: dict[str, Any] = {
        "mode": schema.reporting_mode(gate, capability(environment, "archive_only")),
        "target_kinds": list(cell["target_kinds"]),
        "features": package["test_args"],
        "invocation": {
            "check_args": package["check_args"],
            "runner_tools": list(package["runner_tools"]),
        },
        "companions": sorted(entry["name"] for entry in cell.get("companions", [])),
        "gap": copy.deepcopy(cell.get("gap")),
    }
    if gate in schema.BUILD_GATES:
        coverage["profile"] = schema.CI_PROFILE
    if gate == "L2":
        coverage["backends"] = sorted(cell.get("backends", []))
    if gate == "check":
        coverage["dependents"] = sorted(cell.get("dependents", []))
    if "test_filter" in cell:
        coverage["test_filter"] = cell["test_filter"]
    if cell.get("companions_only"):
        coverage["companions_only"] = True
    return {
        "package": cell["package"],
        "area": cell["area"],
        "environment": cell["environment"],
        "gate": gate,
        "coverage": coverage,
    }


def reporting_only_records(
    dispatch: list[dict[str, Any]],
    wide: list[dict[str, Any]],
    deferred_cells: list[dict[str, Any]],
) -> list[dict[str, Any]]:
    """Records for the packages whose every requirement is in a deferred environment.

    Such a package has no dispatch cell, so it gets no gate, area, or row; its
    record carries the closure metadata (`input_paths`, `native`, policy) a
    reader needs to judge evidence for those requirements, with `gates` naming
    only the gates its requirements use. A dispatch record that owns cells
    keeps them, and its deferred requirements read that record.
    """
    owners = {cell["package"] for cell in deferred_cells}
    owned = {record["package"] for record in dispatch if record["gates"]}
    records = []
    for record in wide:
        name = record["package"]
        if name not in owners or name in owned:
            continue
        gates = {cell["gate"] for cell in deferred_cells if cell["package"] == name}
        records.append({
            **copy.deepcopy(record),
            "gates": [gate for gate in schema.GATES if gate in gates],
            "reporting_only": True,
        })
    return sorted(records, key=lambda record: record["package"])


def prune_build_records(
    builds: list[dict[str, Any]], cells: list[dict[str, Any]]
) -> list[dict[str, Any]]:
    """Drop the consumer demand that verified evidence removed.

    The overlay never derives a key — the carried plan already computed every
    one, and `--apply-to` reads nothing from the checkout, which is what keeps
    the valid-receipt path free of a Rust toolchain. It only removes: a cell
    resolved to reuse stops referencing its build, and a record whose last
    consumer is satisfied is removed rather than left for an owner to compile
    for nobody.
    """
    demanded: dict[str, list[dict[str, str]]] = {}
    for cell in cells:
        if cell["execution"] == "execute" and cell["gate"] in schema.BUILD_GATES:
            if "build" in cell:
                demanded.setdefault(cell["build"], []).append(
                    {"environment": cell["environment"], "gate": cell["gate"]}
                )
        else:
            cell.pop("build", None)

    kept = []
    for record in builds:
        consumers = demanded.get(record["key"])
        if not consumers:
            continue
        kept.append(
            {
                **record,
                "consumers": sorted(
                    consumers, key=lambda entry: (entry["environment"], entry["gate"])
                ),
            }
        )
    return kept


def archive_builds(plan: dict[str, Any]) -> list[dict[str, Any]]:
    """The plan's build records an owner job produces.

    Every record, unless the plan somehow carries one owned by an environment
    that declares no producer contract — which `validate_resolved_plan` refuses
    and this filter therefore never has to drop.
    """
    producers = archive_producers(plan["environments"])
    return [record for record in plan["builds"] if record["producer"] in producers]


def build_owner_matrix(plan: dict[str, Any]) -> list[dict[str, Any]]:
    """The deterministic native build-owner projection of a resolved plan.

    One entry per producer environment that owns at least one record or runs
    Schematic's fresh-output guard, carrying the runner label a workflow needs,
    the records themselves, and `fresh_output_guard`. A projection, never a
    second calculation: the records come only from the plan's `builds` and the
    guard only from `fresh_output_guard_demand`, so a workflow reading this
    cannot schedule a build the plan did not resolve, and reusing every
    `schematic-gen` test (which prunes its records) cannot drop the guard.

    A guard-only owner has an empty `builds` and `packages`: it produces no
    archive. `native` is the union of what its records' compiles and its guard
    need on that runner.
    """
    runners = {
        environment["name"]: environment["runner"]
        for environment in plan["environments"]
    }
    producers = archive_producers(plan["environments"])
    natives = {entry["package"]: entry.get("native", {}) for entry in plan["packages"]}
    guards = {
        entry["producer"]: entry["native"]
        for entry in fresh_output_guard_demand(plan)
        if entry["producer"] in producers
    }
    owners: dict[str, dict[str, Any]] = {}

    def owner_of(producer: str) -> dict[str, Any]:
        return owners.setdefault(
            producer,
            {
                "environment": producer,
                "runner": runners.get(producer, producer),
                "packages": [],
                "builds": [],
                "fresh_output_guard": producer in guards,
            },
        )

    for record in archive_builds(plan):
        owner_of(record["producer"])["builds"].append(
            {
                "key": record["key"],
                "package": record["package"],
                "artifact": record["artifact"],
                "consumers": record["consumers"],
                "compatible_environments": record["compatible_environments"],
                # The prerequisites this record's own compile needs, spelled for
                # the producer's runner label. The owner job installs the union
                # of what it is about to compile and nothing else.
                "native": sorted(natives.get(record["package"], {}).get(record["producer"], [])),
            }
        )
    for producer in guards:
        owner_of(producer)
    for producer, owner in owners.items():
        owner["packages"] = sorted({entry["package"] for entry in owner["builds"]})
        owner["builds"].sort(key=lambda entry: (entry["package"], entry["key"]))
        owner["native"] = sorted(
            {name for entry in owner["builds"] for name in entry["native"]}
            | set(guards.get(producer, []))
        )
    return [owners[name] for name in sorted(owners)]


def guard_owner_accounting(plan: dict[str, Any]) -> dict[str, Any]:
    """`job_estimate` and `preflight_os` with the guard-only owners counted.

    No cell stands for an owner that runs only the fresh-output guard, so the
    cell-derived fields miss its job and its runner. Applied after
    `outcome_fields` on both the planning and the overlay path, so a plan
    resolved with evidence and one overlaid with it still agree.
    """
    guard_only = [owner for owner in build_owner_matrix(plan) if not owner["builds"]]
    if not guard_only:
        return {}
    return {
        "job_estimate": plan["job_estimate"] + len(guard_only),
        "preflight_os": sorted({*plan["preflight_os"], *(owner["runner"] for owner in guard_only)}),
    }


def fresh_output_guard_demand(plan: dict[str, Any]) -> list[dict[str, Any]]:
    """The `{producer, native}` owners that must run Schematic's fresh-output guard.

    A reporting-generation plan (the current one or historical version 9)
    states its selection, and an empty list schedules no guard. Any other
    readable or historical plan does not, and its `builds` are pruned by
    reuse, so the selection is unknown and is answered conservatively: once on
    the producer of every environment where the plan carries a
    `schematic-gen` test cell, whatever that cell's execution or state.

    ## Errors

    Raises ``ValueError`` for any other generation.
    """
    version = plan.get("schema_version")
    if any(
        schema.is_version(version, reporting)
        for reporting in (
            schema.REPORTING_PLAN_SCHEMA_VERSION,
            schema.HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION,
        )
    ):
        return [
            {"producer": entry["producer"], "native": list(entry["native"])}
            for entry in plan["fresh_output_guards"]
        ]
    if not any(
        schema.is_version(version, known)
        for known in (schema.RESOLVED_PLAN_SCHEMA_VERSION, *schema.HISTORICAL_PLAN_SCHEMA_VERSIONS)
    ):
        raise ValueError(f"resolved plan version {version!r} states no fresh-output guard rule")
    natives = next(
        (entry.get("native", {}) for entry in plan["packages"] if entry["package"] == schema.FRESH_OUTPUT_PACKAGE),
        {},
    )
    producers = {
        producer_of(plan["environments"], cell["environment"])
        for cell in plan["cells"]
        if cell["package"] == schema.FRESH_OUTPUT_PACKAGE and cell["gate"] in schema.BUILD_GATES
    }
    return [
        {"producer": producer, "native": sorted(natives.get(producer, []))}
        for producer in sorted(producers)
    ]


def build_slices(owners: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Package-keyed artifact inventory for diagnostics, never a job matrix."""
    slices = [
        {
            "artifact": entry["artifact"],
            "key": entry["key"],
            "package": entry["package"],
            "producer": owner["environment"],
            "runner": owner["runner"],
            "consumers": entry["consumers"],
            "compatible_environments": entry["compatible_environments"],
            "native": entry["native"],
        }
        for owner in owners
        for entry in owner["builds"]
    ]
    slices.sort(key=lambda entry: entry["artifact"])
    return slices


def environment_events(environment: dict[str, Any]) -> list[str]:
    """The events that schedule `environment`; every event when undeclared.

    A hand-built record (the suites' fixtures, a plan from before the field
    existed) is scheduled everywhere, which is the behavior every such caller
    already relied on.
    """
    return list(environment.get("events") or EVENT_NAMES)


def schedule_environments(
    environments: list[dict[str, Any]],
    event: str | None,
    all_environments: bool = False,
    proven_event: str | None = None,
    selected: Sequence[str] | None = None,
) -> tuple[list[dict[str, Any]], list[dict[str, Any]], list[dict[str, Any]]]:
    """Split the table into the environments this run plans and those it does not.

    ## Returns

    `(scheduled, deferred, proven)`. `deferred` holds the environments `event`
    does not schedule, each as `{name, events}` so a reader sees which event
    will. `proven` holds the environments a `proven_event` run already
    validated for this tree — a push to `main` after a green pull request
    plans only what the pull request could not — as `{name, event}`. With no
    `event`, or with `all_environments`, everything is scheduled and both
    lists are empty; a `proven_event` still applies.

    `selected` (`--environment`, the seed's selection) schedules exactly the
    named environments whatever their `events` say and defers the rest; it
    takes no event input.

    ## Errors

    Raises ``RuntimeError`` for an unknown event, a `selected` name the table
    does not declare or repeats, or `selected` beside an event input.
    """
    if selected is not None:
        if event is not None or all_environments or proven_event is not None:
            raise RuntimeError(
                "an explicit environment selection takes no event, all-environments, "
                "or proven-event input"
            )
        names = [environment["name"] for environment in environments]
        for name in selected:
            if name not in names:
                raise RuntimeError(
                    f"--environment {name!r} is not in the environment table; "
                    f"expected one of {names}"
                )
        repeated = sorted({name for name in selected if list(selected).count(name) > 1})
        if repeated:
            raise RuntimeError(f"--environment repeats {repeated}")
        if not selected:
            raise RuntimeError("an explicit environment selection names no environment")
        return (
            [environment for environment in environments if environment["name"] in selected],
            [
                {"name": environment["name"], "events": environment_events(environment)}
                for environment in environments
                if environment["name"] not in selected
            ],
            [],
        )
    if event is not None and event not in EVENT_NAMES:
        raise RuntimeError(f"unknown event {event!r}; expected one of {list(EVENT_NAMES)}")
    if proven_event is not None and proven_event not in EVENT_NAMES:
        raise RuntimeError(
            f"unknown proven event {proven_event!r}; expected one of {list(EVENT_NAMES)}"
        )
    scheduled: list[dict[str, Any]] = []
    deferred: list[dict[str, Any]] = []
    proven: list[dict[str, Any]] = []
    for environment in environments:
        events = environment_events(environment)
        if proven_event is not None and proven_event in events:
            proven.append({"name": environment["name"], "event": proven_event})
        elif event is None or all_environments or event in events:
            scheduled.append(environment)
        else:
            deferred.append({"name": environment["name"], "events": events})
    return scheduled, deferred, proven


def producing_environments(
    table: list[dict[str, Any]], scheduled: list[dict[str, Any]]
) -> list[tuple[dict[str, Any], list[str]]]:
    """The unscheduled environments a scheduled guest's archive is compiled on.

    An archive-only environment runs what its producer built, so scheduling
    the guest without its producer would plan cells no owner job could feed.
    A producer the event does not schedule bears no cell of its own — its
    lint, check, and test cells were the pull request's — but keeps its build
    records and its preflight runner (fixes/2026-09-19-nightly-scope). Before
    that fix `ubuntu-latest` had to stay on the `schedule` event for the
    WSL2 leg's archives alone, which put 161 Linux cells into every nightly.

    ## Returns

    ``(environment, guests)`` pairs in the table's order: the producer's
    record and the sorted names of the scheduled guests it produces for.
    """
    scheduled_names = {environment["name"] for environment in scheduled}
    producing: list[tuple[dict[str, Any], list[str]]] = []
    for environment in table:
        if environment["name"] in scheduled_names:
            continue
        executes = environment.get("build", {}).get("executes", [])
        guests = sorted(
            name for name in executes if name in scheduled_names and name != environment["name"]
        )
        if guests:
            producing.append((environment, guests))
    return producing


def merge_selections(selections: Sequence[dict[str, Any]]) -> dict[str, Any]:
    """The union of several groups' selections, once per `{package, environment, gate}`.

    Groups plan disjoint environments, so their cells never collide; a package
    selected by two groups keeps one record whose gates cover both. The change
    inventory describes the diff, so it comes from the first group that has
    one (an incremental group), falling back to the first. A
    plan is `full_scope` only when every group is: a full-scope environment
    beside an incremental one must not relabel the incremental one's areas.

    Each group attributed its dependent seams and reverse dependencies
    knowing only its own records, so the union can name, in one group's
    seam or report, a package another group selected. The merge does not
    settle that; `reconcile_selected_dependents` does, once every record of
    the final selection exists.
    """
    records: dict[str, dict[str, Any]] = {}
    for selection in selections:
        for record in selection["package_records"]:
            existing = records.get(record["package"])
            if existing is None:
                records[record["package"]] = copy.deepcopy(record)
                continue
            if "dependent_seam" in record and "dependent_seam" not in existing:
                existing["dependent_seam"] = copy.deepcopy(record["dependent_seam"])
            existing["gates"] = [
                gate for gate in schema.GATES if gate in existing["gates"] or gate in record["gates"]
            ]
    cells: list[dict[str, Any]] = []
    seen: set[tuple[str, str, str]] = set()
    for selection in selections:
        for cell in selection["cells"]:
            key = (cell["package"], cell["environment"], cell["gate"])
            if key not in seen:
                seen.add(key)
                cells.append(cell)
    all_full = all(selection["full_scope"] for selection in selections)
    described = next((s for s in selections if not s["full_scope"]), selections[0])
    selected: set[str] = set()
    for key in ("source_ids", "suite_ids", "input_ids"):
        for selection in selections:
            selected |= set(selection[key])
    return {
        "files": sorted({path for selection in selections for path in selection["files"]}),
        "package_records": sorted(records.values(), key=lambda record: record["package"]),
        "cells": cells,
        "source_ids": set().union(*(s["source_ids"] for s in selections)),
        "suite_ids": set().union(*(s["suite_ids"] for s in selections)),
        "input_ids": set().union(*(s["input_ids"] for s in selections)),
        "reverse_ids": set().union(*(s["reverse_ids"] for s in selections)) - selected,
        "full_scope": all_full,
        "full_gates": set(selections[0]["full_gates"]) if all_full else set(),
        "inventory": described["inventory"],
        # Only the group planning the lint host can select the guard owner.
        "guard_reason": next(
            (s["guard_reason"] for s in selections if s["guard_reason"] is not None), None
        ),
    }


def coverage_contract(cell: dict[str, Any], package: dict[str, Any]) -> str:
    """The identity of what one pending cell must prove, beyond its name.

    An anchor's certification records this per covered cell, and a later
    nightly inherits the cell only while it is unchanged. Two cells with the
    same `{package, environment, gate}` prove different things when the
    backends, test features, target kinds, companion suites, test filter, or
    slow-test inclusion differ, so each of those is part of the identity.
    Selection reasons and execution plumbing are not: they change nothing a
    passing run proved.

    Read only from a pending cell of a full-scope selection, where `backends`
    is still present (reuse strips it).
    """
    gate = cell["gate"]
    terms: dict[str, Any] = {
        "package": cell["package"],
        "environment": cell["environment"],
        "gate": gate,
        "target_kinds": sorted(cell["target_kinds"]),
        "test_filter": cell.get("test_filter", ""),
        "companions": sorted(entry["name"] for entry in cell.get("companions", [])),
        "dependents": sorted(cell.get("dependents", [])),
    }
    if gate in schema.BUILD_GATES:
        terms["test_args"] = package["test_args"]
    if gate == "L1":
        terms["l1_include_slow"] = package["l1_include_slow"]
    if gate == "L2":
        # Both: the declaration, and the part of it this environment hosts.
        terms["declared_backends"] = sorted(package["l2_backends"])
        terms["backends"] = sorted(cell.get("backends", []))
    if gate == "check":
        terms["check_args"] = package["check_args"]
    return schema.identity(schema.canonical(terms))


def required_contracts(selection: dict[str, Any], environment: str) -> dict[tuple[str, str], str]:
    """`{(package, gate): coverage_contract}` for every pending cell of `environment`."""
    records = {record["package"]: record for record in selection["package_records"]}
    return {
        (cell["package"], cell["gate"]): coverage_contract(cell, records[cell["package"]])
        for cell in selection["cells"]
        if cell["environment"] == environment and cell["state"] == "pending"
    }


def contract_cells(contracts: dict[tuple[str, str], str]) -> list[dict[str, str]]:
    return [
        {"package": package, "gate": gate, "contract": contracts[(package, gate)]}
        for package, gate in sorted(contracts)
    ]


def inherited_candidates(
    cells: list[dict[str, Any]],
    package_records: list[dict[str, Any]],
    environments: list[dict[str, Any]],
    root: Path,
    head: str,
) -> dict[str, Any]:
    """`{cells, packages, builds}`: the plan the would-be inherited `cells` form if selected.

    `cells` are copied, so the build references derivation attaches stay on
    the projection.
    """
    candidates = copy.deepcopy(cells)
    builds = derive_build_records(candidates, package_records, environments, root, head)
    return {"cells": candidates, "packages": package_records, "builds": builds}


def inherited_probe(projection: dict[str, Any], inherited: set[tuple[str, str]]) -> dict[str, Any]:
    """`projection` narrowed to the `(package, gate)` keys finally `inherited`.

    Keeps the package records and build records those cells reference, and a
    kept build's `consumers` lists only kept cells, so the probe is a minimal
    plan of exactly the inherited cells (`schema.INHERITED_PROBE_FIELDS`).
    """
    cells = [
        copy.deepcopy(cell) for cell in projection["cells"]
        if (cell["package"], cell["gate"]) in inherited
    ]
    named = {cell["package"] for cell in cells}
    builds = []
    for record in projection["builds"]:
        consumers = sorted(
            {(cell["environment"], cell["gate"]) for cell in cells if cell.get("build") == record["key"]}
        )
        if consumers:
            builds.append(copy.deepcopy(record) | {
                "consumers": [{"environment": e, "gate": g} for e, g in consumers],
            })
    return {
        "packages": [
            copy.deepcopy(record) for record in projection["packages"] if record["package"] in named
        ],
        "cells": cells,
        "builds": builds,
    }


def inherited_blockers(
    cells: list[dict[str, Any]],
    package_records: list[dict[str, Any]],
    environments: list[dict[str, Any]],
    root: Path,
    head: str,
    report_probe: Callable[[dict[str, Any], dict[str, Any]], bool] | None,
    plan: dict[str, Any] | None = None,
) -> dict[tuple[str, str, str], str]:
    """The would-be inherited `cells` that published evidence requires to execute.

    Asked over the plan these cells would form if they were selected, builds
    included (`plan`, the `inherited_candidates` of these arguments, derived
    here when not supplied), so a result qualifies for an inherited cell
    exactly as it would for a selected one: same tree or gate-input
    equivalence, same backends and features, same supersession. The evidence
    authority picks the reader: `notes` asks `local_evidence.blocking_evidence`
    over `root`'s notes (with `report_probe`), `r2` takes the `blocked`
    projection of `evidence-client verify`, which owns report availability
    itself. Under `paused`, or when the client cannot answer, every cell is
    blocked: an unreadable authority adds work and never removes it.
    """
    if not cells:
        return {}
    if plan is None:
        plan = inherited_candidates(cells, package_records, environments, root, head)
    candidates = plan["cells"]
    authority = evidence_authority(root)
    if authority == "notes":
        import contextlib
        import local_evidence  # local import: it imports this module

        with contextlib.chdir(root):
            return local_evidence.blocking_evidence(plan, head, report_probe)
    why = "nothing readable: the evidence authority is paused, so the inherited cell runs"
    if authority == "r2":
        blocked, problem = client_blockers(plan, head, root)
        if blocked is not None:
            return blocked
        why = f"nothing readable: evidence-client could not verify it ({problem})"
    return {(cell["package"], cell["environment"], cell["gate"]): why for cell in candidates}


def evidence_authority(root: Path) -> str:
    """`notes`, `paused`, or `r2`, read through `evidence_client.py`."""
    import evidence_client  # noqa: PLC0415  (only anchored plans read evidence)

    admitted = os.environ.get("BISCUIT_CI_EVIDENCE_AUTHORITY")
    if admitted in evidence_client.AUTHORITIES:
        return admitted
    return evidence_client.authority(root=root)


def client_blockers(
    plan: dict[str, Any], head: str, root: Path
) -> tuple[dict[tuple[str, str, str], str] | None, str]:
    """`(blocked, "")` from `evidence-client verify`, or `(None, why)` when it failed.

    Only cells of `plan` are returned, whatever else the decision names.
    """
    import tempfile
    import evidence_client  # noqa: PLC0415

    wanted = {(cell["package"], cell["environment"], cell["gate"]) for cell in plan["cells"]}
    with tempfile.TemporaryDirectory(prefix="inherited-plan-") as scratch:
        path = Path(scratch) / "plan.json"
        path.write_text(schema.canonical(plan), encoding="utf-8")
        try:
            _, _, blocked = evidence_client.verify(path, NULL_OID, head, root, root=root)
        except evidence_client.EvidenceClientError as error:
            print(f"affected_scope: inherited coverage is not confirmed: {error}", file=sys.stderr)
            return None, str(error)
    return {key: reason for key, reason in blocked.items() if key in wanted}, ""


def apply_policy_delta(
    selection: dict[str, Any],
    chosen: dict[str, Any],
    required: dict[str, Any],
    group: dict[str, Any],
    coverage_anchors: list[dict[str, Any]],
    blockers: Callable[
        [list[dict[str, Any]], list[dict[str, Any]]],
        tuple[dict[tuple[str, str, str], str], dict[str, Any]],
    ],
) -> None:
    """Add what current policy requires beyond the diff, and record each anchor.

    `required` is a full-scope selection of the group's environments evaluated
    now. A pending cell there is inherited from the anchor only when the
    anchor's certification covered it under the same `coverage_contract`; an
    expired gap, a newly declared gate, or a newly required backend or test
    feature inside an existing gate is selected whatever the source diff says,
    and evidence verification then decides whether it executes. A legacy
    anchor recorded no contracts, so it establishes none and every required
    cell the diff does not reselect is selected.

    A covered cell is still not inherited when `blockers(cells, records)`
    reports that published evidence for it (a later failure, or results
    nothing orders) requires execution: the certification proved the anchor,
    not every commit since. It is selected and listed in `reopened_cells`; the
    anchor and every other inherited cell stand. `blockers` also returns the
    candidate projection it asked about, which the row keeps, narrowed to its
    final inherited cells, as `inherited_probe` for certification to
    re-verify.

    A record added here for a reopened or policy-delta cell can belong to a
    package another record's dependent seam still compiles, or that
    `reverse_ids` still reports; `reconcile_selected_dependents` resolves
    that after the last group's delta.
    """
    full_records = {record["package"]: record for record in required["package_records"]}
    for name in group["environments"]:
        entry = group["anchors"][name]
        need = {
            (cell["package"], cell["gate"]): cell
            for cell in required["cells"]
            if cell["environment"] == name and cell["state"] == "pending"
        }
        contracts = required_contracts(required, name)
        selected = {
            (cell["package"], cell["gate"])
            for cell in chosen["cells"]
            if cell["environment"] == name
        }
        covered = entry["covered_cells"]
        held = {
            (cell["package"], cell["gate"]): cell["contract"] for cell in covered or []
        }
        proven = {key for key in need if held.get(key) == contracts[key]}
        delta = sorted(set(need) - proven - selected)
        blocked, projection = blockers(
            [need[key] for key in sorted(proven - selected)],
            [full_records[package] for package in sorted({p for p, _ in proven - selected})],
        )
        reopened = sorted(key for key in proven - selected if (key[0], name, key[1]) in blocked)
        inherited = sorted(proven - selected - set(reopened))
        for package, gate in reopened:
            cell = copy.deepcopy(need[(package, gate)])
            cell["selection_reason"] = (
                f"the anchor's certification covers {gate} on {name}, but published "
                f"evidence shows {blocked[(package, name, gate)]}"
            )
            selection["cells"].append(cell)
            if not any(record["package"] == package for record in selection["package_records"]):
                record = copy.deepcopy(full_records[package])
                record["selection_reason"] = cell["selection_reason"]
                selection["package_records"].append(record)
        for package, gate in delta:
            cell = copy.deepcopy(need[(package, gate)])
            if covered is None:
                cell["selection_reason"] = (
                    f"current policy requires {gate} on {name}; the legacy anchor "
                    "recorded no coverage contract that could prove it"
                )
            elif (package, gate) in held:
                cell["selection_reason"] = (
                    f"current policy changed what {gate} on {name} must prove since "
                    "the anchor's certification"
                )
            else:
                cell["selection_reason"] = (
                    f"current policy requires {gate} on {name}, which the anchor's "
                    "certification does not cover"
                )
            selection["cells"].append(cell)
            if not any(record["package"] == package for record in selection["package_records"]):
                record = copy.deepcopy(full_records[package])
                record["selection_reason"] = cell["selection_reason"]
                selection["package_records"].append(record)
        coverage_anchors.append(anchor_row(entry) | {
            "policy_delta": [{"package": p, "gate": g} for p, g in delta],
            "inherited_cells": [{"package": p, "gate": g} for p, g in inherited],
            "reopened_cells": [{"package": p, "gate": g} for p, g in reopened],
            "required_cells": contract_cells(contracts),
            "inherited_probe": inherited_probe(projection, set(inherited)),
        })
    owned: dict[str, set[str]] = {}
    for cell in selection["cells"]:
        owned.setdefault(cell["package"], set()).add(cell["gate"])
    for record in selection["package_records"]:
        record["gates"] = [gate for gate in schema.GATES if gate in owned.get(record["package"], ())]
    selection["package_records"].sort(key=lambda record: record["package"])


def reconcile_selected_dependents(
    selection: dict[str, Any],
    environments: dict[str, dict[str, Any]],
    packages: dict[str, dict[str, Any]],
    graph: MemberGraph,
    policy: dict[str, dict[str, Any]],
    generation: int = schema.RESOLVED_PLAN_SCHEMA_VERSION,
) -> list[dict[str, Any]]:
    """Make a selected package neither a reported nor a compiled dependent, in place.

    Invariant (`schema.validate_resolved_plan` refuses its breach): a package
    named in `reverse_ids` or in a record's `dependent_seam` holds no package
    record, because a dependent is reported, or compiled inside the changed
    package's check, exactly when it is selected nowhere. `select_group`
    keeps it for one group. Merging anchor groups, and the records
    `apply_policy_delta` adds, can select a package after another group
    attributed it, so this runs once on the final selection.

    A held package leaves `reverse_ids` and every seam. Where a check cell
    actually compiled it as a dependent, that consumer compile moves to its
    own lint cell on the check cell's environment, whose Clippy
    `--all-targets` compiles every declared target kind: an existing lint
    cell already does; the guard owner's guard-only cell is turned into one
    (`compile_guard_owner`); otherwise its ordinary lint cell is added. A
    seam attributed by a group that schedules no check host compiled nothing,
    so its removal adds nothing. A check cell left with no dependents is
    dropped when it existed for them alone, and otherwise becomes an ordinary
    check.

    `environments` are the scheduled environments by name. Returns the cells
    it added, which the caller projects where the generation already
    projected the rest.
    """
    by_name = {entry["name"]: entry for entry in packages.values()}
    records = {record["package"]: record for record in selection["package_records"]}
    held = set(records)
    selection["reverse_ids"] = {
        package_id for package_id in selection["reverse_ids"]
        if packages[package_id]["name"] not in held
    }
    cells = selection["cells"]
    compiled_against: dict[tuple[str, str], set[str]] = {}
    touched: set[str] = set()
    for record in selection["package_records"]:
        owner = record["package"]
        seam = record.get("dependent_seam")
        # The check cell is read on its own: the merged record kept the first
        # group's seam, which another group's check cell need not match.
        checks = [
            cell for cell in cells
            if cell["package"] == owner
            and cell["gate"] == "check"
            and held & set(cell.get("dependents", ()))
        ]
        if not checks and not (seam and held & set(seam["dependents"])):
            continue
        for check in checks:
            kept = [name for name in check["dependents"] if name not in held]
            for name in check["dependents"]:
                if name in held:
                    compiled_against.setdefault((name, check["environment"]), set()).add(owner)
            check["selection_reason"] = check["selection_reason"].replace(
                f"; {dependent_seam_reason(owner, check['dependents'])}",
                f"; {dependent_seam_reason(owner, kept)}" if kept else "",
            )
            if kept:
                check["dependents"] = kept
                continue
            del check["dependents"]
            touched.add(owner)
            if not check["target_kinds"]:
                cells.remove(check)
            else:
                # A generation-10 cell was projected while it was never
                # reusable. It stays executing rather than being projected
                # again: that adds a run and loses no coverage.
                check["reusable"] = not never_reusable(check)
        if not seam:
            continue
        remaining = dependent_seam(
            [name for name in seam["dependents"] if name not in held], by_name
        )
        if remaining is None:
            del record["dependent_seam"]
        else:
            remaining["native"] = seam_native(
                remaining["dependents"], by_name, graph, packages, policy
            )
            record["dependent_seam"] = remaining

    added: list[dict[str, Any]] = []
    for (name, environment), owners in sorted(compiled_against.items()):
        record = records[name]
        kinds = declared_target_kinds(by_name[name])
        lint = next(
            (
                cell for cell in cells
                if cell["package"] == name
                and cell["environment"] == environment
                and cell["gate"] == "lint"
            ),
            None,
        )
        if lint is not None and lint.get("companions_only"):
            compile_guard_owner(record, lint, kinds)
            lint["selection_reason"] = record["selection_reason"] = archive_guard_lint_reason(
                selection["guard_reason"], name, sorted(owners)
            )
        elif lint is None:
            # The dependent's ordinary lint gate, companions included; with no
            # tier and no seam of its own `package_cells` makes no other cell
            # that matters here, and any check it would add is Clippy's too.
            owned = [
                cell
                for cell in package_cells(
                    {**policy[name], "tiers": []},
                    record["area"],
                    kinds,
                    [environments[environment]],
                    {},
                    generation=generation,
                )
                if cell["gate"] == "lint"
            ]
            if not owned:
                raise RuntimeError(
                    f"{name} was compiled as a dependent on {environment}, which hosts no lint gate"
                )
            for cell in owned:
                cell["selection_reason"] = (
                    f"lint gate for {name}, hosted on {environment}; Clippy over its "
                    f"targets compiles it against {', '.join(sorted(owners))} as an "
                    "unchanged direct dependent, because another selection holds "
                    f"a record for {name}"
                )
            cells.extend(owned)
            added.extend(owned)
            touched.add(name)
    owned_gates: dict[str, set[str]] = {}
    for cell in cells:
        owned_gates.setdefault(cell["package"], set()).add(cell["gate"])
    for name in touched:
        records[name]["gates"] = [
            gate for gate in schema.GATES if gate in owned_gates.get(name, ())
        ]
    return added


def anchor_row(entry: dict[str, Any]) -> dict[str, Any]:
    """An anchor input `entry` as a plan's coverage anchor row begins.

    The source always carries both `schema.ANCHOR_SOURCE_DIGESTS`, null when
    the input supplied none.
    """
    row = {key: value for key, value in entry.items() if key != "covered_cells"}
    row["source"] = row["source"] | {name: row["source"].get(name) for name in schema.ANCHOR_SOURCE_DIGESTS}
    return row


def git_changes(anchor: str, head: str, root: Path) -> tuple[list[str], list[str], list[str]]:
    """`(changed, deleted, renamed_from)` between two revisions, as the workflow's diff yields them.

    ## Errors

    Raises ``RuntimeError`` when Git cannot produce the diff. An unreadable
    anchor must stop planning: the caller never substitutes an empty change
    list, which would claim nothing changed.
    """
    import diff_scope  # local import: only a nightly with anchors needs it

    result = subprocess.run(
        ["git", "diff", "--name-status", "-z", anchor, head],
        cwd=root, capture_output=True, timeout=120,
    )
    if result.returncode != 0:
        raise RuntimeError(
            f"git diff {anchor[:9]}..{head[:9]} failed: "
            f"{result.stderr.decode(errors='replace').strip()}"
        )
    changed, deleted, renamed_from = diff_scope.parse_name_status(result.stdout)
    return (
        [os.fsdecode(path) for path in changed],
        [os.fsdecode(path) for path in deleted],
        [os.fsdecode(path) for path in renamed_from],
    )


def coverage_anchor_groups(
    document: Any,
    head: str,
    root: Path,
    changes: Callable[[str, str, Path], tuple[list[str], list[str], list[str]]] = git_changes,
) -> list[dict[str, Any]]:
    """Group a validated anchor document by the comparison each environment shares.

    Environments with the same incremental anchor share one diff and one
    selection; every full-scope fallback shares one group with no diff.

    ## Errors

    Raises ``RuntimeError`` listing every reason `document` is invalid: a
    malformed anchor document stops planning rather than producing a reduced
    plan.
    """
    problems = schema.validate_anchor_input(document)
    if problems:
        raise RuntimeError("invalid anchor input: " + "; ".join(problems))
    keyed: dict[tuple[str, str | None], dict[str, Any]] = {}
    for entry in document["anchors"]:
        group = keyed.setdefault(
            (entry["mode"], entry["anchor"]),
            {"environments": [], "anchors": {}, "full": entry["mode"] == "full"},
        )
        group["environments"].append(entry["environment"])
        group["anchors"][entry["environment"]] = entry
    groups: list[dict[str, Any]] = []
    for (mode, anchor), group in sorted(keyed.items(), key=lambda item: (item[0][0], item[0][1] or "")):
        group["environments"].sort()
        if mode == "full":
            group.update(files=[], deleted=[], renamed_from=[])
        else:
            files, deleted, renamed = changes(anchor, head, root)
            group.update(files=files, deleted=deleted, renamed_from=renamed)
        groups.append(group)
    return groups


#: The reasons `--full-recovery-anchors` accepts: those whose shape is a
#: full-scope fallback with no source run.
FULL_RECOVERY_REASONS = tuple(
    reason for reason in schema.ANCHOR_REASONS
    if schema.ANCHOR_REASON_SHAPES[reason] == ("full", "none")
)


def full_recovery_anchor_input(
    environments: list[dict[str, Any]], event: str | None, reason: str
) -> dict[str, Any]:
    """An anchor input holding one full-scope fallback per environment `event` schedules.

    Stands in for an anchor read that failed or an evidence authority that is
    unavailable, so the plan still records `coverage_anchors` and
    `required_cells`. The document is unvalidated here; `coverage_anchor_groups`
    validates it exactly as it validates a document read with `--anchors`.

    ## Errors

    Raises ``RuntimeError`` for a reason outside `FULL_RECOVERY_REASONS`.
    """
    if reason not in FULL_RECOVERY_REASONS:
        raise RuntimeError(
            f"--full-recovery-anchors reason {reason!r} is not a full-scope fallback reason; "
            f"expected one of {list(FULL_RECOVERY_REASONS)}"
        )
    values = {
        "mode": "full", "anchor": None, "reason": reason,
        "source": {"kind": "none", "run_id": None, "head": None},
        "covered_cells": None,
    }
    scheduled, _, _ = schedule_environments(environments, event)
    return {
        "schema_version": schema.ANCHOR_INPUT_SCHEMA_VERSION,
        "anchors": [
            {
                field: environment["name"] if field == "environment" else copy.deepcopy(values[field])
                for field in schema.ANCHOR_INPUT_ENTRY_FIELDS
            }
            for environment in scheduled
        ],
    }


def calculate_scope(
    files: list[str],
    root: Path,
    metadata: dict[str, Any],
    environments: list[dict[str, Any]],
    policy: dict[str, dict[str, Any]],
    force_all: bool = False,
    base_lockfile: str | None = None,
    base_ref: str | None = None,
    differ: Callable[[str, str], str | None] = diff_against,
    reader: Callable[[str, str], str | None] = read_at_ref,
    accepted_cells: list[dict[str, Any]] | None = None,
    accepted_environments: list[str] | None = None,
    prohibitions: dict[str, dict[str, Any]] | None = None,
    evidence_rejections: list[str] | None = None,
    base: str = NULL_OID,
    head: str = NULL_OID,
    event: str | None = None,
    all_environments: bool = False,
    proven_event: str | None = None,
    deleted: Sequence[str] = (),
    renamed_from: Sequence[str] = (),
    input_reader: Callable[[str], str | None] | None = None,
    coverage_groups: Sequence[dict[str, Any]] | None = None,
    report_probe: Callable[[dict[str, Any], dict[str, Any]], bool] | None = None,
    release_packages: Sequence[str] | None = None,
    release_eligible: frozenset[str] = frozenset(),
    plan_generation: int = schema.RESOLVED_PLAN_SCHEMA_VERSION,
    selected_environments: Sequence[str] | None = None,
    inventory_changes: tuple[Sequence[str], Sequence[str]] | None = None,
) -> dict[str, Any]:
    """The canonical resolved plan for one event.

    One document answers every downstream question: which areas were selected
    and why, which packages contribute to each, and what will happen to each
    `{package, environment, gate}` cell — execute, reuse verified evidence, or
    stand as a governed policy gap. The plan is checked against
    `schema.validate_resolved_plan` before it is returned; an invalid plan
    raises ``RuntimeError`` instead.

    `accepted_cells` is the verified per-cell result set, not an environment
    name. Evidence from macOS and from a prior WSL run therefore combine, and
    an accepted cell is *omitted from execution while staying a cell* — the
    shape that makes the PR #76 seven-cell MISSING regression impossible.

    `prohibitions` maps an environment to the recorded constraint forbidding
    it. A prohibited cell is never scheduled and is listed in
    `prohibited_cells`, which is what `just ci-local --plan` refuses on.

    `event` is the GitHub event this plan is for. An environment the event
    does not schedule contributes no cell, no build, and no preflight runner,
    and is listed in `deferred_environments`; `all_environments` overrides that
    (the `ci:all-os` label). `proven_event` names an event whose run already
    validated this tree, so its environments are listed in
    `proven_environments` and planned nowhere. See `schedule_environments`.

    `selected_environments` replaces the event split with an explicit set
    (`--environment`): exactly those environments bear cells, every other one
    is deferred, and a cell-less producer joins for a selected guest exactly
    as under an event. The plan then records no `event`. It excludes every
    event, anchor, and release input.

    `deleted` is the subset of `files` the diff reports as removed. It is a
    separate input because a name-only diff cannot distinguish a deletion from
    a missing file; the change inventory and the archive-path guard's
    selection both read it, the guard because a removed Rust file triggers
    exemption maintenance even though nothing of it is left to scan.

    `renamed_from` is the old name of each renamed path. It is in neither list
    above — the path set describes the tree after the change — and is read
    only to find test inputs that moved away under a test still naming them.
    `input_reader` returns a repository file's text for that search, reading
    `root` when omitted.

    `coverage_groups` is a nightly's per-environment comparison: one group per
    distinct anchor, each naming its environments, the diff since that anchor,
    and the anchor record (`coverage_anchor_groups` builds them). Each group
    is selected on its own, the selections are unioned once per
    `{package, environment, gate}`, and the plan records every environment's
    anchor, the cells current policy adds beyond the diff, the cells the
    anchor still covers, and the covered cells published evidence reopens
    (`apply_policy_delta`). Those notes are read from `root`'s repository at
    `head`; `report_probe` is the verifier's artifact probe
    (`local_evidence.verify_cells`). Without groups the single
    `files`/`force_all` selection applies to every scheduled environment,
    exactly as before.

    `inventory_changes` is the `(files, deleted)` the change inventory
    reports when the selection reads a narrower diff: a conforming release
    comparison selects only the work before its tested base, yet the plan
    still describes the event's actual diff. A group carries its own as
    `inventory`.

    `release_packages` resolves a release-readiness plan instead of a diff's:
    the named workspace members are selected as if their source changed, on
    every environment of the table whatever the events say, and the plan
    carries `release_scope`. A name outside `release_eligible` (the packages
    `release-plz.toml` enables) is reported there as ineligible and selected
    nowhere. It excludes every diff, event, evidence, and anchor input: what a
    release needs is decided against the published records, not reused here.

    `plan_generation` selects the document written: the compatible
    generation [`schema.RESOLVED_PLAN_SCHEMA_VERSION`] by default, or
    [`schema.REPORTING_PLAN_SCHEMA_VERSION`] only when a caller asks for it
    explicitly. The reporting generation adds the pre-overlay requirements
    (`reporting_requirements`, over `reporting_environments`), the selected
    fresh-output guards, and records for packages carried for reporting only;
    on a pull request its requirements span the environments the event
    defers. Both generations select the same dispatch cells; the reporting
    one takes lint and check results from the verifier (`cell_evidence`).
    """
    if plan_generation not in schema.READABLE_PLAN_SCHEMA_VERSIONS:
        raise RuntimeError(
            f"the planner writes resolved plan versions "
            f"{list(schema.READABLE_PLAN_SCHEMA_VERSIONS)}, not {plan_generation!r}"
        )
    packages = workspace_packages(metadata)
    release_ids: set[str] = set()
    ineligible: list[str] = []
    if release_packages is not None:
        if (
            files or force_all or deleted or renamed_from or coverage_groups is not None
            or event is not None or all_environments or proven_event is not None
            or accepted_cells or accepted_environments or prohibitions or evidence_rejections
            or selected_environments is not None
        ):
            raise RuntimeError(
                "a release-readiness plan selects its packages by name: it takes no "
                "diff, event, evidence, constraint, or anchor input"
            )
        member_ids = {entry["name"]: package_id for package_id, entry in packages.items()}
        unknown = [name for name in release_packages if name not in member_ids]
        if unknown:
            raise RuntimeError(
                f"release packages name {unknown!r}, which are not workspace members"
            )
        release_ids = {member_ids[name] for name in release_packages if name in release_eligible}
        ineligible = sorted(name for name in release_packages if name not in release_eligible)
    graph = member_dependency_graph(metadata)
    table = environments
    if selected_environments is not None and coverage_groups is not None:
        raise RuntimeError("an explicit environment selection takes no coverage anchors")
    cell_environments, deferred_environments, proven_environments = schedule_environments(
        table, event, all_environments, proven_event, selected_environments
    )
    # Producers by demand: a scheduled archive-only guest keeps its producer
    # in the plan's table for builds and preflight, cell-less. Such a producer
    # is neither deferred nor proven for this run — it is listed once, in
    # `producing_environments`, with the guests it compiles for.
    producing = producing_environments(table, cell_environments)
    producing_names = {environment["name"] for environment, _ in producing}
    deferred_environments = [
        entry for entry in deferred_environments if entry["name"] not in producing_names
    ]
    proven_environments = [
        entry for entry in proven_environments if entry["name"] not in producing_names
    ]
    planned_names = {environment["name"] for environment in cell_environments} | producing_names
    environments = [environment for environment in table if environment["name"] in planned_names]

    searched: dict[tuple[str, ...], list[test_inputs.Reference]] = {}

    def select_group(
        files: Sequence[str],
        deleted: Sequence[str],
        renamed_from: Sequence[str],
        force_all: bool,
        cell_environments: list[dict[str, Any]],
        inventory_of: tuple[Sequence[str], Sequence[str]] | None = None,
    ) -> dict[str, Any]:
        """One diff's selection over `cell_environments`: packages and cells.

        Everything between the environment split and the plan's assembly: it
        reads a change list and the environments it plans for, and decides
        which packages are selected and which cells they own. A nightly whose
        environments sit at different anchors runs this once per anchor. It
        reads no evidence and no constraint: its cells are the pre-overlay
        requirements, and `project` decides their execution afterwards.
        """
        full_gates = set(GATES) if force_all else set()
        full_scope = bool(full_gates)

        source_paths = source_paths_by_package(list(files), root, packages)
        changed = (*files, *renamed_from)
        if not full_scope and changed not in searched:
            # Searched once per change list: the reporting view selects the
            # same diff a second time over more environments.
            searched[changed] = test_input_references(
                list(changed),
                root,
                packages,
                input_reader or worktree_reader(root),
                frozenset(name for name, record in policy.items() if record.get("l1_include_slow")),
                declared_source_inputs(policy),
            )
        references = [] if full_scope else searched[changed]
        # A changed file compiled into a package's shipped code IS that package's
        # source, whatever its suffix: selecting it is the ordinary source path.
        embedded_paths: dict[str, list[str]] = {}
        ids_by_package_name = {entry["name"]: package_id for package_id, entry in packages.items()}
        for reference in references:
            if reference.product and ids_by_package_name[reference.package] not in source_paths:
                embedded_paths.setdefault(ids_by_package_name[reference.package], []).append(
                    reference.path
                )
        # A release candidate stands where a source change would: its own
        # gates, and the seam of every unchanged direct consumer, are exactly
        # what a source change to it requires.
        source_ids = set(source_paths) | set(embedded_paths) | release_ids
        # A suite owner selected by a changed input rather than by its own source:
        # its gates run, but the changed path says nothing about its public API, so
        # it contributes no reverse-dependency seam below.
        suite_paths = suite_owner_paths(list(files), packages)
        suite_ids = set(suite_paths) - source_ids
        reverse_map = reverse_dependency_map(graph, packages)
        reverse_ids = (
            direct_dependents(source_ids, graph, packages) - source_ids - suite_ids
        )

        # AC1: an unchanged direct reverse dependent is *reported* here and
        # selected nowhere — no area, no package record, no cell. Its seam is
        # compiled inside the changed package's own check cell instead (Open
        # Question 1, ruled Option B 2026-09-12): each source package's record and
        # `DEPENDENTS_ENVIRONMENT` check cell list the unselected, gating
        # dependents attributed to it. A dependent that is itself selected is
        # excluded (its own gates cover it), and a full-scope run selects
        # everything, so it attributes none.
        affected_ids = set(packages) if full_scope else source_ids | suite_ids
        packages_by_name = {package["name"]: package for package in packages.values()}
        # A dependent a changed test input will select (`select_test_inputs`) builds
        # its own test archive against the changed package, which is the seam; it
        # must not be compiled a second time, or reported as selected nowhere.
        input_reader_ids = (
            {
                ids_by_package_name[reference.package]
                for reference in references
                if not reference.product
                and reference.unit is not None
                and policy[reference.package]["gates"]
                and "L1" in policy[reference.package]["tiers"]
            }
            if any(entry["name"] == TEST_INPUT_ENVIRONMENT for entry in cell_environments)
            else set()
        )

        # The archive-path guard is decided here, before any seam exists, because
        # its owner then holds a record: like an input reader it must never be
        # compiled as an unselected dependent. Its inputs are the change list and
        # the environments alone. A workspace without the owner (a fixture)
        # selects nothing; a real one that lost it is caught by
        # `validate_suite_registry`, which is where an unclaimed suite belongs.
        guard_reason = archive_guard_selection_reason(
            files,
            full_scope,
            deleted,
            {environment["name"] for environment in cell_environments},
        )
        guard_owner = SUITE_REGISTRY[ARCHIVE_GUARD_SUITE]["owner"]
        guard_owner_id = (
            packages_by_name[guard_owner]["id"]
            if guard_reason is not None
            and policy.get(guard_owner, {}).get("gates")
            and packages_by_name[guard_owner]["id"] not in affected_ids
            else None
        )

        def attributed_dependents(package_id: str) -> list[str]:
            return sorted(
                packages[dependent]["name"]
                for dependent in reverse_map[package_id]
                if dependent not in affected_ids
                and dependent not in input_reader_ids
                and dependent != guard_owner_id
                # A `gates = false` member is a governed "CI launches nothing for
                # this package"; compiling it here would launch something.
                and policy[packages[dependent]["name"]]["gates"]
            )
        impacted = sorted(packages[package_id]["name"] for package_id in affected_ids)
        id_of = {packages[package_id]["name"]: package_id for package_id in affected_ids}

        package_records: list[dict[str, Any]] = []
        cells: list[dict[str, Any]] = []
        for name in impacted:
            package_id = id_of[name]
            record = policy[name]
            area = package_area(manifest_directory(root, packages[package_id]))
            if full_scope:
                reason = "explicit full-scope request"
            elif package_id in release_ids:
                reason = "release candidate named by the release package list"
            elif package_id in source_paths:
                reason = f"source change in {source_paths[package_id][0]}"
            elif package_id in embedded_paths:
                reason = (
                    f"embedded file {embedded_paths[package_id][0]} changed; "
                    f"{name} compiles it into shipped code"
                )
            else:
                reason = (
                    f"suite input {suite_paths[package_id][0]} selects its "
                    "registered owner"
                )
            if not record["gates"]:
                package_records.append(
                    non_gating_package_record(record, area, reason)
                )
                continue

            target_kinds = declared_target_kinds(packages[package_id])
            seam = (
                None
                if package_id in suite_ids
                else dependent_seam(attributed_dependents(package_id), packages_by_name)
            )
            unimplemented = None
            if record["unimplemented"]:
                tests_found = package_has_tests(root, packages[package_id])
                unimplemented = {"reason": record["unimplemented"], "tests_found": tests_found}
                if not tests_found:
                    # No test cell: a run of zero tests is indistinguishable
                    # from a broken filter and fails completion. Lint still
                    # compiles every target.
                    record = {**record, "tiers": []}
            owned = package_cells(
                record,
                area,
                target_kinds,
                cell_environments,
                {},
                dependents=seam["dependents"] if seam else (),
                generation=plan_generation,
            )
            cells.extend(owned)
            features = feature_args(record, name)
            package_record = {
                "package": name,
                "area": area,
                "selection_reason": reason,
                "gates": [
                    gate
                    for gate in schema.GATES
                    if any(cell["gate"] == gate for cell in owned)
                ],
                "targets": target_kinds,
                "tiers": record["tiers"],
                "test_args": features,
                "check_args": check_arguments(name, target_kinds, features),
                "l2_backends": record["l2_backends"],
                "runner_tools": record["runner_tools"],
                "companion_suites": record["companion_suites"],
                "archive_includes": record["archive_includes"],
                "sidecars": record["sidecars"],
                "l1_include_slow": record["l1_include_slow"],
                "requires_toolchain": record["requires_toolchain"],
                "native": native_closure(package_id, graph, packages, policy),
                "input_paths": closure_directories(
                    package_id, root, graph, packages
                ),
            }
            if unimplemented:
                package_record["unimplemented"] = unimplemented
            if seam:
                seam["native"] = seam_native(
                    seam["dependents"], packages_by_name, graph, packages, policy
                )
                package_record["dependent_seam"] = seam
            package_records.append(package_record)

        described, described_deleted = inventory_of or (files, deleted)
        inventory = (
            {
                "diff_available": False,
                "reason": (
                    "release-readiness plan for named release candidates; no diff "
                    "was consulted"
                ),
            }
            if release_packages is not None
            else change_inventory(described, full_scope, described_deleted)
        )
        # Already-selected is the other half of the contract and needs no code: the
        # owner's ordinary lint cell carries the guard because its manifest declares
        # the suite, so nothing new is scheduled and `companions_only` stays absent.
        if guard_owner_id is not None:
            # The seam the owner was kept out of above: every gating package
            # whose own dependent seam would otherwise have compiled it. Its
            # guard lint cell then runs Clippy over its targets as well, so
            # holding a record costs that consumer compile nothing.
            compiled_against = (
                []
                if guard_owner_id in input_reader_ids
                else sorted(
                    packages[package_id]["name"]
                    for package_id in affected_ids - suite_ids
                    if guard_owner_id in reverse_map[package_id]
                    and policy[packages[package_id]["name"]]["gates"]
                )
            )
            record, owned = archive_guard_only_selection(
                policy[guard_owner],
                package_area(manifest_directory(root, packages[guard_owner_id])),
                cell_environments,
                archive_guard_lint_reason(guard_reason, guard_owner, compiled_against),
                native_closure(guard_owner_id, graph, packages, policy),
                closure_directories(guard_owner_id, root, graph, packages),
                plan_generation,
                target_kinds=(
                    declared_target_kinds(packages[guard_owner_id]) if compiled_against else []
                ),
            )
            # `guard_reason` requires the lint host, so `owned` is never empty.
            package_records.append(record)
            cells.extend(owned)
            # The area's selection reason must not claim a source change it
            # never saw: what selected the guard was a trigger outside the
            # owner's own source.
            suite_ids = suite_ids | {guard_owner_id}
            # `reverse_ids` was settled before this selection existed. An owner
            # that is also an unchanged direct dependent now holds a record, and
            # a reported dependent is one selected nowhere.
            reverse_ids = reverse_ids - {guard_owner_id}

        input_ids = select_test_inputs(
            references,
            package_records,
            cells,
            packages,
            packages_by_name,
            policy,
            root,
            cell_environments,
            graph,
        )
        # As for the guard owner above: a package a changed test input selected now
        # holds a record, so it is no longer an unchanged dependent reported nowhere.
        reverse_ids = reverse_ids - input_ids
        return {
            "files": list(files),
            "package_records": package_records,
            "cells": cells,
            "source_ids": source_ids,
            "suite_ids": suite_ids,
            "input_ids": input_ids,
            "reverse_ids": reverse_ids,
            "full_scope": full_scope,
            "full_gates": full_gates,
            "inventory": inventory,
            # What selected the guard owner's lint cell, when this group did;
            # `reconcile_selected_dependents` rewrites that cell's reason.
            "guard_reason": guard_reason if guard_owner_id is not None else None,
        }

    by_name = {environment["name"]: environment for environment in cell_environments}
    if coverage_groups is None:
        groups: list[dict[str, Any]] = [{
            "environments": [environment["name"] for environment in cell_environments],
            "files": list(files),
            "deleted": list(deleted),
            "renamed_from": list(renamed_from),
            "full": force_all,
            "inventory": inventory_changes,
        }]
    else:
        groups = list(coverage_groups)
        grouped = [name for group in groups for name in group["environments"]]
        if sorted(grouped) != sorted(by_name):
            raise RuntimeError(
                f"coverage anchors name {sorted(grouped)}, but this event schedules "
                f"{sorted(by_name)}; every scheduled environment needs exactly one anchor"
            )
    accepted = {
        (entry["package"], entry["environment"], entry["gate"]): entry
        for entry in (accepted_cells or [])
        if entry.get("outcome") == "pass"
    }
    whole_environments = whole_environment_evidence(accepted_environments)
    # The reporting generation completes selection, an anchored nightly's
    # inherited and reopened cells included, before evidence or a constraint
    # touches a cell, so neither can change which cells it requires. The
    # compatible generation keeps its order: each group's cells are projected
    # as they are selected, and the cells evidence satisfies are not counted
    # among an anchor's required cells.
    select_first = plan_generation == schema.REPORTING_PLAN_SCHEMA_VERSION

    def project(selection: dict[str, Any]) -> dict[str, Any]:
        if not select_first:
            for cell in selection["cells"]:
                project_cell(cell, accepted, whole_environments, prohibitions, plan_generation)
        return selection

    selections = [
        project(select_group(
            group["files"],
            group["deleted"],
            group["renamed_from"],
            group["full"],
            [by_name[name] for name in group["environments"]],
            group.get("inventory"),
        ))
        for group in groups
    ]
    coverage_anchors: list[dict[str, Any]] = []
    if coverage_groups is None:
        selection = selections[0]
    else:
        selection = merge_selections(selections)
        # Required-now: what a full-scope selection would execute for the
        # environments of every incremental group, evaluated at this run's
        # date and policy. It is what the anchor's coverage is compared with.
        for group, chosen in zip(groups, selections):
            if group["full"]:
                for name in group["environments"]:
                    coverage_anchors.append(anchor_row(group["anchors"][name]) | {
                        "policy_delta": [],
                        "inherited_cells": [],
                        "reopened_cells": [],
                        "required_cells": contract_cells(required_contracts(chosen, name)),
                        "inherited_probe": {"packages": [], "cells": [], "builds": []},
                    })
                continue
            required = project(select_group(
                [], [], [], True, [by_name[name] for name in group["environments"]]
            ))
            def blockers(
                cells: list[dict[str, Any]], records: list[dict[str, Any]]
            ) -> tuple[dict[tuple[str, str, str], str], dict[str, Any]]:
                projection = inherited_candidates(cells, records, environments, root, head)
                return inherited_blockers(
                    cells, records, environments, root, head, report_probe, projection
                ), projection

            apply_policy_delta(selection, chosen, required, group, coverage_anchors, blockers)
    # On the final selection, before the reporting generation projects any
    # cell; a single group is already consistent, so this changes nothing there.
    added = reconcile_selected_dependents(
        selection, by_name, packages, graph, policy, plan_generation
    )
    for cell in added:
        if not select_first:
            project_cell(cell, accepted, whole_environments, prohibitions, plan_generation)
    # A cell is selected or inherited, never both: an added lint cell the
    # anchor would have lent leaves `inherited_cells`, and the probe that
    # certification compares with them.
    taken = {(cell["environment"], cell["package"], cell["gate"]) for cell in added}
    for entry in coverage_anchors:
        kept = [
            cell for cell in entry["inherited_cells"]
            if (entry["environment"], cell["package"], cell["gate"]) not in taken
        ]
        if len(kept) != len(entry["inherited_cells"]):
            entry["inherited_cells"] = kept
            entry["inherited_probe"] = inherited_probe(
                entry["inherited_probe"], {(cell["package"], cell["gate"]) for cell in kept}
            )
    package_records = selection["package_records"]
    cells = selection["cells"]
    source_ids = selection["source_ids"]
    suite_ids = selection["suite_ids"]
    input_ids = selection["input_ids"]
    reverse_ids = selection["reverse_ids"]
    full_scope = selection["full_scope"]
    full_gates = selection["full_gates"]
    inventory = selection["inventory"]
    files = selection["files"]

    reporting: dict[str, Any] = {}
    reporting_only: list[dict[str, Any]] = []
    if select_first:
        required_cells = copy.deepcopy(cells)
        for cell in cells:
            project_cell(cell, accepted, whole_environments, prohibitions, plan_generation)
        view = {environment["name"] for environment in environments}
        deferred_names = {entry["name"] for entry in deferred_environments}
        if event == "pull_request" and deferred_names and coverage_groups is None:
            # The same comparison over every environment the pull request
            # covers, deferred ones included. Only the deferred environments'
            # cells are read from it: the dispatch environments' requirements
            # are the dispatch selection's own, so the two views cannot differ.
            group = groups[0]
            wide = select_group(
                group["files"],
                group["deleted"],
                group["renamed_from"],
                group["full"],
                [entry for entry in table if entry["name"] in by_name or entry["name"] in deferred_names],
            )
            deferred_cells = [cell for cell in wide["cells"] if cell["environment"] in deferred_names]
            required_cells += deferred_cells
            view |= deferred_names
            reporting_only = reporting_only_records(package_records, wide["package_records"], deferred_cells)
            moved = {record["package"] for record in reporting_only}
            package_records = [record for record in package_records if record["package"] not in moved]
            # A record's gates name every gate its requirements use, deferred
            # ones included; under the shipped table a pull request always
            # schedules the lint and check host, so this adds none there.
            for record in package_records:
                deferred = {cell["gate"] for cell in deferred_cells if cell["package"] == record["package"]}
                if deferred - set(record["gates"]):
                    record["gates"] = [
                        gate for gate in schema.GATES if gate in record["gates"] or gate in deferred
                    ]
        records = {record["package"]: record for record in [*package_records, *reporting_only]}
        view_records = sorted(
            (entry for entry in table if entry["name"] in view), key=lambda entry: entry["name"]
        )
        by_view = {entry["name"]: entry for entry in view_records}
        reporting = {
            "reporting_environments": view_records,
            "reporting_requirements": sorted(
                (
                    requirement_row(cell, records[cell["package"]], by_view[cell["environment"]])
                    for cell in required_cells
                ),
                key=lambda row: (row["package"], row["environment"], row["gate"]),
            ),
            "fresh_output_guards": fresh_output_guards(
                required_cells[: len(cells)], package_records, environments
            ),
        }

    gating = [entry for entry in package_records if entry["gates"]]
    if len(gating) > MATRIX_LIMIT:
        raise RuntimeError(
            f"the plan gates {len(gating)} packages, over GitHub's "
            f"{MATRIX_LIMIT}-job matrix ceiling; the fan-out must be grouped"
        )

    # After every cell's execution is decided, never before: a cell satisfied by
    # verified evidence or standing as a governed gap creates no consumer
    # demand, so an all-reused plan derives no build and schedules no owner.
    builds = derive_build_records(cells, package_records, environments, root, head)

    outcomes = outcome_fields(cells, gating, full_scope, environments, evidence_rejections)

    # Area flags drive test-shaped specialized jobs and therefore follow only
    # source changes (or an explicit full-scope request).
    flagged_ids = set(packages) if "test" in full_gates else source_ids
    top_dirs = {
        manifest_directory(root, packages[package_id]).parts[0]
        for package_id in flagged_ids
    }
    flags = {
        directory: directory in top_dirs
        for directory in ("claudine", "darkmatter", "sniff", "playa")
    }
    normalized_files = [raw.replace("\\", "/").removeprefix("./") for raw in files]
    flags["area_drift"] = any(
        path.startswith(AREA_DRIFT_PREFIXES)
        or path in AREA_DRIFT_PATHS
        or path.rpartition("/")[2] == AREA_DRIFT_MANIFEST
        for path in normalized_files
    )

    plan: dict[str, Any] = {
        "schema_version": plan_generation,
        "base": base,
        "head": head,
        "change_class": outcomes["change_class"],
        "change_inventory": inventory,
        "full_scope": full_scope,
        "full_scope_gates": sorted(full_gates, key=GATES.index),
        "areas": area_records(
            package_records,
            full_scope,
            {packages[package_id]["name"] for package_id in suite_ids},
            {packages[package_id]["name"] for package_id in input_ids},
            {packages[package_id]["name"] for package_id in release_ids},
        ),
        "packages": [*package_records, *reporting_only],
        "source_packages": sorted(
            packages[package_id]["name"] for package_id in source_ids
        ),
        "reverse_dependencies": sorted(
            packages[package_id]["name"] for package_id in reverse_ids
        ),
        "environments": environments,
        "cells": cells,
        "builds": builds,
        "accepted_evidence": outcomes["accepted_evidence"],
        "skip_policy": applicable_skip_entries(load_skip_policy(root), cells),
        "evidence_rejections": outcomes["evidence_rejections"],
        "policy_gaps": outcomes["policy_gaps"],
        "prohibited_cells": outcomes["prohibited_cells"],
        "job_estimate": outcomes["job_estimate"],
        "preflight_os": outcomes["preflight_os"],
        "preflight_reason": outcomes["preflight_reason"],
        "flags": flags,
        **reporting,
    }
    # Optional, and absent rather than empty: a plan resolved without an event
    # is byte-identical to one from before the field existed (R9: the schema
    # version follows the required set).
    if event is not None:
        plan["event"] = event
    # The committed toolchain an attempt proof's compiler is compared with.
    # Only the reporting generation carries it, so the default generation's
    # bytes are unchanged.
    if select_first:
        plan["rust_toolchain"] = rust_channel(root)
    if deferred_environments:
        plan["deferred_environments"] = deferred_environments
    if proven_environments:
        plan["proven_environments"] = proven_environments
    if producing:
        plan["producing_environments"] = [
            {"name": environment["name"], "for": guests} for environment, guests in producing
        ]
    if coverage_anchors:
        plan["coverage_anchors"] = sorted(
            coverage_anchors, key=lambda entry: entry["environment"]
        )
    if release_packages is not None:
        # Gaps are `policy_gaps` and consumers are `reverse_dependencies` and
        # the owning check cell's `dependents`; this adds only what no other
        # field says. A table environment that owns no cell cannot establish
        # four-environment readiness, so it is named rather than left implied.
        owned = {cell["environment"] for cell in cells}
        plan["release_scope"] = {
            "packages": sorted(packages[package_id]["name"] for package_id in release_ids),
            "ineligible_packages": [
                {"package": name, "reason": "not enabled for release in release-plz.toml"}
                for name in ineligible
            ],
            "environments_without_cells": [
                environment["name"]
                for environment in cell_environments
                if environment["name"] not in owned
            ],
        }
    plan.update(guard_owner_accounting(plan))
    plan["rows"] = attach_rows(plan)
    # Refused here, before the CLI writes `--plan-out` or prints a projection:
    # a cell naming an environment the event did not schedule would otherwise
    # surface only when its cell contract fails to resolve in CI.
    problems = schema.validate_resolved_plan(plan)
    if problems:
        raise RuntimeError(f"the calculated plan is invalid: {problems[0]}")
    return plan


def attach_rows(plan: dict[str, Any]) -> dict[str, dict[str, Any]]:
    """The plan's dispatch rows, refused before emission if over budget.

    One call site for the pairing so a plan can never carry rows that were
    never checked: [`row_sets`] derives them and [`enforce_output_budgets`]
    decides whether they can be carried at all (ruling R7).
    """
    rows = row_sets(plan)
    enforce_output_budgets(rows)
    return rows


def outcome_fields(
    cells: list[dict[str, Any]],
    gating: list[dict[str, Any]],
    full_scope: bool,
    environments: list[dict[str, Any]],
    evidence_rejections: list[str] | None,
) -> dict[str, Any]:
    """The plan fields that are a function of the resolved cells alone.

    Everything here is derived, never selected: it is recomputed whenever a
    cell's execution changes, whether the planner resolved the cells from
    scratch or `apply_accepted_cells` overlaid evidence on a carried plan.
    """
    change_class, preflight_os, preflight_reason = classify_preflight(
        cells, gating, full_scope, environments
    )
    return {
        "change_class": change_class,
        "accepted_evidence": [
            cell["evidence"] for cell in cells if cell["execution"] == "reuse"
        ],
        "evidence_rejections": list(evidence_rejections or []),
        "policy_gaps": [
            {
                "package": cell["package"],
                "area": cell["area"],
                "environment": cell["environment"],
                "gate": cell["gate"],
                **cell["gap"],
            }
            for cell in cells
            if "gap" in cell
        ],
        "prohibited_cells": [
            f"{cell['package']}/{cell['environment']}/{cell['gate']}"
            for cell in cells
            if cell["state"] == "prohibited"
        ],
        "job_estimate": estimate_jobs(cells, environments),
        "preflight_os": preflight_os,
        "preflight_reason": preflight_reason,
    }


def apply_accepted_cells(
    plan: dict[str, Any],
    accepted_cells: list[dict[str, Any]] | None,
    evidence_rejections: list[str] | None,
    accepted_environments: list[str] | None = None,
    known_failures: list[dict[str, Any]] | None = None,
    plan_generation: int | None = None,
    blocking_evidence: list[dict[str, Any]] | None = None,
) -> dict[str, Any]:
    """The resolved plan with verified evidence applied, selection untouched.

    The plan a scope receipt carries is authoritative for one exact
    `{base, head, tree}` (fixes/2026-09-10-local-affected-scope, R3): CI may
    add the evidence it verified after the receipt was written, but it may not
    re-select areas, packages, gates, targets, features, or environment
    policy. This is the only operation CI performs on a carried plan, and it
    reads nothing from the checkout — no `cargo metadata`, no manifest policy,
    no environment table — because the plan carries what it needs.

    A cell is resolved to reuse when it is `reusable`, is pending execution or
    prohibited, and the accepted set names a passing result for it (under the
    carried plan's generation's rules; see `cell_evidence`). Failing results
    are diagnostic records, never execution substitutes. A `blocking_evidence`
    entry (`read_blocking_evidence`) applies to the same reusable, pending or
    prohibited cells and is decided before accepted evidence: kind `failure`
    omits the cell as a `known-failure` carrying the disposition, and kind
    `conflict` leaves an executing cell executing with the disposition as
    context (a prohibited cell stays prohibited). Every other cell is
    left exactly as carried, and the cell-derived fields are recomputed from
    the result. Only dispatch cells are touched: an accepted result for a
    requirement the event defers changes nothing, and the reporting
    generation's `reporting_*` and `fresh_output_guards` arrays are carried
    unchanged.

    `plan_generation` is the generation the caller's path requires. A carried
    plan of another generation is a scope-schema miss: the caller resolves a
    fresh plan instead of overlaying one that cannot state what it needs.

    ## Returns

    A new document; `plan` is not modified. For a plan the planner resolved
    without evidence, the result is byte-identical to the planner resolving
    the same inputs with the same evidence.

    ## Errors

    Raises ``RuntimeError`` when `plan` does not validate: a document from
    another schema generation lacks the facts this overlay depends on. A
    generation other than `plan_generation` raises one whose message begins
    `scope-schema:`.
    """
    problems = schema.validate_resolved_plan(plan)
    if problems:
        raise RuntimeError(f"the plan to apply evidence to is invalid: {problems[0]}")
    generation = plan["schema_version"]
    if plan_generation is not None and generation != plan_generation:
        raise RuntimeError(
            f"scope-schema: the carried plan is version {generation}, this path requires "
            f"{plan_generation}; resolve a fresh plan from the admitted inputs"
        )
    applied = copy.deepcopy(plan)
    accepted = {
        (entry["package"], entry["environment"], entry["gate"]): entry
        for entry in (accepted_cells or [])
        if entry.get("outcome") == "pass"
    }
    failures = {
        (entry["package"], entry["environment"], entry["gate"]): entry for entry in (known_failures or [])
    }
    blocking = {
        (entry["package"], entry["environment"], entry["gate"]): entry for entry in (blocking_evidence or [])
    }
    whole_environments = whole_environment_evidence(accepted_environments)
    for cell in applied["cells"]:
        if not cell["reusable"] or cell["state"] not in ("pending", "prohibited"):
            continue
        disposition = blocking.get((cell["package"], cell["environment"], cell["gate"]))
        if disposition is not None:
            typed = {name: disposition[name] for name in schema.BLOCKING_EVIDENCE_FIELDS}
            if disposition["kind"] == "failure":
                mark_known_failure(cell, typed)
                continue
            # A conflict is never satisfied by evidence, so no accepted pass
            # reaches the cell either way.
            if cell["execution"] == "execute":
                cell["blocking_evidence"] = typed
            continue
        failure = failures.get((cell["package"], cell["environment"], cell["gate"]))
        if failure is not None and failure.get("test_filter") == cell.get("test_filter"):
            mark_reused(cell, failure)
            cell.update(execution="omit", state="known-failure", failure_reason=failure["reason"])
            continue
        evidence = cell_evidence(cell, accepted, whole_environments, generation)
        if evidence is not None:
            mark_reused(cell, evidence)
    applied["builds"] = prune_build_records(applied["builds"], applied["cells"])
    # Re-derived, never carried forward: evidence applied here removes
    # executions, and a row set describing the pre-overlay plan would dispatch
    # work this document says is already satisfied.
    applied["rows"] = attach_rows(applied)
    gating = [
        entry for entry in applied["packages"] if entry["gates"] and not entry.get("reporting_only")
    ]
    applied.update(
        outcome_fields(
            applied["cells"],
            gating,
            applied["full_scope"],
            applied["environments"],
            evidence_rejections,
        )
    )
    applied.update(guard_owner_accounting(applied))
    return applied


def non_gating_package_record(
    record: dict[str, Any], area: str, reason: str
) -> dict[str, Any]:
    """A selected package that launches nothing.

    `gates = false` is an owned, dated exclusion, so the package stays visible
    in its area with an empty gate list and no cells. Dropping it would hide a
    governed absence; giving it cells would demand results nothing produces.
    The exclusion rides on the record because the rollup's policy document is
    projected from the plan, and that is the only place the governance is read.
    """
    return {
        "package": record["package"],
        "area": area,
        "selection_reason": f"{reason}; gates = false, so it launches nothing",
        "gates": [],
        "targets": [],
        "tiers": [],
        "test_args": "",
        "check_args": "",
        "l2_backends": [],
        "runner_tools": [],
        "companion_suites": [],
        "archive_includes": [],
        "sidecars": [],
        "l1_include_slow": record["l1_include_slow"],
        "native": {},
        "exclusion": record["exclusion"],
    }


def native_closure(
    package_id: str,
    graph: MemberGraph,
    packages: dict[str, dict[str, Any]],
    policy: dict[str, dict[str, Any]],
) -> dict[str, list[str]]:
    """System packages the whole build closure needs, per runner OS."""
    native: dict[str, list[str]] = {}
    for member_id in build_closure(package_id, graph, packages):
        member = policy[packages[member_id]["name"]]
        for os_name, declared in member["native"].items():
            bucket = native.setdefault(os_name, [])
            for entry in declared:
                if entry not in bucket:
                    bucket.append(entry)
    # Sorted so the plan is byte-stable across runs (set-iteration order is
    # PYTHONHASHSEED-dependent); nothing consumes the order, but noisy diffs
    # obscure real scope changes.
    return {os_name: sorted(bucket) for os_name, bucket in native.items()}


def closure_directories(
    package_id: str,
    root: Path,
    graph: MemberGraph,
    packages: dict[str, dict[str, Any]],
) -> list[str]:
    """The manifest directories of a package's build closure, sorted.

    The path half of the gate-input identity of spec section 3.3. The planner
    is the only thing that knows the closure, so the plan carries it; a verifier
    reading the plan then hashes exactly these directories plus the gate's
    global inputs, instead of re-deriving a second closure from a second source.
    """
    return sorted(
        manifest_directory(root, packages[member_id]).as_posix()
        for member_id in build_closure(package_id, graph, packages)
    )


def area_records(
    package_records: list[dict[str, Any]],
    full_scope: bool,
    suite_owners: set[str] | None = None,
    input_readers: set[str] | None = None,
    release_candidates: set[str] | None = None,
) -> list[dict[str, Any]]:
    """Areas grouped from their packages, in sorted order.

    Area is a grouping derived from package, never a stored identity (Design
    Decision 1), so it is assembled here rather than carried anywhere.

    `suite_owners` names the packages selected because a registered suite they
    own verifies a changed input rather than because their own source changed;
    an area holding only those must not claim a source change it did not see.
    `input_readers` are the packages selected only because a test of theirs
    reads a changed file, under the same rule. `release_candidates` are the
    packages a release-readiness plan selected by name; no source changed.

    Every area states [`EXECUTION_PATH`]: one path per area per run, stated on
    the record itself (ruling R9).
    """
    owners = suite_owners or set()
    readers = input_readers or set()
    candidates = release_candidates or set()
    grouped: dict[str, list[str]] = {}
    for entry in package_records:
        grouped.setdefault(entry["area"], []).append(entry["package"])

    def reason(members: list[str]) -> str:
        if full_scope:
            return "explicit full-scope request"
        named = ", ".join(sorted(members))
        if candidates and set(members) <= candidates:
            return f"release candidate package(s) {named}"
        if set(members) <= owners:
            return f"changed suite input owned by package(s) {named}"
        if set(members) <= readers:
            return f"changed test input read by package(s) {named}"
        if set(members) <= owners | readers:
            return f"changed suite or test input of package(s) {named}"
        return f"source change in package(s) {named}"

    return [
        {
            "area": area,
            "selection_reason": reason(members),
            "packages": sorted(members),
            "execution_path": EXECUTION_PATH,
        }
        for area, members in sorted(grouped.items())
    ]


# ---------------------------------------------------------------------------
# Change inventory
# ---------------------------------------------------------------------------

#: Suffixes that make a changed path code. `.py` is here because `scripts/ci/`
#: is the planner's own source, not its configuration.
SOURCE_SUFFIXES = frozenset({
    ".bash", ".c", ".cc", ".cjs", ".cpp", ".cs", ".css", ".fish", ".go", ".h",
    ".hpp", ".html", ".java", ".js", ".jsx", ".kt", ".lua", ".mjs", ".nu",
    ".php", ".pl", ".proto", ".ps1", ".py", ".rb", ".rs", ".scala", ".scm",
    ".scss", ".sh", ".sql", ".svelte", ".swift", ".ts", ".tsx", ".vue", ".zsh",
})

DOCUMENTATION_SUFFIXES = frozenset({
    ".adoc", ".markdown", ".md", ".mdx", ".rst", ".txt",
})

CONFIGURATION_SUFFIXES = frozenset({
    ".cfg", ".conf", ".ini", ".json", ".json5", ".jsonc", ".just", ".lock",
    ".properties", ".toml", ".xml", ".yaml", ".yml",
})

#: Extension-less files that are still build or tooling configuration. Compared
#: case-insensitively so `justfile` and `Justfile` are one rule.
CONFIGURATION_NAMES = frozenset({
    ".dockerignore", ".editorconfig", ".env", ".gitattributes", ".gitignore",
    ".npmrc", ".nvmrc", "dockerfile", "justfile", "makefile",
})


def change_bucket(path: str) -> str:
    """The one inventory bucket a normalized `path` belongs to.

    What a file *is* outranks where it sits: `.github/ci/README.md` is
    documentation even though everything else under `.github/` is
    configuration. `other` is reached deliberately, not by falling through — an
    extension-less `LICENSE` is neither code, prose the repo publishes, nor
    configuration anything reads.
    """
    name = path.rsplit("/", 1)[-1]
    suffix = PurePosixPath(name).suffix.lower()
    if suffix in SOURCE_SUFFIXES:
        return "source"
    if suffix in DOCUMENTATION_SUFFIXES:
        return "documentation"
    if suffix in CONFIGURATION_SUFFIXES or name.lower() in CONFIGURATION_NAMES:
        return "configuration"
    if "docs" in path.split("/")[:-1]:
        return "documentation"
    if path.startswith(".github/"):
        return "configuration"
    return "other"


def change_inventory(
    files: Sequence[str], full_scope: bool, deleted: Sequence[str] = ()
) -> dict[str, Any]:
    """What changed, classified once, for every reader of the plan.

    R8: computed from the changed paths alone and deliberately independent of
    `change_class`, which [`classify_preflight`] derives from the *gating
    packages* a change selects. The two answer different questions and are
    allowed to disagree — a lone `Cargo.lock` edit reports
    `change_class: documentation` because it selects no gating package, while
    its path is plainly `configuration`.

    A manual full-scope run consulted no diff, so it records that fact rather
    than empty buckets a reader would take for "nothing changed": `paths`,
    `counts`, and `deleted` are present exactly when `diff_available` is true.

    `deleted` is the subset of `files` the diff reports as removed. It is a
    separate input because `git diff --name-only` cannot distinguish a deletion
    from a path that is simply missing, and a consumer that treated every
    missing path as a deletion would silently stop checking a file the diff
    named. A deleted path still appears in its bucket: it changed.
    """
    if full_scope:
        return {
            "diff_available": False,
            "reason": (
                "explicit full-scope request selects every package; no diff "
                "was consulted"
            ),
        }

    buckets: dict[str, set[str]] = {bucket: set() for bucket in schema.CHANGE_BUCKETS}
    for raw_file in files:
        path = normalized_path(raw_file).strip()
        if path:
            buckets[change_bucket(path)].add(path)

    paths = {bucket: sorted(buckets[bucket]) for bucket in schema.CHANGE_BUCKETS}
    counts = {bucket: len(entries) for bucket, entries in paths.items()}
    counts["total"] = sum(counts.values())
    return {
        "diff_available": True,
        "paths": paths,
        "counts": counts,
        "deleted": normalized_paths(deleted),
    }


def normalized_paths(raw_files: Sequence[str]) -> list[str]:
    """One normalized, sorted, de-duplicated spelling per non-empty path."""
    return sorted({normalized_path(raw).strip() for raw in raw_files} - {""})


def archive_guard_eligible(path: str) -> bool:
    """Whether a normalized path is in the archive-path guard's scan domain.

    The selection half of the one policy the scanner also applies
    (`test_toolkit::archive_guard::is_eligible`). A build script is excluded
    because it runs on the producer, where the compile-time value is the only
    correct answer.

    The guard's own three sources are deliberately NOT excluded here. The
    scanner skips them, but they are owned inputs ([`ARCHIVE_GUARD_OWN_INPUTS`])
    and select the guard either way; a second exclusion list on this side would
    be a second thing to keep in step.
    """
    if not path.endswith(".rs"):
        return False
    if path.rsplit("/", 1)[-1] == "build.rs":
        return False
    return not (set(path.split("/")) & ARCHIVE_GUARD_SKIPPED_DIRS)


def archive_guard_triggered(path: str) -> bool:
    """Whether one normalized changed path selects the guard.

    Two reasons and no others: the path is source the guard would scan, or it
    is one of the guard's own declared inputs. Documentation, lockfiles, and
    the manifests and workflow files outside [`ARCHIVE_GUARD_OWN_INPUTS`]
    select no guard.
    """
    return archive_guard_eligible(path) or path in ARCHIVE_GUARD_OWN_INPUTS


def archive_guard_selection_reason(
    files: Sequence[str],
    full_scope: bool,
    deleted: Sequence[str],
    scheduled: set[str],
) -> str | None:
    """Why this run selects the archive-path guard, or `None` when it does not.

    The guard always scans the whole eligible tree; this decides only whether
    it runs. It runs on [`LINT_ENVIRONMENT`] alone and never forces that
    environment into a run whose `scheduled` environments omit it, so without
    it nothing is selected whatever changed. Otherwise a full-scope request
    selects it, and so does any changed or deleted path that
    [`archive_guard_triggered`] admits; the reason names the first such path
    in sorted order, so one input yields one witness. A deletion triggers on
    its own because exemption maintenance must run when an exempted file
    disappears, even though nothing is left of it to scan.
    """
    if LINT_ENVIRONMENT not in scheduled:
        return None
    if full_scope:
        return "full-scope request"
    trigger = next(
        (path for path in normalized_paths([*files, *deleted]) if archive_guard_triggered(path)),
        None,
    )
    return None if trigger is None else f"changed path {trigger}"


def archive_guard_only_selection(
    record: dict[str, Any],
    area: str,
    environments: list[dict[str, Any]],
    reason: str,
    native: dict[str, list[str]],
    input_paths: list[str],
    generation: int = schema.RESOLVED_PLAN_SCHEMA_VERSION,
    *,
    target_kinds: Sequence[str] = (),
) -> tuple[dict[str, Any], list[dict[str, Any]]]:
    """The guard owner's lint-only package record and its single cell.

    Selecting the owner the ordinary way would schedule its L1 on four
    environments, its Node companions, and the reverse-dependency seam its
    public API carries — work a Rust file in another area says nothing about.
    So `package_cells` is handed a policy with no tier, which is what makes
    exactly one cell exist: `{owner, ubuntu-latest, lint}`.

    With no `target_kinds` the cell is guard-only: `companions_only` marks its
    required work as its companions rather than the package's own Clippy,
    which this selection did not ask for. `target_kinds` (the owner's declared
    kinds) is passed when the owner holds this record instead of being
    compiled in a changed package's dependent seam; the cell is then an
    ordinary Clippy lint over those kinds (`compile_guard_owner`), which is
    that consumer compile, and it still carries the guard and nothing else.

    `reason` is the whole selection reason the record and its cell carry;
    the caller builds it with [`archive_guard_lint_reason`] from
    [`archive_guard_selection_reason`], so it names the trigger and never
    claims a changed-file scan.

    A cell carrying the guard is never reusable (`never_reusable`): the scan
    reads every eligible file in the checkout, and no evidence identity here
    represents those inputs.
    """
    lint_only = {**record, "tiers": [], "companion_suites": [ARCHIVE_GUARD_SUITE]}
    cells = package_cells(lint_only, area, [], environments, {}, generation=generation)
    for cell in cells:
        cell["selection_reason"] = reason
        cell["companions_only"] = True

    package_record = {
        "package": record["package"],
        "area": area,
        "selection_reason": reason,
        "gates": [
            gate for gate in schema.GATES if any(cell["gate"] == gate for cell in cells)
        ],
        "targets": [],
        "tiers": [],
        "test_args": "",
        "check_args": check_arguments(record["package"], [], ""),
        "l2_backends": record["l2_backends"],
        "runner_tools": record["runner_tools"],
        "companion_suites": [ARCHIVE_GUARD_SUITE],
        "archive_includes": record["archive_includes"],
        "sidecars": record["sidecars"],
        "l1_include_slow": record["l1_include_slow"],
        "requires_toolchain": record["requires_toolchain"],
        "native": native,
        "input_paths": input_paths,
    }
    if target_kinds:
        for cell in cells:
            compile_guard_owner(package_record, cell, target_kinds)
    return package_record, cells


def archive_guard_lint_reason(
    guard_reason: str, owner: str, compiled_against: Sequence[str]
) -> str:
    """The selection reason of the guard owner's lint cell and record.

    `compiled_against` names the changed packages whose dependent seam the
    owner would otherwise have been compiled in; empty, the cell is guard-only.
    """
    if compiled_against:
        return (
            f"archive-path guard selected by {guard_reason}; this lint cell runs "
            f"the guard and Clippy over {owner}'s targets, which compiles "
            f"it against {', '.join(compiled_against)} as an unchanged direct "
            f"dependent, and no other {owner} work"
        )
    return (
        f"archive-path guard selected by {guard_reason}; this lint cell runs "
        f"the guard alone and no other {owner} work"
    )


def compile_guard_owner(
    record: dict[str, Any], cell: dict[str, Any], target_kinds: Sequence[str]
) -> None:
    """Turn the guard owner's guard-only lint `cell` into Clippy over `target_kinds`, in place.

    The cell then requires the owner's own lint as well as the guard, so it
    loses `companions_only`, and `record` names the kinds it compiles. No
    check cell is added: Clippy's `--all-targets` already compiles them.
    """
    kinds = list(target_kinds)
    cell["target_kinds"] = kinds
    cell.pop("companions_only", None)
    record["targets"] = kinds
    record["check_args"] = check_arguments(record["package"], kinds, "")


def worktree_reader(root: Path) -> Callable[[str], str | None]:
    """A test-input reader over the checkout at `root`.

    Every selection boundary plans from a checkout that IS the head tree (the
    hook materializes one when it is not), so the checkout is the source the
    plan describes.
    """

    def read(path: str) -> str | None:
        try:
            return (root / path).read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            return None

    return read


def declared_source_inputs(policy: dict[str, dict[str, Any]]) -> dict[str, frozenset[str]]:
    """Each declared `source-inputs` path -> the packages that declared it."""
    declared: dict[str, set[str]] = {}
    for name, record in policy.items():
        for path in record.get("source_inputs", ()):
            declared.setdefault(path, set()).add(name)
    return {path: frozenset(names) for path, names in declared.items()}


def test_input_references(
    paths: Sequence[str],
    root: Path,
    packages: dict[str, dict[str, Any]],
    reader: Callable[[str], str | None],
    include_slow: frozenset[str],
    source_inputs: dict[str, frozenset[str]] | None = None,
    *,
    documents: Sequence[str] | None = None,
) -> list[test_inputs.Reference]:
    """Every place compiled code names one of the changed `paths`.

    Source paths are left out unless a package declared the path in its
    `source-inputs`, and then only that package's references count. A source
    change already selects its owning package, and scanning every source path
    for every reader is broad: guard tests walk whole package directories, so a
    general rule would attach their tests to most source edits. The
    declaration names the cross-package couplings that are worth a narrowed
    cell — a contract suite that executes another package's script.

    A file under one of the internal prompt folders is never a test input: the
    folders are tools, possibly drafts, and CI never tests them
    (`INTERNAL_PROMPT_PREFIXES`).

    A Markdown document that transcludes a changed path (`::file`, directly or
    through other documents) is searched too, and a test reading it is
    reported against the changed path. Only test references carry over: a
    shipped embed holds the document's text, not the files it transcludes.
    """
    source_inputs = source_inputs or {}
    candidates = [
        path
        for path in normalized_paths(paths)
        if not path.startswith(INTERNAL_PROMPT_PREFIXES)
        and (not is_package_source_path(PurePosixPath(path)) or path in source_inputs)
    ]
    if not candidates:
        return []
    reached = test_inputs.transcluding_documents(
        candidates, markdown_documents(root, candidates) if documents is None else documents, reader
    )
    targets = test_inputs.targets_from_metadata(packages.values(), root.resolve().as_posix())
    references: list[test_inputs.Reference] = []
    for reference in test_inputs.scan(
        targets, reader, [*candidates, *sorted(reached)], include_slow
    ):
        named = reference.path
        if any(path == named or path.startswith(named + "/") for path in candidates):
            references.append(reference)
        if reference.product:
            continue
        transcluded = {
            path
            for document, paths in reached.items()
            if document == named or document.startswith(named + "/")
            for path in paths
        }
        references.extend(replace(reference, path=path) for path in sorted(transcluded))
    return [
        reference
        for reference in dict.fromkeys(references)
        if not is_package_source_path(PurePosixPath(reference.path))
        or reference.package in source_inputs.get(reference.path, ())
    ]


def markdown_documents(root: Path, paths: Sequence[str]) -> list[str]:
    """The Markdown files that could transclude one of `paths`.

    The search covers each path's top-level directory, where its transcluders
    live (`prompts/_os.md` is pulled in from `prompts/`); a path at the
    repository root has none. Build output and dependency trees are skipped.
    """
    skipped = {".git", "target", "node_modules"}
    documents: list[str] = []
    for top in sorted({path.split("/", 1)[0] for path in paths if "/" in path}):
        for directory, children, files in os.walk(root / top):
            children[:] = sorted(child for child in children if child not in skipped)
            relative = Path(directory).relative_to(root).as_posix()
            documents.extend(f"{relative}/{name}" for name in sorted(files) if name.endswith(".md"))
    return documents


def select_test_inputs(
    references: list[test_inputs.Reference],
    package_records: list[dict[str, Any]],
    cells: list[dict[str, Any]],
    packages: dict[str, dict[str, Any]],
    packages_by_name: dict[str, dict[str, Any]],
    policy: dict[str, dict[str, Any]],
    root: Path,
    environments: list[dict[str, Any]],
    graph: MemberGraph,
) -> set[str]:
    """Add one narrowed L1 cell per package whose tests read a changed file.

    A package whose L1 the plan already runs needs nothing: its whole suite
    covers the narrowed one. A package the plan carries for another reason
    alone (the archive-path guard's lint cell) gains the cell on its existing
    record. `package_records` and `cells` are extended in place.

    ## Returns

    The ids of the packages this selection brought into the plan, so their
    area can say why it was selected.
    """
    covered = {entry["package"] for entry in package_records if "L1" in entry["gates"]}
    units: dict[str, dict[str, set[str]]] = {}
    for reference in references:
        if reference.product or reference.unit is None or reference.package in covered:
            continue
        units.setdefault(reference.package, {}).setdefault(reference.unit, set()).add(
            reference.path
        )

    selected: set[str] = set()
    for name in sorted(units):
        record = policy[name]
        # `gates = false` is a governed "CI launches nothing for this package".
        if not record["gates"] or "L1" not in record["tiers"]:
            continue
        package_id = packages_by_name[name]["id"]
        area = package_area(manifest_directory(root, packages[package_id]))
        read = sorted({path for paths in units[name].values() for path in paths})
        reason = (
            f"test input {read[0]} changed"
            + (f" (and {len(read) - 1} more)" if len(read) > 1 else "")
            + f"; runs only the {len(units[name])} test unit(s) of {name} that read it"
        )
        owned = test_input_only_cells(
            record,
            area,
            declared_target_kinds(packages[package_id]),
            environments,
            reason,
            " | ".join(f"({unit})" for unit in sorted(units[name])),
        )
        if not owned:
            continue
        cells.extend(owned)
        selected.add(package_id)
        existing = next((entry for entry in package_records if entry["package"] == name), None)
        if existing is not None:
            existing["gates"] = [
                gate for gate in schema.GATES if gate in existing["gates"] or gate == "L1"
            ]
            existing["tiers"] = ["L1"]
            existing["test_args"] = feature_args(record, name)
            existing["selection_reason"] = f"{existing['selection_reason']}; {reason}"
            continue
        package_records.append(
            {
                "package": name,
                "area": area,
                "selection_reason": reason,
                "gates": ["L1"],
                "targets": declared_target_kinds(packages[package_id]),
                "tiers": ["L1"],
                "test_args": feature_args(record, name),
                "check_args": check_arguments(name, [], ""),
                "l2_backends": record["l2_backends"],
                "runner_tools": record["runner_tools"],
                "companion_suites": [],
                "archive_includes": record["archive_includes"],
                "sidecars": record["sidecars"],
                "l1_include_slow": record["l1_include_slow"],
                "requires_toolchain": record["requires_toolchain"],
                "native": native_closure(package_id, graph, packages, policy),
                "input_paths": closure_directories(package_id, root, graph, packages),
            }
        )
    return selected


def test_input_only_cells(
    record: dict[str, Any],
    area: str,
    target_kinds: list[str],
    environments: list[dict[str, Any]],
    reason: str,
    test_filter: str,
) -> list[dict[str, Any]]:
    """The one narrowed L1 cell a changed test input schedules, if its host is planned.

    Built through [`package_cells`] with the package's own policy reduced to
    its L1 tier and handed only [`TEST_INPUT_ENVIRONMENT`], so the cell's
    execution, target kinds, and profile are exactly an ordinary L1 cell's,
    except that `test_filter` intersects the tier's own expression, naming
    only the tests that read the changed file.

    The cell is returned unprojected. Evidence must be applied after the
    filter is set, because [`cell_evidence`] reads it: only an exact-tree
    receipt cell carrying the same filter satisfies the cell, and it may come
    from any host.
    """
    hosts = [entry for entry in environments if entry["name"] == TEST_INPUT_ENVIRONMENT]
    if not hosts:
        return []
    l1_only = {**record, "tiers": ["L1"], "companion_suites": []}
    owned = [
        cell
        for cell in package_cells(l1_only, area, target_kinds, hosts, {})
        if cell["gate"] == "L1"
    ]
    for cell in owned:
        cell["selection_reason"] = reason
        if cell["execution"] == "execute":
            cell["test_filter"] = test_filter
    return owned


def classify_preflight(
    cells: list[dict[str, Any]],
    gating: list[dict[str, Any]],
    full_scope: bool,
    environments: list[dict[str, Any]],
) -> tuple[str, list[str], str]:
    """Classify the change and derive its bootstrap-preflight OS matrix (D3).

    ## Returns

    A ``(change_class, preflight_os, reason)`` triple. ``change_class`` is one
    of ``"full"``, ``"package"``, or ``"documentation"``.
    """
    if full_scope:
        # Every runner the plan's environments land on — the table after the
        # event filtered it, so a scheduled run preflights no runner that
        # hosts nothing that night.
        return (
            "full",
            sorted({SCOPE_HOST_OS, *(environment["runner"] for environment in environments)}),
            "explicit full-scope request selects every scheduled runner OS",
        )

    if gating:
        # Preflight runs on RUNNER labels, so each environment is resolved to
        # the runner that hosts it — `wsl2-ubuntu` preflights on
        # `windows-latest`.
        runner_of = {environment["name"]: environment["runner"] for environment in environments}
        os_set = {SCOPE_HOST_OS}
        for cell in cells:
            if cell["execution"] != "execute":
                continue
            os_set.add(runner_of.get(cell["environment"], cell["environment"]))
            # The producer that compiles the cell's archive preflights too,
            # even when it bears no cell of its own (a nightly's Linux owner
            # for the WSL2 guest): the owner job runs on that runner.
            if cell["gate"] in schema.BUILD_GATES:
                try:
                    producer = producer_of(environments, cell["environment"])
                except RuntimeError:
                    continue
                os_set.add(runner_of.get(producer, producer))
        reason = (
            f"package-local change across {len(gating)} package(s); "
            "preflight covers the scope host plus the runner OS hosting each "
            "package's required environments and the producers compiling for them"
        )
        return "package", sorted(os_set), reason

    # R10: preflight establishes the prerequisites a package fan-out consumes.
    # With no gating package there is no fan-out, so there is nothing to
    # establish and the matrix is empty — `ci.yml`'s scalar guard reads this
    # exact `[]` and resolves the job to `skipped` right after `scope`.
    return (
        "documentation",
        [],
        "no build/test packages affected; there is no fan-out to bootstrap",
    )


# ---------------------------------------------------------------------------
# Transitional legacy projection
# ---------------------------------------------------------------------------


def row_sets(plan: dict[str, Any]) -> dict[str, dict[str, Any]]:
    """The area-local dispatch rows the hosted matrices expand.

    One row per executing cell, partitioned into the four disjoint sets each
    area dispatches: `wsl` takes every archive-only guest cell, `check` and
    `lint` take their gates, and `test` takes the native test tiers. Reused,
    accepted-gap, prohibited, and event-deferred work creates no row, because
    none of them is an execution.

    A row carries dispatch identity alone — `{package, gate, environment,
    runner}`, in that order (ruling R1) — and the job it expands into resolves
    the rest of its execution contract from this same plan by the
    `{package, environment, gate}` the row names. Every area the plan selects
    appears here, executing or not: an all-reused or gap-only area still owns a
    blocking audit, and an absent key would read as an absent area.

    Pure, and the plan is its only input: CI derives these from a carried scope
    receipt, where there is no checkout to consult.
    """
    runners = {
        entry["name"]: entry["runner"]
        for entry in plan["environments"]
        if isinstance(entry, dict)
    }
    areas = {
        entry["area"]: {
            **{name: [] for name in schema.ROW_SET_NAMES},
            **{f"has_{name}_rows": False for name in schema.ROW_SET_NAMES},
        }
        for entry in plan["areas"]
    }

    for cell in plan["cells"]:
        if cell["execution"] != "execute":
            continue
        document = areas.get(cell["area"])
        if document is None:
            # An area the plan does not list cannot be dispatched to: its
            # caller identity is the area record. Skipping it here would hide
            # that; `validate_resolved_plan` refuses the document instead.
            continue
        if cell["environment"] == "wsl2-ubuntu":
            name = "wsl"
        elif cell["gate"] in ("check", "lint"):
            name = cell["gate"]
        else:
            name = "test"
        document[name].append(
            {
                "package": cell["package"],
                "gate": cell["gate"],
                "environment": cell["environment"],
                "runner": runners.get(cell["environment"], cell["environment"]),
            }
        )

    for document in areas.values():
        for name in schema.ROW_SET_NAMES:
            document[name].sort(
                key=lambda row: (row["package"], row["gate"], row["environment"])
            )
            document[f"has_{name}_rows"] = bool(document[name])
    return areas


def enforce_output_budgets(rows: dict[str, dict[str, Any]]) -> None:
    """Refuse a plan whose dispatch rows cannot be carried (ruling R7).

    The planner is the only place this is checked, and it refuses whole: a
    truncated matrix is exactly the silently-dropped-cell defect this feature
    exists to remove, and a downstream re-derivation would be a second budget
    to keep aligned.

    ## Errors

    Raises ``RuntimeError`` naming the ceiling that was exceeded — GitHub's
    per-matrix job limit, [`AREA_ROW_SET_BUDGET`] with the area that exceeded
    it, or [`TOTAL_ROW_SET_BUDGET`].
    """
    for area in sorted(rows):
        document = rows[area]
        for name in schema.ROW_SET_NAMES:
            count = len(document.get(name, ()))
            if count > MATRIX_LIMIT:
                raise RuntimeError(
                    f"area {area!r} dispatches {count} {name} rows, over GitHub's "
                    f"{MATRIX_LIMIT}-job matrix ceiling; the area must be split "
                    "before it can be scheduled"
                )
        size = len(schema.canonical(document))
        if size > AREA_ROW_SET_BUDGET:
            raise RuntimeError(
                f"area {area!r} serializes {size} bytes of dispatch rows, over the "
                f"{AREA_ROW_SET_BUDGET}-byte per-area output budget; the rows are "
                "refused whole rather than truncated"
            )
    total = len(schema.canonical(rows))
    if total > TOTAL_ROW_SET_BUDGET:
        raise RuntimeError(
            f"the plan serializes {total} bytes of dispatch rows across "
            f"{len(rows)} areas, over the {TOTAL_ROW_SET_BUDGET}-byte scope output "
            "budget; the rows are refused whole rather than truncated"
        )


def legacy_scope_document(plan: dict[str, Any]) -> dict[str, Any]:
    """The `scope.json` projection of the resolved plan.

    It carries the scalars and per-area outputs `ci.yml`'s `scope` job
    publishes, and the policy and build-owner projections `ci-rollup` and
    `ci.yml`'s owner job read. It carries no per-package environment list:
    producers resolve their contract from the plan by cell key, and
    `just/ci-local.just` reads the plan's package records and cells.

    It is a projection, never a second calculation: the plan is its only
    input, so CI can project a carried receipt without touching the checkout.

    `scheduled_areas` are the areas owning at least one gating package, each
    one `_area-ci.yml` call. An area whose cells are all reused or accepted
    gaps is still scheduled: it keeps its blocking audit and result slice. A
    package carried for reporting only dispatches nothing and is projected
    nowhere here.
    """
    dispatched = [entry for entry in plan["packages"] if not entry.get("reporting_only")]
    scheduled = sorted({entry["area"] for entry in dispatched if entry["gates"]})
    owners = build_owner_matrix(plan)
    slices = build_slices(owners)

    return {
        "packages": [entry["package"] for entry in dispatched],
        "areas": plan["areas"],
        "scheduled_areas": scheduled,
        # Derived here rather than read from `plan["rows"]`: one function
        # computes the rows, so the document a workflow expands and the
        # document `ci-plan` renders cannot disagree about what will run.
        "area_rows": row_sets(plan),
        "area_slugs": {area: area_slug(area) for area in scheduled},
        "source_packages": plan["source_packages"],
        "reverse_dependencies": plan["reverse_dependencies"],
        "full_scope": plan["full_scope"],
        "full_scope_gates": plan["full_scope_gates"],
        "change_class": plan["change_class"],
        "preflight_os": plan["preflight_os"],
        "preflight_reason": plan["preflight_reason"],
        "policy": [
            policy_record(entry, {"test"} if entry["tiers"] else set())
            for entry in dispatched
        ],
        "build_owners": owners,
        "build_slices": slices,
        "build_artifacts": [entry["artifact"] for entry in slices],
        "build_runners": {entry["artifact"]: entry["runner"] for entry in slices},
        "job_estimate": plan["job_estimate"],
        "flags": plan["flags"],
    }


def expand_arguments_file(argv: Sequence[str]) -> list[str]:
    """`argv` with `--arguments-file FILE` replaced by FILE's NUL-delimited tokens.

    The tokens are appended after every other argument, because they are the
    `--deleted … --renamed-from … -- <path>…` tail `diff_scope.py` writes. A
    file, not argv, because a large diff outgrows what `xargs` passes in one
    invocation: BSD `xargs` stops at 5,000 arguments and silently runs the
    planner again on the rest, which then sees changed paths without their
    `--deleted` declarations (the PR 92/93 merge, 5,439 arguments).
    """
    arguments = list(argv)
    if "--arguments-file" not in arguments:
        return arguments
    index = arguments.index("--arguments-file")
    if index + 1 >= len(arguments):
        raise SystemExit("affected_scope: --arguments-file needs a path")
    source = Path(arguments[index + 1])
    tokens = source.read_bytes().split(b"\0")
    if tokens and tokens[-1] == b"":
        tokens.pop()
    return arguments[:index] + arguments[index + 2 :] + [os.fsdecode(token) for token in tokens]


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--all", action="store_true", help="select the full workspace")
    parser.add_argument(
        "--apply-to",
        metavar="FILE",
        help=(
            "apply the accepted cells and rejections to this already-resolved "
            "plan instead of selecting scope; reads no manifest, policy, or "
            "environment table, and excludes --all, --constraints, and files"
        ),
    )
    parser.add_argument("--failure-decision", metavar="FILE", help="apply verified post-merge failures from this exact plan's decision")
    parser.add_argument(
        "--blocking-evidence",
        metavar="FILE",
        help=(
            "with --apply-to: the verifier's sorted blocking dispositions; a "
            "failure omits its cell as a known failure, a conflict rides on the "
            "executing cell. Excludes --failure-decision"
        ),
    )
    parser.add_argument(
        "--accepted-cells",
        metavar="FILE",
        help=(
            "JSON list of verified {package, environment, gate} cells to reuse "
            "instead of executing; `-` reads stdin"
        ),
    )
    parser.add_argument(
        "--accepted-environment",
        action="append",
        choices=ENVIRONMENTS,
        default=[],
        metavar="NAME",
        help=(
            "accept every cell of this environment on a whole-environment "
            "receipt; repeatable"
        ),
    )
    parser.add_argument(
        "--resolved-plan",
        action="store_true",
        help=(
            "emit the canonical resolved plan instead of the legacy scope "
            "document the workflow still reads"
        ),
    )
    parser.add_argument(
        "--plan-generation",
        type=int,
        choices=schema.READABLE_PLAN_SCHEMA_VERSIONS,
        metavar="VERSION",
        help=(
            f"resolved plan generation to write: {schema.RESOLVED_PLAN_SCHEMA_VERSION} "
            f"(the default) or {schema.REPORTING_PLAN_SCHEMA_VERSION}, which adds the "
            "reporting requirements and fresh-output guards; with --apply-to, the "
            "generation the carried plan must be, refused as a scope-schema miss otherwise"
        ),
    )
    parser.add_argument(
        "--plan-out",
        metavar="FILE",
        help=(
            "also write the canonical resolved plan here; one calculation "
            "serves both the workflow's legacy document and the plan surface"
        ),
    )
    parser.add_argument(
        "--constraints",
        metavar="DIR",
        help=(
            "persisted execution-constraint store; environments it forbids are "
            "resolved to prohibited cells instead of scheduled ones"
        ),
    )
    parser.add_argument(
        "--evidence-rejections",
        metavar="FILE",
        help="JSON list of coded reasons published evidence was refused",
    )
    parser.add_argument(
        "--anchors",
        metavar="FILE",
        help=(
            "a nightly's per-environment comparison anchors "
            "(`reuse_validation.py nightly-anchors`); each environment is "
            "planned from the diff since its own anchor, or in full, and the "
            "selections are unioned once per cell. Excludes --all and a file list"
        ),
    )
    parser.add_argument(
        "--full-recovery-anchors",
        metavar="REASON",
        help=(
            "plan as --anchors would from a document holding one full-scope "
            "fallback per environment --event schedules, each carrying REASON "
            f"(one of {', '.join(FULL_RECOVERY_REASONS)}); for an anchor read "
            "that failed or an unavailable evidence authority. Requires --event; "
            "excludes --anchors and everything --anchors excludes"
        ),
    )
    parser.add_argument(
        "--artifact-repo",
        metavar="OWNER/NAME",
        help=(
            "with --anchors or --full-recovery-anchors: the repository whose "
            "workflow artifacts back hosted "
            "observations, so a passing retry can supersede a failure on an "
            "inherited cell (as `local_evidence.py verify --artifact-repo`). Read "
            "only while the evidence authority is `notes`"
        ),
    )
    parser.add_argument("--repo", type=Path, default=ROOT, help="candidate checkout to plan")
    parser.add_argument("--release-comparison", help="trusted release comparison document")
    parser.add_argument("--release-guard", help="trusted release-guard executable")
    parser.add_argument("--base", default=NULL_OID, help="base revision under test")
    parser.add_argument("--head", default=NULL_OID, help="head revision under test")
    parser.add_argument(
        "--event",
        choices=EVENT_NAMES,
        help=(
            "the GitHub event this plan is for; an environment the event does "
            "not schedule is deferred, not planned. Omitted: every environment"
        ),
    )
    parser.add_argument(
        "--all-environments",
        action="store_true",
        help="plan every environment regardless of --event (the ci:all-os label)",
    )
    parser.add_argument(
        "--proven-event",
        choices=EVENT_NAMES,
        metavar="EVENT",
        help=(
            "an event whose run already validated this tree; its environments "
            "are listed as proven and planned nowhere"
        ),
    )
    parser.add_argument(
        "--environment",
        action="append",
        default=[],
        metavar="NAME",
        help=(
            "plan exactly this environment of the table, whatever its events; "
            "repeatable (`just ci-seed`). A producer a selected guest needs "
            "joins cell-less. Requires --all and --resolved-plan and excludes "
            "every event, anchor, release, and receipt input"
        ),
    )
    parser.add_argument(
        "--deleted",
        action="append",
        default=[],
        metavar="PATH",
        help=(
            "a path the diff reports as removed; repeatable. A name-only diff "
            "cannot tell a deletion from a missing file, so the distinction is "
            "declared rather than guessed"
        ),
    )
    parser.add_argument(
        "--renamed-from",
        action="append",
        default=[],
        metavar="PATH",
        help=(
            "the old name of a renamed path; repeatable. Read only to find the "
            "tests that still name it"
        ),
    )
    parser.add_argument(
        "--arguments-file",
        metavar="FILE",
        help=(
            "read the diff's argument tail (`diff_scope.py`'s NUL-delimited "
            "output) from FILE instead of argv"
        ),
    )
    parser.add_argument(
        "--release-packages-file",
        metavar="FILE",
        help=(
            "resolve a release-readiness plan for the release candidates this "
            "JSON document names, on every environment; prints the resolved "
            "plan and takes only --base, --head, and --plan-out besides"
        ),
    )
    parser.add_argument("files", nargs="*", help="changed repository-relative paths")
    args = parser.parse_args(expand_arguments_file(sys.argv[1:]))
    if args.environment:
        repeated = sorted({name for name in args.environment if args.environment.count(name) > 1})
        if repeated:
            parser.error(f"--environment repeats {', '.join(repeated)}")
        excluded = [
            flag for flag, present in (
                ("--event", args.event), ("--all-environments", args.all_environments),
                ("--proven-event", args.proven_event), ("--anchors", args.anchors),
                ("--full-recovery-anchors", args.full_recovery_anchors),
                ("--artifact-repo", args.artifact_repo),
                ("--release-packages-file", args.release_packages_file),
                ("--release-comparison", args.release_comparison),
                ("--apply-to", args.apply_to), ("--accepted-cells", args.accepted_cells),
                ("--accepted-environment", args.accepted_environment),
                ("--evidence-rejections", args.evidence_rejections),
                ("--deleted", args.deleted), ("--renamed-from", args.renamed_from),
                ("a file list", args.files),
            ) if present
        ]
        if excluded:
            parser.error(f"--environment cannot be combined with {', '.join(excluded)}")
        if not (args.all and args.resolved_plan):
            parser.error("--environment selects the full workspace: it requires --all and --resolved-plan")
    if bool(args.release_comparison) != bool(args.release_guard):
        parser.error("--release-comparison and --release-guard require one another")
    if args.release_comparison and (args.apply_to or args.release_packages_file):
        parser.error("--release-comparison applies only to a fresh event plan")
    if args.failure_decision and not args.apply_to:
        parser.error("--failure-decision requires --apply-to")
    if args.blocking_evidence and not args.apply_to:
        parser.error("--blocking-evidence requires --apply-to")
    if args.blocking_evidence and args.failure_decision:
        parser.error("--blocking-evidence and --failure-decision are alternative failure inputs")
    if args.release_packages_file and (
        args.apply_to or args.all or args.files or args.deleted or args.renamed_from
        or args.event or args.all_environments or args.proven_event or args.anchors
        or args.full_recovery_anchors or args.artifact_repo or args.constraints or args.accepted_cells
        or args.accepted_environment or args.evidence_rejections
    ):
        parser.error(
            "--release-packages-file selects its packages by name on every "
            "environment: it combines only with --base, --head, --plan-out, and "
            "--resolved-plan"
        )
    if args.anchors and (
        args.apply_to or args.all or args.files or args.deleted or args.renamed_from
        or args.all_environments or args.proven_event
    ):
        parser.error(
            "--anchors derives every diff itself: it cannot be combined with "
            "--apply-to, --all, --all-environments, --proven-event, --deleted, "
            "--renamed-from, or a file list"
        )
    if args.full_recovery_anchors is not None:
        if args.anchors:
            parser.error("--full-recovery-anchors replaces the anchor document: it excludes --anchors")
        if args.full_recovery_anchors not in FULL_RECOVERY_REASONS:
            parser.error(
                f"--full-recovery-anchors {args.full_recovery_anchors!r} is not a full-scope "
                f"fallback reason; expected one of {', '.join(FULL_RECOVERY_REASONS)}"
            )
        if not args.event:
            parser.error("--full-recovery-anchors plans the environments an event schedules: it requires --event")
        if (
            args.apply_to or args.all or args.files or args.deleted or args.renamed_from
            or args.all_environments or args.proven_event
        ):
            parser.error(
                "--full-recovery-anchors derives every diff itself: it cannot be combined "
                "with --apply-to, --all, --all-environments, --proven-event, --deleted, "
                "--renamed-from, or a file list"
            )
    if args.artifact_repo and not (args.anchors or args.full_recovery_anchors is not None):
        parser.error(
            "--artifact-repo probes inherited coverage and needs --anchors or --full-recovery-anchors"
        )
    if args.apply_to and (
        args.all or args.files or args.constraints or args.deleted or args.renamed_from
        or args.event or args.all_environments or args.proven_event
    ):
        parser.error(
            "--apply-to applies evidence to a carried plan and performs no "
            "selection: it cannot be combined with --all, --constraints, --event, "
            "--all-environments, --proven-event, --deleted, --renamed-from, or a "
            "file list"
        )
    return args


RELEASE_PACKAGES_KIND = "release_packages"
RELEASE_PACKAGES_SCHEMA_VERSION = 1
RELEASE_PACKAGES_FIELDS = ("kind", "schema_version", "packages")


def read_release_packages(source: str) -> list[str]:
    """The release candidates `--release-packages-file` names, validated.

    The document is exactly
    `{"kind": "release_packages", "schema_version": 1, "packages": [...]}`:
    distinct, non-empty package names, in any order. An empty list is valid
    and plans nothing. Read before any metadata or policy is loaded, so a bad
    list costs no planner work; whether each name is a workspace member is
    checked by `calculate_scope`, which holds the workspace.

    ## Errors

    Raises ``RuntimeError`` naming the file and the offending location for
    unreadable or non-UTF-8 bytes, a byte-order mark, invalid JSON (duplicate
    keys, `NaN`, trailing content), and any other shape.
    """
    where = f"release packages file {source}"
    try:
        text = Path(source).read_bytes().decode("utf-8")
    except (OSError, UnicodeDecodeError) as error:
        raise RuntimeError(f"{where}: unreadable: {error}") from None
    if text.startswith("\ufeff"):
        raise RuntimeError(f"{where}: starts with a byte-order mark")
    try:
        document = schema.loads_strict(text)
    except ValueError as error:
        raise RuntimeError(f"{where}: invalid JSON: {error}") from None
    if not isinstance(document, dict):
        raise RuntimeError(f"{where}: must be an object, found {type(document).__name__}")
    missing = [name for name in RELEASE_PACKAGES_FIELDS if name not in document]
    unknown = sorted(set(document) - set(RELEASE_PACKAGES_FIELDS))
    if missing or unknown:
        raise RuntimeError(f"{where}: missing fields {missing}, unknown fields {unknown}")
    if document["kind"] != RELEASE_PACKAGES_KIND:
        raise RuntimeError(f"{where}: kind is {document['kind']!r}, expected {RELEASE_PACKAGES_KIND!r}")
    if not schema.is_version(document["schema_version"], RELEASE_PACKAGES_SCHEMA_VERSION):
        raise RuntimeError(
            f"{where}: schema_version is {document['schema_version']!r}, expected "
            f"{RELEASE_PACKAGES_SCHEMA_VERSION}"
        )
    names = document["packages"]
    if not isinstance(names, list):
        raise RuntimeError(f"{where}: packages must be a list, found {type(names).__name__}")
    seen: set[str] = set()
    for index, name in enumerate(names):
        if not isinstance(name, str) or not name:
            raise RuntimeError(f"{where}: packages[{index}] must be a non-empty string, found {name!r}")
        if name in seen:
            raise RuntimeError(f"{where}: packages[{index}] repeats {name!r}")
        seen.add(name)
    return list(names)


def release_eligible_packages(root: Path) -> frozenset[str]:
    """The packages `release-plz.toml` enables, through publication's own loader."""
    import release_path  # noqa: PLC0415  (only release mode reads the release config)

    config = root / "release-plz.toml"
    return release_path.load_release_config(
        config.read_text(encoding="utf-8"), source=config.name
    ).enabled


def read_accepted_cells(source: str | None) -> list[dict[str, Any]]:
    """The verified per-cell result set, or an empty one.

    ## Errors

    Raises ``RuntimeError`` when the document is not a list of cells naming a
    package, an environment, and a gate. Silently ignoring a malformed
    evidence file would schedule nothing and call the gap verified.
    """
    if not source:
        return []
    text = sys.stdin.read() if source == "-" else Path(source).read_text(encoding="utf-8")
    document = schema.loads_strict(text)
    if not isinstance(document, list):
        raise RuntimeError(f"accepted cells must be a JSON list, got {type(document).__name__}")
    for entry in document:
        missing = {"package", "environment", "gate"} - set(entry or {})
        if missing:
            raise RuntimeError(f"accepted cell {entry!r} is missing {sorted(missing)}")
    return document


def read_known_failures(source: str | None, plan_text: str, plan: dict[str, Any]) -> list[dict[str, Any]]:
    if source is None:
        return []
    document = schema.loads_strict(Path(source).read_text(encoding="utf-8"))
    if (
        not isinstance(document, dict) or document.get("kind") != "decision"
        or not schema.is_version(document.get("schema_version"), 1)
        or document.get("scope") != "main" or not isinstance(plan, dict) or document.get("head") != plan.get("head")
        or document.get("plan_sha256") != schema.identity(plan_text)
        or plan.get("event") not in ("push", "workflow_dispatch")
    ):
        raise RuntimeError(f"{source}: known failures require a decision for this exact main plan")
    failures = document.get("known_failures")
    if not isinstance(failures, list):
        raise RuntimeError(f"{source}: /known_failures must be a list")
    seen = set()
    for index, failure in enumerate(failures):
        problems = schema.known_failure_problems(f"{source} /known_failures/{index}", failure)
        if problems:
            raise RuntimeError(problems[0])
        key = (failure["package"], failure["environment"], failure["gate"])
        if key in seen:
            raise RuntimeError(f"{source}: /known_failures/{index} repeats {key}")
        seen.add(key)
    return failures


def read_blocking_evidence(
    source: str | None, plan: Any, accepted_cells: list[dict[str, Any]] | None
) -> list[dict[str, Any]] | None:
    """The verifier's blocking dispositions for `plan`, or `None` without a file.

    The file is the array the evidence client's decision publishes as its
    top-level `blocking_evidence`: entries of `{package, environment, gate,
    kind, reason, references}`, sorted and unique on the cell key. Every entry
    must name a cell of `plan`, and none may also be an accepted pass: a cell
    cannot be both satisfied and blocked by the same verification.

    ## Errors

    Raises ``RuntimeError`` naming `source` and the entry's location for the
    first problem; nothing is applied from a file with any.
    """
    if source is None:
        return None
    problems = schema.validate_resolved_plan(plan)
    if problems:
        raise RuntimeError(f"the plan to apply evidence to is invalid: {problems[0]}")
    document = schema.loads_strict(Path(source).read_text(encoding="utf-8"))
    if not isinstance(document, list):
        raise RuntimeError(f"{source}: blocking evidence must be a JSON list, got {type(document).__name__}")
    keys = ("package", "environment", "gate")
    planned = {tuple(cell[key] for key in keys) for cell in plan["cells"]}
    accepted = {
        tuple(entry.get(key) for key in keys)
        for entry in (accepted_cells or [])
        if entry.get("outcome") == "pass"
    }
    previous: tuple[str, ...] | None = None
    for index, entry in enumerate(document):
        where = f"{source} /{index}"
        problems = schema.blocking_evidence_problems(where, entry, keys)
        if problems:
            raise RuntimeError(problems[0])
        key = tuple(entry[name] for name in keys)
        if previous is not None and key <= previous:
            raise RuntimeError(
                f"{where} {'repeats' if key == previous else 'is out of order after'} "
                f"{'/'.join(previous)}; entries are sorted and unique by package, environment, gate"
            )
        previous = key
        if key not in planned:
            raise RuntimeError(f"{where} names {'/'.join(key)}, which is not a cell of the plan")
        if key in accepted:
            raise RuntimeError(f"{where} blocks {'/'.join(key)}, which the accepted cells also pass")
    return document


def read_prohibitions(directory: str | None) -> dict[str, dict[str, Any]]:
    """The recorded constraints, keyed by the environment each forbids.

    The store is only ever the explicit `--constraints` directory: its default
    location is resolved by `constraints.py` at the trigger boundary (the hook,
    `just ci-local`), never here, so CI, which passes no store, cannot read one.
    """
    if not directory:
        return {}
    import constraints  # local import: the planner runs where the store may not exist

    active, _expired, malformed = constraints.load(directory)
    return {
        entry.environment: {
            "owner": entry.document.get("owner", ""),
            "reason": entry.document.get("reason", ""),
            "expiry": entry.document.get("expiry", ""),
            "source": entry.path.name,
        }
        for entry in active + malformed
        if entry.environment
    }


def read_evidence_rejections(source: str | None) -> list[str]:
    if not source:
        return []
    document = schema.loads_strict(Path(source).read_text(encoding="utf-8"))
    if not isinstance(document, list) or not all(isinstance(x, str) for x in document):
        raise RuntimeError("evidence rejections must be a JSON list of strings")
    return document


#: The forge comparison's reasons for each of its outcomes, as
#: `evidence-client release comparison` writes them. Its failures are the
#: plan's `unavailable` reasons.
COMPARISON_REASONS: dict[str, tuple[str, ...]] = {
    "ordinary": ("ordinary-change",),
    "verified": ("verified",),
    "unavailable": schema.RELEASE_COMPARISON_REASONS["unavailable"],
}


def read_release_comparison(path: str, head: str) -> dict[str, Any]:
    """The forge comparison document at `path`, for the planned `head`.

    A `verified` comparison carries every field and a non-empty sorted
    package set; an `ordinary` one carries none beyond its outcome; an
    `unavailable` one may name its pull request.

    ## Errors

    Raises ``RuntimeError`` or ``release_path.ReleasePathError`` for a shape
    the comparison client never writes, before any guard runs.
    """
    import release_path

    where = "release comparison"
    document = schema.loads_strict(Path(path).read_text(encoding="utf-8"))
    optional = ("pr", "base", "base_tree", "head_tree", "packages")
    release_path._exact(document, where, ("schema_version", "head", "outcome", "reason"), optional)
    if release_path.req_int(document, "schema_version") != 1:
        raise RuntimeError(f"{where}.schema_version must be 1")
    if release_path.req_sha(document, "head") != head:
        raise RuntimeError(f"{where}.head is not the planned head")
    outcome = release_path._one_of(document["outcome"], f"{where}.outcome", tuple(COMPARISON_REASONS))
    release_path._one_of(document["reason"], f"{where}.reason", COMPARISON_REASONS[outcome])
    carried = [key for key in optional if key in document]
    if outcome == "ordinary" and carried:
        raise RuntimeError(f"{where} is ordinary and carries {', '.join(carried)}")
    if outcome == "unavailable" and carried not in ([], ["pr"]):
        raise RuntimeError(f"{where} is unavailable and carries more than its pull request")
    if outcome == "verified" and carried != list(optional):
        raise RuntimeError(f"{where} is verified and lacks {', '.join(sorted(set(optional) - set(carried)))}")
    if "pr" in document:
        release_path._positive(document, where, "pr")
    if outcome == "verified":
        for key in ("base", "base_tree", "head_tree"):
            release_path.req_sha(document, key)
        names = list(release_path._strings(document["packages"], f"{where}.packages"))
        if not names or names != sorted(set(names)):
            raise RuntimeError(f"{where}.packages must be a non-empty, sorted set of names")
    return document


@contextlib.contextmanager
def committed_reader(root: Path, commit: str, tracked: frozenset[str]):
    """A test-input reader over `commit`'s tree, through one `git cat-file --batch`.

    A path outside `tracked`, or a blob that is not UTF-8, reads as absent,
    exactly as `worktree_reader` treats a missing or undecodable file.
    """
    process = subprocess.Popen(
        ["git", "cat-file", "--batch"], cwd=root, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
    )
    assert process.stdin is not None and process.stdout is not None

    def read(path: str) -> str | None:
        if path not in tracked or "\n" in path:
            return None
        process.stdin.write(f"{commit}:".encode() + os.fsencode(path) + b"\n")
        process.stdin.flush()
        header = process.stdout.readline().split()
        if len(header) != 3:
            raise RuntimeError(f"git cat-file cannot read tracked {path!r} at {commit[:9]}")
        data = process.stdout.read(int(header[2]))
        process.stdout.read(1)
        if header[1] != b"blob":
            return None
        try:
            return data.decode("utf-8")
        except UnicodeDecodeError:
            return None

    try:
        yield read
    finally:
        process.stdin.close()
        process.stdout.close()
        process.wait(timeout=120)


def changelog_input(
    root: Path,
    head: str,
    changelogs: Sequence[str],
    packages: dict[str, dict[str, Any]],
    policy: dict[str, dict[str, Any]],
) -> str | None:
    """The first of `changelogs` that compiled code at `head` embeds or a test reads.

    The same search ordinary selection runs (`test_input_references`, with
    `select_group`'s package and policy arguments), over the committed
    candidate tree rather than the checkout, Markdown transclusion included.
    """
    listing = subprocess.run(
        ["git", "ls-tree", "-rz", "--name-only", head], cwd=root, check=True,
        capture_output=True, timeout=120,
    ).stdout
    tracked = frozenset(os.fsdecode(path) for path in listing.split(b"\0") if path)
    tops = {path.split("/", 1)[0] for path in changelogs if "/" in path}
    documents = sorted(path for path in tracked if path.endswith(".md") and path.split("/", 1)[0] in tops)
    with committed_reader(root, head, tracked) as read:
        references = test_input_references(
            changelogs, root, packages, read,
            frozenset(name for name, record in policy.items() if record.get("l1_include_slow")),
            declared_source_inputs(policy), documents=documents,
        )
    return references[0].path if references else None


def release_comparison(
    args: argparse.Namespace,
    root: Path,
    packages: dict[str, dict[str, Any]],
    policy: dict[str, dict[str, Any]],
) -> dict[str, Any] | None:
    """The plan's `release_comparison`, or `None` for an ordinary change.

    A verified forge comparison runs the trusted guard once over its base and
    the planned head. Anything that cannot be verified — a malformed
    comparison, a guard error, a verdict that binds other objects — is
    `unavailable` with no verdict, so the selection stays ordinary. A
    conforming verdict whose package set differs from the comparison's, or
    whose changelog compiled code reads, is rejected and keeps its verdict.
    """
    if args.release_comparison is None:
        return None
    import release_path

    result: dict[str, Any] = {
        "head": args.head, "outcome": "unavailable", "reason": "comparison-unavailable",
        "applied_environments": [],
    }
    failures = (ValueError, RuntimeError, OSError, release_path.ReleasePathError, subprocess.SubprocessError)
    try:
        document = read_release_comparison(args.release_comparison, args.head)
    except failures as error:
        print(f"release comparison: {error}", file=sys.stderr)
        return result
    if document["outcome"] == "ordinary":
        return None
    if "pr" in document:
        result["pr"] = document["pr"]
    if document["outcome"] == "unavailable":
        return {**result, "reason": document["reason"]}
    try:
        if args.event not in ("pull_request", "push", "workflow_dispatch"):
            raise RuntimeError(f"a release comparison does not apply to event {args.event!r}")
        if args.event == "pull_request" and document["base"] != args.base:
            raise RuntimeError("the comparison's base is not the pull request's base")
        result["base"] = document["base"]
        # `_guard` binds the verdict's commits and trees to Git and its exit
        # status to its outcome; the forge comparison must name the same trees.
        verdict = release_path._guard(release_path.Runner(), root, args.release_guard, document["base"], args.head)
        problems = schema.release_verdict_problems("release-guard", verdict)
        if problems:
            raise RuntimeError("; ".join(problems))
        if (verdict["base_tree"], verdict["head_tree"]) != (document["base_tree"], document["head_tree"]):
            raise RuntimeError("the guard and the forge comparison cite different trees")
        result["verdict"] = verdict
        if verdict["outcome"] == "rejected":
            return {**result, "outcome": "rejected", "reason": "guard-rejected"}
        if [entry["name"] for entry in verdict["packages"]] != document["packages"]:
            return {**result, "outcome": "rejected", "reason": "package-selection"}
        path = changelog_input(root, args.head, [entry["changelog"] for entry in verdict["packages"]],
                               packages, policy)
    except failures as error:
        print(f"release comparison: {error}", file=sys.stderr)
        result.pop("verdict", None)
        return result
    if path is not None:
        return {**result, "outcome": "rejected", "reason": "changelog-input", "path": path}
    return {**result, "outcome": "conforming", "reason": "verified"}


def release_diff(
    args: argparse.Namespace, root: Path, comparison: dict[str, Any] | None,
    groups: list[dict[str, Any]] | None,
) -> list[str] | None:
    """Narrow a conforming release's selection to the work before its tested base H.

    A pull request at exactly H..head owes nothing; a push's direct range, or
    an incremental anchor group, whose start is H or an ancestor of H owes
    the diff from that start to H. Recomputing that diff keeps an earlier edit
    to a manifest or lockfile the release also touched, which subtracting the
    release's paths would lose. Full groups, incomparable anchors, an explicit
    full run, and every other event keep their ordinary selection. The diff is
    replaced in `args` (one range) or in each narrowed group, which keeps its
    untrimmed `inventory`.

    ## Returns

    The environments whose selection was narrowed, or `None` for every
    planned environment when the plan's one range was.
    """
    if comparison is None or comparison["outcome"] != "conforming" or args.all:
        return []
    tested = comparison["base"]
    if groups is None:
        if args.event == "pull_request":
            debt: tuple[list[str], list[str], list[str]] = ([], [], [])
        elif args.event == "push" and args.base != NULL_OID and git_is_ancestor(args.base, tested, root):
            debt = git_changes(args.base, tested, root)
        else:
            return []
        args.files, args.deleted, args.renamed_from = debt
        return None
    if args.event not in ("push", "workflow_dispatch"):
        return []
    applied = []
    for group in groups:
        if group["full"]:
            continue
        anchor = next(iter(group["anchors"].values()))["anchor"]
        if not git_is_ancestor(anchor, tested, root):
            continue
        group["inventory"] = (group["files"], group["deleted"])
        files, deleted, renamed = git_changes(anchor, tested, root)
        group.update(files=files, deleted=deleted, renamed_from=renamed)
        applied.extend(group["environments"])
    return sorted(applied)


def git_is_ancestor(base: str, head: str, root: Path) -> bool:
    check = subprocess.run(["git", "merge-base", "--is-ancestor", base, head], cwd=root,
                           capture_output=True, timeout=120)
    return check.returncode == 0


def main() -> None:
    args = parse_args()
    root = args.repo.resolve()
    release_packages = (
        read_release_packages(args.release_packages_file)
        if args.release_packages_file
        else None
    )
    accepted_cells = read_accepted_cells(args.accepted_cells)
    evidence_rejections = read_evidence_rejections(args.evidence_rejections)
    if args.apply_to:
        # The carried plan is the selection. Nothing from the checkout is
        # consulted here, so a receipt CI accepted cannot be second-guessed.
        plan_text = Path(args.apply_to).read_bytes().decode("utf-8")
        carried = schema.loads_strict(plan_text)
        plan = apply_accepted_cells(
            carried,
            accepted_cells,
            evidence_rejections,
            accepted_environments=args.accepted_environment,
            known_failures=read_known_failures(args.failure_decision, plan_text, carried),
            blocking_evidence=read_blocking_evidence(args.blocking_evidence, carried, accepted_cells),
            plan_generation=args.plan_generation,
        )
    else:
        environments = load_environments(root / ".github" / "ci" / "environments.json")
        runner_labels = {environment["runner"] for environment in environments}
        metadata = load_metadata(root)
        validate_no_shadow_workspaces(metadata, root)
        policy = package_ci_policy(workspace_packages(metadata), runner_labels, root)
        groups = None
        probe = None
        if args.anchors or args.full_recovery_anchors is not None:
            groups = coverage_anchor_groups(
                schema.loads_strict(Path(args.anchors).read_text(encoding="utf-8"))
                if args.anchors
                else full_recovery_anchor_input(environments, args.event, args.full_recovery_anchors),
                args.head,
                root,
            )
            # The probe serves the notes reader only; under `r2` the client
            # owns report availability, and nothing is probed when paused.
            if args.artifact_repo and evidence_authority(root) == "notes":
                import hosted_observations  # noqa: PLC0415  (only the nightly reaches the network)

                probe = hosted_observations.gh_probe(args.artifact_repo)
        if args.release_comparison and groups is None and args.base != NULL_OID:
            args.files, args.deleted, args.renamed_from = git_changes(args.base, args.head, root)
        comparison = release_comparison(args, root, workspace_packages(metadata), policy)
        untrimmed = (list(args.files), list(args.deleted))
        applied = release_diff(args, root, comparison, groups)
        plan = calculate_scope(
            args.files,
            root,
            metadata,
            environments,
            policy,
            args.all,
            differ=lambda ref, path: diff_against(ref, path, root=root),
            reader=lambda ref, path: read_at_ref(ref, path, root=root),
            accepted_cells=accepted_cells,
            accepted_environments=args.accepted_environment,
            prohibitions=read_prohibitions(args.constraints),
            evidence_rejections=evidence_rejections,
            base=args.base,
            head=args.head,
            event=args.event,
            all_environments=args.all_environments,
            proven_event=args.proven_event,
            selected_environments=args.environment or None,
            deleted=args.deleted,
            renamed_from=args.renamed_from,
            coverage_groups=groups,
            report_probe=probe,
            release_packages=release_packages,
            release_eligible=(
                release_eligible_packages(root) if release_packages is not None else frozenset()
            ),
            plan_generation=(
                schema.RESOLVED_PLAN_SCHEMA_VERSION
                if args.plan_generation is None
                else args.plan_generation
            ),
            inventory_changes=untrimmed if comparison is not None else None,
        )
        if comparison is not None:
            planned = {environment["name"] for environment in plan["environments"]}
            comparison["applied_environments"] = sorted(planned if applied is None else planned.intersection(applied))
            plan["release_comparison"] = comparison
            problems = schema.validate_resolved_plan(plan)
            if problems:
                raise RuntimeError("invalid release comparison projection: " + "; ".join(problems))
    if args.plan_out:
        Path(args.plan_out).write_text(schema.canonical(plan), encoding="utf-8")
    # The legacy projection drops `release_scope`, which is the point of the mode.
    document = (
        plan if args.resolved_plan or release_packages is not None
        else legacy_scope_document(plan)
    )
    print(json.dumps(document, separators=(",", ":")))


if __name__ == "__main__":
    main()
