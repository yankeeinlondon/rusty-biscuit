#!/usr/bin/env python3
"""Regression fixtures for the canonical area-aware execution plan.

Every fixture here runs the *real* planner, the `ci-planner` binary built from
this checkout (`real_planner`), against the *real* workspace, so a fixture
cannot drift from the shipped policy.

Baseline for these numbers: `fixes/2026-09-11-cicd-cleanup/baseline-2026-09-11.md`.
"""

from __future__ import annotations

import copy
import functools
import json
import re
import subprocess
import sys
import tempfile
import tomllib
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import cell_contract  # noqa: E402
import schema  # noqa: E402
from real_planner import real_planner  # noqa: E402
from tool_guard import require_tools  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
SUITE_REGISTRY = json.loads(
    (ROOT / "ci-planner" / "lib" / "src" / "tables" / "suite_registry.json").read_text(encoding="utf-8")
)
ARCHIVE_GUARD_SUITE = "archive-path-guard"
#: The one environment that compiles `check` cells and lint.
CHECK_ENVIRONMENT = "ubuntu-latest"
#: The planner's name for the area sniff spells as the empty string.
ROOT_AREA = "root"
PLANNER_ENFORCED_BY = "the repo-deps companion suites (BISCUIT_REQUIRE_CARGO)"


class PlannerError(RuntimeError):
    """A planner run that exited non-zero; the message is its stderr."""


class Planner:
    """The `ci-planner` CLI, one subprocess per distinct request.

    Plans are cached as canonical text, so a request repeated across tests
    costs one run and every caller gets its own copy.
    """

    def __init__(self, binary: Path) -> None:
        self.binary = binary
        self.cache: dict[str, str] = {}

    def run(self, *args: str) -> str:
        completed = subprocess.run(
            [str(self.binary), *args], cwd=ROOT, capture_output=True, text=True, timeout=300
        )
        if completed.returncode != 0:
            raise PlannerError(completed.stderr.strip().removeprefix("ci-planner: "))
        return completed.stdout

    def cached(self, key: object, produce) -> dict:
        token = json.dumps(key, sort_keys=True, default=str)
        if token not in self.cache:
            self.cache[token] = produce()
        return json.loads(self.cache[token])

    def select(
        self,
        files: tuple[str, ...],
        *,
        force_all: bool = False,
        event: str | None = None,
        all_environments: bool = False,
        plan_generation: int | None = None,
        prohibitions: dict | None = None,
    ) -> dict:
        def produce() -> str:
            with tempfile.TemporaryDirectory() as directory:
                args = ["select", "--resolved-plan"]
                if force_all:
                    args.append("--all")
                if event:
                    args += ["--event", event]
                if all_environments:
                    args.append("--all-environments")
                if plan_generation is not None:
                    args += ["--plan-generation", str(plan_generation)]
                if prohibitions:
                    store = Path(directory) / "constraints"
                    for environment, record in prohibitions.items():
                        # One directory per environment: two may share a source name.
                        path = store / environment / record["source"]
                        path.parent.mkdir(parents=True)
                        body = {key: record[key] for key in ("owner", "reason", "expiry")}
                        path.write_text(json.dumps({"environment": environment, **body}), encoding="utf-8")
                    args += ["--constraints", str(store)]
                output = Path(directory) / "plan.json"
                self.run(*args, "--plan-out", str(output), "--", *files)
                return output.read_text(encoding="utf-8")

        return self.cached(
            ["select", files, force_all, event, all_environments, plan_generation, prohibitions], produce
        )

    def apply(
        self,
        plan: dict,
        accepted: list[dict],
        rejections: list[str] = (),
        *,
        plan_generation: int | None = None,
        failure_decision: Path | None = None,
    ) -> dict:
        """`apply --selection`: the overlay CI runs on a carried plan."""
        text = schema.canonical(plan)

        def produce() -> str:
            with tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                (root / "plan.json").write_text(text, encoding="utf-8")
                (root / "accepted.json").write_text(json.dumps(accepted), encoding="utf-8")
                args = ["apply", "--selection", str(root / "plan.json"), "--resolved-plan",
                        "--accepted-cells", str(root / "accepted.json")]
                if rejections:
                    (root / "rejections.json").write_text(json.dumps(list(rejections)), encoding="utf-8")
                    args += ["--evidence-rejections", str(root / "rejections.json")]
                if plan_generation is not None:
                    args += ["--plan-generation", str(plan_generation)]
                if failure_decision is not None:
                    args += ["--failure-decision", str(failure_decision)]
                self.run(*args, "--plan-out", str(root / "applied.json"))
                return (root / "applied.json").read_text(encoding="utf-8")

        if failure_decision is not None:
            return json.loads(produce())
        return self.cached(["apply", text, accepted, list(rejections), plan_generation], produce)

    def project(self, plan: dict, *, resolved: bool = False) -> dict:
        """`project --plan`: the legacy scope document, or the recomputed plan."""
        text = schema.canonical(plan)

        def produce() -> str:
            with tempfile.TemporaryDirectory() as directory:
                path = Path(directory) / "plan.json"
                path.write_text(text, encoding="utf-8")
                return self.run("project", "--plan", str(path), *(["--resolved-plan"] if resolved else []))

        return self.cached(["project", text, resolved], produce)


@functools.cache
def workspace_members() -> dict[str, dict]:
    """`cargo metadata`'s workspace members, by package name."""
    metadata = json.loads(
        subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"],
            cwd=ROOT, check=True, capture_output=True, text=True,
        ).stdout
    )
    members = set(metadata["workspace_members"])
    return {package["name"]: package for package in metadata["packages"] if package["id"] in members}


def declared_companions() -> dict[str, list[str]]:
    """Each member's `[package.metadata.ci.tests] companion-suites`, where non-empty."""
    declared = {}
    for name, package in workspace_members().items():
        suites = (((package.get("metadata") or {}).get("ci") or {}).get("tests") or {}).get("companion-suites", [])
        if suites:
            declared[name] = list(suites)
    return declared


def archive_producers(environments: list[dict]) -> set[str]:
    """The environments that produce archives: those declaring `build.executes`."""
    return {entry["name"] for entry in environments if "executes" in entry.get("build", {})}


def estimate_jobs(cells: list[dict], environments: list[dict]) -> int:
    """The plan's job estimate before guard-only owners: an archive-only cell is two jobs."""
    def archive_only(entry: dict) -> bool:
        value = entry["capabilities"]["archive_only"]
        return value if isinstance(value, bool) else bool(value.get("available"))

    guests = {entry["name"] for entry in environments if archive_only(entry)}
    return sum(2 if cell["environment"] in guests else 1 for cell in cells if cell["execution"] == "execute")


def rust_channel() -> str:
    return tomllib.loads((ROOT / "rust-toolchain.toml").read_text(encoding="utf-8"))["toolchain"]["channel"]


def dispatched_rows(plan: dict, package: str) -> list[dict]:
    """Every dispatch row `ci.yml` hands out for `package`, across row sets."""
    return [
        row
        for document in plan["rows"].values()
        for name in schema.ROW_SET_NAMES
        for row in document[name]
        if row["package"] == package
    ]


def producer_contracts(plan: dict, package: str) -> dict[tuple[str, str], dict[str, str]]:
    """What each of `package`'s producer jobs resolves, by `(environment, gate)`.

    The real resolver on the real rows: this is what a job reads instead of a
    per-package environment list.
    """
    return {
        (row["environment"], row["gate"]): cell_contract.contract(plan, row, "")
        for row in dispatched_rows(plan, package)
    }

#: The one workspace member where `sniff repo package-area` disagrees with
#: sniff's own area universe, measured 2026-09-11 over all 73 members and
#: re-measured 2026-09-15 against a release `sniff-detection-cli` built from this
#: worktree, which answers identically.
#:
#: `sniff repo package-area` run from `biscuit-test-harness/` answers
#: `biscuit-test-harness`, but `sniff repo package-areas` does not list that
#: name, and the three identically shaped root-level members (`renderable`,
#: `biscuit-browser-harness`, `tabby`) all answer the repository-root area,
#: which sniff spells as the empty string and the planner as `ROOT_AREA` (see
#: `planner_area_name`). The root area is therefore the answer consistent with
#: `make_package_area` in `sniff/lib/src/filesystem/repo/detection.rs` and with
#: the universe, and it is what the planner emits. Named here rather than tolerated silently: when
#: sniff is fixed, this entry fails and gets deleted.
SNIFF_SELF_INCONSISTENT = {"biscuit-test-harness": ("root", "biscuit-test-harness")}

#: Named because a skip that says only "requires sniff" claims nothing about
#: where the invariant IS checked, and AC15 had no written answer to that.
#: `ci-tooling` and `preflight` both run this suite and neither provisions the
#: binary: a release `sniff-detection-cli` costs 4m25s cold and 1m39s with a warm
#: dependency cache, measured in
#: `reviews/2026-09-15-python-test-code/spike-4-results.md`.
SNIFF_ENFORCED_BY = (
    "`ci.yml`'s `area-drift` job, which builds sniff-detection-cli, sets "
    "BISCUIT_REQUIRE_SNIFF, and whose result `ci-gate` folds"
)
SNIFF_DETAIL = (
    "The nightly `area-drift` workflow is the backstop, and `just ci-local` on "
    "a developer host that has sniff installed runs it too. `ci-tooling` and "
    "`preflight` do not provision it."
)


def require_sniff() -> None:
    """Skip where `sniff` is genuinely absent; fail where it was provisioned."""
    require_tools("sniff", enforced_by=SNIFF_ENFORCED_BY, detail=SNIFF_DETAIL)


def sniff_package_area(directory: Path) -> str:
    """The area sniff reports for a workspace member's manifest directory.

    Deliberately not reimplemented here — the point of the drift contract is to
    ask the other tool, not to compare the planner against a second copy of its
    own rule.
    """
    completed = subprocess.run(
        # `--no-error`: sniff answers the repository-root area with an empty
        # name and treats an empty name as "no result", which exits 1.
        ["sniff", "repo", "package-area", "--json", "--no-error"],
        check=True,
        capture_output=True,
        text=True,
        cwd=directory,
        timeout=180,
    )
    return planner_area_name(json.loads(completed.stdout)["name"])


def sniff_package_areas() -> dict[Path, str]:
    """The area sniff reports for each package it discovers, by its directory.

    One whole-repository discovery answers every member at once: from a
    package's own directory, `sniff repo package-area` answers that package's
    `package_area` (`RepoInfo::package_area_for_dir`), the field read here. A
    member sniff does not discover as a package is absent, and only
    `sniff_package_area` answers for it.
    """
    completed = subprocess.run(
        ["sniff", "filesystem", "--json"],
        check=True,
        capture_output=True,
        text=True,
        cwd=ROOT,
        timeout=180,
    )
    return {
        Path(package["path"]).resolve(): planner_area_name(package["package_area"])
        for package in json.loads(completed.stdout)["repo"]["packages"]
    }


def planner_area_name(sniff_area: str) -> str:
    """Sniff's area name as the planner spells it.

    The identity for every area but one: sniff's repository-root area is the
    empty string, which cannot be a matrix key, so the planner names it
    `ROOT_AREA`. A sniff that still answers `root` there maps to itself.
    """
    return sniff_area or ROOT_AREA


class PlannerFixture(unittest.TestCase):
    """One planner binary, and one `cargo metadata` load, for the whole module."""

    planner: Planner | None = None

    @classmethod
    def setUpClass(cls) -> None:
        if PlannerFixture.planner is None:
            PlannerFixture.planner = Planner(real_planner(enforced_by=PLANNER_ENFORCED_BY))
        cls.packages = workspace_members()

    def plan(self, *files: str, force_all: bool = False, accepted_cells: list[dict] | None = None,
             **resolution) -> dict:
        """`ci-planner select`, then, with `accepted_cells`, `apply` on its plan."""
        plan = self.planner.select(files, force_all=force_all, **resolution)
        if accepted_cells is None:
            return plan
        return self.planner.apply(plan, list(accepted_cells))

    def apply(self, plan: dict, accepted: list[dict], rejections: list[str] = (), **options) -> dict:
        return self.planner.apply(plan, list(accepted), rejections, **options)

    def project(self, plan: dict) -> dict:
        """The legacy scope document `ci.yml` reads, from `ci-planner project`."""
        return self.planner.project(plan)

    def build_owners(self, plan: dict) -> list[dict]:
        return self.project(plan)["build_owners"]

    # -- shape-tolerant readers ---------------------------------------------
    #
    # Each reader accepts the plan the planner emits *today* where the answer
    # exists in it, and fails with a precise, stable message where it does not.
    # That message is the pending oracle: it distinguishes "not implemented"
    # from "fixture broken", which is the whole point of the Phase 2 checkpoint.

    def job_packages(self, plan: dict) -> list[str]:
        """Packages this plan gives at least one job to.

        A `gates = false` package has a record and an empty gate list, so the
        filter is what separates "selected" from "scheduled".
        """
        return sorted(entry["package"] for entry in plan["packages"] if entry["gates"])

    def selected_areas(self, plan: dict) -> list[str]:
        self.assertIn(
            "areas",
            plan,
            "the resolved plan has no 'areas' field: the planner still emits the "
            "unversioned scope document, which knows only packages",
        )
        return sorted(entry["area"] for entry in plan["areas"])

    def cells(self, plan: dict) -> list[dict]:
        self.assertIn(
            "cells",
            plan,
            "the resolved plan has no 'cells' field: per-cell execution, origin, "
            "and state do not exist yet",
        )
        return plan["cells"]

    def manifest_directory(self, package: str) -> Path:
        return Path(
            next(
                record["manifest_path"]
                for record in self.packages.values()
                if record["name"] == package
            )
        ).parent

    def package_record(self, plan: dict, package: str) -> dict:
        self.assertEqual(
            plan.get("schema_version"),
            schema.RESOLVED_PLAN_SCHEMA_VERSION,
            "the resolved plan has no 'schema_version' field: the planner still "
            "emits the unversioned scope document",
        )
        return next(entry for entry in plan["packages"] if entry["package"] == package)


class SelectionTests(PlannerFixture):
    """AC1: only impacted areas are selected, and nothing else appears."""

    def test_claudine_and_playa_source_selects_only_those_packages(self) -> None:
        # `test-toolkit` is the third name because a Rust file is source the
        # archive-path guard scans, and the guard is selected by what it
        # checks. That selection is lint-only and is pinned in ci-planner's
        # selection tests.
        plan = self.plan("claudine/lib/src/lib.rs", "playa/lib/src/lib.rs")
        self.assertEqual(
            ["claudine", "playa", "test-toolkit"], self.job_packages(plan)
        )

    def test_claudine_and_playa_source_selects_those_two_as_source(self) -> None:
        # Non-pending: the half of AC1 that already holds. Guards against a
        # Phase 3 change that removes the over-selection by under-selecting.
        plan = self.plan("claudine/lib/src/lib.rs", "playa/lib/src/lib.rs")
        self.assertEqual(["claudine", "playa"], plan["source_packages"])

    def test_an_unchanged_dependent_area_receives_no_job(self) -> None:
        plan = self.plan("darkmatter/lib/src/lib.rs")
        scheduled = set(self.job_packages(plan))
        self.assertEqual(
            [],
            sorted(scheduled & set(plan["reverse_dependencies"])),
            "unchanged reverse dependents must receive no job, area, or cell",
        )

    def test_a_gates_false_package_is_selected_but_launches_nothing(self) -> None:
        # `gates = false` is an owned, dated exclusion, so the package stays
        # visible in its area with no gates and no cells. Dropping it would
        # hide a governed absence; giving it cells would demand results
        # nothing produces.
        plan = self.plan("biscuit-clipboard/lib/src/lib.rs")
        record = self.package_record(plan, "biscuit-clipboard")
        self.assertEqual([], record["gates"])
        self.assertEqual("biscuit-clipboard", record["area"])
        self.assertNotIn("biscuit-clipboard", self.job_packages(plan))
        self.assertEqual(
            [],
            [cell for cell in self.cells(plan) if cell["package"] == "biscuit-clipboard"],
        )

    def test_documentation_only_change_selects_no_package_job(self) -> None:
        # A document no test reads. One a test does read — `docs/topics/ci-cd.md`
        # is asserted by `test-toolkit`'s CI-documentation contracts — selects
        # exactly those tests (fixes/2026-09-22-test-input-blind-spot).
        plan = self.plan("docs/comment-quality.md")
        self.assertEqual([], self.job_packages(plan))
        self.assertEqual("documentation", plan["change_class"])

    def test_ci_tooling_change_schedules_its_owner_and_nothing_else(self) -> None:
        # Until `scripts/` joined the root workspace these suites ran in a job
        # no plan selected. `repo-deps` owns them now, so the change reaches CI
        # as an ordinary package job. `cell_contract.py` is ALSO a declared
        # input of the archive-path guard — it builds the rows the guard's
        # cell runs from — so it selects that guard's lint-only owner beside it.
        plan = self.plan("scripts/ci/cell_contract.py")
        self.assertEqual(["repo-deps", "test-toolkit"], self.job_packages(plan))
        record = self.package_record(plan, "repo-deps")
        self.assertEqual("root", record["area"])
        self.assertEqual("package", plan["change_class"])


class SuiteOwnershipCorpusTests(PlannerFixture):
    """AC4/AC5 against the shipped registry, manifests, and workspace graph.

    ci-planner's policy tests validate the registry as a table. These fixtures
    are what stop the table from being internally consistent and wrong about
    the repository: an owner that is not a member, a manifest claiming a suite
    the registry gives to someone else, or a trigger that selects the wrong
    package once the real member set is in play.
    """

    def test_every_registered_owner_is_a_workspace_member(self) -> None:
        members = {record["name"] for record in self.packages.values()}
        orphans = sorted(
            {
                entry["owner"]
                for entry in SUITE_REGISTRY.values()
                if entry["owner"] not in members
            }
        )
        self.assertEqual(
            [],
            orphans,
            "a suite owned by a non-member is owned by nothing CI can schedule",
        )

    def test_every_declared_companion_is_registered_to_its_declarer(self) -> None:
        # A maintenance registration is compiled into the planner rather than
        # listed in the JSON table; the planner attaching it, with its
        # `maintenance` record, to the declarer's own cells is its registration.
        attached: dict[str, set[str]] = {}
        for cell in self.plan(force_all=True)["cells"]:
            for companion in cell.get("companions", []):
                if "maintenance" in companion:
                    attached.setdefault(companion["name"], set()).add(cell["package"])
        for package, suites in sorted(declared_companions().items()):
            for suite in suites:
                if suite not in SUITE_REGISTRY and suite in attached:
                    self.assertEqual({package}, attached[suite], f"maintenance suite '{suite}' attaches elsewhere")
                    continue
                entry = SUITE_REGISTRY.get(suite, {})
                self.assertEqual(
                    package,
                    entry.get("owner"),
                    f"{package} declares companion suite '{suite}', registered "
                    f"to {entry.get('owner')!r}",
                )

    # Ownership is the whole-tier selection. Several of these files are
    # also read by `test-toolkit`'s contract tests, `ci-planner`'s policy and
    # input tests, `evidence-client`'s, `sniff`'s lockfile
    # parser tests, or `darkmatter`'s shipped schema corpus tests, which a
    # changed test input schedules separately as one
    # narrowed Linux L1 cell; that is
    # the second column, and it never widens into ownership.
    TOOLING_TRIGGERS = {
        ".github/ci/ci-baseline.toml": (["repo-deps"], ["ci-planner", "test-toolkit"]),
        ".github/ci/environments.json": (["repo-deps"], ["ci-planner", "evidence-client", "test-toolkit"]),
        "scripts/Cargo.toml": (["repo-deps"], ["ci-planner", "test-toolkit"]),
        ".github/workflows/ci.yml": (["test-toolkit"], ["ci-planner", "repo-deps"]),
        ".github/workflows/_area-ci.yml": (["test-toolkit"], ["ci-planner", "repo-deps"]),
        "tools/test-audit/package.json": (["test-toolkit"], ["ci-planner"]),
        "pnpm-lock.yaml": (["test-toolkit"], ["sniff"]),
        "pnpm-workspace.yaml": (["test-toolkit"], ["repo-deps"]),
        "tools/test-toolkit/Cargo.toml": (["test-toolkit"], ["ci-planner"]),
        "docs/topics/ci-cd.md": ([], ["ci-planner", "darkmatter", "test-toolkit"]),
        "darkmatter/README.md": ([], ["darkmatter"]),
    }

    def check_the_tooling_trigger_selects_exactly_its_owner(self, path: str) -> None:
        owners, readers = self.TOOLING_TRIGGERS[path]
        plan = self.plan(path)
        narrowed = sorted(
            {cell["package"] for cell in self.cells(plan) if cell.get("test_filter")}
        )
        self.assertEqual(readers, narrowed)
        self.assertEqual(
            owners,
            [
                package
                for package in self.job_packages(plan)
                if any(
                    cell["package"] == package and not cell.get("test_filter")
                    for cell in self.cells(plan)
                )
            ],
        )

    def test_every_tooling_trigger_has_its_own_test(self) -> None:
        expected = {tooling_trigger_test_name(path) for path in self.TOOLING_TRIGGERS}
        stamped = {
            name for name in dir(type(self)) if name.startswith(f"{TOOLING_TRIGGER_PREFIX}__")
        }
        self.assertEqual([], sorted(expected - stamped), "triggers without their own test")
        self.assertEqual([], sorted(stamped - expected), "tests whose trigger is gone")

    def test_a_trigger_selection_compiles_no_reverse_dependents(self) -> None:
        # A workflow edit says nothing about test-toolkit's public API, so the
        # dependent seam its own source change carries must not appear here —
        # that seam compiles eleven consumers on Linux.
        # `ci-planner` and `repo-deps` each ride along as one narrowed L1
        # cell: their tests read the workflow.
        triggered = self.plan(".github/workflows/_area-ci.yml")
        self.assertEqual(["ci-planner", "repo-deps", "test-toolkit"], self.job_packages(triggered))
        self.assertEqual([], triggered["reverse_dependencies"])
        self.assertNotIn(
            "dependent_seam", self.package_record(triggered, "test-toolkit")
        )
        self.assertEqual(
            [],
            [
                cell
                for cell in self.cells(triggered)
                if cell["gate"] == "check"
            ],
            "no unchanged dependent means no check cell to compile it in",
        )

        sourced = self.plan("tools/test-toolkit/src/lib.rs")
        self.assertIn(
            "dependent_seam",
            self.package_record(sourced, "test-toolkit"),
            "a real source change must still carry the seam",
        )


TOOLING_TRIGGER_PREFIX = "test_each_tooling_trigger_selects_exactly_its_owner"


def tooling_trigger_test_name(path: str) -> str:
    return f"{TOOLING_TRIGGER_PREFIX}__{re.sub(r'[^0-9A-Za-z]+', '_', path).strip('_').lower()}"


# One discovered test per trigger, so the matrix never shares one test's
# Level 1 time budget; `test_every_tooling_trigger_has_its_own_test` guards it.
for _path in SuiteOwnershipCorpusTests.TOOLING_TRIGGERS:

    def _test(self: SuiteOwnershipCorpusTests, path: str = _path) -> None:
        self.check_the_tooling_trigger_selects_exactly_its_owner(path)

    _test.__name__ = tooling_trigger_test_name(_path)
    if hasattr(SuiteOwnershipCorpusTests, _test.__name__):
        raise RuntimeError(f"{_test.__name__} would test two triggers")
    setattr(SuiteOwnershipCorpusTests, _test.__name__, _test)


class DependentSeamTests(PlannerFixture):
    """Open Question 1, Option B, against the real workspace graph.

    A darkmatter change compiles its unchanged direct dependents (`darkmatter-lsp` and
    `darkmatter-cli` among them) inside darkmatter's own `ubuntu-latest` check
    cell; those dependents still receive no job, area, or cell.
    """

    def test_a_hub_change_attributes_its_unchanged_dependents_to_its_own_check(self) -> None:
        plan = self.plan("darkmatter/lib/src/lib.rs")
        record = self.package_record(plan, "darkmatter")
        seam = record["dependent_seam"]
        self.assertLessEqual({"darkmatter-lsp", "darkmatter-cli"}, set(seam["dependents"]))
        self.assertEqual(sorted(seam["dependents"]), seam["dependents"])
        self.assertLessEqual(set(seam["dependents"]), set(plan["reverse_dependencies"]))
        self.assertEqual(
            [], sorted(set(seam["dependents"]) & set(self.job_packages(plan)))
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))
        for name in seam["dependents"]:
            self.assertRegex(seam["check_args"], rf"(^| )-p {name}( |$)")
        self.assertNotIn("--all-targets", seam["check_args"])

    def test_only_the_linux_check_cell_carries_the_seam(self) -> None:
        plan = self.plan("darkmatter/lib/src/lib.rs")
        record = self.package_record(plan, "darkmatter")
        checks = {
            cell["environment"]: cell
            for cell in self.cells(plan)
            if cell["package"] == "darkmatter" and cell["gate"] == "check"
        }
        self.assertIn("ubuntu-latest", checks)
        self.assertEqual(record["dependent_seam"]["dependents"], checks["ubuntu-latest"]["dependents"])
        for environment, cell in checks.items():
            if environment != "ubuntu-latest":
                self.assertNotIn("dependents", cell)
        # The Linux check producer is handed the seam's arguments.
        contract = producer_contracts(plan, "darkmatter")[("ubuntu-latest", "check")]
        self.assertEqual(
            record["dependent_seam"]["check_args"], contract["dependents_check_args"]
        )

    def test_a_full_scope_run_attributes_no_dependents(self) -> None:
        plan = self.plan(force_all=True)
        self.assertEqual([], [entry["package"] for entry in plan["packages"] if "dependent_seam" in entry])
        self.assertEqual([], [cell for cell in self.cells(plan) if "dependents" in cell])


class AreaGroupingTests(PlannerFixture):
    """AC2 and AC15: area is derived from the manifest directory."""

    def test_claudine_and_playa_select_their_two_areas(self) -> None:
        # `tools` rides along on every Rust change: it holds the archive-path
        # guard's lint-only owner. Area derivation is what is under test here.
        plan = self.plan("claudine/lib/src/lib.rs", "playa/lib/src/lib.rs")
        self.assertEqual(["claudine", "playa", "tools"], self.selected_areas(plan))

    def test_a_nested_area_is_its_own_area_not_its_parent(self) -> None:
        plan = self.plan("claudine/rendezvous/core/src/lib.rs")
        self.assertEqual(
            ["claudine/rendezvous", "tools"], self.selected_areas(plan)
        )

    def test_the_darkmatter_lsp_crate_belongs_to_the_darkmatter_area(self) -> None:
        # Measured, not assumed: `sniff repo package-area` run from
        # `darkmatter/dmls` answers `darkmatter`, because the area is the
        # manifest directory's parent. `darkmatter/dmls` IS an area in sniff's
        # universe — it is the area of `darkmatter/dmls/zed-dmls-cli`, not of
        # the `darkmatter-lsp` package itself. AC15 makes sniff the authority, so the
        # planner must reproduce this rather than the intuitive grouping.
        plan = self.plan("darkmatter/dmls/src/lib.rs")
        self.assertEqual(["darkmatter", "tools"], self.selected_areas(plan))
        zed = self.plan("darkmatter/dmls/zed-dmls-cli/src/main.rs")
        self.assertEqual(["darkmatter/dmls", "tools"], self.selected_areas(zed))

    def test_the_planners_area_matches_sniff_for_every_layout_the_repo_uses(
        self,
    ) -> None:
        require_sniff()
        # Five layouts, because sniff's rule is not "the manifest's parent
        # directory" and a reimplementation that assumed so would pass on the
        # common case and be wrong for three of these. Phase 3 derives the rule;
        # this fixture is the oracle it has to satisfy.
        plan = self.plan(force_all=True)
        self.selected_areas(plan)
        derived = {entry["package"]: entry["area"] for entry in plan["packages"]}
        # The all-member contract reads these answers from one discovery; each
        # layout is where that reading could part from the per-directory one.
        discovered = sniff_package_areas()
        mismatched = []
        for name in (
            "claudine",  # area/lib
            "rendezvous-core",  # nested area/component
            "darkmatter-lsp",  # manifest directory IS the nested area
            "test-toolkit",  # grouped under a shared `tools` area
            "biscuit-visualized",  # area/src
        ):
            if name not in derived:
                mismatched.append((name, "absent from the plan", ""))
                continue
            directory = self.manifest_directory(name)
            actual = sniff_package_area(directory)
            if derived[name] != actual:
                mismatched.append((name, derived[name], actual))
            if discovered.get(directory.resolve(), actual) != actual:
                mismatched.append((name, "one discovery", discovered[directory.resolve()]))
        self.assertEqual([], mismatched)

    def test_every_workspace_members_area_matches_sniff(self) -> None:
        require_sniff()
        # AC15 in full: every member, not a sample. The five-layout fixture
        # above stays because it names the layouts a reader has to think about;
        # this one is what actually catches drift when a package moves.
        plan = self.plan(force_all=True)
        derived = {entry["package"]: entry["area"] for entry in plan["packages"]}
        directories = {
            record["name"]: Path(record["manifest_path"]).parent
            for record in self.packages.values()
        }
        self.assertEqual(
            set(derived),
            set(directories),
            "a full-scope plan must hold a record for every workspace member",
        )

        names = sorted(directories)
        # One discovery, not one per member: each `sniff repo package-area`
        # repeats the whole-repository walk.
        discovered = sniff_package_areas()
        answers = {
            name: (
                discovered[directories[name].resolve()]
                if directories[name].resolve() in discovered
                else sniff_package_area(directories[name])
            )
            for name in names
        }

        mismatched = {
            name: (derived[name], answers[name])
            for name in names
            if derived[name] != answers[name]
        }
        self.assertEqual(
            SNIFF_SELF_INCONSISTENT,
            mismatched,
            "the planner's area mapping drifted from `sniff repo package-area`; "
            "the planner replicates sniff's rule and owns no mapping of its own",
        )

    def test_the_area_universe_is_a_subset_of_sniffs(self) -> None:
        require_sniff()
        universe = {
            planner_area_name(name)
            for name in json.loads(
                subprocess.run(
                    ["sniff", "repo", "package-areas", "--json"],
                    check=True,
                    capture_output=True,
                    text=True,
                    cwd=ROOT,
                    timeout=120,
                ).stdout
            )
        }
        plan = self.plan(force_all=True)
        # A subset, not equality: sniff reports areas that contain no Cargo
        # workspace member at all (`agent-sandbox`, `visualizer`, `root`), which
        # the planner can never select.
        self.assertEqual(set(), set(self.selected_areas(plan)) - universe)

    def test_full_scope_gives_every_scheduled_package_a_selected_area(self) -> None:
        plan = self.plan(force_all=True)
        areas = set(self.selected_areas(plan))
        self.assertEqual(
            set(),
            {entry["area"] for entry in plan["packages"]} - areas,
            "every package contributes to an area the plan selected",
        )


class TargetCoverageTests(PlannerFixture):
    """AC3: explicit target kinds replace the blanket `--all-targets` contract."""

    def test_a_selected_package_names_the_target_kinds_it_needs(self) -> None:
        plan = self.plan("claudine/lib/src/lib.rs")
        record = self.package_record(plan, "claudine")
        self.assertTrue(set(record["targets"]) <= set(schema.TARGET_KINDS))
        self.assertIn("lib", record["targets"])

    def test_every_cell_reports_where_its_compile_coverage_came_from(self) -> None:
        plan = self.plan("claudine/lib/src/lib.rs")
        uncredited = [
            cell
            for cell in self.cells(plan)
            if cell["gate"] in ("check", "L1") and not cell["compile_coverage_from"]
        ]
        self.assertEqual([], uncredited)

    def test_no_package_record_asks_for_every_target_by_flag(self) -> None:
        # Non-pending: `--all-targets` must never be smuggled through the
        # planner's argument strings.
        plan = self.plan(force_all=True)
        offenders = [
            entry["package"]
            for entry in plan["packages"]
            if "--all-targets" in f"{entry['check_args']} {entry['test_args']}"
        ]
        self.assertEqual([], offenders)

    NATIVE = ["ubuntu-latest", "windows-latest", "macos-latest"]
    SELECTORS = {"example": "--examples", "bench": "--benches"}
    BLANKET = ("--all-targets", "--lib", "--bins", "--tests")

    def check_environments(self, plan: dict, package: str) -> list[str]:
        return [
            cell["environment"]
            for cell in self.cells(plan)
            if cell["package"] == package and cell["gate"] == "check"
        ]

    def test_example_targets_are_checked_on_the_check_environment_not_the_guest(self) -> None:
        plan = self.plan("biscuit-speaks/lib/src/lib.rs")
        record = self.package_record(plan, "biscuit-speaks")
        self.assertEqual(["lib", "test", "example"], record["targets"], "fixture: examples only")
        self.assertEqual(
            [CHECK_ENVIRONMENT], self.check_environments(plan, "biscuit-speaks")
        )
        for cell in self.cells(plan):
            if cell["package"] == "biscuit-speaks" and cell["gate"] == "check":
                self.assertEqual(["example"], cell["target_kinds"])
                self.assertIn(cell["environment"], cell["selection_reason"])
        wsl = next(
            cell
            for cell in self.cells(plan)
            if cell["package"] == "biscuit-speaks" and cell["environment"] == "wsl2-ubuntu"
        )
        self.assertEqual("ubuntu-latest archive build", wsl["compile_coverage_from"])

    def test_check_args_carry_exactly_the_declared_uncovered_selectors(self) -> None:
        plan = self.plan(force_all=True)
        shapes_seen: set[tuple[str, ...]] = set()
        for record in plan["packages"]:
            if not record["gates"]:
                continue
            with self.subTest(package=record["package"]):
                expected = [
                    self.SELECTORS[kind] for kind in ("example", "bench") if kind in record["targets"]
                ]
                tokens = record["check_args"].split()
                self.assertEqual(expected, [token for token in tokens if token in self.SELECTORS.values()])
                self.assertEqual(["-p", record["package"]], tokens[:2])
                self.assertEqual([], [token for token in tokens if token in self.BLANKET])
                # One check environment, like lint (fixes/2026-09-18-ci-cadence,
                # decision 3): the example and bench kinds compile once.
                self.assertEqual(
                    [CHECK_ENVIRONMENT] if expected else [],
                    self.check_environments(plan, record["package"]),
                )
                shapes_seen.add(tuple(expected))
        # Non-vacuous only if the workspace still holds every shape.
        self.assertEqual(
            {(), ("--examples",), ("--benches",), ("--examples", "--benches")}, shapes_seen
        )

    def test_a_reused_linux_l1_reuses_the_check_cell_and_macos_reuses_none(self) -> None:
        def accepted(environment: str) -> list[dict[str, str]]:
            return [
                {
                    "package": "biscuit-speaks",
                    "environment": environment,
                    "gate": "L1",
                    "outcome": "pass",
                    "origin": "local",
                }
            ]

        def states(plan: dict) -> dict[tuple[str, str], str]:
            return {
                (cell["environment"], cell["gate"]): cell["execution"]
                for cell in self.cells(plan)
                if cell["package"] == "biscuit-speaks"
            }

        check = CHECK_ENVIRONMENT
        # biscuit-speaks has unchanged direct dependents, so its one check
        # cell also compiles their seam — which no local run builds, so the
        # Linux L1 pass covers the L1 cell and never the check.
        plan = self.plan("biscuit-speaks/lib/src/lib.rs", accepted_cells=accepted(check))
        linux = states(plan)
        self.assertEqual("reuse", linux[(check, "L1")], "fixture: Linux L1 reused")
        self.assertEqual("execute", linux[(check, "check")])
        seam = next(
            cell for cell in self.cells(plan)
            if cell["package"] == "biscuit-speaks" and cell["gate"] == "check"
        )
        self.assertFalse(seam["reusable"])
        self.assertIn("claudine", seam["dependents"])
        rows = {
            (row["environment"], row["gate"])
            for row in dispatched_rows(plan, "biscuit-speaks")
        }
        self.assertEqual({(check, "check")}, {cell for cell in rows if cell[1] == "check"})
        self.assertNotIn((check, "L1"), rows, "the reused L1 cell dispatches no row")
        # A macOS pass stands in for no check: there is no macOS check cell.
        plan = self.plan("biscuit-speaks/lib/src/lib.rs", accepted_cells=accepted("macos-latest"))
        macos = states(plan)
        self.assertEqual("reuse", macos[("macos-latest", "L1")], "fixture: macOS L1 reused")
        self.assertNotIn(("macos-latest", "check"), macos)
        self.assertEqual("execute", macos[(check, "check")])

    def test_the_workflow_command_joined_with_check_args_selects_only_the_declared_kinds(self) -> None:
        # The review's "test the final command": the planner's string and the
        # workflow's template, joined, and the guest's archive build kept apart.
        package_ci = (ROOT / ".github/workflows/_package-ci.yml").read_text()
        template = next(
            line.strip()
            for line in package_ci.splitlines()
            if line.strip().startswith("run: cargo check ")
        )
        self.assertEqual(
            "run: cargo check ${{ steps.cell.outputs.check_args }}", template
        )
        plan = self.plan("biscuit-speaks/lib/src/lib.rs")
        record = self.package_record(plan, "biscuit-speaks")
        command = template.removeprefix("run: ").replace(
            "${{ steps.cell.outputs.check_args }}", record["check_args"]
        )
        self.assertTrue(
            command.startswith("cargo check -p biscuit-speaks --examples"), command
        )
        self.assertNotIn("--benches", command)
        for flag in self.BLANKET:
            self.assertNotIn(flag, command)
        # The guest consumes a build record rather than an archive argument
        # list, so there is no selector for a check flag to leak into. Comments
        # explain what was removed; only executable YAML can violate it.
        self.assertIn("row: ${{ toJSON(matrix) }}", package_ci)
        executable = "\n".join(
            line for line in package_ci.splitlines() if not line.lstrip().startswith("#")
        )
        self.assertNotIn("archive-args", executable)


class EnvironmentCoverageTests(PlannerFixture):
    """AC3: Linux and Windows coverage survives a macOS reuse."""

    def test_linux_and_windows_compile_coverage_survives_a_macos_reuse(self) -> None:
        plan = self.plan("claudine/lib/src/lib.rs")
        compiled = {
            cell["environment"]
            for cell in self.cells(plan)
            if cell["gate"] in ("check", "L1")
        }
        self.assertLessEqual({"ubuntu-latest", "windows-latest"}, compiled)

    def test_wsl_compile_coverage_is_the_ubuntu_archive_build(self) -> None:
        plan = self.plan("claudine/lib/src/lib.rs")
        wsl_compiles = [
            cell
            for cell in self.cells(plan)
            if cell["environment"] == "wsl2-ubuntu" and cell["gate"] == "check"
        ]
        self.assertEqual(
            [],
            wsl_compiles,
            "the toolchain-free WSL guest never compiles; its compile coverage "
            "is the ubuntu-latest archive build",
        )


class PlanDocumentTests(PlannerFixture):
    """The planner's output is the frozen resolved plan, or it is not a plan."""

    def test_the_emitted_plan_validates_against_the_frozen_schema(self) -> None:
        plan = self.plan("claudine/lib/src/lib.rs")
        self.assertEqual([], schema.validate_resolved_plan(plan))

    def test_a_full_scope_plan_validates_against_the_frozen_schema(self) -> None:
        plan = self.plan(force_all=True)
        self.assertEqual([], schema.validate_resolved_plan(plan))

    def test_a_documentation_plan_validates_against_the_frozen_schema(self) -> None:
        plan = self.plan("docs/topics/ci-cd.md")
        self.assertEqual([], schema.validate_resolved_plan(plan))

    def test_the_plan_carries_no_single_excluded_environment(self) -> None:
        plan = self.plan("claudine/lib/src/lib.rs")
        self.assertNotIn(
            "malformed-receipt: resolved plan has unknown field 'excluded_environment'",
            schema.validate_resolved_plan(plan),
            "one excluded environment cannot express evidence from two hosts; "
            "the resolved plan replaces it with per-cell origin",
        )

    def test_the_job_estimate_stays_within_githubs_limits(self) -> None:
        # Non-pending: the ceiling holds today and Phase 6 must not breach it.
        plan = self.plan(force_all=True)
        self.assertLess(plan["job_estimate"], 1000)


class StoredPlanDocumentTests(unittest.TestCase):
    """Resolved plans that live outside `scripts/ci` move with the schema.

    The pre-push hook's stored fixtures are resolved plans no planner run
    produces, so a schema bump cannot break them where the
    author would see it. It broke them silently once: version 5 landed while
    all six stayed on version 4, and 22 hook tests failed with
    `unknown-schema-version` in a suite the schema's author had no reason to
    run (`fixes/2026-09-19-less-brittle`). Reading them from the schema's own
    suite is what makes the next bump fail at its source. The hook now plans
    in process, so no stub planner remains to check.
    """

    HOOK_FIXTURES = ROOT / "scripts" / "ci" / "fixtures" / "pre-push"

    def test_every_stored_hook_plan_validates(self) -> None:
        stored = sorted((self.HOOK_FIXTURES / "plans").glob("plan-*.json"))
        self.assertNotEqual(
            [], stored, f"no plan fixture under {self.HOOK_FIXTURES}"
        )
        for path in stored:
            with self.subTest(fixture=path.name):
                document = json.loads(path.read_text(encoding="utf-8"))
                self.assertEqual([], schema.validate_resolved_plan(document))


class ClosurePathTests(PlannerFixture):
    """AC7: the plan carries the paths a cell's gate-input identity covers."""

    def test_a_selected_package_declares_its_own_manifest_directory(self) -> None:
        plan = self.plan("claudine/lib/src/lib.rs")
        paths = self.package_record(plan, "claudine")["input_paths"]
        self.assertIn("claudine/lib", paths)

    def test_the_closure_reaches_a_real_workspace_dependency(self) -> None:
        # claudine depends on darkmatter, so a darkmatter edit must be able to
        # move claudine's identity. If the closure stopped at the package's own
        # directory, an older receipt would survive a dependency change.
        plan = self.plan("claudine/lib/src/lib.rs")
        paths = self.package_record(plan, "claudine")["input_paths"]
        self.assertIn("darkmatter/lib", paths)

    def test_every_declared_path_exists_in_the_checkout(self) -> None:
        plan = self.plan("claudine/lib/src/lib.rs", "playa/lib/src/lib.rs")
        for entry in plan["packages"]:
            for path in entry.get("input_paths", []):
                with self.subTest(package=entry["package"], path=path):
                    self.assertTrue((ROOT / path).is_dir(), path)

    def test_a_non_gating_package_declares_no_closure(self) -> None:
        plan = self.plan(force_all=True)
        non_gating = [entry for entry in plan["packages"] if not entry["gates"]]
        self.assertTrue(non_gating, "the workspace has at least one gates=false package")
        for entry in non_gating:
            self.assertEqual([], entry.get("input_paths", []))


class ProhibitionTests(PlannerFixture):
    """AC17: a recorded constraint resolves to prohibited cells, never to jobs."""

    CONSTRAINT = {
        "owner": "ken",
        "reason": "do not rerun WSL for this branch",
        "expiry": "2099-01-01",
        "source": "current.json",
    }

    def wsl_cells(self, plan: dict) -> list[dict]:
        return [
            cell for cell in self.cells(plan) if cell["environment"] == "wsl2-ubuntu"
        ]

    def test_a_prohibited_environment_schedules_nothing(self) -> None:
        plan = self.plan(
            "claudine/lib/src/lib.rs", prohibitions={"wsl2-ubuntu": self.CONSTRAINT}
        )
        executing = [cell for cell in self.wsl_cells(plan) if cell["execution"] == "execute"]
        self.assertEqual([], executing)

    def test_a_prohibited_cell_stays_a_cell_and_names_its_constraint(self) -> None:
        plan = self.plan(
            "claudine/lib/src/lib.rs", prohibitions={"wsl2-ubuntu": self.CONSTRAINT}
        )
        prohibited = [cell for cell in self.wsl_cells(plan) if cell["state"] == "prohibited"]
        self.assertTrue(prohibited, "the WSL cells vanished instead of being prohibited")
        for cell in prohibited:
            self.assertEqual(self.CONSTRAINT, cell["prohibition"])
        self.assertEqual(
            sorted(
                f"{cell['package']}/wsl2-ubuntu/{cell['gate']}" for cell in prohibited
            ),
            sorted(plan["prohibited_cells"]),
        )

    def test_a_prohibited_plan_still_validates(self) -> None:
        plan = self.plan(
            "claudine/lib/src/lib.rs", prohibitions={"wsl2-ubuntu": self.CONSTRAINT}
        )
        self.assertEqual([], schema.validate_resolved_plan(plan))

    def test_another_environment_is_untouched_by_the_constraint(self) -> None:
        plan = self.plan(
            "claudine/lib/src/lib.rs", prohibitions={"wsl2-ubuntu": self.CONSTRAINT}
        )
        elsewhere = [
            cell
            for cell in self.cells(plan)
            if cell["environment"] != "wsl2-ubuntu" and cell["state"] == "prohibited"
        ]
        self.assertEqual([], elsewhere)
        self.assertTrue(
            any(
                cell["execution"] == "execute"
                for cell in self.cells(plan)
                if cell["environment"] == "ubuntu-latest"
            )
        )

    def test_evidence_satisfies_a_constraint_instead_of_violating_it(self) -> None:
        # A cell the constraint forbids but evidence already covers is reused,
        # not prohibited: the constraint protects the host's time, and a reused
        # cell consumes none of it.
        plan = self.plan("claudine/lib/src/lib.rs")
        wsl_gates = {cell["gate"] for cell in self.wsl_cells(plan)}
        accepted = [
            {
                "package": "claudine",
                "environment": "wsl2-ubuntu",
                "gate": gate,
                "outcome": "pass",
                "origin": "prior-local",
            }
            for gate in sorted(wsl_gates)
        ]
        resolved = self.plan(
            "claudine/lib/src/lib.rs",
            accepted_cells=accepted,
            prohibitions={"wsl2-ubuntu": self.CONSTRAINT},
        )
        claudine_wsl = [
            cell
            for cell in self.wsl_cells(resolved)
            if cell["package"] == "claudine"
        ]
        self.assertTrue(claudine_wsl)
        for cell in claudine_wsl:
            self.assertEqual("reused", cell["state"])
        self.assertNotIn(
            "claudine/wsl2-ubuntu/L1",
            resolved["prohibited_cells"],
        )

    def test_no_constraint_leaves_the_plan_exactly_as_before(self) -> None:
        self.assertEqual(
            schema.canonical(self.plan("claudine/lib/src/lib.rs")),
            schema.canonical(self.plan("claudine/lib/src/lib.rs", prohibitions={})),
        )


class ResultCompletenessTests(PlannerFixture):
    """Spec §5: the machine-readable results survive `ci-verdict`'s removal.

    Once the global verdict job is gone, the only `ci-results` documents a run
    produces are the per-area slices `_area-ci.yml` uploads, one per entry in
    `scheduled_areas`. Their union is complete only if every cell the plan
    resolved belongs to a scheduled area — including the cells no runner will
    execute, which is precisely where a completeness hole would hide, because
    nothing red would appear when one went missing.
    """

    def scheduled(self, plan: dict) -> dict:
        return self.project(plan)

    def test_every_resolved_cell_belongs_to_a_scheduled_area(self) -> None:
        plans = {
            "two areas": self.plan("claudine/lib/src/lib.rs", "playa/lib/src/lib.rs"),
            "nested area": self.plan("claudine/rendezvous/core/src/lib.rs"),
            "full scope": self.plan(force_all=True),
        }
        for label, plan in plans.items():
            scheduled = set(self.scheduled(plan)["scheduled_areas"])
            orphaned = sorted(
                {
                    f"{cell['package']}/{cell['environment']}/{cell['gate']}"
                    f" in {cell['area']}"
                    for cell in self.cells(plan)
                    if cell["area"] not in scheduled
                }
            )
            self.assertEqual(
                [],
                orphaned,
                f"{label}: a cell whose area never fans out reaches no result slice",
            )

    def test_an_area_with_all_test_cells_reused_still_owns_a_result_slice(self) -> None:
        # Lint always executes, even when every test cell has prior evidence.
        # The area's slice must include those local-origin results alongside it.
        plan = self.plan("playa/cli/src/main.rs")
        playa_cells = [cell for cell in self.cells(plan) if cell["area"] == "playa"]
        self.assertTrue(playa_cells, "the fixture must select the playa area")
        accepted = [
            {
                "package": cell["package"],
                "environment": cell["environment"],
                "gate": cell["gate"],
                "outcome": "pass",
                "origin": "local",
            }
            for cell in playa_cells
        ]
        reused = self.plan("playa/cli/src/main.rs", accepted_cells=accepted)
        states = {
            cell["state"] for cell in self.cells(reused)
            if cell["area"] == "playa" and cell["gate"] != "lint"
        }
        self.assertEqual({"reused"}, states, "the fixture must reuse every test cell")
        lint = [
            cell
            for cell in self.cells(reused)
            if cell["gate"] == "lint" and cell["area"] == "playa"
        ]
        self.assertEqual(1, len(lint))
        self.assertEqual("pending", lint[0]["state"])
        self.assertEqual("ci", lint[0]["origin"])
        self.assertFalse(lint[0]["reusable"])

        scheduled = self.scheduled(reused)
        self.assertIn(
            "playa",
            scheduled["scheduled_areas"],
            "an area with reused tests must still fan out, or its results reach no slice",
        )
        rows = scheduled["area_rows"]["playa"]
        self.assertTrue(rows["lint"], "the area's lint cell still dispatches")
        for name in ("test", "check", "wsl"):
            self.assertEqual([], rows[name], f"no {name} runner may be scheduled for a reused cell")
            self.assertFalse(rows[f"has_{name}_rows"])

    def test_every_scheduled_area_has_an_artifact_safe_slice_name(self) -> None:
        # The slice artifact is `ci-results-<slug>`; a nested area name is not
        # a legal artifact name, and a collision would have two areas
        # overwriting one document.
        plan = self.plan(force_all=True)
        scheduled = self.scheduled(plan)
        slugs = scheduled["area_slugs"]
        self.assertEqual(sorted(scheduled["scheduled_areas"]), sorted(slugs))
        self.assertEqual(
            len(slugs), len(set(slugs.values())), "two areas share one slice name"
        )
        for area, slug in slugs.items():
            self.assertEqual(area.replace("/", "--"), slug)
            self.assertNotIn("/", f"ci-results-{slug}.json")


class BuildOwnershipTests(PlannerFixture):
    """Validation checkpoint 2 of `fixes/2026-09-12-single-os-compile/plan.md`.

    Every fixture runs the real planner against the real workspace, so a
    build key here is the key CI would compute for the same change.
    """

    #: Declares L1, L2, and browser, so its one compatible Linux configuration
    #: is demanded by more than one tier.
    THREE_TIER_PACKAGE = "biscuit-terminal"
    THREE_TIER_SOURCE = "biscuit-terminal/lib/src/lib.rs"

    def builds_of(self, plan: dict, package: str) -> dict[str, dict]:
        return {
            record["producer"]: record
            for record in plan["builds"]
            if record["package"] == package
        }

    def test_the_plan_is_valid_and_every_executing_tier_names_one_build(self) -> None:
        plan = self.plan(self.THREE_TIER_SOURCE)
        self.assertEqual([], schema.validate_resolved_plan(plan))
        for cell in plan["cells"]:
            executing_tier = (
                cell["execution"] == "execute" and cell["gate"] in schema.BUILD_GATES
            )
            self.assertEqual(
                executing_tier,
                "build" in cell,
                f"{cell['package']}/{cell['environment']}/{cell['gate']}",
            )

    def test_l1_and_browser_consumers_share_one_compatible_linux_key(self) -> None:
        # The specification's central claim: tiers whose only compile-time
        # difference is a runtime nextest filter compile once.
        plan = self.plan(self.THREE_TIER_SOURCE)
        keys = {
            (cell["environment"], cell["gate"]): cell["build"]
            for cell in plan["cells"]
            if cell["package"] == self.THREE_TIER_PACKAGE and "build" in cell
        }
        self.assertEqual(
            keys[("ubuntu-latest", "L1")],
            keys[("ubuntu-latest", "browser")],
            "L1 and browser differ only in a runtime filter and must share one build",
        )
        self.assertEqual(
            keys[("ubuntu-latest", "L1")],
            keys[("wsl2-ubuntu", "L1")],
            "the WSL2 guest consumes the Linux producer's archive",
        )

    def test_one_linux_build_still_yields_two_distinct_result_cells(self) -> None:
        # Spec section 5: a Linux pass is never WSL2 evidence.
        plan = self.plan(self.THREE_TIER_SOURCE)
        record = self.builds_of(plan, self.THREE_TIER_PACKAGE)["ubuntu-latest"]
        self.assertIn({"environment": "ubuntu-latest", "gate": "L1"}, record["consumers"])
        self.assertIn({"environment": "wsl2-ubuntu", "gate": "L1"}, record["consumers"])
        results = [
            (cell["environment"], cell["gate"])
            for cell in plan["cells"]
            if cell["package"] == self.THREE_TIER_PACKAGE and cell["gate"] == "L1"
        ]
        self.assertIn(("ubuntu-latest", "L1"), results)
        self.assertIn(("wsl2-ubuntu", "L1"), results)

    def test_each_native_producer_owns_exactly_one_key_for_the_package(self) -> None:
        plan = self.plan(self.THREE_TIER_SOURCE)
        owners = [
            record["producer"]
            for record in plan["builds"]
            if record["package"] == self.THREE_TIER_PACKAGE
        ]
        self.assertEqual(
            ["macos-latest", "ubuntu-latest", "windows-latest"], sorted(owners)
        )
        self.assertEqual(len(owners), len(set(owners)), "a key may have one owner only")

    def test_incompatible_target_abis_split_the_key(self) -> None:
        plan = self.plan(self.THREE_TIER_SOURCE)
        records = self.builds_of(plan, self.THREE_TIER_PACKAGE)
        keys = {name: record["key"] for name, record in records.items()}
        self.assertEqual(3, len(set(keys.values())), keys)
        self.assertNotIn(
            "wsl2-ubuntu", records["windows-latest"]["compatible_environments"]
        )

    def test_a_governed_gap_creates_no_consumer_demand(self) -> None:
        # Every L2 cell of this package is an accepted gap (its only backend is
        # a GUI emulator no runner hosts), so no build lists an L2 consumer.
        plan = self.plan(self.THREE_TIER_SOURCE)
        gaps = [
            cell
            for cell in plan["cells"]
            if cell["package"] == self.THREE_TIER_PACKAGE and cell["gate"] == "L2"
        ]
        self.assertTrue(gaps)
        self.assertTrue(all(cell["execution"] == "omit" for cell in gaps), gaps)
        self.assertEqual(
            [],
            [
                consumer
                for record in plan["builds"]
                for consumer in record["consumers"]
                if consumer["gate"] == "L2"
            ],
        )

    def test_an_all_reused_plan_schedules_no_owner(self) -> None:
        plan = self.plan(self.THREE_TIER_SOURCE)
        accepted = [
            {
                "package": cell["package"],
                "environment": cell["environment"],
                "gate": cell["gate"],
                "outcome": "pass",
                "evidence": {"ref": f"refs/notes/ci-local/{cell['environment']}"},
            }
            for cell in plan["cells"]
            if cell["execution"] == "execute" and cell["gate"] in schema.BUILD_GATES
        ]
        applied = self.apply(plan, accepted, [])
        self.assertEqual([], schema.validate_resolved_plan(applied))
        self.assertEqual([], applied["builds"], "a satisfied cell demands no compile")
        self.assertTrue(all("build" not in cell for cell in applied["cells"]))

    def test_evidence_for_one_environment_leaves_the_other_owners_standing(self) -> None:
        plan = self.plan(self.THREE_TIER_SOURCE)
        before = self.builds_of(plan, self.THREE_TIER_PACKAGE)
        applied = self.apply(
            plan,
            [
                {
                    "package": self.THREE_TIER_PACKAGE,
                    "environment": "macos-latest",
                    "gate": "L1",
                    "outcome": "pass",
                    "evidence": {"ref": "refs/notes/ci-local/macos-latest"},
                }
            ],
            [],
        )
        self.assertEqual([], schema.validate_resolved_plan(applied))
        after = self.builds_of(applied, self.THREE_TIER_PACKAGE)
        self.assertNotIn("macos-latest", after)
        self.assertEqual(
            {name: record["key"] for name, record in before.items() if name != "macos-latest"},
            {name: record["key"] for name, record in after.items()},
            "the overlay removes demand; it never recomputes a key",
        )

    def test_partial_evidence_shrinks_a_shared_records_consumer_list(self) -> None:
        plan = self.plan(self.THREE_TIER_SOURCE)
        applied = self.apply(
            plan,
            [
                {
                    "package": self.THREE_TIER_PACKAGE,
                    "environment": "wsl2-ubuntu",
                    "gate": "L1",
                    "outcome": "pass",
                    "evidence": {"ref": "refs/notes/ci-local/wsl2-ubuntu"},
                }
            ],
            [],
        )
        self.assertEqual([], schema.validate_resolved_plan(applied))
        record = self.builds_of(applied, self.THREE_TIER_PACKAGE)["ubuntu-latest"]
        self.assertNotIn({"environment": "wsl2-ubuntu", "gate": "L1"}, record["consumers"])
        self.assertIn({"environment": "ubuntu-latest", "gate": "L1"}, record["consumers"])

    def test_lint_and_check_cells_reference_no_build_and_keep_their_coverage(self) -> None:
        # Spec section 6: Clippy is another compiler driver and check-only
        # kinds may emit no executable, so neither consumes an archive.
        plan = self.plan(self.THREE_TIER_SOURCE)
        compile_gates = [
            cell for cell in plan["cells"] if cell["gate"] in ("lint", "check")
        ]
        self.assertTrue(compile_gates)
        for cell in compile_gates:
            self.assertNotIn("build", cell)
        checks = [cell for cell in compile_gates if cell["gate"] == "check"]
        self.assertTrue(checks, "the check cells must survive build derivation")
        self.assertTrue(all(cell["compile_coverage_from"] == "check" for cell in checks))

    def test_two_packages_get_two_keys_from_one_owner(self) -> None:
        plan = self.plan("claudine/lib/src/lib.rs", "playa/lib/src/lib.rs")
        linux = [
            record for record in plan["builds"] if record["producer"] == "ubuntu-latest"
        ]
        self.assertEqual(
            ["claudine", "playa"], sorted(record["package"] for record in linux)
        )
        self.assertEqual(
            2, len({record["key"] for record in linux}), "one key per package"
        )

    def test_a_different_identity_splits_the_key(self) -> None:
        # Each producer compiles for its own host and target, so one package's
        # records carry distinct identities, and each must carry its own key
        # rather than a silent union. The digest rule itself (XXH64 of the
        # canonical identity) is pinned in Rust: `biscuit_hash::planned_build_key`,
        # ci-planner's build-record tests, and the `ci-build key` contract.
        plan = self.plan(self.THREE_TIER_SOURCE)
        records = list(self.builds_of(plan, self.THREE_TIER_PACKAGE).values())
        self.assertGreater(len(records), 1, "the package compiles on more than one producer")
        for record in records:
            self.assertRegex(record["key"], r"^[0-9a-f]{16}$")
        self.assertEqual(
            len({schema.canonical(record["identity"]) for record in records}),
            len({record["key"] for record in records}),
            "one key per distinct identity",
        )

    def test_no_unchanged_reverse_dependent_becomes_an_owner_or_a_consumer(self) -> None:
        plan = self.plan("darkmatter/lib/src/lib.rs")
        reported = set(plan["reverse_dependencies"])
        self.assertTrue(reported)
        self.assertEqual(
            [],
            sorted({record["package"] for record in plan["builds"]} & reported),
            "a reported dependent must receive no build record",
        )
        areas = {record["area"] for record in plan["areas"]}
        owners = self.build_owners(plan)
        self.assertTrue(owners)
        for owner in owners:
            for package in owner["packages"]:
                entry = self.package_record(plan, package)
                self.assertIn(entry["area"], areas)

    def cutover(self, plan: dict) -> set:
        return archive_producers(plan["environments"])

    def test_the_owner_matrix_is_derived_only_from_the_final_plan(self) -> None:
        plan = self.plan(self.THREE_TIER_SOURCE)
        owners = self.build_owners(plan)
        cutover = self.cutover(plan)
        self.assertEqual(sorted(cutover), [owner["environment"] for owner in owners])
        runners = {
            environment["name"]: environment["runner"]
            for environment in plan["environments"]
        }
        for owner in owners:
            self.assertEqual(runners[owner["environment"]], owner["runner"])
        self.assertEqual(
            sorted(
                record["key"]
                for record in plan["builds"]
                if record["producer"] in cutover
            ),
            sorted(entry["key"] for owner in owners for entry in owner["builds"]),
            "every cut-over record reaches exactly one owner slice",
        )

    def test_every_native_producer_reaches_the_owner_matrix_after_the_cutover(
        self,
    ) -> None:
        # Phase 5's outcome, as a property of the two workflow-facing
        # projections rather than of a workflow condition: macOS and native
        # Windows own their archives exactly as Linux already did, each on its
        # own runner, and each package's matrix entry names all three.
        plan = self.plan(self.THREE_TIER_SOURCE)
        owners = {owner["environment"]: owner for owner in self.build_owners(plan)}
        self.assertEqual(
            ["macos-latest", "ubuntu-latest", "windows-latest"], sorted(owners)
        )
        self.assertEqual("macos-latest", owners["macos-latest"]["runner"])
        self.assertEqual("windows-latest", owners["windows-latest"]["runner"])

        records = self.builds_of(plan, self.THREE_TIER_PACKAGE)
        contracts = producer_contracts(plan, self.THREE_TIER_PACKAGE)
        self.assertEqual(
            sorted(record["key"] for record in records.values()),
            sorted({contract["build_key"] for contract in contracts.values()} - {""}),
            "every producer's record now reaches its package's consumers",
        )
        # The one pairing that must stay structurally impossible, restated where
        # the workflow reads it: the Windows consumer's artifact is the Windows
        # owner's, never the Linux one the WSL2 guest shares.
        windows = contracts[("windows-latest", "L1")]
        self.assertEqual("windows-latest", windows["build_producer"])
        self.assertEqual(records["windows-latest"]["artifact"], windows["build_artifact"])
        self.assertNotEqual(records["ubuntu-latest"]["artifact"], windows["build_artifact"])
        self.assertEqual(
            [{"environment": "windows-latest", "gate": "L1"}],
            records["windows-latest"]["consumers"],
        )

    def test_an_environment_that_owns_nothing_reaches_no_owner_job(self) -> None:
        # The archive-only guest is the one environment with no producer
        # contract. It consumes the Linux record and must never appear as an
        # owner, in the matrix or in a package's build references — which is
        # what would send a consumer looking for an artifact nobody uploads.
        plan = self.plan(self.THREE_TIER_SOURCE)
        owners = {owner["environment"] for owner in self.build_owners(plan)}
        self.assertNotIn("wsl2-ubuntu", owners)
        self.assertEqual(owners, self.cutover(plan))
        contracts = producer_contracts(plan, self.THREE_TIER_PACKAGE)
        self.assertEqual(
            set(),
            {contract["build_producer"] for contract in contracts.values()} - owners - {""},
            "a producer is handed only archives an owner will produce",
        )
        # And the guest's cells are still served: by the Linux record, as one of
        # its consumers.
        linux = next(
            record
            for record in plan["builds"]
            if record["package"] == self.THREE_TIER_PACKAGE
            and record["producer"] == "ubuntu-latest"
        )
        self.assertIn(
            "wsl2-ubuntu",
            {consumer["environment"] for consumer in linux["consumers"]},
        )

    def test_each_producer_is_handed_its_own_build_reference(self) -> None:
        plan = self.plan(self.THREE_TIER_SOURCE)
        cutover = self.cutover(plan)
        scheduled = [
            record
            for record in plan["builds"]
            if record["producer"] in cutover and record["package"] == self.THREE_TIER_PACKAGE
        ]
        self.assertTrue(scheduled)
        contracts = producer_contracts(plan, self.THREE_TIER_PACKAGE)
        for record in scheduled:
            for consumer in record["consumers"]:
                contract = contracts[(consumer["environment"], consumer["gate"])]
                self.assertEqual(record["key"], contract["build_key"], consumer)
                self.assertEqual(record["artifact"], contract["build_artifact"], consumer)
                self.assertEqual("true", contract["consumes_archive"], consumer)
        self.assertEqual(self.project(plan)["build_owners"], self.build_owners(plan))

    def test_the_owner_slices_flatten_to_the_workflow_matrix(self) -> None:
        plan = self.plan(self.THREE_TIER_SOURCE)
        scoped = self.project(plan)
        owners = scoped["build_owners"]
        slices = scoped["build_slices"]
        self.assertEqual(
            sorted(entry["artifact"] for owner in owners for entry in owner["builds"]),
            [entry["artifact"] for entry in slices],
            "one leg per record, in deterministic artifact order",
        )
        self.assertEqual(
            [entry["artifact"] for entry in slices], scoped["build_artifacts"]
        )
        self.assertEqual(
            {entry["artifact"]: entry["runner"] for entry in slices},
            scoped["build_runners"],
        )
        for entry in slices:
            self.assertEqual(
                f"build-{entry['package']}-{entry['producer']}-{entry['key']}",
                entry["artifact"],
            )
            self.assertTrue(entry["consumers"], "an owner leg exists only for demand")

    def test_an_owner_leg_carries_its_own_native_prerequisites(self) -> None:
        plan = self.plan(self.THREE_TIER_SOURCE)
        scoped = self.project(plan)
        for entry in scoped["build_slices"]:
            declared = self.package_record(plan, entry["package"])["native"]
            self.assertEqual(
                sorted(declared.get(entry["producer"], [])),
                entry["native"],
                "the leg installs the prerequisites of the compile it performs",
            )
        for owner in scoped["build_owners"]:
            self.assertEqual(
                sorted({name for build in owner["builds"] for name in build["native"]}),
                owner["native"],
                "the producer's union is the union of its records",
            )

    def test_one_linux_build_feeds_native_linux_and_the_wsl2_guest(self) -> None:
        # Validation checkpoint 4, as a property of the documents: one key, one
        # artifact, and one owner leg serving the native Linux tiers AND the
        # WSL2 guest — which keeps its own, separate result cell.
        plan = self.plan(self.THREE_TIER_SOURCE)
        record = self.builds_of(plan, self.THREE_TIER_PACKAGE)["ubuntu-latest"]
        consumers = {
            (entry["environment"], entry["gate"]) for entry in record["consumers"]
        }
        self.assertIn(("ubuntu-latest", "L1"), consumers)
        self.assertIn(("wsl2-ubuntu", "L1"), consumers)
        self.assertTrue(
            {gate for environment, gate in consumers if environment == "ubuntu-latest"}
            - {"L1"},
            "this fixture must also carry a Linux L2 or browser consumer",
        )
        self.assertEqual(
            {"ubuntu-latest", "wsl2-ubuntu"},
            {environment for environment, _ in consumers},
            "a Linux archive is consumed by exactly its own environment and its guest",
        )

        # The two environments reach the SAME artifact through the workflow
        # projections, and remain two distinct result cells.
        scoped = self.project(plan)
        contracts = producer_contracts(plan, self.THREE_TIER_PACKAGE)
        for cell in (("ubuntu-latest", "L1"), ("wsl2-ubuntu", "L1")):
            self.assertEqual(record["artifact"], contracts[cell]["build_artifact"], cell)
        self.assertEqual(
            [record["artifact"]],
            [
                slice_["artifact"]
                for slice_ in scoped["build_slices"]
                if slice_["package"] == self.THREE_TIER_PACKAGE
                and slice_["producer"] == "ubuntu-latest"
            ],
            "one owner leg, not one per consuming environment",
        )
        cells = {
            (cell["environment"], cell["gate"])
            for cell in plan["cells"]
            if cell["package"] == self.THREE_TIER_PACKAGE
            and cell.get("build") == record["key"]
        }
        self.assertEqual(consumers, cells)
        self.assertIn(("wsl2-ubuntu", "L1"), cells)
        self.assertIn(("ubuntu-latest", "L1"), cells)

    def test_a_documentation_change_schedules_no_owner_at_all(self) -> None:
        # A document no test reads: one a test reads schedules that test.
        plan = self.plan("docs/comment-quality.md")
        self.assertEqual([], plan["builds"])
        scoped = self.project(plan)
        self.assertEqual([], scoped["build_owners"])
        self.assertEqual([], scoped["build_slices"])
        self.assertEqual([], scoped["build_artifacts"])
        self.assertEqual({}, scoped["build_runners"])


class ScopeReceiptMigrationTests(PlannerFixture):
    """R9/AC10: the inventory bump costs exactly one scope-receipt miss.

    `SCOPE_RECEIPT_SCHEMA_VERSION` does not move. The miss comes from the
    receipt's embedded `plan_schema_version`, which is exactly what makes it a
    single rejection followed by one fresh calculation rather than an in-place
    upgrade of a document written against the previous generation.
    """

    def receipt(self, plan: dict, plan_schema_version: int) -> dict:
        projection = self.project(plan)
        return {
            "schema_version": schema.SCOPE_RECEIPT_SCHEMA_VERSION,
            "plan_schema_version": plan_schema_version,
            "base": plan["base"],
            "head": plan["head"],
            "tree": "d" * 40,
            "plan": plan,
            "scope": {
                name: projection[name] for name in schema.SCOPE_PROJECTION_FIELDS
            },
        }

    def test_a_version_2_scope_receipt_misses_once_with_scope_schema(self) -> None:
        plan = self.plan("docs/testing-strategy.md")
        problems = schema.validate_scope_receipt(self.receipt(plan, 2))
        if not problems:
            raise AssertionError(
                "a version-2 scope receipt must miss with scope-schema once "
                "the plan carries the change inventory; it validated cleanly"
            )
        self.assertTrue(
            problems[0].startswith("scope-schema:"),
            f"the miss must use the existing coded reason: {problems}",
        )
        # "One fresh calculation, never an in-place upgrade": the rejected
        # receipt's plan is left exactly as it was found, and the planner's own
        # answer is the current generation.
        self.assertEqual(2, self.receipt(plan, 2)["plan_schema_version"])
        self.assertEqual(
            schema.RESOLVED_PLAN_SCHEMA_VERSION, self.plan("docs/testing-strategy.md")["schema_version"]
        )

    def test_a_current_generation_scope_receipt_still_validates(self) -> None:
        # NOT pending, and the non-vacuity guard for the fixture above: the
        # rejection must come from the version comparison, not from a receipt
        # this fixture builds wrongly.
        plan = self.plan("docs/testing-strategy.md")
        receipt = self.receipt(plan, schema.RESOLVED_PLAN_SCHEMA_VERSION)
        self.assertEqual([], schema.validate_scope_receipt(receipt))

    def test_a_receipt_from_before_the_guard_scope_left_the_plan_misses_once(self) -> None:
        # The live migration case for the archive-path guard's full-tree scan:
        # a receipt the previous planner wrote carries a version-8 or -9 plan
        # that still holds `archive_guard`. It misses as `scope-schema` alone
        # and is left as found, never stripped and relabeled in place.
        for retired in (8, 9):
            with self.subTest(retired=retired):
                receipt = self.receipt(self.plan("docs/testing-strategy.md"), retired)
                receipt["plan"]["schema_version"] = retired
                receipt["plan"]["archive_guard"] = {"selected": False, "reason": "previous generation"}
                problems = schema.validate_scope_receipt(receipt)
                self.assertEqual(1, len(problems), problems)
                self.assertTrue(problems[0].startswith("scope-schema:"), problems)
                self.assertEqual(retired, receipt["plan"]["schema_version"])
                self.assertIn("archive_guard", receipt["plan"])


class ChangeInventoryEndToEndTests(PlannerFixture):
    """AC10 through the shipped planner and its normal invocation path.

    ci-planner's own unit tests build a synthetic workspace. These run the `ci-planner` binary through the `select` and `apply`
    commands `ci.yml` and `just/ci-local.just` invoke, against the real checkout, so a change that only works in a temporary tree
    is still caught.
    """

    #: One real path per bucket. `tools/test-toolkit` is deliberate: it gates
    #: nothing, so R8's "the two are allowed to disagree" is exercised by real
    #: policy rather than by a fixture arranged to produce it.
    FILES = {
        "configuration": ".github/ci/environments.json",
        "documentation": "docs/testing-strategy.md",
        "source": "tools/test-toolkit/src/lib.rs",
        "other": "LICENSE",
    }

    def run_planner(self, *args: str) -> dict:
        return json.loads(self.planner.run(*args[:1], "--resolved-plan", *args[1:]))

    def test_main_failure_decision_removes_only_its_producer_and_round_trips(self) -> None:
        plan = self.plan("queue/cli/src/main.rs")
        plan["event"] = "push"
        plan["head"] = "1" * 40
        cell = next(cell for cell in plan["cells"] if cell["package"] == "queue-cli"
                    and cell["gate"] == "L1" and cell["environment"] == "ubuntu-latest")
        coords = {field: cell[field] for field in ("package", "environment", "gate")}
        failure = {
            **coords, "outcome": "fail", "origin": "local", "reason": "verified failing observation",
            "evidence": {"ref": "r2:rb/main/queue#observed", "observation": "observed", "commit": "1" * 40},
        }
        text = schema.canonical(plan)
        decision = {
            "kind": "decision", "schema_version": 1, "scope": "main", "head": plan["head"],
            "plan_sha256": schema.identity(text), "known_failures": [failure],
        }
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            carried, evidence, output = (root / name for name in ("plan.json", "decision.json", "applied.json"))
            carried.write_text(text, encoding="utf-8")
            evidence.write_text(schema.canonical(decision), encoding="utf-8")
            applied = self.run_planner(
                "apply", "--selection", str(carried), "--failure-decision", str(evidence), "--plan-out", str(output)
            )
            self.assertEqual(schema.canonical(applied), output.read_text(encoding="utf-8"))
            self.assertEqual([], schema.validate_resolved_plan(applied))
            record = next(cell for cell in applied["cells"] if all(cell[key] == value for key, value in coords.items()))
            self.assertEqual(("omit", "known-failure"), (record["execution"], record["state"]))
            self.assertEqual(failure, record["evidence"])
            self.assertNotIn(("ubuntu-latest", "L1"), producer_contracts(applied, "queue-cli"))
            self.assertIn(("macos-latest", "L1"), producer_contracts(applied, "queue-cli"))
            self.assertTrue(any(package["package"] == "queue-cli" and package["gates"] for package in applied["packages"]))
            reread = self.run_planner("apply", "--selection", str(output))
            self.assertEqual(schema.canonical(applied), schema.canonical(reread))
            for invalid in (None, 1, [], [{"reason": None}], [failure, 1], [failure, failure]):
                with self.subTest(known_failures=invalid):
                    candidate = {**decision, "known_failures": invalid}
                    evidence.write_text(schema.canonical(candidate), encoding="utf-8")
                    apply = ("apply", "--selection", str(carried), "--failure-decision", str(evidence))
                    if invalid == []:
                        self.assertEqual(text, schema.canonical(self.run_planner(*apply)))
                    else:
                        with self.assertRaisesRegex(PlannerError, "/known_failures"):
                            self.run_planner(*apply)
            evidence.write_text(schema.canonical({**decision, "plan_sha256": "0" * 64}), encoding="utf-8")
            with self.assertRaisesRegex(PlannerError, "this exact main plan"):
                self.run_planner("apply", "--selection", str(carried), "--failure-decision", str(evidence))

    def test_the_cli_buckets_the_real_paths_it_was_handed(self) -> None:
        plan = self.run_planner("select", "--", *self.FILES.values())
        self.assertEqual([], schema.validate_resolved_plan(plan))
        self.assertEqual(schema.RESOLVED_PLAN_SCHEMA_VERSION, plan["schema_version"])
        inventory = plan["change_inventory"]
        self.assertIs(True, inventory["diff_available"])
        for bucket, path in self.FILES.items():
            self.assertEqual([path], inventory["paths"][bucket])
            self.assertEqual(1, inventory["counts"][bucket])
        self.assertEqual(len(self.FILES), inventory["counts"]["total"])

    def test_the_cli_records_no_diff_inventory_for_a_full_scope_run(self) -> None:
        inventory = self.run_planner("select", "--all")["change_inventory"]
        self.assertIs(False, inventory["diff_available"])
        self.assertTrue(inventory["reason"])
        self.assertNotIn("paths", inventory)
        self.assertNotIn("counts", inventory)

    def test_the_inventory_survives_a_persist_read_persist_cycle(self) -> None:
        # The plan is persisted twice on the receipt path: `--plan-out` writes
        # it, the hook stores it in a Git note, and CI reads it back and applies
        # evidence to it. The inventory describes what changed, which evidence
        # cannot alter, so it must reach the fan-out byte-identical.
        first = schema.canonical(self.plan(*self.FILES.values()))
        applied = self.apply(json.loads(first), [], [])
        second = schema.canonical(applied)
        third = schema.canonical(self.apply(json.loads(second), [], []))
        self.assertEqual(
            json.loads(first)["change_inventory"],
            json.loads(second)["change_inventory"],
        )
        self.assertEqual(second, third)

    def test_the_inventory_disagrees_with_change_class_where_the_truth_does(
        self,
    ) -> None:
        # R8: the two answer different questions. `rustfmt.toml` selects no
        # gating package, so the class is `documentation`; the path is plainly
        # `configuration`, and a reader seeing both is seeing the truth.
        plan = self.plan("rustfmt.toml")
        self.assertEqual("documentation", plan["change_class"])
        self.assertEqual(
            ["rustfmt.toml"], plan["change_inventory"]["paths"]["configuration"]
        )
        self.assertEqual([], plan["change_inventory"]["paths"]["documentation"])


class RowAdapterOracleTests(PlannerFixture):
    """Contracts for the area-local row adapter.

    The plan's `rows` member is `{area: {test: [...], check: [...], lint: [...],
    wsl: [...], has_test_rows: bool, has_check_rows: bool, has_lint_rows: bool,
    has_wsl_rows: bool}}`, derived only from the final resolved plan; the
    fixtures read it as `ci-planner project --resolved-plan` recomputes it. A
    row is `{package, gate, environment, runner}` in exactly that key order
    (ruling R1) and nothing else. An executing cell's row goes to `wsl` when
    its environment is `wsl2-ubuntu`, to `check` or `lint` by its gate, and to
    `test` otherwise (native L1/L2/browser).
    """

    ROW_ORACLE = "the plan carries no row adapter"
    ROW_SETS = ("test", "check", "lint", "wsl")
    ROW_KEYS = ["package", "gate", "environment", "runner"]

    def row_sets(self, plan: dict) -> dict:
        # Recomputed by `ci-planner project`, so a synthesized plan's rows come
        # from its cells rather than from the `rows` it was copied with.
        rows = self.planner.project(plan, resolved=True).get("rows")
        if rows is None:
            raise AssertionError(f"{self.ROW_ORACLE}: the recomputed plan has no `rows`")
        self.assertIsInstance(rows, dict)
        return rows

    def row_key(self, row: dict) -> tuple[str, str, str]:
        return (row["package"], row["environment"], row["gate"])

    def expected_set(self, cell: dict) -> str:
        if cell["environment"] == "wsl2-ubuntu":
            return "wsl"
        if cell["gate"] in ("check", "lint"):
            return cell["gate"]
        return "test"

    def corpus(self) -> dict[str, dict]:
        """The Phase 1 corpus shapes (spikes/plans/README.md), planned live.

        Produced by the real planner on the real workspace rather than loaded
        from the frozen files, so the oracles stay meaningful after the schema
        moves to version 5 and the frozen files become the previous
        generation.
        """
        everything = self.plan(force_all=True)
        executing = [
            cell for cell in everything["cells"] if cell["execution"] == "execute"
        ]

        def accepted(cells: list[dict]) -> list[dict]:
            return [
                {
                    "package": cell["package"],
                    "environment": cell["environment"],
                    "gate": cell["gate"],
                    "origin": "local",
                    "outcome": "pass",
                    "evidence": {
                        "ref": f"refs/notes/ci-local/{cell['environment']}"
                    },
                }
                for cell in cells
            ]

        return {
            "pr": self.plan("biscuit-hash/lib/src/lib.rs"),
            "all": everything,
            "all-reused": self.plan(
                force_all=True, accepted_cells=accepted(executing)
            ),
            "mixed": self.plan(
                force_all=True,
                accepted_cells=accepted(
                    cell
                    for cell in executing
                    if cell["environment"] == "wsl2-ubuntu" and cell["gate"] == "L1"
                ),
            ),
            "nightly": self.plan(force_all=True, event="schedule"),
            "prohibited": self.plan(
                force_all=True,
                prohibitions={
                    "wsl2-ubuntu": {
                        "owner": "ken",
                        "reason": "spike: prohibit the WSL2 leg to shape the corpus",
                        "expiry": "2027-12-31",
                        "source": "current.json",
                    }
                },
            ),
        }

    def assert_partitions_executing_cells(self, plan: dict) -> None:
        rows = self.row_sets(plan)
        environments = {
            entry["name"]: entry for entry in plan["environments"]
        }
        packages = {entry["package"]: entry for entry in plan["packages"]}
        executing = {
            (cell["package"], cell["environment"], cell["gate"]): cell
            for cell in plan["cells"]
            if cell["execution"] == "execute"
        }

        self.assertEqual(
            sorted({entry["area"] for entry in plan["areas"]}),
            sorted(rows),
            "every selected area appears in the row document, executing or not",
        )
        observed: dict[tuple[str, str, str], str] = {}
        for area, document in sorted(rows.items()):
            for name in self.ROW_SETS:
                self.assertIn(name, document, f"area {area} lacks its {name} row set")
                flag = document.get(f"has_{name}_rows")
                self.assertIsInstance(
                    flag,
                    bool,
                    f"area {area} lacks its scalar has_{name}_rows guard",
                )
                self.assertEqual(
                    bool(document[name]),
                    flag,
                    f"area {area} has_{name}_rows is true exactly when the "
                    f"{name} row set is nonempty",
                )
                for row in document[name]:
                    self.assertEqual(
                        self.ROW_KEYS,
                        list(row),
                        f"a row carries exactly the dispatch keys, in R1's "
                        f"order: {row}",
                    )
                    key = self.row_key(row)
                    self.assertNotIn(
                        key,
                        observed,
                        f"row key {key} appears in both {observed.get(key)} and "
                        f"{area}/{name}; one executing cell is exactly one row",
                    )
                    observed[key] = f"{area}/{name}"
                    self.assertIn(
                        key,
                        executing,
                        f"{area}/{name} carries a row no executing cell backs: "
                        f"{row}",
                    )
                    self.assertEqual(
                        area,
                        packages[row["package"]]["area"],
                        "a row is dispatched inside its package's area",
                    )
                    self.assertEqual(
                        environments[row["environment"]]["runner"],
                        row["runner"],
                        "the runner comes from the plan's environment table",
                    )
                    self.assertEqual(
                        name,
                        self.expected_set(executing[key]),
                        f"{key} landed in {name} but belongs in "
                        f"{self.expected_set(executing[key])}",
                    )

        self.assertEqual(
            sorted(executing),
            sorted(observed),
            "the four row sets partition the plan's executing cells exactly",
        )
        # Reused, accepted-gap, prohibited, and deferred work produces no row:
        # everything not executing is absent, not merely outnumbered.
        for cell in plan["cells"]:
            if cell["execution"] != "execute":
                self.assertNotIn(
                    (cell["package"], cell["environment"], cell["gate"]),
                    observed,
                    f"a {cell['execution']}/{cell['state']} cell created a row",
                )

    def test_the_four_row_sets_partition_the_executing_cells_for_each_corpus_shape(
        self,
    ) -> None:
        # Not `subTest`: its failures are recorded by the harness rather than
        # raised, so the pending wrapper could not see them. Every failing
        # shape is named in one raised assertion instead.
        problems = []
        for name, plan in self.corpus().items():
            try:
                self.assert_partitions_executing_cells(plan)
            except AssertionError as failure:
                problems.append(f"{name}: {failure}")
        if problems:
            raise AssertionError("\n".join(problems))

    def test_a_wsl2_row_never_appears_in_the_native_test_set(self) -> None:
        for name, plan in self.corpus().items():
            rows = self.row_sets(plan)
            for area, document in rows.items():
                for row in document["test"]:
                    self.assertNotEqual(
                        "wsl2-ubuntu",
                        row["environment"],
                        f"{area}'s native test set carries the WSL2 row {row}; "
                        "the guest is dispatched through the wsl set alone",
                    )
                for row in document["wsl"]:
                    self.assertEqual(
                        "wsl2-ubuntu",
                        row["environment"],
                        f"{area}'s wsl set carries the native row {row}",
                    )

    def test_an_area_with_zero_executing_cells_still_appears(self) -> None:
        # The gap-only shape from the Phase 1 corpus: derived, as
        # `spikes/plans/README.md` records, by keeping only the accepted-gap
        # cells, the areas and packages that own them, and no builds. No real
        # plan is gap-only today (lint never reuses), so the shape is
        # synthesized on purpose: it is the all-reused-or-gap area whose audit,
        # slice, and publisher must survive with no execution call at all.
        everything = self.plan(force_all=True)
        gap_cells = [
            cell for cell in everything["cells"] if cell["state"] == "accepted-gap"
        ]
        gap_packages = sorted({cell["package"] for cell in gap_cells})
        document = {
            **everything,
            "cells": gap_cells,
            "packages": [
                entry
                for entry in everything["packages"]
                if entry["package"] in gap_packages
            ],
            "builds": [],
            "job_estimate": 0,
        }
        self.assertEqual(
            [],
            schema.validate_resolved_plan(document),
            "the gap-only trim must stay a valid plan, or the fixture is "
            "testing a document the planner would never write",
        )
        self.assertTrue(gap_cells, "the full-workspace plan carries no gap cells")

        rows = self.row_sets(document)
        scheduled = self.project(document)["scheduled_areas"]
        for area in scheduled:
            self.assertIn(area, rows, "a gap-only area keeps its row document")
            for name in self.ROW_SETS:
                self.assertEqual(
                    [], rows[area][name], f"a gap-only area schedules no {name} rows"
                )
                self.assertIs(False, rows[area][f"has_{name}_rows"])


class RowSetBoundaryTests(PlannerFixture):
    """The four inputs one area hands its execution call partition its cells.

    The boundary, not the adapter: `RowAdapterOracleTests` proves the plan's
    `rows` itself, and this proves that what `_area-ci.yml` actually FORWARDS is the
    same four sets — read out of the shipped YAML rather than restated here, so
    a forwarding expression that started naming the wrong key fails.
    """

    AREA_WORKFLOW = ROOT / ".github" / "workflows" / "_area-ci.yml"
    EXECUTION_WORKFLOW = ROOT / ".github" / "workflows" / "_package-ci.yml"

    def forwarded_sets(self) -> dict[str, str]:
        """`{input name: row-set key}`, read from the area workflow's `with:`."""
        source = self.AREA_WORKFLOW.read_text(encoding="utf-8")
        forwarded = {}
        for match in re.finditer(
            r"^      ([a-z]+)-rows: \$\{\{ toJSON\(fromJSON\(inputs\.rows\)\.([a-z]+)\) \}\}$",
            source,
            re.M,
        ):
            forwarded[f"{match.group(1)}-rows"] = match.group(2)
        return forwarded

    def expanded_inputs(self) -> dict[str, str]:
        """`{input name: matrix key}` for each row set the execution workflow expands."""
        source = self.EXECUTION_WORKFLOW.read_text(encoding="utf-8")
        return {
            match.group(1): match.group(1)
            for match in re.finditer(
                r"^        include: \$\{\{ fromJSON\(inputs\.([a-z-]+)\) \}\}$",
                source,
                re.M,
            )
        }

    def test_the_area_forwards_exactly_the_four_sets_the_execution_workflow_expands(
        self,
    ) -> None:
        forwarded = self.forwarded_sets()
        self.assertEqual(
            {"test-rows", "check-rows", "lint-rows", "wsl-rows"},
            set(forwarded),
            "the area must forward one input per row set and no others",
        )
        self.assertEqual(
            set(forwarded),
            set(self.expanded_inputs()),
            "every forwarded row set must be expanded, and every expanded one "
            "must be forwarded; a set nobody expands is work nothing dispatches",
        )
        self.assertEqual(
            sorted(schema.ROW_SET_NAMES),
            sorted(forwarded.values()),
            "the forwarded keys must be the planner's own row-set names",
        )

    def test_the_forwarded_inputs_partition_the_areas_executing_cells(self) -> None:
        # Read from the PLAN, as the workflow does: the rows are serialized
        # into `scope.json`, expanded by GitHub, and each row is then joined
        # back to a cell. Nothing recomputes the partition downstream.
        plan = self.plan(force_all=True)
        rows = plan["rows"]
        forwarded = self.forwarded_sets()
        executing: dict[str, set] = {}
        for cell in plan["cells"]:
            if cell["execution"] == "execute":
                executing.setdefault(cell["area"], set()).add(
                    (cell["package"], cell["environment"], cell["gate"])
                )
        self.assertTrue(executing, "the full-workspace plan executes nothing")

        for area, document in sorted(rows.items()):
            dispatched: list[tuple[str, str, str]] = []
            for key in forwarded.values():
                dispatched.extend(
                    (row["package"], row["environment"], row["gate"])
                    for row in document[key]
                )
            self.assertEqual(
                len(dispatched),
                len(set(dispatched)),
                f"area {area} dispatches a duplicate cell key across its four inputs",
            )
            self.assertEqual(
                executing.get(area, set()),
                set(dispatched),
                f"area {area}: the four forwarded inputs must equal its "
                "executing cells exactly — no dropped, invented, or altered row",
            )

    def test_a_dropped_row_set_is_visible_as_missing_coverage(self) -> None:
        # Non-vacuity: the partition check above must be able to fail. Dropping
        # one forwarded input is exactly the PR #76 defect this feature exists
        # to remove.
        plan = self.plan(force_all=True)
        rows = plan["rows"]
        area = next(
            area
            for area, document in rows.items()
            if document["test"] and document["lint"]
        )
        without_lint = [
            (row["package"], row["environment"], row["gate"])
            for key in ("test", "check", "wsl")
            for row in rows[area][key]
        ]
        executing = {
            (cell["package"], cell["environment"], cell["gate"])
            for cell in plan["cells"]
            if cell["execution"] == "execute" and cell["area"] == area
        }
        self.assertNotEqual(executing, set(without_lint))


class CellContractTests(PlannerFixture):
    """`scripts/ci/cell_contract.py`: the one reader every producer job uses.

    Driven as a SUBPROCESS, never as a module: the tool crosses a CLI boundary
    (exit status, stderr, an appended `$GITHUB_OUTPUT` file) and that boundary
    is what the workflow depends on. Every plan here is real planner output.
    """

    TOOL = ROOT / "scripts" / "ci" / "cell_contract.py"

    @classmethod
    def setUpClass(cls) -> None:
        super().setUpClass()
        cls.workspace_plan = cls().plan(force_all=True)

    def run_tool(
        self, plan: dict, row: dict | str, head: str | None = None
    ) -> tuple[int, dict[str, str], str]:
        """Run the shipped tool and read back what it published."""
        directory = Path(self.enterContext(tempfile.TemporaryDirectory()))
        plan_path = directory / "resolved-plan.json"
        plan_path.write_text(schema.canonical(plan), encoding="utf-8")
        output = directory / "github-output"
        output.touch()
        completed = subprocess.run(
            [
                sys.executable,
                str(self.TOOL),
                "--plan",
                str(plan_path),
                "--row",
                row if isinstance(row, str) else json.dumps(row),
                "--head",
                plan["head"] if head is None else head,
                "--github-output",
                str(output),
            ],
            capture_output=True,
            text=True,
        )
        published = {}
        for line in output.read_text(encoding="utf-8").splitlines():
            key, _, value = line.partition("=")
            published[key] = value
        return completed.returncode, published, completed.stderr

    def a_row(self, plan: dict, name: str) -> dict:
        """One dispatch row of the given set, from the real adapter."""
        for _, document in sorted(plan["rows"].items()):
            if document[name]:
                return document[name][0]
        raise AssertionError(f"the full-workspace plan dispatches no {name} rows")

    def assert_refused(self, code: str, stderr: str, published: dict) -> None:
        self.assertIn(
            code,
            schema.CELL_CONTRACT_REJECTIONS,
            "every refusal is a declared code, not free prose",
        )
        self.assertIn(code, stderr, stderr)
        self.assertEqual(
            {}, published, "a refused row publishes no contract at all"
        )

    def test_every_dispatched_row_resolves_to_its_own_cell(self) -> None:
        plan = self.workspace_plan
        rows = plan["rows"]
        # One representative per (set, gate) pair rather than all 374: the
        # tool is a subprocess and the partition itself is proved above.
        sampled: dict[tuple[str, str], dict] = {}
        for document in rows.values():
            for name in ("test", "check", "lint", "wsl"):
                for row in document[name]:
                    sampled.setdefault((name, row["gate"]), row)
        self.assertTrue(sampled, "the full-workspace plan dispatches no rows")
        for (name, gate), row in sorted(sampled.items()):
            code, published, stderr = self.run_tool(plan, row)
            self.assertEqual(0, code, f"{name}/{gate}: {stderr}")
            self.assertEqual(
                f"{row['package']}/{row['environment']}/{row['gate']}",
                published["cell"],
                "the contract names the cell the row dispatched",
            )
            for field in ("package", "gate", "environment", "runner"):
                self.assertEqual(row[field], published[field])

    def test_the_contract_carries_the_execution_inputs_the_job_needs(self) -> None:
        plan = self.workspace_plan
        row = self.a_row(plan, "test")
        code, published, stderr = self.run_tool(plan, row)
        self.assertEqual(0, code, stderr)
        package = next(
            entry for entry in plan["packages"] if entry["package"] == row["package"]
        )
        cell = next(
            entry
            for entry in plan["cells"]
            if (entry["package"], entry["environment"], entry["gate"])
            == (row["package"], row["environment"], row["gate"])
        )
        self.assertEqual(package["test_args"], published["test_args"])
        self.assertEqual(package["check_args"], published["check_args"])
        self.assertEqual(json.dumps(package["runner_tools"]), published["runner_tools"])
        # `backends` is what THIS cell must prove (the plan's hostable subset);
        # the package-wide declaration rides along for the coverage summary.
        self.assertEqual(json.dumps(cell.get("backends", [])), published["backends"])
        self.assertEqual(
            json.dumps(package["l2_backends"]), published["declared_backends"]
        )
        self.assertEqual(cell["profile"], published["profile"])
        self.assertEqual(
            {"L1": "_test", "L2": "_test_l2", "browser": "_test_browser"}[row["gate"]],
            published["recipe"],
        )
        self.assertEqual(cell["build"], published["build_key"])
        self.assertTrue(published["build_artifact"])
        self.assertEqual("true", published["consumes_archive"])
        self.assertEqual("true", published["cargo_work"])
        self.assertEqual("true", published["requires_nextest"])

    def test_the_result_artifact_names_are_derived_once(self) -> None:
        plan = self.workspace_plan
        for name in ("test", "check", "lint", "wsl"):
            row = self.a_row(plan, name)
            code, published, stderr = self.run_tool(plan, row)
            self.assertEqual(0, code, stderr)
            gate, package, environment = (
                row["gate"],
                row["package"],
                row["environment"],
            )
            # `ci-rollup` keys a status by TIER, and the lint cell's status has
            # never carried an environment — the one asymmetry in the names.
            self.assertEqual(
                f"status-{package}-lint"
                if gate == "lint"
                else f"status-{package}-{gate}-{environment}",
                published["status_artifact"],
            )
            self.assertEqual(
                f"junit-{package}-{gate}-{environment}", published["junit_artifact"]
            )
            self.assertEqual(
                f"completion-{package}-{gate}-{environment}",
                published["completion_artifact"],
            )

    def test_a_check_row_carries_its_dependent_seam_and_no_recipe(self) -> None:
        # A PR-shaped plan, not the full workspace: the dependent seam exists
        # only where a reverse dependency was NOT selected, which a
        # force-everything plan never produces.
        plan = self.plan("biscuit-hash/lib/src/lib.rs")
        rows = plan["rows"]
        row = next(
            row
            for document in rows.values()
            for row in document["check"]
            if next(
                entry
                for entry in plan["packages"]
                if entry["package"] == row["package"]
            ).get("dependent_seam")
        )
        seam = next(
            entry for entry in plan["packages"] if entry["package"] == row["package"]
        )["dependent_seam"]
        code, published, stderr = self.run_tool(plan, row)
        self.assertEqual(0, code, stderr)
        self.assertEqual(seam["check_args"], published["dependents_check_args"])
        self.assertEqual(json.dumps(seam["dependents"]), published["dependents"])
        self.assertEqual(json.dumps(seam["native"]), published["dependents_native"])
        self.assertEqual("", published["recipe"], "a check gate drives no nextest")
        self.assertEqual("", published["profile"])
        self.assertEqual("", published["build_key"], "check compiles in place")

    def test_a_guest_row_takes_the_linux_native_prerequisites(self) -> None:
        plan = self.workspace_plan
        rows = plan["rows"]
        row = next(
            row
            for document in rows.values()
            for row in document["wsl"]
            if next(
                entry
                for entry in plan["packages"]
                if entry["package"] == row["package"]
            )["native"].get("ubuntu-latest")
        )
        expected = next(
            entry for entry in plan["packages"] if entry["package"] == row["package"]
        )["native"]["ubuntu-latest"]
        code, published, stderr = self.run_tool(plan, row)
        self.assertEqual(0, code, stderr)
        self.assertEqual("windows-latest", published["runner"])
        self.assertEqual("wsl2-ubuntu", published["environment"])
        self.assertEqual(
            json.dumps(expected),
            published["native_packages"],
            "a WSL2 guest IS Linux and consumes the environment's native_key "
            "list, never the Windows runner's — as a JSON array, because a "
            "package name is an opaque literal and word-splitting one would "
            "corrupt anything carrying a space or a glob character",
        )
        self.assertEqual(
            "x86_64-unknown-linux-gnu",
            published["target"],
            "an archive-only environment declares no target of its own; the "
            "binaries it runs were compiled for the producer's",
        )

    def test_a_native_row_reports_its_own_execution_target(self) -> None:
        plan = self.workspace_plan
        targets = {
            entry["name"]: (entry.get("build") or {}).get("target")
            for entry in plan["environments"]
        }
        for name in ("test", "check", "lint"):
            row = self.a_row(plan, name)
            code, published, stderr = self.run_tool(plan, row)
            self.assertEqual(0, code, stderr)
            self.assertEqual(targets[row["environment"]], published["target"])

    def test_a_row_for_a_cell_the_plan_does_not_carry_is_refused(self) -> None:
        plan = self.workspace_plan
        row = dict(self.a_row(plan, "test"), package="no-such-package")
        code, published, stderr = self.run_tool(plan, row)
        self.assertEqual(1, code)
        self.assert_refused("cell-contract-unknown", stderr, published)

    def test_a_duplicated_cell_is_refused_rather_than_taking_the_first(self) -> None:
        plan = self.workspace_plan
        row = self.a_row(plan, "test")
        cell = next(
            entry
            for entry in plan["cells"]
            if (entry["package"], entry["environment"], entry["gate"])
            == (row["package"], row["environment"], row["gate"])
        )
        corrupted = {**plan, "cells": [*plan["cells"], copy.deepcopy(cell)]}
        code, published, stderr = self.run_tool(corrupted, row)
        self.assertEqual(1, code)
        self.assert_refused("cell-contract-duplicate", stderr, published)

    def test_a_row_for_a_reused_cell_is_refused(self) -> None:
        plan = self.workspace_plan
        row = self.a_row(plan, "test")
        cells = []
        for cell in plan["cells"]:
            key = (cell["package"], cell["environment"], cell["gate"])
            if key == (row["package"], row["environment"], row["gate"]):
                cell = {**cell, "execution": "reuse", "state": "reused"}
            cells.append(cell)
        code, published, stderr = self.run_tool({**plan, "cells": cells}, row)
        self.assertEqual(1, code)
        self.assert_refused("cell-contract-not-executing", stderr, published)

    def test_a_row_dispatched_to_the_wrong_runner_is_refused(self) -> None:
        plan = self.workspace_plan
        row = dict(self.a_row(plan, "wsl"), runner="ubuntu-latest")
        code, published, stderr = self.run_tool(plan, row)
        self.assertEqual(1, code)
        self.assert_refused("cell-contract-mismatch", stderr, published)

    def test_a_row_naming_an_unknown_environment_is_refused(self) -> None:
        plan = self.workspace_plan
        row = dict(self.a_row(plan, "test"), environment="freebsd-latest")
        code, published, stderr = self.run_tool(plan, row)
        self.assertEqual(1, code)
        # Unknown to the cells first: the message names the cell key, which is
        # what a reader needs before the environment table is even consulted.
        self.assert_refused("cell-contract-unknown", stderr, published)

    def test_a_plan_resolved_for_another_revision_is_refused(self) -> None:
        plan = self.workspace_plan
        row = self.a_row(plan, "test")
        code, published, stderr = self.run_tool(plan, row, head="c0ffee" + "0" * 34)
        self.assertEqual(1, code)
        self.assert_refused("cell-contract-head", stderr, published)

    def test_a_malformed_row_is_refused_rather_than_defaulted(self) -> None:
        plan = self.workspace_plan
        for spelling in ("not json", "[]", '{"package": "repo-deps"}', "{}"):
            code, published, stderr = self.run_tool(plan, spelling)
            self.assertEqual(1, code, spelling)
            self.assert_refused("cell-contract-row", stderr, published)

    def test_a_dangling_build_reference_stops_the_job(self) -> None:
        plan = self.workspace_plan
        row = self.a_row(plan, "test")
        code, published, stderr = self.run_tool(
            {**plan, "builds": []},
            row,
        )
        self.assertEqual(1, code)
        self.assert_refused("cell-contract-build", stderr, published)

    # --- the Bash-only route: explicit Cargo and archive decisions ----------

    def row_of(self, plan: dict, package: str, environment: str, gate: str) -> dict:
        """The dispatch row the planner derived for one cell."""
        for document in plan["rows"].values():
            for name in ("test", "check", "lint", "wsl"):
                for row in document[name]:
                    if (row["package"], row["environment"], row["gate"]) == (package, environment, gate):
                        return row
        raise AssertionError(f"the plan dispatches no row {package}/{environment}/{gate}")

    def assert_bash_only(self, published: dict) -> None:
        """A row with no Cargo work: no toolchain, archive, nextest, or native library."""
        for name in ("cargo_work", "requires_toolchain", "requires_nextest", "consumes_archive",
                     "build_key", "build_producer", "build_artifact", "profile"):
            self.assertEqual("", published[name], name)
        self.assertEqual("[]", published["native_packages"])
        self.assertEqual("[]", published["target_kinds"])
        self.assertEqual("true", published["companions_only"])
        self.assertEqual("true", published["maintenance"])
        self.assertEqual('["sweep"]', published["companion_suites"])

    def test_a_companion_only_test_row_names_no_cargo_work(self) -> None:
        # A pull request: the one event that plans macOS.
        plan = self.plan("scripts/sweep.sh", event="pull_request")
        self.assertEqual([], plan["builds"])
        for environment in ("ubuntu-latest", "macos-latest"):
            with self.subTest(environment=environment):
                code, published, stderr = self.run_tool(plan, self.row_of(plan, "repo-deps", environment, "L1"))
                self.assertEqual(0, code, stderr)
                self.assert_bash_only(published)

    def test_a_companion_only_wsl2_row_needs_no_build_and_no_producer(self) -> None:
        plan = self.plan("scripts/sweep.sh", event="push")
        row = self.row_of(plan, "repo-deps", "wsl2-ubuntu", "L1")
        self.assertIn(row, plan["rows"]["root"]["wsl"], "the guest's Bash row stays a WSL2 row")
        code, published, stderr = self.run_tool(plan, row)
        self.assertEqual(0, code, stderr)
        self.assert_bash_only(published)
        self.assertEqual("", published["target"], "no archive, so no producer's target")
        self.assertEqual("status-repo-deps-L1-wsl2-ubuntu", published["status_artifact"])

    def test_a_maintenance_only_lint_row_needs_no_toolchain(self) -> None:
        plan = self.plan("scripts/sweep.sh", event="push")
        code, published, stderr = self.run_tool(plan, self.row_of(plan, "repo-deps", "ubuntu-latest", "lint"))
        self.assertEqual(0, code, stderr)
        self.assert_bash_only(published)

    def test_a_mixed_row_keeps_its_cargo_work_beside_the_attachment(self) -> None:
        plan = self.plan("scripts/sweep.sh", "scripts/lib.rs", event="push")
        code, published, stderr = self.run_tool(plan, self.row_of(plan, "repo-deps", "ubuntu-latest", "L1"))
        self.assertEqual(0, code, stderr)
        for name in ("cargo_work", "requires_nextest", "consumes_archive", "maintenance", "requires_toolchain"):
            self.assertEqual("true", published[name], name)
        self.assertEqual("", published["companions_only"])
        self.assertTrue(published["build_key"])
        self.assertIn("sweep", json.loads(published["companion_suites"]))
        # The guest's half of the same change is Bash-only under its Cargo gap.
        wsl = next(cell for cell in plan["cells"] if (cell["package"], cell["environment"], cell["gate"])
                   == ("repo-deps", "wsl2-ubuntu", "L1"))
        self.assertIn("cargo_gap", wsl)
        code, published, stderr = self.run_tool(plan, self.row_of(plan, "repo-deps", "wsl2-ubuntu", "L1"))
        self.assertEqual(0, code, stderr)
        self.assert_bash_only(published)

    def test_a_guard_only_lint_row_keeps_its_nextest_and_toolchain(self) -> None:
        plan = self.plan("claudine/lib/src/lib.rs", event="pull_request")
        row = self.row_of(plan, "test-toolkit", "ubuntu-latest", "lint")
        code, published, stderr = self.run_tool(plan, row)
        self.assertEqual(0, code, stderr)
        self.assertEqual("true", published["companions_only"])
        self.assertIn(ARCHIVE_GUARD_SUITE, json.loads(published["companion_suites"]))
        self.assertEqual("true", published["cargo_work"], "the guard compiles and runs a nextest binary")
        self.assertEqual("true", published["requires_nextest"])
        self.assertEqual("", published["maintenance"])

    def test_the_contract_is_appended_and_is_byte_identical_on_a_rerun(self) -> None:
        # The tool appends to `$GITHUB_OUTPUT`, which a job may already have
        # written to. Two runs of the same row must publish the same bytes, or
        # a retried step would change the contract under the gate command.
        plan = self.workspace_plan
        row = self.a_row(plan, "test")
        first = self.run_tool(plan, row)
        second = self.run_tool(plan, row)
        self.assertEqual(first[0], second[0])
        self.assertEqual(first[1], second[1])


class ArchiveGuardCorpusTests(PlannerFixture):
    """The guard's registration against the shipped workspace.

    ci-planner's input and selection tests pin the trigger table and the
    guard-only cell.
    These are the cases only the real checkout can answer: that the registered
    suite has the owner it claims and that the real recipe it names exists.
    """

    def test_the_registered_guard_is_owned_and_declared_by_test_toolkit(self) -> None:
        # The registry's own validation of this entry is the Rust planner's
        # (`policy::suites_the_shipped_registry_validates_against_the_workspace_manifests_claims`).
        entry = SUITE_REGISTRY[ARCHIVE_GUARD_SUITE]
        self.assertEqual("test-toolkit", entry["owner"])
        self.assertIn(
            ARCHIVE_GUARD_SUITE,
            declared_companions()["test-toolkit"],
            "the owner's manifest must claim the suite, or nothing schedules it",
        )

    def test_the_guard_recipe_the_registry_names_exists(self) -> None:
        # `validate_package_ci` already enforces this for every declared suite;
        # naming it here is what makes a renamed recipe fail as a guard defect
        # rather than as an unattributed manifest error.
        for directory, recipe in SUITE_REGISTRY[
            ARCHIVE_GUARD_SUITE
        ]["just"]:
            with self.subTest(recipe=recipe):
                justfile = (ROOT / directory / "justfile").read_text(encoding="utf-8")
                self.assertRegex(justfile, rf"(?m)^{recipe}(?::|\s)")


REPORTING = schema.REPORTING_PLAN_SCHEMA_VERSION
SCHEMATIC = "schematic/gen/src/lib.rs"


def keys(cells: list[dict]) -> list[tuple[str, str, str]]:
    return sorted((cell["package"], cell["environment"], cell["gate"]) for cell in cells)


def passes(plan: dict, gates: tuple[str, ...] = ("lint", "check", "L1", "L2", "browser")) -> list[dict]:
    """A verified pass for every cell of `plan` on `gates`, as the verifier reports one."""
    return [
        {
            "package": cell["package"], "environment": cell["environment"], "gate": cell["gate"],
            "origin": "local", "outcome": "pass", "evidence": {"ref": "r2:fixture"},
            **({"test_filter": cell["test_filter"]} if "test_filter" in cell else {}),
        }
        for cell in plan["cells"]
        if cell["gate"] in gates and cell["execution"] == "execute"
    ]


def reporting_facts(plan: dict) -> str:
    """The arrays no overlay may change, plus the reporting-only records, as bytes."""
    return schema.canonical({
        **{name: plan[name] for name in schema.REPORTING_PLAN_FIELDS},
        "reporting_only": [entry for entry in plan["packages"] if entry.get("reporting_only")],
    })


class ReportingGenerationTests(PlannerFixture):
    """The reporting generation selects first and projects execution second.

    Its requirement and guard arrays are the selection before evidence or a
    constraint, so they are equal however the dispatch view was reached:
    planned with evidence, or planned without and overlaid afterwards.
    """

    #: Inputs spanning the selection paths: an ordinary change with a dependent
    #: seam and the archive-path guard, Schematic, no change, and the full
    #: workspace. Source paths only: a non-source path makes the planner search
    #: every test for readers, which costs seconds per plan; ci-planner's
    #: synthetic selection tests cover a narrowed test input.
    CORPUS = (
        (("claudine/lib/src/lib.rs",), {}),
        ((SCHEMATIC,), {}),
        ((), {}),
        ((), {"force_all": True}),
    )
    EVENTS = (
        {"event": "pull_request"},
        {"event": "pull_request", "all_environments": True},
        {"event": "push"},
    )

    def v11(self, *files: str, **resolution) -> dict:
        plan = self.plan(*files, plan_generation=REPORTING, **resolution)
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan

    def corpus(self):
        for files, extra in self.CORPUS:
            for event in self.EVENTS:
                yield files, {**extra, **event}

    def test_version_10_stays_the_default_and_states_no_reporting_facts(self) -> None:
        default = self.plan("claudine/lib/src/lib.rs", event="pull_request")
        explicit = self.plan(
            "claudine/lib/src/lib.rs", event="pull_request", plan_generation=schema.RESOLVED_PLAN_SCHEMA_VERSION
        )
        self.assertEqual(schema.RESOLVED_PLAN_SCHEMA_VERSION, default["schema_version"])
        self.assertEqual(schema.canonical(default), schema.canonical(explicit))
        for name in schema.REPORTING_PLAN_FIELDS:
            self.assertNotIn(name, default)
        for retired in (7, 8, 9):
            with self.subTest(retired=retired), self.assertRaises(RuntimeError):
                self.plan("claudine/lib/src/lib.rs", plan_generation=retired)

    def test_every_reporting_plan_validates_and_dispatches_what_version_10_does(self) -> None:
        # The one dispatch difference is Rule 9's eligibility flag: the
        # verifier proves lint and companion activity, so those cells become
        # reusable. Rows, builds, areas, and packages are the same document;
        # version 11 alone also states the toolchain attempts are compared with.
        for files, resolution in self.corpus():
            with self.subTest(files=files, **resolution):
                old = self.plan(*files, **resolution)
                new = self.v11(*files, **resolution)
                stripped = {k: v for k, v in new.items() if k not in schema.REPORTING_PLAN_FIELDS}
                stripped["schema_version"] = old["schema_version"]
                self.assertEqual(new["rust_toolchain"], rust_channel())
                self.assertNotIn("rust_toolchain", old)
                del stripped["rust_toolchain"]
                for plan in (old, stripped):
                    for cell in plan["cells"]:
                        cell.pop("reusable")
                self.assertEqual(schema.canonical(old), schema.canonical(stripped))

    def test_an_ordinary_pull_request_reports_every_environment_but_dispatches_two(self) -> None:
        plan = self.v11(SCHEMATIC, event="pull_request")
        names = [entry["name"] for entry in plan["reporting_environments"]]
        policy = json.loads((ROOT / ".github" / "ci" / "environments.json").read_text(encoding="utf-8"))
        self.assertEqual(sorted(entry["name"] for entry in policy["environments"]), names)
        deferred = {entry["name"] for entry in plan["deferred_environments"]}
        self.assertEqual({"windows-latest", "wsl2-ubuntu"}, deferred)
        required = {row["environment"] for row in plan["reporting_requirements"]}
        self.assertTrue(deferred <= required, required)
        # Advisory only: a deferred requirement has no cell, row, build, or owner.
        self.assertFalse(deferred & {cell["environment"] for cell in plan["cells"]})
        self.assertFalse(deferred & {entry["name"] for entry in plan["environments"]})
        self.assertFalse(deferred & {
            row["environment"] for row in dispatched_rows(plan, "schematic-gen")
        })
        self.assertFalse(deferred & {
            consumer["environment"] for build in plan["builds"] for consumer in build["consumers"]
        })
        wsl = next(
            row for row in plan["reporting_requirements"]
            if row["environment"] == "wsl2-ubuntu" and row["package"] == "schematic-gen"
        )
        self.assertEqual("archive", wsl["coverage"]["mode"])

    def test_an_all_os_pull_request_requires_exactly_what_it_dispatches(self) -> None:
        plan = self.v11(SCHEMATIC, event="pull_request", all_environments=True)
        self.assertEqual(
            sorted(entry["name"] for entry in plan["environments"]),
            [entry["name"] for entry in plan["reporting_environments"]],
        )
        self.assertEqual(keys(plan["cells"]), keys(plan["reporting_requirements"]))

    def test_an_empty_plan_states_zero_requirements_explicitly(self) -> None:
        plan = self.v11(event="pull_request")
        self.assertEqual([], plan["cells"])
        self.assertEqual([], plan["reporting_requirements"])
        self.assertEqual([], plan["fresh_output_guards"])
        self.assertEqual(4, len(plan["reporting_environments"]))

    def test_planning_with_evidence_equals_overlaying_it_and_keeps_the_requirements(self) -> None:
        for files, resolution in self.corpus():
            plain = self.v11(*files, **resolution)
            for label, accepted in (("all", passes(plain)), ("tests", passes(plain, ("L1",)))):
                with self.subTest(files=files, evidence=label, **resolution):
                    direct = self.v11(*files, accepted_cells=accepted, **resolution)
                    overlaid = self.apply(plain, accepted, [])
                    self.assertEqual(schema.canonical(direct), schema.canonical(overlaid))
                    self.assertEqual(reporting_facts(plain), reporting_facts(overlaid))

    def test_all_reused_execution_keeps_requirements_and_guard_demand(self) -> None:
        plain = self.v11(SCHEMATIC, event="pull_request")
        reused = self.apply(plain, passes(plain), [])
        executing = [cell for cell in reused["cells"] if cell["execution"] == "execute"]
        # Only what no attempt elsewhere can prove still runs: the guard's
        # lint cell. Every Schematic build is pruned, its guard demand is not.
        self.assertEqual([("test-toolkit", "ubuntu-latest", "lint")], keys(executing))
        self.assertEqual([], [b for b in reused["builds"] if b["package"] == "schematic-gen"])
        self.assertEqual(plain["fresh_output_guards"], reused["fresh_output_guards"])
        self.assertEqual(reporting_facts(plain), reporting_facts(reused))

    def test_a_constraint_changes_dispatch_but_not_the_requirements(self) -> None:
        constraint = {"owner": "ken", "reason": "busy", "expiry": "2099-01-01", "source": "c.json"}
        for files, resolution in self.corpus():
            with self.subTest(files=files, **resolution):
                plain = self.v11(*files, **resolution)
                constrained = self.v11(
                    *files, prohibitions={"macos-latest": constraint, "ubuntu-latest": constraint},
                    **resolution,
                )
                self.assertEqual(reporting_facts(plain), reporting_facts(constrained))

    def test_an_accepted_deferred_result_creates_and_removes_no_work(self) -> None:
        plain = self.v11(SCHEMATIC, event="pull_request")
        advisory = [
            {"package": row["package"], "environment": row["environment"], "gate": row["gate"],
             "origin": "local", "outcome": "pass", "evidence": {"ref": "r2:fixture"}}
            for row in plain["reporting_requirements"]
            if row["environment"] in ("windows-latest", "wsl2-ubuntu")
        ]
        self.assertTrue(advisory)
        self.assertEqual(
            schema.canonical(plain), schema.canonical(self.apply(plain, advisory, []))
        )
        self.assertEqual(
            schema.canonical(plain),
            schema.canonical(self.v11(SCHEMATIC, event="pull_request", accepted_cells=advisory)),
        )

    def test_a_version_10_receipt_on_the_reporting_path_is_a_scope_schema_miss(self) -> None:
        carried = self.plan(SCHEMATIC, event="pull_request")
        receipt_problems = schema.validate_scope_receipt(
            ScopeReceiptMigrationTests.receipt(self, carried, schema.RESOLVED_PLAN_SCHEMA_VERSION)  # type: ignore[arg-type]
        )
        self.assertEqual([], receipt_problems, "the receipt itself is a readable generation")
        with self.assertRaisesRegex(PlannerError, r"^error: scope-schema:"):
            self.apply(carried, [], [], plan_generation=REPORTING)
        fresh = self.v11(SCHEMATIC, event="pull_request")
        self.assertEqual(REPORTING, fresh["schema_version"])
        self.assertEqual(keys(carried["cells"]), keys(fresh["cells"]))
        # Without a required generation the overlay keeps the carried one.
        self.assertEqual(
            schema.RESOLVED_PLAN_SCHEMA_VERSION, self.apply(carried, [], [])["schema_version"]
        )


class ReportingCommandEvidenceTests(PlannerFixture):
    """Rule 9: on the reporting generation lint and check take the verifier's answer."""

    def lint_and_check(self, plan: dict) -> dict[str, dict]:
        return {
            cell["gate"]: cell
            for cell in plan["cells"]
            if cell["package"] == "schematic-gen" and cell["gate"] in ("lint", "check")
        }

    def test_a_check_is_not_substituted_from_l1_on_the_reporting_generation(self) -> None:
        l1 = [entry for entry in passes(self.plan(SCHEMATIC, event="pull_request"), ("L1",))
              if entry["package"] == "schematic-gen"]
        old = self.lint_and_check(self.plan(SCHEMATIC, event="pull_request", accepted_cells=l1))
        new = self.lint_and_check(
            self.plan(SCHEMATIC, event="pull_request", accepted_cells=l1, plan_generation=REPORTING)
        )
        self.assertEqual("L1", old["check"]["evidence"]["covered_by"])
        self.assertEqual("execute", new["check"]["execution"])

    def test_direct_lint_and_check_results_are_reused_on_the_reporting_generation(self) -> None:
        plain = self.plan(SCHEMATIC, event="pull_request", plan_generation=REPORTING)
        direct = [entry for entry in passes(plain, ("lint", "check")) if entry["package"] == "schematic-gen"]
        self.assertEqual(2, len(direct))
        for plan in (
            self.apply(plain, direct, []),
            self.plan(SCHEMATIC, event="pull_request", accepted_cells=direct, plan_generation=REPORTING),
        ):
            cells = self.lint_and_check(plan)
            self.assertEqual({"reuse"}, {cell["execution"] for cell in cells.values()})
        # Version 8 keeps lint non-reusable and ignores a direct check result.
        old = self.lint_and_check(self.plan(SCHEMATIC, event="pull_request", accepted_cells=direct))
        self.assertEqual({"execute"}, {cell["execution"] for cell in old.values()})

    def test_a_dependent_check_and_a_guard_cell_execute_whatever_is_accepted(self) -> None:
        plain = self.plan("claudine/lib/src/lib.rs", event="pull_request", plan_generation=REPORTING)
        accepted = passes(plain)
        pinned = {("claudine", "ubuntu-latest", "check"), ("test-toolkit", "ubuntu-latest", "lint")}
        self.assertTrue(pinned <= set(keys(plain["cells"])))
        for plan in (
            self.apply(plain, accepted, []),
            self.plan("claudine/lib/src/lib.rs", event="pull_request", accepted_cells=accepted,
                      plan_generation=REPORTING),
        ):
            executing = keys([cell for cell in plan["cells"] if cell["execution"] == "execute"])
            self.assertEqual(sorted(pinned), executing)
        guard = next(cell for cell in plain["cells"] if cell["package"] == "test-toolkit")
        self.assertIs(True, guard["companions_only"])
        self.assertIs(False, guard["reusable"])


class ReportingFreshOutputGuardTests(PlannerFixture):
    """Rule 12: guard demand is the selection's, not the pruned builds'."""

    def guards(self, *files: str, **resolution) -> list[dict]:
        plan = self.plan(*files, plan_generation=REPORTING, **resolution)
        self.assertEqual([], schema.validate_resolved_plan(plan))
        return plan["fresh_output_guards"]

    def native(self, producer: str) -> list[str]:
        plan = self.plan(SCHEMATIC, event="push")
        record = next(entry for entry in plan["packages"] if entry["package"] == "schematic-gen")
        return sorted(record["native"].get(producer, []))

    def test_each_selected_producer_runs_the_guard_once(self) -> None:
        self.assertEqual(
            [{"producer": name, "native": self.native(name)} for name in ("macos-latest", "ubuntu-latest")],
            self.guards(SCHEMATIC, event="pull_request"),
        )
        # A push schedules Windows, whose producer compiles for itself, and no
        # macOS; the WSL2 guest's archive comes from the Linux producer.
        self.assertEqual(
            ["ubuntu-latest", "windows-latest"],
            [entry["producer"] for entry in self.guards(SCHEMATIC, event="push")],
        )

    def test_an_empty_or_unrelated_selection_runs_no_guard(self) -> None:
        self.assertEqual([], self.guards(event="pull_request"))
        self.assertEqual([], self.guards("claudine/lib/src/lib.rs", event="pull_request"))

    def test_reused_tests_keep_the_guard_demand(self) -> None:
        plain = self.plan(SCHEMATIC, event="pull_request", plan_generation=REPORTING)
        tests = [entry for entry in passes(plain, ("L1", "L2")) if entry["package"] == "schematic-gen"]
        reused = self.plan(SCHEMATIC, event="pull_request", accepted_cells=tests, plan_generation=REPORTING)
        self.assertEqual([], [b for b in reused["builds"] if b["package"] == "schematic-gen"])
        self.assertEqual(plain["fresh_output_guards"], reused["fresh_output_guards"])
        guarded = [owner["environment"] for owner in self.build_owners(reused) if owner["fresh_output_guard"]]
        self.assertEqual([entry["producer"] for entry in plain["fresh_output_guards"]], guarded)



class GuardOwnerTests(PlannerFixture):
    """Rule 12: an owner runs the fresh-output guard whether or not it builds.

    `build_owner_matrix` unions the guard demand with the surviving records, so
    reusing every test a producer would build for still schedules that
    producer's owner, as a guard-only owner with no records.
    """

    def owners(self, plan: dict) -> dict[str, dict]:
        return {owner["environment"]: owner for owner in self.build_owners(plan)}

    def reuse_tests(self, plain: dict, environment: str | None = None) -> dict:
        accepted = [
            entry for entry in passes(plain, ("L1", "L2", "browser"))
            if environment is None or entry["environment"] == environment
        ]
        return self.apply(plain, accepted, [])

    def guard_native(self, plan: dict, producer: str) -> list[str]:
        record = next(entry for entry in plan["packages"] if entry["package"] == "schematic-gen")
        return sorted(record["native"].get(producer, []))

    def test_a_reused_schematic_producer_keeps_a_guard_only_owner(self) -> None:
        plain = self.plan(SCHEMATIC, event="pull_request", plan_generation=REPORTING)
        reused = self.reuse_tests(plain, "macos-latest")
        self.assertEqual([], schema.validate_resolved_plan(reused))
        self.assertFalse([b for b in reused["builds"] if b["producer"] == "macos-latest"])
        macos = self.owners(reused)["macos-latest"]
        self.assertEqual(
            {"environment": "macos-latest", "runner": "macos-latest", "packages": [], "builds": [],
             "fresh_output_guard": True, "native": self.guard_native(reused, "macos-latest")},
            macos,
        )
        # No cell stands for that job, so the accounting adds it: its runner is
        # preflighted and it is counted once.
        self.assertFalse(any(
            cell["environment"] == "macos-latest" and cell["execution"] == "execute"
            for cell in reused["cells"]
        ))
        self.assertIn("macos-latest", reused["preflight_os"])
        self.assertEqual(
            estimate_jobs(reused["cells"], reused["environments"]) + 1,
            reused["job_estimate"],
        )
        # Planning with the evidence reaches the same document as overlaying it.
        direct = self.plan(
            SCHEMATIC, event="pull_request", plan_generation=REPORTING,
            accepted_cells=[e for e in passes(plain, ("L1", "L2", "browser")) if e["environment"] == "macos-latest"],
        )
        self.assertEqual(schema.canonical(direct), schema.canonical(reused))
        # A guard-only owner contributes no artifact to the inventories.
        scoped = self.project(reused)
        self.assertIn(macos, scoped["build_owners"])
        self.assertFalse([entry for entry in scoped["build_slices"] if entry["producer"] == "macos-latest"])
        self.assertFalse([name for name in scoped["build_artifacts"] if "-macos-latest-" in name])

    def test_a_guard_plus_build_owner_is_one_owner_counted_by_its_cells(self) -> None:
        plain = self.plan(SCHEMATIC, event="pull_request", plan_generation=REPORTING)
        owners = self.owners(plain)
        self.assertEqual(["macos-latest", "ubuntu-latest"], sorted(owners))
        for producer, owner in owners.items():
            with self.subTest(producer=producer):
                self.assertIs(True, owner["fresh_output_guard"])
                self.assertIn("schematic-gen", owner["packages"])
                self.assertTrue(set(self.guard_native(plain, producer)) <= set(owner["native"]))
        self.assertEqual(
            estimate_jobs(plain["cells"], plain["environments"]), plain["job_estimate"]
        )

    def test_an_empty_selection_schedules_no_owner(self) -> None:
        for generation in (schema.RESOLVED_PLAN_SCHEMA_VERSION, REPORTING):
            with self.subTest(generation=generation):
                plan = self.plan(event="pull_request", plan_generation=generation)
                self.assertEqual([], self.build_owners(plan))
                self.assertEqual([], self.project(plan)["build_owners"])

    def test_an_unrelated_change_selects_no_guard(self) -> None:
        for generation in (schema.RESOLVED_PLAN_SCHEMA_VERSION, REPORTING):
            with self.subTest(generation=generation):
                plan = self.plan("claudine/lib/src/lib.rs", event="pull_request", plan_generation=generation)
                owners = self.build_owners(plan)
                self.assertTrue(owners)
                self.assertEqual([], [owner for owner in owners if owner["fresh_output_guard"]])
                self.assertTrue(all(owner["builds"] for owner in owners))

    def test_an_older_plan_falls_back_to_every_schematic_producer(self) -> None:
        # The default generation states no guard selection, and its pruned
        # `builds` cannot say one existed: the conservative rule schedules it.
        plain = self.plan(SCHEMATIC, event="pull_request")
        self.assertEqual(schema.RESOLVED_PLAN_SCHEMA_VERSION, plain["schema_version"])
        reused = self.reuse_tests(plain)
        self.assertEqual([], [b for b in reused["builds"] if b["package"] == "schematic-gen"])
        owners = self.owners(reused)
        self.assertEqual(["macos-latest", "ubuntu-latest"], sorted(owners))
        for owner in owners.values():
            self.assertEqual(([], True), (owner["builds"], owner["fresh_output_guard"]))
        # The generations before 10 are no longer read at all.
        for version in (8, 7):
            with self.subTest(version=version), self.assertRaisesRegex(PlannerError, "schema-version"):
                self.owners({**copy.deepcopy(reused), "schema_version": version})
        self.assertEqual(["macos-latest", "ubuntu-latest"], reused["preflight_os"])

    def test_guard_only_owners_leave_the_archive_path_guard_and_dependent_checks_executing(self) -> None:
        # The companion runs on an ordinary lint cell (test-toolkit changed)
        # and on its guard-only lint cell (another source changed); a check
        # compiling unchanged dependents runs in both. Everything else reused.
        for files, check in (
            ((SCHEMATIC, "tools/test-toolkit/src/lib.rs"), "test-toolkit"),
            ((SCHEMATIC, "claudine/lib/src/lib.rs"), "claudine"),
        ):
            with self.subTest(files=files):
                plain = self.plan(*files, event="pull_request", plan_generation=REPORTING)
                reused = self.apply(plain, passes(plain), [])
                executing = {
                    (cell["package"], cell["environment"], cell["gate"]): cell
                    for cell in reused["cells"]
                    if cell["execution"] == "execute"
                }
                lint = executing[("test-toolkit", "ubuntu-latest", "lint")]
                self.assertIn("archive-path-guard", [entry["name"] for entry in lint["companions"]])
                self.assertEqual(check == "claudine", bool(lint.get("companions_only")))
                self.assertTrue(executing[(check, "ubuntu-latest", "check")]["dependents"])
                owners = self.owners(reused)
                self.assertEqual(["macos-latest", "ubuntu-latest"], sorted(owners))
                self.assertTrue(all(owner["fresh_output_guard"] and not owner["builds"] for owner in owners.values()))


if __name__ == "__main__":
    unittest.main(verbosity=2)
