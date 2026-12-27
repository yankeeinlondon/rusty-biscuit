#!/usr/bin/env python3
"""Canonical CI contracts: the resolved plan, the validation receipt, the scope
receipt, and the two documents a producer proves itself with — the expected-test
manifest and the completion record.

One module owns both documents so the planner, the evidence verifier, the hook,
and the Rust rollup cannot drift into private copies of the same vocabulary.
`fixes/2026-09-11-cicd-cleanup/spec.md` requires exactly this: "Determine the
smallest coherent schema/workflow changes... Avoid parallel planners, duplicate
policy stores".

The field contract is also dumped to `.github/ci/schemas/contract.json` so the
Rust side can assert its structs against the same source without spawning a
Python process. `test_schema.py` fails when that file drifts from this module.

## Notes

`ci-planner` emits the resolved plan, `local_evidence.py` verifies
receipts against it per cell, and the Rust rollup reads it through `--plan`.
All three are on this contract; `verified_environment` survives only as the
version-1 reader.

Phase 3 amended the frozen field list once, adding `source_packages` and
`reverse_dependencies`. Both are load-bearing rather than convenience: AC1 is
stated over the difference between "changed" and "selected", and OQ1's seam
report needs the dependent names. The version stayed 1 because no consumer had
read version 1 yet, so there was no document to migrate.

Phase 4 amended it a second time, adding the optional `input_paths` (a
package's build-closure manifest directories) and `evidence_rejections`. The
gate-input equivalence rule of spec section 3.3 is defined over the build
closure, and the planner is the only thing that knows it; without the field
there is nowhere for a verifier to learn which paths a cell's identity covers.
Both are optional, so every version-1 document already written stays valid and
the version again stayed 1.

Version 2 makes the plan self-sufficient for the two operations CI performs on
a carried scope receipt without re-selecting anything: applying verified
evidence (`apply_accepted_cells` in the retired Python planner) and projecting
the legacy `scope.json` (`legacy_scope_document`). It adds the plan-level `environments`
table the cells were resolved against, per-package `l1_include_slow` and the
non-gating `exclusion`, and per-cell `reusable`. They are required, and the
version moved, because a version-1 receipt lacks them: it now misses as
`scope-schema` and CI calculates scope itself, which the receipt contract
permits, rather than hitting and then having to re-run selection to finish.

Version 3 adds build records (`fixes/2026-09-12-single-os-compile/spec.md`):
the plan-level `builds` list and the per-cell `build` reference that names one
of them. A build record is plumbing keyed by `{package, producer environment,
build}` — never a result cell, never baseline-eligible — and it exists so an
executing test cell can say which immutable compile it consumes instead of
compiling its own. A version-2 receipt carries no build records at all, so it
misses as `scope-schema` and CI resolves the plan itself rather than being
partially upgraded into a document whose builds nothing derived.

Version 4 exists because two changes each called themselves version 3 on
separate branches: the build records above, and the `change_inventory` below.
The merged document requires both, so "3" named two incompatible shapes — a
document from either branch passed the version check and then failed on a
missing field, which reads as a corrupt document rather than a version skew.
4 names the union, and either older shape now misses as
`unknown-schema-version`, which is what it is.

`change_inventory` is the changed paths, normalized and bucketed once by the
calculator so every reader — the plan renderer, the local pre-push report,
`ci-reporting` — states the same thing about what changed. It is computed from
the paths alone and is deliberately allowed to disagree with `change_class`,
which is derived from the gating packages a change selects. A version-2 or
version-3 scope receipt therefore misses once as `scope-schema` and is never
upgraded in place; validation receipts are untouched, so
`RECEIPT_SCHEMA_VERSION` does not move.

Version 5 adds the required `archive_guard` scope
(`fixes/2026-09-19-less-brittle`) and the `deleted` half of the change
inventory it reads. The guard scans repository source for compile-time paths
that do not survive an archived run, and the planner is the only thing that
knows which files an event put in scope; a plan that carried no answer would
leave the guard choosing between an empty scan and a full one, and it refuses
to guess.

`2026-09-19-direct-cell-execution` numbered its own changes 5 and 6 on a
branch developed alongside it: the hosted workflows stop consuming environment
lists and expand one matrix row per executing cell, so every input a downstream
job used to receive as a workflow argument has to be answerable from the plan
alone. It adds the plan-level `skip_policy` snapshot of
`.github/ci/ci-baseline.toml` (ruling R8 — producers and the audit read the
plan, never the file), the area-level `execution_path` that says which dispatch
form that area is on (R9), the per-cell `profile` and `requires_node`
execution inputs, and an executing L2 cell's `backends`, the hostable subset
its producer must prove.

Version 7 is those two together, for the reason version 4 exists: "5" named two
incompatible shapes. A version-4, -5, or -6 scope receipt misses once as
`scope-schema`; `RECEIPT_SCHEMA_VERSION` again does not move, because neither a
scheduling representation nor a scan scope is a reason to invalidate a
validated cell.

Version 8 adds the omitted `known-failure` cell. Version 9 adds the three
reporting arrays (`REPORTING_PLAN_FIELDS`): the pre-reuse requirements across
the reporting view and the selected fresh-output guards. The planner wrote
version 8 by default and 9 only under an active evidence activation, and a
version-8 or -7 plan's reporting and guard facts are unknown, never empty.

Versions 10 and 11 are versions 8 and 9 without the `archive_guard` scope
(`2026-10-06-archive-guard-full-tree`): the guard always scans the full
eligible tree, so the planner decides only whether it runs, and that decision
is the lint cell's `companions`. Both writer generations move together because
each carried the field. Versions 7, 8, and 9 stay readable only as stored
history (`HISTORICAL_PLAN_SCHEMA_VERSIONS`), where `archive_guard` is required
but never interpreted, and a scope receipt carrying 8 or 9 misses once as
`scope-schema`.

Versions 12 and 13 are versions 10 and 11 plus the maintenance shapes
(`2026-11-17-too-much-work`): a companion-only L1 cell or requirement row
(native reporting mode), `maintenance` companion attachments, `cargo_gap`,
and coverage anchors' `components` and `component_coverage`
(`MAINTENANCE_PLAN_SHAPES`). Both writer generations move together, as they
did for 10 and 11. Versions 10 and 11 stay readable and are written on
request, but every generation before 12, historical ones included, refuses a
maintenance shape by generation (`_maintenance_generation_problems`), before
the field set.

Versions 14 and 15 are versions 12 and 13 plus the change-aware members
(`REFINED_PLAN_SHAPES`): the `filter_kind` and `selectors` a `test_filter` is
derived from, a package's `input_exclusions` and `input_additions`, the
document's `reductions`, `reduced_packages`, `restored`, and
`lint_suppliers`, a Linux lint cell's `native_lint` and `clippy_evidence`, and
an evidence record's `supplied_by`. Versions 10 to
13 stay readable and are written on request, and refuse those members by
generation (`_refined_generation_problems`).

The direct-cell-execution work adds two producer-side documents on their own
version lines. `EXPECTED_MANIFEST_SCHEMA_VERSION` moves 1 → 2: a v1 manifest
listed only the identities a tier selected, which cannot tell a test that was
never compiled on this target from one that stopped running, so v2 records the
ignored and excluded identities and the provenance of the listing.
`COMPLETION_RECORD_SCHEMA_VERSION` starts at 1 — the artifact a producer
publishes to say it ran what the plan scheduled. Neither touches the plan or
the receipt.
"""

from __future__ import annotations

import hashlib
import json
import re
from datetime import date
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
CONTRACT_PATH = ROOT / ".github" / "ci" / "schemas" / "contract.json"

#: The plan generation the planner writes.
RESOLVED_PLAN_SCHEMA_VERSION = 14
#: The generation that carries the reporting arrays. Read by every current
#: reader; written once the planner's reporting projection is selected.
REPORTING_PLAN_SCHEMA_VERSION = 15
#: The generations 14 and 15 succeed: still read, and written on request, but
#: never carrying a change-aware member.
PREDECESSOR_PLAN_SCHEMA_VERSION = 12
PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION = 13
#: The generations before those, on the same terms and without a maintenance
#: shape either.
EARLIER_PLAN_SCHEMA_VERSION = 10
EARLIER_REPORTING_PLAN_SCHEMA_VERSION = 11
#: The generations a current reader accepts.
READABLE_PLAN_SCHEMA_VERSIONS = (
    EARLIER_PLAN_SCHEMA_VERSION,
    EARLIER_REPORTING_PLAN_SCHEMA_VERSION,
    PREDECESSOR_PLAN_SCHEMA_VERSION,
    PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION,
    RESOLVED_PLAN_SCHEMA_VERSION,
    REPORTING_PLAN_SCHEMA_VERSION,
)
#: The readable generations that carry the reporting arrays.
REPORTING_PLAN_SCHEMA_VERSIONS = (
    EARLIER_REPORTING_PLAN_SCHEMA_VERSION,
    PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION,
    REPORTING_PLAN_SCHEMA_VERSION,
)
#: The generations that define the maintenance shapes; every other one,
#: historical ones included, refuses them by generation.
MAINTENANCE_PLAN_SCHEMA_VERSIONS = (
    PREDECESSOR_PLAN_SCHEMA_VERSION,
    PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION,
    RESOLVED_PLAN_SCHEMA_VERSION,
    REPORTING_PLAN_SCHEMA_VERSION,
)
#: The generations that define the change-aware members, refused by generation
#: in every other one.
REFINED_PLAN_SCHEMA_VERSIONS = (RESOLVED_PLAN_SCHEMA_VERSION, REPORTING_PLAN_SCHEMA_VERSION)
#: The members only `MAINTENANCE_PLAN_SCHEMA_VERSIONS` define, by the record
#: that carries them. `companions_only` is new only on an L1 cell or row; a
#: companion-only lint cell is as old as version 7.
MAINTENANCE_PLAN_SHAPES = {
    "cell": ("companions_only", "cargo_gap"),
    "companion": ("maintenance",),
    "reporting_coverage": ("companions_only", "cargo_gap"),
    "coverage_anchor": ("component_coverage",),
    "coverage_required_cell": ("components",),
}
#: The members only `REFINED_PLAN_SCHEMA_VERSIONS` define, by the record that
#: carries them.
REFINED_PLAN_SHAPES = {
    "document": ("reductions", "reduced_packages", "restored", "lint_suppliers"),
    "package": ("input_exclusions", "input_additions"),
    "cell": ("filter_kind", "selectors", "native_lint", "clippy_evidence"),
    "cell_evidence": ("supplied_by",),
    "reporting_coverage": ("filter_kind", "selectors"),
}
#: Why a cell is filtered: its tests read a changed file, or compile one.
FILTER_KINDS = ("test-input", "test-code")
#: Where a plan may carry a `test-input` filter: tests that read a changed
#: file prove their repository on one host, in the fast tier.
TEST_INPUT_CELL = ("ubuntu-latest", "L1")
SELECTOR_MATCHES = ("exact", "family", "binary")
REDUCTION_STATES = ("filtered", "omitted")
#: The environments whose local lint can stand for Linux lint.
NATIVE_LINT_ENVIRONMENTS = ("macos-latest", "windows-latest")
NATIVE_LINT_STATES = ("eligible", "refused")
#: The longest `test_filter` a plan may carry, in UTF-8 bytes: the filter is
#: one command-line argument, and Windows limits a whole command line to
#: 32,767 characters.
TEST_FILTER_LIMIT = 16_384
#: Generations read only where a stored plan is
#: (`validate_resolved_plan(..., historical=True)`). Each carries the retired
#: `HISTORICAL_PLAN_FIELDS`.
HISTORICAL_PLAN_SCHEMA_VERSIONS = (7, 8, 9)
#: The historical generation that carried the reporting arrays.
HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION = 9
RECEIPT_SCHEMA_VERSION = 2

#: The observation collection a note under `refs/notes/ci-local/<environment>`
#: carries: one commit's independently produced, immutable observations. The
#: per-cell contract inside an observation is still the version-2 receipt cell,
#: so `RECEIPT_SCHEMA_VERSION` does not move. Version-1 and -2 notes stay
#: readable as single-observation collections and are never upgraded in place.
COLLECTION_SCHEMA_VERSION = 3

#: A collection larger than this is refused at publication; the producer keeps
#: its proof locally and the cells it covers stay scheduled for everyone else.
COLLECTION_SIZE_LIMIT = 256 * 1024

#: The collection a Git note carries when it also holds command evidence: a
#: version-3 collection plus the required `commands`. Written only to Git
#: notes; R2, the inbox, and hosted runs stay at version 3. A command record
#: carries the bytes its observation and proof cite, hence the larger bound.
COMMAND_COLLECTION_SCHEMA_VERSION = 4
COMMAND_COLLECTION_SIZE_LIMIT = 1024 * 1024

#: What a scheduled nightly publishes, per environment, once its final gate
#: passed and every required audit ran: the proof that the environment's
#: planned coverage was accounted for at that head. A later nightly may use that
#: run as the comparison anchor for the same environment and no other. The
#: resolved plan stays at its version: `coverage_anchors` is optional and
#: absent on every event but a scheduled one, like `event` and
#: `deferred_environments`.
CERTIFICATION_SCHEMA_VERSION = 2

#: Certification generations still read as stored proof. Version 1 entries
#: are whole-cell contracts only; version 2 admits `components` on a covered
#: entry, so a certification can rely on a component's digest.
HISTORICAL_CERTIFICATION_SCHEMA_VERSIONS = (1,)

#: The coverage policy the certification contract itself is written against.
#: A certification below this version earns no anchor credit; raise it when the
#: meaning of "certified" tightens.
COVERAGE_POLICY_VERSION = 1

ANCHOR_MODES = ("incremental", "full")
ANCHOR_SOURCE_KINDS = ("nightly-certified", "nightly-legacy", "none")

#: Why an environment was anchored where it was. Every full-scope fallback has
#: one of these so a reader never has to infer a bootstrap from silence:
#: `bootstrap-no-run` (no successful scheduled run exists), `api-failure`
#: (the run list or a lookup could not be read), `search-exhausted` (the
#: bounded search ended with candidates unexamined), `policy-uncertified`
#: (candidate runs exist but none carries a valid certification for this
#: environment), `no-qualifying-ancestor` (qualifying runs exist, none is an
#: ancestor of the head). The two incremental reasons name the evidence kind.
ANCHOR_REASONS = (
    "bootstrap-no-run",
    "api-failure",
    "search-exhausted",
    "policy-uncertified",
    "no-qualifying-ancestor",
    "certified-ancestor",
    "legacy-wsl2-ancestor",
)

#: The `(mode, source.kind)` each reason implies.
ANCHOR_REASON_SHAPES: dict[str, tuple[str, str]] = {
    "bootstrap-no-run": ("full", "none"),
    "api-failure": ("full", "none"),
    "search-exhausted": ("full", "none"),
    "policy-uncertified": ("full", "none"),
    "no-qualifying-ancestor": ("full", "none"),
    "certified-ancestor": ("incremental", "nightly-certified"),
    "legacy-wsl2-ancestor": ("incremental", "nightly-legacy"),
}

#: The scope receipt: what the planner selected for one exact `{base, head,
#: tree}`, published by the hook under `refs/notes/ci-local/scope` and taken as
#: the plan by CI on an exact match (`fixes/2026-09-10-local-affected-scope`,
#: R3). Distinct from the validation receipt: it carries no outcome. Retired
#: as a transport: the hook no longer publishes it and no workflow adopts it;
#: the format stays so an existing note can be read as history.
SCOPE_RECEIPT_SCHEMA_VERSION = 1

#: The last receipt version that predates per-cell outcomes. Accepted only on
#: exact tree identity, pass-only, whole-environment, and never upgraded in
#: place (spec section 3.6).
LEGACY_RECEIPT_SCHEMA_VERSION = 1

#: The producer's expected-test manifest (`just/devops.just::_expected_manifest`).
#: Version 2 records `ignored` and `excluded` identities explicitly instead of
#: dropping them, and carries the provenance — environment, tier, target,
#: resolved nextest version, archive mode, and the selection applied — without
#: which a listing proves nothing about the report it is compared to.
EXPECTED_MANIFEST_SCHEMA_VERSION = 2

#: The producer completion record (`scripts/ci/completion.py`). Written only
#: after validation succeeds, so `complete: true` cannot exist without the
#: evidence behind it (ruling R10).
COMPLETION_RECORD_SCHEMA_VERSION = 1

#: Rendered in place of counts and duration for a version-1 receipt. Verbatim
#: from spec section 3.6 — the text is part of the contract, not decoration.
UNRECORDED_MEASUREMENT = "not recorded (v1 receipt)"

ENVIRONMENTS = ("ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu")

#: The GitHub events a plan can be resolved for, as `github.event_name` spells
#: them. ci-planner's `tables::EVENT_NAMES` is this tuple.
EVENTS = ("pull_request", "push", "schedule", "workflow_dispatch")

#: A cell's gate. `check` and `lint` are compile-time gates; the rest are test
#: tiers. One flat vocabulary because a cell key is `{package, environment,
#: gate/tier}` and the two kinds are never both present for one key.
GATES = ("lint", "check", "L1", "L2", "browser")

#: The gates whose execution consumes a Nextest archive, and therefore the only
#: gates a cell may reference a build from. `check` and `lint` are deliberately
#: separate configurations (spec section 6): Clippy is another compiler driver,
#: and check-only target kinds may emit no executable at all.
BUILD_GATES = ("L1", "L2", "browser")

#: Cargo target kinds a check or test gate may be asked to cover. Replaces the
#: blanket `--all-targets` contract (spec section 1.6).
TARGET_KINDS = ("lib", "bin", "test", "example", "bench")

#: What the plan intends to happen to a cell.
EXECUTIONS = ("execute", "reuse", "omit")

#: Where a cell's result comes from. `prior-local` is a receipt from an older
#: head accepted through gate-input identity; `local` is the current head's.
ORIGINS = ("ci", "local", "prior-local", "none")

#: The plan-time state of a cell, before any result exists.
CELL_STATES = ("pending", "reused", "accepted-gap", "prohibited", "known-failure")

#: How an area's work reaches its hosted jobs: one matrix row per executing
#: cell. The environment-list form (`lists`) is not admitted, because no
#: shipped workflow can dispatch it; a plan that claimed it would describe work
#: nothing runs. Ruling R9's per-area switch was replaced by an all-areas
#: switch whose rollback is a revert (Phase 7 of
#: `2026-09-19-direct-cell-execution`); Phase 8 retires this field.
EXECUTION_PATHS = ("rows",)

#: One dispatch row's keys, in the order a matrix job's label renders them
#: (ruling R1). Dispatch identity only: everything else a job needs it resolves
#: from the plan by the `{package, environment, gate}` this row names.
ROW_FIELDS = ("package", "gate", "environment", "runner")

#: The four disjoint row sets one area dispatches. `wsl` takes every
#: archive-only guest cell, `check` and `lint` their gates, and `test` the
#: native test tiers; together they partition the area's executing cells.
ROW_SET_NAMES = ("test", "check", "lint", "wsl")

#: The nextest profile a hosted test cell runs under. One value today — the
#: workflows export `NEXTEST_PROFILE: ci` for every tier — carried on the cell
#: so the producer's expected-test listing and its gate command select from one
#: recorded answer rather than two independent conventions.
CI_PROFILE = "ci"

#: Buckets of the plan's change inventory, in report order. Exhaustive and
#: disjoint over the changed paths: `other` is the declared home for a path no
#: rule claims, so a reader never has to wonder whether a path was dropped.
CHANGE_BUCKETS = ("configuration", "documentation", "source", "other")

#: The machine-readable result state for a governed, unexpired policy gap.
#: Design Decision 10: never inferred from a GitHub conclusion, so retry and
#: rollup logic cannot mistake it for an interruption.
ACCEPTED_GAP_STATE = "ACCEPTED GAP"

#: Whether a local run finished the work it claimed. Only `complete` is
#: reusable evidence (spec section 3.4).
COMPLETIONS = ("complete", "interrupted", "partial")

OUTCOMES = ("pass", "fail")

#: Why a receipt, or one of its cells, was not accepted. Shared by the verifier,
#: the planner, and `just ci-local --plan` so a rejection reads the same
#: everywhere. Adding a code is a contract change.
REJECTIONS = (
    "missing-receipt",
    "malformed-receipt",
    "unknown-schema-version",
    "unknown-environment",
    "unknown-gate",
    "unknown-package",
    "tree-mismatch",
    "environment-mismatch",
    "revision-mismatch",
    "gate-inputs-changed",
    "incomplete-run",
    "failed-cell",
    "conflicting-evidence",
    "dirty-tree",
    "v1-requires-exact-tree",
    "v1-not-equivalence-eligible",
    "v1-is-pass-only",
    #: Observation collections (version 3). A retry link that dangles, cycles,
    #: names itself, or crosses cells; an id that is not the identity of its
    #: content; a report reference that cannot be shown to exist or whose bytes
    #: differ; a producer kind whose required proof is missing.
    "observation-link-invalid",
    "observation-id-mismatch",
    "observation-report-unavailable",
    "observation-proof-missing",
    #: The plan's snapshot of the exact-skip policy (ruling R8). All three are
    #: planner-time errors: the snapshot travels in the artifact a carried scope
    #: receipt reuses, so an approval that cannot be bound to a cell, one whose
    #: expiry has passed, or a snapshot that cannot say what it read must be
    #: refused here rather than surprising a producer hours later.
    "skip-policy-cell",
    "skip-policy-expired",
    "skip-policy-provenance",
)

#: Why CI declined a scope receipt and calculated scope itself. Kept apart
#: from [`REJECTIONS`]: those refuse a *cell's outcome*; these refuse a whole
#: document, and the two are never reported in the same list.
SCOPE_REJECTIONS = (
    "scope-missing",
    "scope-schema",
    "scope-head-mismatch",
    "scope-tree-mismatch",
    "scope-base-mismatch",
    "scope-event-mismatch",
    "scope-malformed",
)

#: Why a consumer refused its build inputs. Mirrored by `ci-build`'s own
#: `REJECTIONS` constant, which `contract.json` is asserted against.
#:
#: Kept apart from both [`REJECTIONS`] and [`SCOPE_REJECTIONS`]: those refuse a
#: cell's outcome and a whole scope document respectively. These refuse the
#: *inputs* to a cell that has not run yet, and every one is an infrastructure
#: verdict a workflow reports — never a test result, and never something a
#: consumer may repair by compiling a replacement.
BUILD_REJECTIONS = (
    "build-manifest-missing",
    "build-manifest-malformed",
    "build-manifest-schema",
    "build-digest-mismatch",
    "build-key-mismatch",
    "build-source-mismatch",
    "build-environment-incompatible",
    "build-runtime-incompatible",
    "build-archive-missing",
    "build-archive-corrupt",
    "build-sidecar-missing",
    "build-sidecar-corrupt",
    "build-asset-missing",
    "build-inventory-incomplete",
    "build-inventory-unexpected",
)

#: Why a producer refused to certify its own cell. Kept apart from every other
#: rejection tuple: these are decided ON the producer, before any artifact is
#: published, and each one means "this job did not prove what it was asked to
#: prove" rather than "a test failed" or "an input was unreadable".
COMPLETION_REJECTIONS = (
    "completion-plan-unreadable",
    "completion-cell-unknown",
    "completion-cell-not-executing",
    "completion-manifest-missing",
    "completion-manifest-schema",
    "completion-manifest-provenance",
    "completion-manifest-target",
    "completion-manifest-selection",
    "completion-report-missing",
    "completion-report-malformed",
    "completion-report-duplicate",
    "completion-test-missing",
    "completion-test-unexpected",
    "completion-test-failed",
    "completion-skip-unapproved",
    "completion-expected-empty",
    "completion-companion-incomplete",
    "completion-companion-failed",
    "completion-backend-unproven",
    "completion-test-stranded",
)

#: Why a producer refused a dispatch row before running anything. A row carries
#: dispatch identity alone, so every one of these means the row and the plan
#: disagree about what this run scheduled — the class of defect direct cell
#: execution exists to make impossible to ignore.
CELL_CONTRACT_REJECTIONS = (
    "cell-contract-row",
    "cell-contract-head",
    "cell-contract-unknown",
    "cell-contract-duplicate",
    "cell-contract-not-executing",
    "cell-contract-mismatch",
    "cell-contract-package",
    "cell-contract-build",
)

#: The tier markers `_tier_filter` builds every canonical selection from. The
#: filter STRINGS stay in `just/devops.just` — copying them here is the drift
#: this feature exists to remove — but the vocabulary is what tells an ad hoc
#: `-E 'test(one_test)'` apart from a tier expression, which is the only way a
#: producer can notice a filter that shrank its expected and observed sets
#: together. `test_completion.py` checks the shipped filters against it.
TIER_MARKERS = ("level2_", "level3_", "browser_", "real_", "slow_", "perf_")

#: What a canonical selection must say for each tier, as data rather than as
#: the filter strings. `completion.py` binds a listing's recorded expression
#: to the cell's gate through this table, so a `_tier_filter` that drifted to
#: another tier's marker cannot certify itself: `nextest list` and `nextest
#: run` would agree with each other and disagree with this. A positive tier
#: selects exactly its own marker. An L1-shaped tier negates a union of
#: markers that MUST take every other tier out and MAY also take out the
#: L1-internal ones — `slow_` unless `l1-include-slow`, `perf_` for
#: `git-wt-cli` — because those two vary by package and switch, not by gate.
CANONICAL_SELECTION: dict[str, Any] = {
    "selects": {"L2": "level2_", "L3": "level3_", "browser": "browser_", "real": "real_"},
    "excludes": {
        "tiers": ["L1", "sanity"],
        "must": ["level2_", "level3_", "browser_", "real_"],
        "may": ["slow_", "perf_"],
    },
}

#: Cap on `failed_tests` carried in a receipt cell. A failing L1 suite can name
#: thousands of tests; a Git note is not a report store. Past the cap the cell
#: sets `failure_detail_truncated` and the full list stays in the host report.
FAILURE_DETAIL_LIMIT = 20

_SHA = re.compile(r"[0-9a-f]{40}")
_IDENTITY = re.compile(r"[0-9a-f]{8,64}")

#: A Windows drive prefix. `C:rel.rs` is drive-relative rather than absolute,
#: so the leading-slash test does not cover it.
_DRIVE = re.compile(r"[A-Za-z]:")

#: A planned build key: sixteen lowercase hex digits of XXH64, as `ci-build
#: key` writes it. Narrower than [`_IDENTITY`] on purpose — a SHA-256 here
#: would mean something computed the key outside the one hashing boundary.
_BUILD_KEY = re.compile(r"[0-9a-f]{16}")


# ---------------------------------------------------------------------------
# Field contract
# ---------------------------------------------------------------------------

#: Required keys, in the order a reader should expect them. Value is `True` for
#: a required key and `False` for one that may be absent.
RESOLVED_PLAN_FIELDS: dict[str, bool] = {
    "schema_version": True,
    "base": True,
    "head": True,
    "change_class": True,
    #: What changed, bucketed once from the changed paths. A sibling of
    #: `change_class`, never a summary of it: `change_class` is derived from the
    #: gating packages a change selects, so the two are allowed to disagree and
    #: a reader is seeing the truth when they do.
    "change_inventory": True,
    "full_scope": True,
    "full_scope_gates": True,
    "areas": True,
    "packages": True,
    #: Packages whose own source changed, as opposed to packages the plan
    #: selected. Kept distinct because AC1 is stated over the difference: a
    #: direct reverse dependent is reported and never selected.
    "source_packages": True,
    #: Direct reverse Cargo dependents of `source_packages` that the plan did
    #: NOT select. Reported so a reader can see the seam OQ1 governs; they
    #: receive no area, package record, or cell under any OQ1 option.
    "reverse_dependencies": True,
    #: The `.github/ci/environments.json` records the cells were resolved
    #: against, verbatim. Evidence application and the legacy projection need
    #: runner labels, native keys, and capabilities; carrying them is what
    #: lets CI act on a receipt without consulting the checkout's table.
    "environments": True,
    "cells": True,
    #: The run-scoped build records the executing test cells consume, one per
    #: distinct planned build key. Empty when nothing executes: evidence-
    #: satisfied and governed cells create no consumer demand, so an all-reused
    #: plan schedules no owner at all.
    "builds": True,
    "accepted_evidence": True,
    #: The snapshot of `.github/ci/ci-baseline.toml`'s approved exact-skip
    #: budget, with the entries that apply to this plan's cells and provenance
    #: naming the file and its content hash. Required: an optional snapshot
    #: would let a plan silently carry no policy at all, and the producer that
    #: decides whether an observed skip is approved reads only the plan.
    "skip_policy": True,
    #: The dispatch rows derived from the executing cells, `{area: {test,
    #: check, lint, wsl, has_*_rows}}`. Optional and derived: `row_sets` is the
    #: one function that computes it, every consumer re-derives rather than
    #: trusting a carried copy, and it rides in the document so the renderer
    #: and the workflow show the same dispatch.
    "rows": False,
    #: Why each rejected receipt cell was refused, one coded reason per entry.
    #: Optional because a plan resolved with no evidence at all has nothing to
    #: report; `just ci-local --plan` renders it when present (AC7).
    "evidence_rejections": False,
    "policy_gaps": True,
    "prohibited_cells": True,
    "job_estimate": True,
    "preflight_os": True,
    "preflight_reason": True,
    "flags": True,
    #: The GitHub event the plan was resolved for, and the environments that
    #: event does not schedule (`{name, events}`) or that an earlier run of
    #: another event already validated for this tree (`{name, event}`). All
    #: three are optional and absent rather than empty, so a plan resolved
    #: without an event is byte-identical to one from before they existed
    #: (fixes/2026-09-18-ci-cadence).
    "event": False,
    #: The committed `rust-toolchain.toml` channel the plan was resolved
    #: with: an attempt proof's compiler is compared with it. Written by the
    #: reporting-generation planner; absent from any other plan, so that
    #: plan's attempts are not compared with a toolchain.
    "rust_toolchain": False,
    "deferred_environments": False,
    "proven_environments": False,
    #: Environments in the plan's table for their build records and preflight
    #: runner alone (`{name, for}`): the event did not schedule them, but a
    #: scheduled archive-only guest runs what they compile. Optional and absent
    #: rather than empty (fixes/2026-09-19-nightly-scope).
    "producing_environments": False,
    #: One entry per scheduled environment on a nightly: where that
    #: environment's comparison anchor is and why (`COVERAGE_ANCHOR_FIELDS`).
    #: Optional and absent on every other event, so no other plan changes.
    "coverage_anchors": False,
    #: Present exactly on a release-readiness plan (`ci-planner select
    #: --release-packages-file`): the candidates it selected, the named
    #: packages it refused as release-ineligible, and the environments of its
    #: table that own no cell (`RELEASE_SCOPE_FIELDS`). Optional and absent on
    #: every other plan, so no other plan changes by a byte.
    "release_scope": False,
    #: Present exactly when the planner was handed a release comparison that
    #: is not an ordinary change (`RELEASE_COMPARISON_FIELDS`). Optional and
    #: absent on every other plan; a present null is invalid.
    "release_comparison": False,
}

RELEASE_COMPARISON_FIELDS: dict[str, bool] = {
    #: The plan's own head: the proposed or accepted release commit.
    "head": True,
    "outcome": True,
    #: One of `RELEASE_COMPARISON_REASONS[outcome]`.
    "reason": True,
    #: The environments whose selection read the narrowed range, sorted.
    #: Non-empty only on a `conforming` outcome; empty when no range was
    #: narrowed (an explicit full run, full or incomparable anchors).
    "applied_environments": True,
    #: The Release PR. Required on `conforming` and `rejected`; an
    #: `unavailable` comparison omits it when it never identified one.
    "pr": False,
    #: H, the tested commit the release edit is compared with. Required on
    #: `conforming` and `rejected`.
    "base": False,
    #: The parsed `release-guard check` result (`RELEASE_VERDICT_FIELDS`).
    #: Required on `conforming` and `rejected`, absent on `unavailable`.
    "verdict": False,
    #: The embedded or test-read changelog, exactly on `changelog-input`.
    "path": False,
}

#: The reasons each `release_comparison` outcome admits. A `rejected`
#: outcome is the guard's own (`guard-rejected`), a package set that differs
#: from the compared Release PR's (`package-selection`), or a conforming edit
#: whose changelog compiled code reads (`changelog-input`); `unavailable`
#: carries the forge comparison's failure or the planner's own.
RELEASE_COMPARISON_REASONS: dict[str, tuple[str, ...]] = {
    "conforming": ("verified",),
    "rejected": ("guard-rejected", "package-selection", "changelog-input"),
    "unavailable": (
        "record-missing", "record-invalid", "association-mismatch", "stale-base",
        "tree-mismatch", "comparison-unavailable",
    ),
}

#: `release-guard check`'s verdict (`release/docs/guard.md`), as a plan
#: carries it. Every field is required.
RELEASE_VERDICT_FIELDS: dict[str, bool] = {
    "schema_version": True,
    "base": True,
    "head": True,
    "base_tree": True,
    "head_tree": True,
    "outcome": True,
    #: Sorted by name; non-empty on a conforming verdict.
    "packages": True,
    #: Every changed path, sorted; non-empty on a conforming verdict.
    "paths": True,
    #: Sorted; empty exactly on a conforming verdict.
    "violations": True,
}

RELEASE_VERDICT_PACKAGE_FIELDS: dict[str, bool] = {
    "name": True,
    "manifest": True,
    "changelog": True,
    "from": True,
    "to": True,
}

RELEASE_VERDICT_VIOLATION_FIELDS: dict[str, bool] = {
    #: Empty when the violation names no single path (`no-version-bump`).
    "path": True,
    "code": True,
    "detail": True,
}

RELEASE_SCOPE_FIELDS: dict[str, bool] = {
    #: The release candidates the plan selected: its publication scope. The
    #: consumers it reports (`reverse_dependencies`, a check cell's
    #: `dependents`) widen the evidence a release needs, never this list.
    "packages": True,
    #: `{package, reason}` for each named package `release-plz.toml` does not
    #: enable; such a package holds no record and no cell.
    "ineligible_packages": True,
    #: Table environments owning no cell. One cannot establish readiness.
    "environments_without_cells": True,
}

COVERAGE_ANCHOR_FIELDS: dict[str, bool] = {
    "environment": True,
    "mode": True,
    #: A full Git object ID when `mode` is `incremental`, null when `full`.
    "anchor": True,
    "reason": True,
    "source": True,
    #: `{package, gate}` cells the current policy requires that the anchor's
    #: certification does not cover under the same coverage contract (expired
    #: gaps, newly declared gates, new backends or test features inside a
    #: gate, every cell of a legacy anchor), selected whatever the diff says.
    "policy_delta": True,
    #: `{package, gate}` cells the anchor already covers and this plan does not
    #: reselect. They are what keeps coverage transitive: a nightly that
    #: executes nothing still certifies the cells its anchor proved.
    "inherited_cells": True,
    #: `{package, gate}` cells the anchor covers that this plan selects anyway
    #: because published evidence for them (a later qualifying failure no
    #: passing retry supersedes, or results nothing orders) requires
    #: execution. Each is a plan cell; none is also inherited.
    "reopened_cells": True,
    #: `{package, gate, contract}` for every cell current policy requires of
    #: this environment, `contract` being the planner's `coverage_contract`.
    #: The certification copies the contract of each cell it covers from here,
    #: so a later nightly can tell a cell whose contract changed (a new
    #: backend or test feature) from one its anchor proved.
    "required_cells": True,
    #: The would-be plan (`INHERITED_PROBE_FIELDS`) the planner asked the
    #: evidence reader about, filtered to `inherited_cells` after reopening:
    #: those cells as candidates, the package records they name, and the build
    #: records they reference. A protected reader re-verifies exactly these
    #: cells under the feature and build identities the planner judged; the
    #: plan digest binds them. Written on every row by the current planner
    #: (empty lists when nothing is inherited) and absent on older plans.
    "inherited_probe": False,
    #: `{package, gate, selected, inherited}` for every required cell whose
    #: entry carries `components`: the component digests this plan's own cell
    #: actually runs (`selected`) and those its anchor proves (`inherited`).
    #: Absent on a row with no component-bearing cell.
    "component_coverage": False,
}

INHERITED_PROBE_FIELDS: dict[str, bool] = {"packages": True, "cells": True, "builds": True}

#: The digests binding an incremental source to the stored anchor envelope it
#: was read from: the certification's and its stored plan's SHA-256. Optional
#: members of a coverage source, so anchor inputs and plans written before
#: them stay valid; each is 64 lowercase hex for a `nightly-certified` source
#: and null for any other. The plan writes both on every row, null when its
#: anchor input supplied none.
ANCHOR_SOURCE_DIGESTS = ("certification_sha256", "plan_sha256")

#: A certification's `anchors_used` entry: the plan's anchor without its
#: `required_cells`, which the certification already carries as contracts on
#: `covered_cells`, and without the fields added after certification v1
#: (`inherited_probe` and the source digests), so a certification's bytes do
#: not depend on which planner generation wrote its plan. The certification's
#: `plan_identity` still binds the whole plan. Project with
#: [`certification_anchor`].
CERTIFICATION_ANCHOR_FIELDS: dict[str, bool] = {
    key: value
    for key, value in COVERAGE_ANCHOR_FIELDS.items()
    if key not in ("required_cells", "inherited_probe", "component_coverage")
}

CERTIFICATION_SOURCE_FIELDS: dict[str, bool] = {"kind": True, "run_id": True, "head": True}
COVERAGE_SOURCE_FIELDS: dict[str, bool] = CERTIFICATION_SOURCE_FIELDS | {
    name: False for name in ANCHOR_SOURCE_DIGESTS
}


def certification_anchor(entry: dict[str, Any]) -> dict[str, Any]:
    """`entry`, a plan's coverage anchor, projected to the certification v1 field set."""
    projected = {key: value for key, value in entry.items() if key in CERTIFICATION_ANCHOR_FIELDS}
    source = projected.get("source")
    if isinstance(source, dict):
        projected["source"] = {
            key: value for key, value in source.items() if key in CERTIFICATION_SOURCE_FIELDS
        }
    return projected

CERTIFICATION_FIELDS: dict[str, bool] = {
    "schema_version": True,
    "run_id": True,
    "attempt": True,
    "workflow_path": True,
    "event": True,
    "head": True,
    "tree": True,
    "environment": True,
    "coverage_policy_version": True,
    "environments_digest": True,
    "plan_identity": True,
    #: Why each environment of the run was anchored where it was, so a
    #: certification states which history it was built on.
    "anchors_used": True,
    "certified": True,
    "cells": True,
    "covered_cells": True,
    "audits": True,
}

#: The document `reuse_validation.py nightly-anchors` hands the planner: the
#: anchor resolved for each environment the nightly schedules, plus the cells
#: each certified anchor covers. The plan's own `coverage_anchors` is derived
#: from it, so this is a planning input, not a stored contract.
ANCHOR_INPUT_SCHEMA_VERSION = 1
ANCHOR_INPUT_FIELDS: dict[str, bool] = {"schema_version": True, "anchors": True}
ANCHOR_INPUT_ENTRY_FIELDS: dict[str, bool] = {
    "environment": True,
    "mode": True,
    "anchor": True,
    "reason": True,
    "source": True,
    #: Null when the anchor proves no list of cells (a full-scope fallback or a
    #: legacy run); a list, possibly empty, of `{package, gate, contract}` for a
    #: certified anchor.
    "covered_cells": True,
}

CERTIFICATION_CELL_COUNTS = ("executing", "reused", "accepted_gap", "inherited")
CERTIFICATION_AUDIT_FIELDS: dict[str, bool] = {"required": True, "passed": True}

#: `paths` and `counts` are present exactly when `diff_available` is true, and
#: `reason` exactly when it is false. A manual full-scope run consulted no diff;
#: recording empty buckets would read as "nothing changed", which is a different
#: and false claim.
CHANGE_INVENTORY_FIELDS: dict[str, bool] = {
    "diff_available": True,
    "paths": False,
    "counts": False,
    #: The subset of the diff's paths that were REMOVED. Gated exactly like
    #: `paths` and `counts`. Declared rather than inferred: `git diff
    #: --name-only` cannot tell a deletion from a path that is simply not there,
    #: and a consumer that treated every missing path as a deletion would stop
    #: checking a file the diff named.
    "deleted": False,
    "reason": False,
}

#: Top-level fields only a historical generation carries. Required there, so a
#: stored plan keeps its exact shape, and never interpreted: the guard's scan
#: scope it held no longer reaches any reader.
HISTORICAL_PLAN_FIELDS: dict[str, bool] = {
    "archive_guard": True,
}

AREA_FIELDS: dict[str, bool] = {
    "area": True,
    "selection_reason": True,
    "packages": True,
    #: Which dispatch form this area is on (ruling R9). Required, because
    #: "unstated" is the one answer a workflow branching on it cannot act on.
    "execution_path": True,
}

#: The plan's snapshot of the hand-edited exact-skip policy. `source` and
#: `content_hash` are the provenance: which file was read and what it hashed
#: to, so an audit reading the plan alone can say what policy it is applying.
SKIP_POLICY_FIELDS: dict[str, bool] = {
    "source": True,
    "content_hash": True,
    "entries": True,
}

#: One approved exact-test skip, keyed like every other stored result. `backend`
#: narrows it to one L2 terminal backend; `expiry` is optional but an expired
#: entry is refused rather than ignored.
SKIP_ENTRY_FIELDS: dict[str, bool] = {
    "package": True,
    "environment": True,
    "gate": True,
    "owner": True,
    "reason": True,
    "source_run": True,
    #: The exact `<testsuite>::<testcase>` identities approved, as the baseline
    #: file spells them. Optional: an entry that names none approves any
    #: observed skip in its cell, which is the widest an approval can be and
    #: still be owned, dated, and attributable.
    "tests": False,
    "backend": False,
    "expiry": False,
}

PACKAGE_FIELDS: dict[str, bool] = {
    "package": True,
    "area": True,
    "selection_reason": True,
    "gates": True,
    "targets": True,
    "tiers": True,
    "test_args": True,
    "check_args": True,
    "l2_backends": True,
    "runner_tools": True,
    "companion_suites": True,
    #: Build outputs the producer must add to this package's archive, relative
    #: to the profile output directory. Declared by the package because the
    #: package is what breaks when one is missing.
    "archive_includes": True,
    #: Named build sidecars from `.github/ci/sidecars.json` — another package's
    #: binaries, compiled by the producer and shipped beside the archive
    #: because a consumer with no Cargo cannot build one.
    "sidecars": True,
    #: The package's `l1-include-slow` policy, which `cell_contract.py` hands
    #: the test job; it is resolved from the plan, never re-read.
    "l1_include_slow": True,
    "native": True,
    #: The package's `requires-toolchain` policy: its L1 drives `cargo`/`rustc`
    #: itself, so the consumer provisions the pinned toolchain where the
    #: environment has `cargo_toolchain`. Resolved per cell by
    #: `cell_contract.py`, never re-read from the checkout. Optional (absent reads as false) so a plan
    #: written before the field existed still projects.
    "requires_toolchain": False,
    #: The governance of a `gates = false` package: exclusion class, owner,
    #: reason, expiry. Present exactly when `gates` is empty, because the
    #: rollup's policy document is projected from the plan and reads it there.
    "exclusion": False,
    #: Repository-relative manifest directories of the package's build closure,
    #: dev-dependencies included. The gate-input identity of spec section 3.3
    #: is computed over these plus the gate's global inputs. Optional: a plan
    #: that omits it simply makes its cells exact-tree-only for reuse.
    "input_paths": False,
    #: Versions 14 and 15, written together: the files the package's gate-input
    #: identity leaves out of `input_paths` (only the tests of the dependency
    #: that owns them compile them) and the compiled files it adds from outside
    #: them. Sorted, each path once. Both absent means the planner could not
    #: read the workspace's compile routes. A consumer of `input_paths` for
    #: anything but the identity ignores both.
    "input_exclusions": False,
    "input_additions": False,
    #: The unchanged direct reverse dependencies compiled inside this package's
    #: own `ubuntu-latest` check cell (Open Question 1, Option B): the sorted
    #: `dependents` names and the explicit `check_args` that compile them.
    #: Present exactly when at least one is attributed, even when the event
    #: schedules no `ubuntu-latest` and so plans no check cell to compile them
    #: (a push its pull request proved); never names a package the plan also
    #: selects.
    "dependent_seam": False,
    #: A package declaring `unimplemented`: `{reason, tests_found}`. While
    #: `tests_found` is false the package has no test tier and no test cell;
    #: once true it is scheduled normally and the marker is stale.
    "unimplemented": False,
    #: A reporting generation only, and present only as `true`: the
    #: package is in the reporting view and holds no dispatch work — no cell,
    #: no area membership, no row. Its record carries the metadata a reporting requirement's input
    #: closure needs, nothing more.
    "reporting_only": False,
}

CELL_FIELDS: dict[str, bool] = {
    "package": True,
    "area": True,
    "environment": True,
    "gate": True,
    "execution": True,
    "origin": True,
    "state": True,
    #: Whether a local receipt may ever satisfy this cell. False for `check`
    #: (no receipt records one) and for an L1 host a companion suite needs;
    #: decided by policy at resolution time so applying evidence later needs
    #: no policy.
    "reusable": True,
    "target_kinds": True,
    "compile_coverage_from": True,
    "selection_reason": True,
    "evidence": False,
    "failure_reason": False,
    #: Versions 10 and later, added in place: the verifier's typed blocking
    #: disposition, `{kind, reason, references}` (see
    #: [`blocking_evidence_problems`]). Kind `failure` rides only on a
    #: `known-failure` cell, which then carries no legacy `evidence`; kind
    #: `conflict` rides only on an executing cell, as context for the result
    #: it still owes. Absent is every cell's meaning before the amendment.
    "blocking_evidence": False,
    "gap": False,
    "prohibition": False,
    #: On a `check` cell only: the package record's `dependent_seam.dependents`,
    #: carried so a reader of the cell alone sees what it also compiled.
    "dependents": False,
    #: The registered companion suites THIS cell must run: name, canonical
    #: recipe, declared environment, and whether counts are expected. Present
    #: only on a cell a companion attaches to, which is the same cell R7 makes
    #: non-reusable.
    "companions": False,
    #: On a `lint` or `L1` cell with companions only: the cell's required work
    #: is those companions and NOT the package's own Clippy or Cargo tests,
    #: because nothing selected the package's Rust work there. Optional, so
    #: every cell written before it stays valid.
    "companions_only": False,
    #: On a companion-only L1 cell: the governed Cargo capability
    #: gap (`cargo_toolchain`) its package's Cargo tests stand under on this
    #: environment, while the cell's non-Cargo checks still run. Optional.
    "cargo_gap": False,
    #: The planned build key this cell executes. Present exactly on an
    #: executing [`BUILD_GATES`] cell: a reused, governed, or prohibited cell
    #: consumes no build, and lint and check compile their own configurations.
    "build": False,
    #: The nextest profile this cell's gate command and its expected-test
    #: listing both select. Present exactly where `build` is, and for the same
    #: reason: a lint or check gate drives no nextest selection at all, so a
    #: profile on one is a misbinding rather than a harmless extra.
    "profile": False,
    #: Whether this cell provisions Node and pnpm before its gate. Optional and
    #: present only when true, like `requires_toolchain`: absent reads as false,
    #: so a plan written before the field existed still projects.
    "requires_node": False,
    #: The terminal backends THIS cell must prove drove a test: the sorted,
    #: non-empty subset of the package's `l2_backends` that the cell's
    #: environment can host. Present exactly on an executing L2 cell. The
    #: producer requires these through `BISCUIT_TEST_REQUIRED_BACKENDS`, records
    #: them in its expected manifest, and `completion.py` demands a proof for
    #: each — reading the package-wide list instead is what refused every
    #: mixed-backend cell before schema version 6.
    "backends": False,
    #: On an L1 cell a changed test input selected: the nextest filterset naming
    #: exactly the tests that read it. The producer intersects it with the
    #: tier's own expression (`BISCUIT_TEST_NARROW`) in both the gate and its
    #: expected-test listing. Such a cell is satisfied only by an exact-tree
    #: receipt cell carrying the same filter, from any host
    #: (docs/cicd/test-inputs.md). Optional: absent means the whole tier.
    "test_filter": False,
    #: Versions 14 and 15, exactly beside `test_filter`: one of `FILTER_KINDS`,
    #: and the sorted, unique `SELECTOR_FIELDS` records the filter text is
    #: derived from (`selector_filter`).
    "filter_kind": False,
    "selectors": False,
    #: Versions 14 and 15, on a pull request's `ubuntu-latest` lint cell: for
    #: each of `NATIVE_LINT_ENVIRONMENTS` the planner judged, whether a local
    #: lint there can stand for this cell (`NATIVE_LINT_FIELDS`).
    "native_lint": False,
    #: Versions 14 and 15, on an executing companion-only `ubuntu-latest` lint
    #: cell: the passing evidence that satisfied its Clippy, while the
    #: companions it still owes run. Names the cell itself, and `supplied_by`
    #: when a native lint supplied it.
    "clippy_evidence": False,
}

#: The top-level arrays a reporting generation (`REPORTING_PLAN_SCHEMA_VERSIONS`
#: and historical 9) requires and every other one never carries.
#: Each is required even when empty: an empty array is an explicit "none",
#: and absence is what an older generation means by "unknown".
REPORTING_PLAN_FIELDS: dict[str, bool] = {
    #: The environment-table records the requirements were resolved against,
    #: sorted by name. Every `environments` record appears here verbatim; on a
    #: pull request the view also carries the environments the event defers.
    "reporting_environments": True,
    #: The pre-reuse requirement rows, one per `{package, environment, gate}`,
    #: sorted by that key. Evidence overlay never changes them; `cells` is the
    #: event's dispatch view of the same selection.
    "reporting_requirements": True,
    #: One `{producer, native}` row per archive producer that compiles
    #: `schematic-gen` before reuse pruning, sorted by producer.
    "fresh_output_guards": True,
}

#: The document fields versions 14 and 15 add.
REFINED_PLAN_FIELDS: dict[str, bool] = {
    #: The cells the plan narrowed or left out of ordinary scope
    #: (`REDUCTION_FIELDS`), sorted by cell. Empty means none.
    "reductions": True,
    #: The sorted packages `reductions` names on `ubuntu-latest`.
    "reduced_packages": True,
    #: The packages a verified run receipt sent back to ordinary Linux scope.
    #: Absent rather than empty.
    "restored": False,
    #: On a pull request: the environment records of the native lints the plan
    #: schedules nothing for but whose local lint may stand for Linux lint,
    #: sorted by name. They state the build contract that evidence is judged
    #: against. Absent rather than empty.
    "lint_suppliers": False,
}

#: One selected test, test family, or whole test binary; `test` is absent
#: exactly when `match` is `binary`.
SELECTOR_FIELDS: dict[str, bool] = {"binary_id": True, "match": True, "test": False}

REDUCTION_FIELDS: dict[str, bool] = {
    "package": True,
    "environment": True,
    "gate": True,
    #: `filtered` (the plan's cell carries a `test_filter`) or `omitted` (the
    #: plan carries no Cargo work for it).
    "state": True,
    "reasons": True,
}

#: One supplier's verdict; `reason` is present exactly when it is `refused`.
NATIVE_LINT_FIELDS: dict[str, bool] = {"state": True, "reason": False}

#: One reporting requirement: a cell coordinate and what covering it takes.
REPORTING_REQUIREMENT_FIELDS: dict[str, bool] = {
    "package": True,
    "area": True,
    "environment": True,
    "gate": True,
    "coverage": True,
}

#: What a requirement demands of any attempt that covers it, independent of
#: build IDs and dispatch-only fields (`execution`, `origin`, `state`,
#: `selection_reason`, `build`).
REPORTING_COVERAGE_FIELDS: dict[str, bool] = {
    #: `REPORTING_MODES`, derived from the gate and the environment's
    #: `archive_only` capability.
    "mode": True,
    "target_kinds": True,
    #: The package's isolated feature arguments (its `test_args`), as a build
    #: identity spells them.
    "features": True,
    #: `{check_args, runner_tools}`, the package record's invocation policy.
    "invocation": True,
    #: The sorted names of the companion suites the cell must run.
    "companions": True,
    #: A governance record (the cell's `gap`) or null. A record with
    #: `governed: true` is an accepted gap, never a pass.
    "gap": True,
    #: Present exactly on a test gate (`BUILD_GATES`).
    "profile": False,
    #: Present only on a narrowed L1 row; the cell's `test_filter`,
    #: `filter_kind`, and `selectors`.
    "test_filter": False,
    "filter_kind": False,
    "selectors": False,
    #: Present exactly on an L2 row: the sorted hostable backends.
    "backends": False,
    #: Present exactly on a check row: the sorted dependents it compiles.
    "dependents": False,
    #: Present only as `true`, on a lint or L1 row whose work is its companions.
    "companions_only": False,
    #: Present only on a companion-only L1 row: its cell's `cargo_gap`.
    "cargo_gap": False,
}

REPORTING_INVOCATION_FIELDS: dict[str, bool] = {"check_args": True, "runner_tools": True}

#: `native-or-archive`: a native-capable test cell, proved by a compatible
#: native run or a verified archive. `archive`: an archive-only environment's
#: test cell. `native`: a command gate, compiled on the planned environment.
REPORTING_MODES = ("native-or-archive", "archive", "native")

FRESH_OUTPUT_GUARD_FIELDS: dict[str, bool] = {"producer": True, "native": True}

#: The one package whose fresh-output guard a build owner runs.
FRESH_OUTPUT_PACKAGE = "schematic-gen"

#: One immutable compile configuration, its native owner, and every result cell
#: that executes its outputs. Identity is `{package, producer, key}`; area is
#: never part of it, and `key` is the digest of [`BUILD_IDENTITY_FIELDS`].
BUILD_FIELDS: dict[str, bool] = {
    "key": True,
    "package": True,
    #: The native environment that compiles this record. Exactly one — a build
    #: key with two owners is what plan validation exists to refuse.
    "producer": True,
    #: `build-<package>-<producer>-<key>`. Package-keyed like every other
    #: store; `build` is an internal artifact tier, never a result-cell gate.
    "artifact": True,
    #: The execution environments the producer's contract permits, whether or
    #: not this run consumes them all.
    "compatible_environments": True,
    #: Why a consumer outside the producer's own environment is allowed. Human
    #: prose for `ci-plan`; the machine rule is the environment table's.
    "compatibility_reason": True,
    #: The `{environment, gate}` cells that execute these outputs, sorted. A
    #: record with none is removed rather than left unconsumed.
    "consumers": True,
    #: Every plan-known input the key was computed from, unhashed. Stored so a
    #: reader can see *why* two cells share or split a key without recomputing
    #: the digest, and so the producer's realized manifest has something to
    #: check itself against.
    "identity": True,
}

BUILD_CONSUMER_FIELDS: dict[str, bool] = {"environment": True, "gate": True}

#: The compile-affecting inputs the planner knows. Discovered inputs — the
#: actual linker and native-library versions, the archive checksums — belong to
#: the producer's realized manifest, not here.
BUILD_IDENTITY_FIELDS: dict[str, bool] = {
    #: The plan's head. One revision is the identity of both the source tree
    #: and, with `lockfile` below, the resolved dependency graph.
    "source_commit": True,
    "lockfile": True,
    "rust": True,
    "nextest": True,
    "host": True,
    "target": True,
    "profile": True,
    "rustflags": True,
    "cargo_config": True,
    "linker": True,
    "archive_format": True,
    "package": True,
    "target_kinds": True,
    #: The package's isolated feature arguments, verbatim. Two packages with
    #: different feature graphs split keys even in one owner's target tree.
    "features": True,
    "native": True,
    "archive_includes": True,
    "sidecars": True,
}

RECEIPT_FIELDS: dict[str, bool] = {
    "schema_version": True,
    "environment": True,
    "base": True,
    "head": True,
    "tree": True,
    "scope_identity": True,
    "completion": True,
    "host": True,
    "cells": True,
}

#: The optional receipt-cell field naming a mixed cell's nextest reports,
#: whose `report` is its maintenance case results. The adapter cites each
#: beside `report` and leaves the field out of the observation's cell, so a
#: local mixed observation has a hosted one's shape. Not in
#: `RECEIPT_CELL_FIELDS`, which is also the observation cell's contract.
CARGO_REPORTS = "cargo_reports"

RECEIPT_CELL_FIELDS: dict[str, bool] = {
    "package": True,
    "gate": True,
    "outcome": True,
    "exit_code": True,
    "completion": True,
    "counts": True,
    "duration_s": True,
    "gate_input_identity": True,
    "backends": True,
    "report": True,
    "failed_tests": False,
    "failure_detail_truncated": False,
    #: `{key, digest}` of the build record this cell's tests actually ran from,
    #: when the run consumed a verified archive. Optional because a cell that
    #: compiled in place has no archive to name, and because every receipt
    #: written before archives existed must stay readable.
    "build": False,
    #: The narrowing the run applied (docs/cicd/test-inputs.md). A
    #: cell carrying it proves only those tests, and only on its exact tree;
    #: it never stands in for the whole tier.
    "test_filter": False,
    #: Which of `FILTER_KINDS` narrowed the cell. Absent beside a `test_filter`
    #: means `test-input`, the only kind there was when the field was added.
    "filter_kind": False,
}

#: What a receipt cell's `build` names: the PLANNED key and the producer's
#: REALIZED digest, read from the manifest the consumer verified.
RECEIPT_BUILD_FIELDS: dict[str, bool] = {"key": True, "digest": True}

HOST_FIELDS: dict[str, bool] = {"os": True, "kernel": True, "report_dir": True}

COLLECTION_FIELDS: dict[str, bool] = {
    "schema_version": True,
    "environment": True,
    "head": True,
    "tree": True,
    #: Sorted by `observation_id`; may be a real empty list (zero proof).
    "observations": True,
}

#: A version-4 collection. `commands` is sorted by
#: `observation.observation_id`, unique, and may be empty.
COMMAND_COLLECTION_FIELDS: dict[str, bool] = {**COLLECTION_FIELDS, "commands": True}

COMMAND_RECORD_FIELDS: dict[str, bool] = {
    #: A command observation (`command_observation` version 1).
    "observation": True,
    #: The attempt proof that supplements it (`attempt_proof` version 1).
    "proof": True,
    #: The bytes those two cite: member name to UTF-8 text.
    "members": True,
}

#: One completed or attempted run of one cell. Immutable: its id is the
#: identity of every other field, so republishing the same observation is a
#: no-op and the same id with different content is corruption.
OBSERVATION_FIELDS: dict[str, bool] = {
    "observation_id": True,
    #: The `observation_id` this one retries. Absent means "declares no retry";
    #: null is malformed. Supersession is never inferred from time.
    "retry_of": False,
    "producer": True,
    "base": True,
    "scope_identity": True,
    #: Whether the run as a whole finished; the cell carries its own.
    "completion": True,
    #: A version-2 receipt cell, unchanged.
    "cell": True,
    #: Absent exactly for a `hook` producer, which proves through the junit
    #: counts in the cell; required for every other producer kind.
    "proof": False,
    #: Immutable references to the reports the cell names.
    "reports": True,
    #: The package's isolated feature arguments the run used, verbatim, as the
    #: plan's build identity spells them. Absent means no feature arguments.
    "features": False,
}

OBSERVATION_PRODUCER_KINDS = ("hook", "rig", "hosted", "seed")

#: The host a producer ran on. `report_dir` is the durable directory holding
#: `host-dir` reports; it is optional only because a hosted producer has none.
OBSERVATION_HOST_FIELDS: dict[str, bool] = {
    "os": True,
    "kernel": True,
    "label": False,
    "report_dir": False,
}

OBSERVATION_PRODUCER_FIELDS: dict[str, bool] = {
    "kind": True,
    "host": True,
    "workflow": False,
    "run_id": False,
    "attempt": False,
    "seed_id": False,
}

#: What a `rig`, `hosted`, or `seed` producer cites to show the cell ran the work
#: the plan scheduled. `completion_record_digest` is required of a passing cell
#: only: `completion.py` refuses a run with a failing test, so a completed
#: failure has no record to cite, and the failure still blocks reuse without
#: one. A failing observation may also omit `proof` altogether, because a
#: failure needs no proof that everything else ran.
OBSERVATION_PROOF_FIELDS: dict[str, bool] = {
    "nextest_version": True,
    "target": True,
    "expected_listing_digest": True,
    "completion_record_digest": False,
}

#: A companion-only cell's proof: its case listing and completion record,
#: with none of the Cargo provenance (`nextest_version`, `target`) a Rust
#: proof carries together. Mirrors `CASE_ONLY_PROOF_FIELDS` in the Rust
#: evidence client's `contracts/original.rs`.
CASE_ONLY_PROOF_FIELDS: dict[str, bool] = {
    "expected_listing_digest": True,
    "completion_record_digest": False,
}


def _is_case_only_proof(proof: Any) -> bool:
    """Whether `proof` takes the case-only shape: no `nextest_version` or
    `target`, and a listing digest. Any other proof is judged as a Rust
    proof, so every historically reported problem is unchanged."""
    return (
        isinstance(proof, dict)
        and "nextest_version" not in proof
        and "target" not in proof
        and "expected_listing_digest" in proof
    )


#: Where a `rig` or `seed` producer retains the two documents its proof cites,
#: inside `producer.host.report_dir`. The proof carries only their digests, so
#: a reader on the producing host can recheck them byte for byte and a reader
#: elsewhere accepts them with provenance, as it does a `host-dir` report. A
#: directory therefore holds one run of one cell: a second run of the same
#: cell would replace the documents the first run's digests name.
PROOF_EXPECTED_FILE = "{package}-{gate}.expected.json"
PROOF_COMPLETION_FILE = "{package}-{gate}.completion.json"

OBSERVATION_REPORT_FIELDS: dict[str, bool] = {
    "path": True,
    "sha256": True,
    "bytes": True,
    "store": True,
}

#: Where a report's bytes live. `host-dir` is `producer.host.report_dir`;
#: `artifact` is a retained workflow artifact. An `artifact` reference needs a
#: probe to be verified, and without one it is treated as unavailable.
OBSERVATION_REPORT_STORES = ("host-dir", "artifact")

SCOPE_RECEIPT_FIELDS: dict[str, bool] = {
    "schema_version": True,
    "base": True,
    "head": True,
    "tree": True,
    "plan_schema_version": True,
    #: The canonical resolved plan, exactly as `--plan-out` writes it.
    "plan": True,
    #: Legacy wire projection retained for receipt-schema compatibility;
    #: consumers derive scheduling projections from the canonical plan.
    "scope": True,
}

#: Required keys of the retained legacy wire projection. Scheduling consumers
#: re-project from `plan`; validation preserves the receipt schema contract.
SCOPE_PROJECTION_FIELDS = (
    "packages",
    "areas",
    "scheduled_areas",
    #: The dispatch rows `ci.yml` hands each area, `{area: {test, check, lint,
    #: wsl, has_*_rows}}`. A scope receipt is re-projected from its carried
    #: plan rather than read back, so this is derived with everything else —
    #: but it is what the fan-out expands, so a projection without it would
    #: schedule nothing.
    "area_rows",
    "area_slugs",
    "source_packages",
    "reverse_dependencies",
    "full_scope",
    "full_scope_gates",
    "change_class",
    "preflight_os",
    "preflight_reason",
    "policy",
    #: The deterministic native build-owner matrix, one entry per producer
    #: environment that owns at least one record. Derived from the final plan,
    #: never re-planned.
    "build_owners",
    #: The same owners flattened one entry per planned record, plus the matrix
    #: vector and `runs-on` lookup `ci.yml`'s owner job expands. Present even
    #: when empty: an all-reused plan schedules no owner and must say so.
    "build_slices",
    "build_artifacts",
    "build_runners",
    "job_estimate",
    "flags",
)

COUNT_FIELDS = ("total", "passed", "failed", "skipped", "errored")

#: The producer's expected-test manifest. Every provenance field is required:
#: a listing that cannot say which environment, tier, target, nextest binary,
#: transport, and selection produced it is not comparable to any report, and
#: the one thing a v1 manifest could not express — why an identity is absent —
#: is exactly what the tightened skip rule now turns into a failure.
EXPECTED_MANIFEST_FIELDS: dict[str, bool] = {
    "schema_version": True,
    "environment": True,
    "tier": True,
    #: The target triple the listed binaries were COMPILED for, read from the
    #: listing itself. In archive mode that is the producer's target, not the
    #: consumer's host — which is the point: `cfg` decided what exists when the
    #: archive was built.
    "target": True,
    "nextest_version": True,
    "from_archive": True,
    "selection": True,
    "packages": True,
    #: The L2 terminal backends and companion suites the producer was told to
    #: require. Optional, and cross-checked against the plan rather than trusted:
    #: the plan is the source of truth, and a disagreement means the job was
    #: provisioned for different work than the plan scheduled.
    "backends": False,
    "companion_suites": False,
}

#: What the listing selected with. `filter` is `_tier_filter`'s expression for
#: this tier (package-scoped in archive mode); `profile` and `test_args` are the
#: cell's and the package's, so a producer that ran something else says so.
EXPECTED_SELECTION_FIELDS: dict[str, bool] = {
    "filter": True,
    "profile": True,
    "test_args": True,
    #: The narrowed cell's planned `selectors`, present exactly when it has any.
    "selectors": False,
}

#: One package's listing. Three disjoint identity sets: `tests` is what must
#: report a result, `ignored` what `#[ignore]` excused, and `excluded` what the
#: tier expression did not select. A test compiled out by `cfg` appears in none
#: of them — it does not exist on this target.
EXPECTED_PACKAGE_FIELDS: dict[str, bool] = {
    "tests": True,
    "ignored": True,
    "excluded": True,
    #: The nextest IDs of the binaries `tests` come from. An identity alone does
    #: not say where the binary ID ends (`a::l1::x`). Optional for listings
    #: written before narrowed cells carried selectors; those cells require it.
    "binaries": False,
}

#: The completion record, keyed like every other stored result. `complete` is
#: never written false by a successful validation — the record exists only when
#: the producer proved its cell, so an absent record and a false one are the
#: same verdict to the audit (ruling R10).
COMPLETION_RECORD_FIELDS: dict[str, bool] = {
    "schema_version": True,
    "package": True,
    "environment": True,
    "gate": True,
    "complete": True,
    #: The revision the plan was resolved for and this job tested.
    "head": True,
    "run": True,
    "attempt": True,
    #: The nextest binary that both listed and ran this cell's tests (R4).
    #: Present exactly when the cell ran tests: a check or lint gate drives no
    #: nextest at all, and a placeholder there would read as a version.
    "nextest_version": False,
    #: Every staged report the comparison read, relative to the staging tree.
    #: The audit's inventory check: a record naming a report nothing uploaded
    #: is unproven coverage.
    "reports": True,
    #: The planned build key this cell consumed, present exactly when the cell
    #: references one.
    "build": False,
    #: The package's `input_paths` — what this gate's identity is computed over.
    #: Optional because a plan may omit them, which simply makes the cell
    #: exact-tree-only for reuse.
    "gate_inputs": False,
    #: The companion suites and L2 backends this cell proved, when it owed any.
    "companions": False,
    "backends": False,
}


def contract() -> dict[str, Any]:
    """The whole field contract, for cross-language assertion."""
    return {
        "resolved_plan": {
            "schema_version": RESOLVED_PLAN_SCHEMA_VERSION,
            "reporting_schema_version": REPORTING_PLAN_SCHEMA_VERSION,
            "predecessor_schema_version": PREDECESSOR_PLAN_SCHEMA_VERSION,
            "predecessor_reporting_schema_version": PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION,
            "readable_schema_versions": list(READABLE_PLAN_SCHEMA_VERSIONS),
            "reporting_schema_versions": list(REPORTING_PLAN_SCHEMA_VERSIONS),
            "maintenance_schema_versions": list(MAINTENANCE_PLAN_SCHEMA_VERSIONS),
            "maintenance_shapes": {location: list(members) for location, members in MAINTENANCE_PLAN_SHAPES.items()},
            "refined_schema_versions": list(REFINED_PLAN_SCHEMA_VERSIONS),
            "refined_shapes": {location: list(members) for location, members in REFINED_PLAN_SHAPES.items()},
            "earlier_schema_version": EARLIER_PLAN_SCHEMA_VERSION,
            "earlier_reporting_schema_version": EARLIER_REPORTING_PLAN_SCHEMA_VERSION,
            "historical_schema_versions": list(HISTORICAL_PLAN_SCHEMA_VERSIONS),
            "historical_reporting_schema_version": HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION,
            "historical_document": HISTORICAL_PLAN_FIELDS,
            "document": RESOLVED_PLAN_FIELDS,
            "reporting_document": REPORTING_PLAN_FIELDS,
            "refined_document": REFINED_PLAN_FIELDS,
            "selector": SELECTOR_FIELDS,
            "selector_matches": list(SELECTOR_MATCHES),
            "filter_kinds": list(FILTER_KINDS),
            "test_input_cell": dict(zip(("environment", "gate"), TEST_INPUT_CELL)),
            "test_filter_limit": TEST_FILTER_LIMIT,
            "reduction": REDUCTION_FIELDS,
            "reduction_states": list(REDUCTION_STATES),
            "native_lint": NATIVE_LINT_FIELDS,
            "native_lint_environments": list(NATIVE_LINT_ENVIRONMENTS),
            "native_lint_states": list(NATIVE_LINT_STATES),
            "reporting_requirement": REPORTING_REQUIREMENT_FIELDS,
            "reporting_coverage": REPORTING_COVERAGE_FIELDS,
            "reporting_invocation": REPORTING_INVOCATION_FIELDS,
            "reporting_modes": list(REPORTING_MODES),
            "fresh_output_guard": FRESH_OUTPUT_GUARD_FIELDS,
            "fresh_output_package": FRESH_OUTPUT_PACKAGE,
            "area": AREA_FIELDS,
            "package": PACKAGE_FIELDS,
            "cell": CELL_FIELDS,
            "build": BUILD_FIELDS,
            "build_consumer": BUILD_CONSUMER_FIELDS,
            "build_identity": BUILD_IDENTITY_FIELDS,
            "change_inventory": CHANGE_INVENTORY_FIELDS,
            "skip_policy": SKIP_POLICY_FIELDS,
            "skip_entry": SKIP_ENTRY_FIELDS,
            "row": list(ROW_FIELDS),
            "row_sets": list(ROW_SET_NAMES),
            "coverage_anchor": COVERAGE_ANCHOR_FIELDS,
            "coverage_source": COVERAGE_SOURCE_FIELDS,
            "inherited_probe": INHERITED_PROBE_FIELDS,
            "release_scope": RELEASE_SCOPE_FIELDS,
            "release_comparison": RELEASE_COMPARISON_FIELDS,
            "release_comparison_reasons": {
                outcome: list(reasons) for outcome, reasons in RELEASE_COMPARISON_REASONS.items()
            },
            "release_verdict": RELEASE_VERDICT_FIELDS,
            "release_verdict_package": RELEASE_VERDICT_PACKAGE_FIELDS,
            "release_verdict_violation": RELEASE_VERDICT_VIOLATION_FIELDS,
        },
        "certification": {
            "schema_version": CERTIFICATION_SCHEMA_VERSION,
            "coverage_policy_version": COVERAGE_POLICY_VERSION,
            "document": CERTIFICATION_FIELDS,
            "audits": CERTIFICATION_AUDIT_FIELDS,
            "cell_counts": list(CERTIFICATION_CELL_COUNTS),
            "anchor_modes": list(ANCHOR_MODES),
            "anchor_reasons": list(ANCHOR_REASONS),
            "anchor_source_kinds": list(ANCHOR_SOURCE_KINDS),
            "anchor": CERTIFICATION_ANCHOR_FIELDS,
            "anchor_source": CERTIFICATION_SOURCE_FIELDS,
        },
        "receipt": {
            "schema_version": RECEIPT_SCHEMA_VERSION,
            "legacy_schema_version": LEGACY_RECEIPT_SCHEMA_VERSION,
            "document": RECEIPT_FIELDS,
            "cell": RECEIPT_CELL_FIELDS,
            "cell_build": RECEIPT_BUILD_FIELDS,
            "host": HOST_FIELDS,
            "collection": {
                "schema_version": COLLECTION_SCHEMA_VERSION,
                "size_limit": COLLECTION_SIZE_LIMIT,
                "document": COLLECTION_FIELDS,
                "observation": OBSERVATION_FIELDS,
                "producer": OBSERVATION_PRODUCER_FIELDS,
                "producer_kinds": list(OBSERVATION_PRODUCER_KINDS),
                "host": OBSERVATION_HOST_FIELDS,
                "proof": OBSERVATION_PROOF_FIELDS,
                "report": OBSERVATION_REPORT_FIELDS,
                "report_stores": list(OBSERVATION_REPORT_STORES),
            },
            "command_collection": {
                "schema_version": COMMAND_COLLECTION_SCHEMA_VERSION,
                "size_limit": COMMAND_COLLECTION_SIZE_LIMIT,
                "document": COMMAND_COLLECTION_FIELDS,
                "record": COMMAND_RECORD_FIELDS,
            },
            "counts": list(COUNT_FIELDS),
            "failure_detail_limit": FAILURE_DETAIL_LIMIT,
            "unrecorded_measurement": UNRECORDED_MEASUREMENT,
        },
        "expected_manifest": {
            "schema_version": EXPECTED_MANIFEST_SCHEMA_VERSION,
            "document": EXPECTED_MANIFEST_FIELDS,
            "selection": EXPECTED_SELECTION_FIELDS,
            "package": EXPECTED_PACKAGE_FIELDS,
        },
        "completion_record": {
            "schema_version": COMPLETION_RECORD_SCHEMA_VERSION,
            "document": COMPLETION_RECORD_FIELDS,
            "rejections": list(COMPLETION_REJECTIONS),
        },
        "cell_contract": {
            "rejections": list(CELL_CONTRACT_REJECTIONS),
        },
        "scope_receipt": {
            "schema_version": SCOPE_RECEIPT_SCHEMA_VERSION,
            "document": SCOPE_RECEIPT_FIELDS,
            "projection": list(SCOPE_PROJECTION_FIELDS),
            "rejections": list(SCOPE_REJECTIONS),
        },
        "vocabulary": {
            "environments": list(ENVIRONMENTS),
            "gates": list(GATES),
            "build_gates": list(BUILD_GATES),
            "target_kinds": list(TARGET_KINDS),
            "executions": list(EXECUTIONS),
            "origins": list(ORIGINS),
            "cell_states": list(CELL_STATES),
            "execution_paths": list(EXECUTION_PATHS),
            "ci_profile": CI_PROFILE,
            "change_buckets": list(CHANGE_BUCKETS),
            "accepted_gap_state": ACCEPTED_GAP_STATE,
            "completions": list(COMPLETIONS),
            "outcomes": list(OUTCOMES),
            "rejections": list(REJECTIONS),
            "build_rejections": list(BUILD_REJECTIONS),
            "completion_rejections": list(COMPLETION_REJECTIONS),
            "tier_markers": list(TIER_MARKERS),
            "canonical_selection": CANONICAL_SELECTION,
        },
    }


def canonical(document: dict[str, Any]) -> str:
    """The byte form persisted to a Git note or a scope artifact.

    Sorted and separator-tight so a receipt round-trips to identical bytes;
    evidence comparison is a byte comparison, never a structural one.
    """
    return json.dumps(document, sort_keys=True, separators=(",", ":"))


def identity(text: str) -> str:
    """The hex identity of a canonical byte string.

    One function so a scope identity and a gate-input identity are comparable
    artifacts rather than two conventions. The width satisfies the `[0-9a-f]
    {8,64}` shape both receipt fields are validated against.
    """
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


# ---------------------------------------------------------------------------
# Validation
# ---------------------------------------------------------------------------


def _keys(
    where: str, value: Any, fields: dict[str, bool], code: str = "malformed-receipt"
) -> list[str]:
    if not isinstance(value, dict):
        return [f"{code}: {where} must be an object"]
    problems = [
        f"{code}: {where} is missing required field '{name}'"
        for name, required in fields.items()
        if required and name not in value
    ]
    problems += [
        f"{code}: {where} has unknown field '{name}'"
        for name in sorted(value)
        if name not in fields
    ]
    return problems


def _member(where: str, value: Any, allowed: tuple[str, ...], code: str) -> list[str]:
    if value in allowed:
        return []
    return [f"{code}: {where} is {value!r}, expected one of {list(allowed)}"]


def _sha(where: str, value: Any) -> list[str]:
    if isinstance(value, str) and _SHA.fullmatch(value):
        return []
    return [f"malformed-receipt: {where} is not a full Git object ID: {value!r}"]


def _str_list(where: str, value: Any, allowed: tuple[str, ...] | None = None) -> list[str]:
    if not isinstance(value, list) or not all(isinstance(item, str) for item in value):
        return [f"malformed-receipt: {where} must be a list of strings"]
    if allowed is None:
        return []
    return [
        f"malformed-receipt: {where} contains unknown value {item!r}"
        for item in value
        if item not in allowed
    ]


def _is_normalized_relative_path(entry: str) -> bool:
    """Whether `entry` is one POSIX-spelled path inside the repository.

    Containment is part of normalization here, not a separate rule: every
    consumer resolves a plan path against the checkout root, and `/etc/passwd`,
    `C:/windows`, or `pkg/../../outside.rs` each name a file nothing that read
    this plan agreed to read.
    """
    if not entry or entry != entry.strip():
        return False
    if "\\" in entry or entry.startswith("./"):
        return False
    if entry.startswith("/"):
        return False
    if _DRIVE.match(entry):
        return False
    return ".." not in entry.split("/")


def _unnormalized(where: str, entries: list[str]) -> list[str]:
    return [
        f"malformed-receipt: {where} carries {entry!r}, which is not a "
        "normalized repository-relative path"
        for entry in entries
        if not _is_normalized_relative_path(entry)
    ]


def _normalized_path_list(where: str, value: Any) -> list[str]:
    """Every reason `value` is not a sorted, de-duplicated, normalized path list.

    One spelling per path, so a Windows-spelled diff and a POSIX-spelled one
    produce the same document and two planners cannot disagree about whether a
    file is in scope.
    """
    problems = _str_list(where, value)
    if problems:
        return problems
    if list(value) != sorted(value):
        problems.append(f"malformed-receipt: {where} is not sorted")
    if len(set(value)) != len(value):
        problems.append(f"malformed-receipt: {where} repeats a path")
    return problems + _unnormalized(where, list(value))


def _change_inventory(value: Any) -> list[str]:
    """Every reason `value` is not a valid change inventory, or an empty list.

    The invariants a reader depends on: one normalized spelling per path, one
    bucket per path, sorted buckets, and counts that were derived from the
    lists rather than reported alongside them.
    """
    where = "resolved plan change_inventory"
    problems = _keys(where, value, CHANGE_INVENTORY_FIELDS)
    if problems:
        return problems

    available = value["diff_available"]
    if not isinstance(available, bool):
        return [f"malformed-receipt: {where} diff_available must be a boolean"]

    if not available:
        problems = [
            f"malformed-receipt: {where} reports no diff and must not carry {name!r}"
            for name in ("paths", "counts", "deleted")
            if name in value
        ]
        if not isinstance(value.get("reason"), str) or not value.get("reason"):
            problems.append(
                f"malformed-receipt: {where} reports no diff and must state why"
            )
        return problems

    if "reason" in value:
        problems.append(
            f"malformed-receipt: {where} carries a diff inventory and must not "
            "also carry an absence reason"
        )
    for name in ("paths", "counts", "deleted"):
        if name not in value:
            problems.append(
                f"malformed-receipt: {where} carries a diff and is missing {name!r}"
            )
    if problems:
        return problems

    problems += _normalized_path_list(f"{where} deleted", value["deleted"])

    paths, counts = value["paths"], value["counts"]
    if not isinstance(paths, dict) or sorted(paths) != sorted(CHANGE_BUCKETS):
        return [
            f"malformed-receipt: {where} paths must name exactly "
            f"{list(CHANGE_BUCKETS)}"
        ]
    if not isinstance(counts, dict) or sorted(counts) != sorted(
        (*CHANGE_BUCKETS, "total")
    ):
        return [
            f"malformed-receipt: {where} counts must name exactly "
            f"{[*CHANGE_BUCKETS, 'total']}"
        ]

    seen: set[str] = set()
    for bucket in CHANGE_BUCKETS:
        entries = paths[bucket]
        problems += _str_list(f"{where} paths {bucket}", entries)
        if not isinstance(entries, list) or not all(
            isinstance(entry, str) for entry in entries
        ):
            continue
        if list(entries) != sorted(entries):
            problems.append(f"malformed-receipt: {where} {bucket} is not sorted")
        problems += _unnormalized(f"{where} {bucket}", entries)
        problems += [
            f"malformed-receipt: {where} places {entry!r} in more than one bucket"
            for entry in entries
            if entry in seen or entries.count(entry) > 1
        ]
        seen.update(entries)
        if counts[bucket] != len(entries):
            problems.append(
                f"malformed-receipt: {where} counts {bucket} is "
                f"{counts[bucket]!r} but the bucket holds {len(entries)}"
            )
    if counts["total"] != len(seen):
        problems.append(
            f"malformed-receipt: {where} counts total is {counts['total']!r} "
            f"but the buckets hold {len(seen)} paths"
        )
    return problems


def _as_date(value: Any) -> date | None:
    """`value` as a calendar date, or `None` when it is not one."""
    if isinstance(value, date):
        return value
    if not isinstance(value, str):
        return None
    try:
        return date.fromisoformat(value)
    except ValueError:
        return None


def _skip_policy(value: Any, cells: set[tuple[str, str, str]], today: date) -> list[str]:
    """Every reason `value` is not a valid exact-skip snapshot (ruling R8).

    The provenance code covers the snapshot's own shape, not only a malformed
    hash: a snapshot that cannot say which file it read and what that file
    hashed to excuses nothing, however well-formed its entries are.
    """
    problems = _keys(
        "resolved plan skip_policy", value, SKIP_POLICY_FIELDS, "skip-policy-provenance"
    )
    if problems:
        return problems

    if not isinstance(value["source"], str) or not value["source"]:
        problems.append(
            "skip-policy-provenance: resolved plan skip_policy names no source file"
        )
    content_hash = value["content_hash"]
    if not isinstance(content_hash, str) or not _IDENTITY.fullmatch(content_hash):
        problems.append(
            f"skip-policy-provenance: resolved plan skip_policy content_hash "
            f"{content_hash!r} is not a content digest"
        )

    entries = value["entries"]
    if not isinstance(entries, list):
        return problems + [
            "malformed-receipt: resolved plan skip_policy entries must be a list"
        ]
    for index, entry in enumerate(entries):
        label = f"resolved plan skip_policy entry {index}"
        entry_problems = _keys(label, entry, SKIP_ENTRY_FIELDS)
        problems += entry_problems
        if entry_problems or not isinstance(entry, dict):
            continue
        problems += _member(
            f"{label} environment", entry["environment"], ENVIRONMENTS, "unknown-environment"
        )
        problems += _member(f"{label} gate", entry["gate"], GATES, "unknown-gate")
        problems += [
            f"malformed-receipt: {label} has no {field}"
            for field in ("owner", "reason", "source_run")
            if not entry[field]
        ]
        if "tests" in entry:
            problems += _str_list(f"{label} tests", entry["tests"])
        if "backend" in entry and not (
            isinstance(entry["backend"], str) and entry["backend"]
        ):
            problems.append(f"malformed-receipt: {label} names an empty backend")
        key = (entry["package"], entry["environment"], entry["gate"])
        if key not in cells:
            problems.append(
                f"skip-policy-cell: {label} approves {key[0]}/{key[1]}/{key[2]}, "
                "which this plan does not carry; an approval nothing can bind to "
                "is a policy the audit would never apply"
            )
        if "expiry" in entry:
            expiry = _as_date(entry["expiry"])
            if expiry is None:
                problems.append(
                    f"skip-policy-provenance: {label} expiry {entry['expiry']!r} is "
                    "not a YYYY-MM-DD date"
                )
            elif expiry < today:
                problems.append(
                    f"skip-policy-expired: {label} expired on {entry['expiry']}; an "
                    "expired approval is refused at planning time, not discovered by "
                    "a producer"
                )
    return problems


def _rows(value: Any, areas: set[str]) -> list[str]:
    """Every reason `value` is not a valid dispatch-row document.

    Shape, key order, area membership, and global uniqueness only. The join
    back to the cells is deliberately not asserted here: `row_sets` derives the
    document from the plan's cells in one place, and re-deriving it inside
    validation would make the check agree with itself rather than with the
    scheduler.
    """
    if not isinstance(value, dict):
        return ["malformed-receipt: resolved plan rows must be an object"]
    problems: list[str] = []
    seen: dict[tuple[str, str, str], str] = {}
    for area in sorted(value):
        document = value[area]
        if area not in areas:
            problems.append(
                f"malformed-receipt: resolved plan rows name area {area!r}, which "
                "the plan does not select"
            )
        if not isinstance(document, dict):
            problems.append(f"malformed-receipt: resolved plan rows {area} must be an object")
            continue
        expected = {*ROW_SET_NAMES, *(f"has_{name}_rows" for name in ROW_SET_NAMES)}
        if set(document) != expected:
            problems.append(
                f"malformed-receipt: resolved plan rows {area} must carry exactly "
                f"{sorted(expected)}"
            )
            continue
        for name in ROW_SET_NAMES:
            rows = document[name]
            if not isinstance(rows, list):
                problems.append(
                    f"malformed-receipt: resolved plan rows {area} {name} must be a list"
                )
                continue
            if document[f"has_{name}_rows"] is not bool(rows):
                problems.append(
                    f"malformed-receipt: resolved plan rows {area} has_{name}_rows "
                    "must be true exactly when the row set is nonempty"
                )
            for row in rows:
                # The key SET, not the key order: [`canonical`] sorts keys, so
                # a plan that has been persisted once no longer spells a row in
                # R1's order. That order is the emitter's contract — it is what
                # GitHub renders a matrix job's label from, and `row_sets`
                # builds every row in it — and it survives the `scope.json`
                # projection the workflow actually expands.
                if not isinstance(row, dict) or set(row) != set(ROW_FIELDS):
                    problems.append(
                        f"malformed-receipt: resolved plan rows {area} {name} carries "
                        f"{row!r}, which is not a {list(ROW_FIELDS)} dispatch row"
                    )
                    continue
                problems += _member(
                    f"resolved plan rows {area} {name} environment",
                    row["environment"],
                    ENVIRONMENTS,
                    "unknown-environment",
                )
                problems += _member(
                    f"resolved plan rows {area} {name} gate", row["gate"], GATES, "unknown-gate"
                )
                if not isinstance(row["package"], str):
                    problems.append(
                        f"malformed-receipt: resolved plan rows {area} {name} package is "
                        f"{row['package']!r}, not a package name"
                    )
                key = (row["package"], row["environment"], row["gate"])
                if not all(isinstance(part, str) for part in key):
                    continue
                if key in seen:
                    problems.append(
                        f"conflicting-evidence: resolved plan rows dispatch "
                        f"{key[0]}/{key[1]}/{key[2]} from both {seen[key]} and "
                        f"{area}/{name}; one executing cell is exactly one row"
                    )
                seen[key] = f"{area}/{name}"
    return problems


def _unimplemented(entry: dict[str, Any]) -> list[str]:
    where = f"package {entry['package']} unimplemented"
    marker = entry["unimplemented"]
    if not isinstance(marker, dict) or set(marker) != {"reason", "tests_found"}:
        return [f"malformed-receipt: {where} must be {{reason, tests_found}}"]
    problems = []
    if not isinstance(marker["reason"], str) or not marker["reason"].strip():
        problems.append(f"malformed-receipt: {where} reason must be a non-empty string")
    if not isinstance(marker["tests_found"], bool):
        problems.append(f"malformed-receipt: {where} tests_found must be a boolean")
    elif not marker["tests_found"] and entry.get("tiers"):
        problems.append(
            f"malformed-receipt: {where} has no tests but declares tiers {entry['tiers']}"
        )
    return problems


def validate_resolved_plan(document: Any, today: Any = None, *, historical: bool = False) -> list[str]:
    """Every reason `document` is not a valid resolved plan, or an empty list.

    `today` is the date an approval's expiry is judged against, defaulting to
    the current date. A caller that validates a stored document as of some
    other day passes it explicitly.

    Every cell, reused and omitted ones included, must name an environment in
    the plan's `environments` that is not a `producing_environments` entry.

    Versions 10 to 15 are read; `historical` also admits versions 7, 8, and
    9, for a stored plan, each carrying `HISTORICAL_PLAN_FIELDS`. Only versions
    11, 13, 15, and historical 9 carry `REPORTING_PLAN_FIELDS`, and they must
    carry all three. Only versions 12 and later carry a maintenance shape, and
    only versions 14 and 15 a change-aware member.

    ## Returns

    Problems in document order. Each begins with a code from [`REJECTIONS`] so
    a caller can classify without parsing prose.
    """
    judged = _as_date(today) or date.today()
    # Version before shape, deliberately. A document from an older schema
    # usually differs in BOTH, and the field check would then report the field
    # it lacks — sending the reader after a corrupt document when the answer is
    # that this tool moved on. Guarded on presence because the field check
    # below is what proves the key exists at all.
    readable = READABLE_PLAN_SCHEMA_VERSIONS + (HISTORICAL_PLAN_SCHEMA_VERSIONS if historical else ())
    if isinstance(document, dict) and "schema_version" in document:
        version = document["schema_version"]
        if not any(is_version(version, known) for known in readable):
            return [
                f"unknown-schema-version: resolved plan is version "
                f"{document['schema_version']!r}, this tool writes "
                f"{RESOLVED_PLAN_SCHEMA_VERSION} and reads "
                f"{', '.join(str(known) for known in sorted(readable))}"
            ]
    version = document.get("schema_version") if isinstance(document, dict) else None
    generation = next((known for known in readable if is_version(version, known)), None)
    reporting = generation in REPORTING_PLAN_SCHEMA_VERSIONS or (
        historical and is_version(version, HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION)
    )
    partner = _reporting_partner(generation)
    stored = historical and any(is_version(version, known) for known in HISTORICAL_PLAN_SCHEMA_VERSIONS)
    if isinstance(document, dict) and "schema_version" in document and not reporting:
        # Named before the field check: an older generation carrying these is
        # a mislabeled newer plan, not a plan with a stray field. A missing
        # version is the field check's to name.
        carried = [name for name in REPORTING_PLAN_FIELDS if name in document]
        if carried:
            return [
                f"malformed-receipt: resolved plan version {document.get('schema_version')!r} "
                f"carries {', '.join(repr(name) for name in carried)}, which only version "
                f"{partner} defines"
            ]
    refined = generation in REFINED_PLAN_SCHEMA_VERSIONS
    if isinstance(document, dict) and generation is not None:
        # Named before the field check, for the same reason: an older
        # generation carrying a newer member is a mislabeled newer plan.
        carried = [] if generation in MAINTENANCE_PLAN_SCHEMA_VERSIONS else _maintenance_generation_problems(document, generation)
        carried += [] if refined else _refined_generation_problems(document, generation)
        if carried:
            return carried

    fields = {
        **RESOLVED_PLAN_FIELDS,
        **(REPORTING_PLAN_FIELDS if reporting else {}),
        **(REFINED_PLAN_FIELDS if refined else {}),
        **(HISTORICAL_PLAN_FIELDS if stored else {}),
    }
    problems = _keys("resolved plan", document, fields)
    if problems:
        return problems

    for field in ("base", "head"):
        problems += _sha(f"resolved plan {field}", document[field])
    problems += _member(
        "resolved plan change_class",
        document["change_class"],
        ("full", "package", "documentation"),
        "malformed-receipt",
    )
    problems += _change_inventory(document["change_inventory"])

    areas = {}
    for entry in document["areas"]:
        problems += _keys("area record", entry, AREA_FIELDS)
        if isinstance(entry, dict) and "area" in entry:
            if not isinstance(entry["area"], str):
                problems.append(
                    f"malformed-receipt: area record area is {entry['area']!r}, not an area name"
                )
                continue
            areas[entry["area"]] = entry
            if not entry.get("selection_reason"):
                problems.append(
                    f"malformed-receipt: area {entry['area']!r} has no selection reason"
                )
            if "execution_path" in entry:
                problems += _member(
                    f"area {entry['area']} execution_path",
                    entry["execution_path"],
                    EXECUTION_PATHS,
                    "malformed-receipt",
                )

    packages = {}
    for entry in document["packages"]:
        problems += _keys("package record", entry, PACKAGE_FIELDS)
        if not isinstance(entry, dict) or "package" not in entry:
            continue
        if not isinstance(entry["package"], str):
            problems.append(
                f"malformed-receipt: package record package is {entry['package']!r}, "
                "not a package name"
            )
            continue
        packages[entry["package"]] = entry
        if "reporting_only" in entry:
            if not reporting:
                problems.append(
                    f"malformed-receipt: package {entry['package']} is reporting_only, "
                    f"which only a version {partner} plan defines"
                )
            elif entry["reporting_only"] is not True:
                problems.append(
                    f"malformed-receipt: package {entry['package']} reporting_only is "
                    "present only as true"
                )
        if entry.get("reporting_only") is True:
            # A reporting-only package's area is metadata, not a selection.
            if not isinstance(entry.get("area"), str):
                problems.append(
                    f"malformed-receipt: package {entry['package']!r} names area "
                    f"{entry.get('area')!r}, which is not an area name"
                )
        elif not isinstance(entry.get("area"), str) or entry["area"] not in areas:
            problems.append(
                f"unknown-package: package {entry['package']!r} names area "
                f"{entry.get('area')!r}, which the plan does not select"
            )
        problems += _str_list(
            f"package {entry['package']} gates", entry.get("gates"), GATES
        )
        problems += _str_list(
            f"package {entry['package']} targets", entry.get("targets"), TARGET_KINDS
        )
        if not entry.get("selection_reason"):
            problems.append(
                f"malformed-receipt: package {entry['package']!r} has no selection reason"
            )
        if "input_paths" in entry:
            problems += _str_list(
                f"package {entry['package']} input_paths", entry["input_paths"]
            )
        if not isinstance(entry.get("l1_include_slow"), bool):
            problems.append(
                f"malformed-receipt: package {entry['package']} l1_include_slow must be a boolean"
            )
        # Two plans select a package that gates nothing without excluding it:
        # a push whose pull request already proved every environment it
        # schedules plans no environment at all, and an `unimplemented`
        # package with no tests has no test cell, so an event that schedules
        # no Linux lint leaves it nothing. Anywhere else an empty gate list is
        # an owned `gates = false` exclusion.
        marker = entry.get("unimplemented")
        nothing_scheduled = document.get("environments") == [] or (
            isinstance(marker, dict) and marker.get("tests_found") is False
        )
        if "exclusion" in entry and entry.get("gates") != []:
            problems.append(
                f"malformed-receipt: package {entry['package']} carries an exclusion "
                "but gates something"
            )
        elif entry.get("gates") == [] and "exclusion" not in entry and not nothing_scheduled:
            problems.append(
                f"malformed-receipt: package {entry['package']} gates nothing "
                "without an exclusion"
            )
        if "unimplemented" in entry:
            problems += _unimplemented(entry)
        if "dependent_seam" in entry:
            problems += _dependent_seam(entry["package"], entry["dependent_seam"])

    if not isinstance(document["environments"], list) or not all(
        isinstance(environment, dict) and isinstance(environment.get("name"), str)
        for environment in document["environments"]
    ):
        problems.append(
            "malformed-receipt: resolved plan environments must be a list of named records"
        )

    problems += _str_list("resolved plan source_packages", document["source_packages"])
    problems += _str_list(
        "resolved plan reverse_dependencies", document["reverse_dependencies"]
    )
    if isinstance(document["reverse_dependencies"], list):
        # AC1, machine-checked: naming a dependent is reporting, never selecting.
        problems += [
            f"unknown-package: {name!r} is reported as an unchanged reverse "
            "dependency and must not also hold a package record"
            for name in document["reverse_dependencies"]
            if isinstance(name, str) and name in packages
        ]
    for name, entry in packages.items():
        seam = entry.get("dependent_seam")
        if isinstance(seam, dict) and isinstance(seam.get("dependents"), list):
            # The same rule for the compiled seam: a dependent is compiled
            # inside the changed package's cell BECAUSE it is not selected.
            problems += [
                f"unknown-package: {dependent!r} is compiled as a dependent of "
                f"{name!r} and must not also hold a package record"
                for dependent in seam["dependents"]
                if isinstance(dependent, str) and dependent in packages
            ]

    for entry in document["cells"]:
        problems += _keys("cell record", entry, CELL_FIELDS)
        if not isinstance(entry, dict) or "package" not in entry:
            continue
        label = f"cell {entry.get('package')}/{entry.get('environment')}/{entry.get('gate')}"
        problems += _member(f"{label} environment", entry.get("environment"), ENVIRONMENTS, "unknown-environment")
        problems += _member(f"{label} gate", entry.get("gate"), GATES, "unknown-gate")
        problems += _member(f"{label} execution", entry.get("execution"), EXECUTIONS, "malformed-receipt")
        problems += _member(f"{label} origin", entry.get("origin"), ORIGINS, "malformed-receipt")
        problems += _member(f"{label} state", entry.get("state"), CELL_STATES, "malformed-receipt")
        problems += _str_list(f"{label} target_kinds", entry.get("target_kinds"), TARGET_KINDS)
        package = packages.get(entry["package"]) if isinstance(entry["package"], str) else None
        if package is None:
            problems.append(
                f"unknown-package: {label} has no package record; package is the "
                "stored identity and every cell must carry one"
            )
        elif entry.get("area") != package.get("area"):
            problems.append(
                f"malformed-receipt: {label} claims area {entry.get('area')!r} but its "
                f"package record says {package.get('area')!r}; area is "
                "derived from package, never independently assigned"
            )
        if not entry.get("selection_reason"):
            problems.append(f"malformed-receipt: {label} has no selection reason")
        if "dependents" in entry:
            problems += _str_list(f"{label} dependents", entry["dependents"])
            if entry.get("gate") != "check":
                problems.append(
                    f"malformed-receipt: {label} carries dependents but only a check "
                    "cell compiles them"
                )
        problems += _cell_backends(label, entry, package)
        if is_version(document.get("schema_version"), 7) and (entry.get("state") == "known-failure" or "failure_reason" in entry):
            problems.append(f"malformed-receipt: {label} uses a v8 failure disposition in a v7 plan")
        if stored and "blocking_evidence" in entry:
            problems.append(
                f"malformed-receipt: {label} carries blocking_evidence, which no version "
                f"before {EARLIER_PLAN_SCHEMA_VERSION} defines"
            )
        problems += _cell_consistency(label, entry)
        problems += _maintenance_cell_problems(label, entry, judged)

    problems += _build_records(document, packages)
    problems += _skip_policy(
        document["skip_policy"],
        {
            (entry["package"], entry["environment"], entry["gate"])
            for entry in document["cells"]
            if isinstance(entry, dict)
            and all(isinstance(entry.get(key), str) for key in ("package", "environment", "gate"))
        },
        judged,
    )
    if "rows" in document:
        problems += _rows(document["rows"], set(areas))

    if "evidence_rejections" in document:
        problems += _str_list(
            "resolved plan evidence_rejections", document["evidence_rejections"]
        )
    if not isinstance(document["job_estimate"], int) or document["job_estimate"] < 0:
        problems.append("malformed-receipt: resolved plan job_estimate must be a non-negative integer")
    if "event" in document:
        problems += _member("resolved plan event", document["event"], EVENTS, "malformed-receipt")
    if "rust_toolchain" in document and (
        not isinstance(document["rust_toolchain"], str) or not document["rust_toolchain"].strip()
    ):
        problems.append("malformed-receipt: resolved plan rust_toolchain must be a non-empty string")
    scheduled = {
        environment["name"]
        for environment in document["environments"]
        if isinstance(environment, dict) and isinstance(environment.get("name"), str)
    } if isinstance(document["environments"], list) else set()
    for field, key in (("deferred_environments", "events"), ("proven_environments", "event")):
        if field not in document:
            continue
        entries = document[field]
        if not isinstance(entries, list) or not entries:
            problems.append(f"malformed-receipt: resolved plan {field} must be a non-empty list")
            continue
        for entry in entries:
            if not isinstance(entry, dict) or set(entry) != {"name", key}:
                problems.append(
                    f"malformed-receipt: resolved plan {field} entries carry exactly "
                    f"'name' and '{key}'"
                )
                continue
            problems += _member(f"resolved plan {field} name", entry["name"], ENVIRONMENTS, "unknown-environment")
            if isinstance(entry["name"], str) and entry["name"] in scheduled:
                problems.append(
                    f"malformed-receipt: resolved plan {field} names {entry['name']!r}, "
                    "which the plan also schedules"
                )
            if key == "events":
                problems += _str_list(f"resolved plan {field} events", entry["events"], EVENTS)
            else:
                problems += _member(f"resolved plan {field} event", entry["event"], EVENTS, "malformed-receipt")
    if "producing_environments" in document:
        entries = document["producing_environments"]
        if not isinstance(entries, list) or not entries:
            problems.append(
                "malformed-receipt: resolved plan producing_environments must be a non-empty list"
            )
        else:
            for entry in entries:
                if not isinstance(entry, dict) or set(entry) != {"name", "for"}:
                    problems.append(
                        "malformed-receipt: resolved plan producing_environments entries carry "
                        "exactly 'name' and 'for'"
                    )
                    continue
                problems += _member(
                    "resolved plan producing_environments name", entry["name"], ENVIRONMENTS, "unknown-environment"
                )
                # A producer is in the table — its owner job and preflight
                # runner come from there — and its guests are scheduled ones.
                if isinstance(entry["name"], str) and entry["name"] not in scheduled:
                    problems.append(
                        f"malformed-receipt: resolved plan producing_environments names "
                        f"{entry['name']!r}, which is not in the plan's environment table"
                    )
                guests = entry["for"]
                if not isinstance(guests, list) or not guests or not all(
                    isinstance(guest, str) and guest in scheduled and guest != entry["name"]
                    for guest in guests
                ):
                    problems.append(
                        f"malformed-receipt: resolved plan producing_environments entry "
                        f"{entry['name']!r} must name scheduled guests it produces for"
                    )
    # A cell, whatever its state, belongs to a scheduled environment that owns
    # cells. A producer is in the table only to build a guest's archives, so a
    # cell naming it is as wrong as one naming an environment the plan dropped.
    producers = {
        entry["name"]: entry["for"]
        for entry in document.get("producing_environments") or []
        if isinstance(entry, dict)
        and set(entry) == {"name", "for"}
        and isinstance(entry["name"], str)
    } if isinstance(document.get("producing_environments"), list) else {}
    for entry in document["cells"]:
        if not isinstance(entry, dict) or not all(
            isinstance(entry.get(key), str) for key in ("package", "environment", "gate")
        ):
            continue
        name = entry["environment"]
        label = f"cell {entry['package']}/{name}/{entry['gate']}"
        if name not in scheduled:
            problems.append(
                f"malformed-receipt: {label} names environment {name!r}, which the "
                "plan's environment table does not carry"
            )
        elif name in producers:
            guests = producers[name]
            guests = (
                ", ".join(guests)
                if isinstance(guests, list) and all(isinstance(guest, str) for guest in guests)
                else repr(guests)
            )
            problems.append(
                f"malformed-receipt: {label} names environment {name!r}, which the "
                f"plan keeps only as a producer of archives for {guests}; a producer "
                "owns no cells"
            )
    if "coverage_anchors" in document:
        entries = document["coverage_anchors"]
        if not isinstance(entries, list) or not entries:
            problems.append(
                "malformed-receipt: resolved plan coverage_anchors must be a non-empty list"
            )
        else:
            seen: set[Any] = set()
            for entry in entries:
                problems += _coverage_anchor("resolved plan coverage_anchors entry", entry)
                name = entry.get("environment") if isinstance(entry, dict) else None
                if isinstance(name, str):
                    if name in seen:
                        problems.append(
                            f"malformed-receipt: resolved plan coverage_anchors names "
                            f"{name!r} twice"
                        )
                    seen.add(name)
                    if name not in scheduled:
                        problems.append(
                            f"malformed-receipt: resolved plan coverage_anchors names "
                            f"{name!r}, which is not in the plan's environment table"
                        )
                    reopened = entry.get("reopened_cells")
                    planned = {
                        (cell.get("package"), cell.get("gate"))
                        for cell in document.get("cells") or []
                        if isinstance(cell, dict) and cell.get("environment") == name
                    }
                    if isinstance(reopened, list) and any(
                        isinstance(cell, dict)
                        and (cell.get("package"), cell.get("gate")) not in planned
                        for cell in reopened
                    ):
                        problems.append(
                            f"malformed-receipt: resolved plan coverage_anchors entry "
                            f"{name!r} reopens a cell the plan does not schedule"
                        )
    if "release_scope" in document:
        problems += _release_scope(document, packages)
    if "release_comparison" in document:
        problems += _release_comparison(document)
    if reporting:
        problems += _reporting_only_dispatch(document, packages)
        problems += _reporting(document, packages)
    if refined:
        problems += _refined(document, packages)
    return problems


def _reporting_only_dispatch(document: dict[str, Any], packages: dict[str, Any]) -> list[str]:
    """Every place a reporting-only package was given dispatch work."""
    reporting_only = {name for name, entry in packages.items() if entry.get("reporting_only") is True}
    if not reporting_only:
        return []
    problems: list[str] = []
    for entry in document["cells"]:
        if isinstance(entry, dict) and entry.get("package") in reporting_only:
            problems.append(
                f"malformed-receipt: cell {entry['package']}/{entry.get('environment')}/"
                f"{entry.get('gate')} dispatches the reporting-only package {entry['package']!r}"
            )
    for area in document["areas"]:
        named = area.get("packages") if isinstance(area, dict) else None
        if isinstance(named, list):
            problems += [
                f"malformed-receipt: area {area.get('area')!r} selects the reporting-only "
                f"package {name!r}"
                for name in named
                if isinstance(name, str) and name in reporting_only
            ]
    rows = document.get("rows")
    if isinstance(rows, dict):
        for area, sets in sorted(rows.items()):
            for name in ROW_SET_NAMES:
                entries = sets.get(name) if isinstance(sets, dict) else None
                for row in entries if isinstance(entries, list) else []:
                    if isinstance(row, dict) and row.get("package") in reporting_only:
                        problems.append(
                            f"malformed-receipt: resolved plan rows {area} {name} dispatch "
                            f"the reporting-only package {row['package']!r}"
                        )
    return problems


def _reporting_list(where: str, value: Any) -> tuple[list[str], list[Any]]:
    """A required reporting array: `null` and a non-list are refused whole."""
    if not isinstance(value, list):
        return [f"malformed-receipt: resolved plan {where} must be a list"], []
    return [], value


def _sorted_unique(where: str, keys: list[Any], what: str) -> list[str]:
    problems: list[str] = []
    seen: set[Any] = set()
    for key in keys:
        if key in seen:
            problems.append(f"malformed-receipt: resolved plan {where} names {what} {key!r} twice")
        seen.add(key)
    if keys != sorted(keys):
        problems.append(f"malformed-receipt: resolved plan {where} must be sorted by {what}")
    return problems


def _environment_record(where: str, entry: Any, allowed: tuple[str, ...]) -> tuple[list[str], str | None]:
    """The problems of one record of an environment list, and its name; `None` when it has none."""
    if not isinstance(entry, dict) or not isinstance(entry.get("name"), str):
        return [f"malformed-receipt: {where} must be a named environment record"], None
    return _member(f"{where} name", entry["name"], allowed, "unknown-environment"), entry["name"]


def _sorted_strings(where: str, value: Any) -> list[str]:
    if not isinstance(value, list) or not all(isinstance(item, str) for item in value):
        return [f"malformed-receipt: {where} must be a list of strings"]
    if value != sorted(set(value)):
        return [f"malformed-receipt: {where} must be sorted and unique"]
    return []


def _archive_only(record: dict[str, Any]) -> bool | None:
    """The record's `archive_only` capability, or `None` when it states none."""
    capabilities = record.get("capabilities")
    value = capabilities.get("archive_only") if isinstance(capabilities, dict) else None
    return value if isinstance(value, bool) else None


def reporting_mode(gate: str, archive_only: bool, companions_only: bool = False) -> str:
    """The execution mode a requirement row's gate and environment demand.

    A companion-only row runs its companions on the environment itself,
    never from an archive.
    """
    if gate not in BUILD_GATES or companions_only:
        return "native"
    return "archive" if archive_only else "native-or-archive"


def _reporting(document: dict[str, Any], packages: dict[str, Any]) -> list[str]:
    """Every reason a version-11 (or historical 9) plan's reporting arrays are not valid.

    The dispatch arrays are checked by the caller; this checks the reporting
    view against them: the view contains the dispatch table verbatim, every
    dispatch cell has a requirement row it agrees with, and every guard names a
    dispatch archive producer.
    """
    problems: list[str] = []
    dispatch = {
        entry["name"]: entry
        for entry in document["environments"]
        if isinstance(entry, dict) and isinstance(entry.get("name"), str)
    } if isinstance(document["environments"], list) else {}

    found, entries = _reporting_list("reporting_environments", document["reporting_environments"])
    problems += found
    view: dict[str, dict[str, Any]] = {}
    names: list[str] = []
    for index, entry in enumerate(entries):
        where = f"resolved plan reporting_environments[{index}]"
        record_problems, name = _environment_record(where, entry, ENVIRONMENTS)
        problems += record_problems
        if name is None:
            continue
        names.append(name)
        view.setdefault(entry["name"], entry)
        if entry["name"] in dispatch and dispatch[entry["name"]] != entry:
            problems.append(
                f"malformed-receipt: {where} differs from the plan's environments record "
                f"for {entry['name']!r}; the reporting view carries it verbatim"
            )
    problems += _sorted_unique("reporting_environments", names, "environment")
    if not found:
        problems += [
            f"malformed-receipt: resolved plan reporting_environments omits the dispatch "
            f"environment {name!r}"
            for name in sorted(dispatch)
            if name not in view
        ]

    producing = {
        entry["name"]
        for entry in document.get("producing_environments") or []
        if isinstance(entry, dict) and isinstance(entry.get("name"), str)
    } if isinstance(document.get("producing_environments"), list) else set()
    cells = {
        (entry["package"], entry["environment"], entry["gate"]): entry
        for entry in document["cells"]
        if isinstance(entry, dict)
        and all(isinstance(entry.get(key), str) for key in ("package", "environment", "gate"))
    }

    found, entries = _reporting_list("reporting_requirements", document["reporting_requirements"])
    problems += found
    rows: dict[tuple[str, str, str], dict[str, Any]] = {}
    keys: list[tuple[str, str, str]] = []
    for index, entry in enumerate(entries):
        where = f"resolved plan reporting_requirements[{index}]"
        shape = _keys(where, entry, REPORTING_REQUIREMENT_FIELDS)
        if shape:
            problems += shape
            continue
        key = (entry["package"], entry["environment"], entry["gate"])
        if not all(isinstance(part, str) for part in key) or not isinstance(entry["area"], str):
            problems.append(
                f"malformed-receipt: {where} package, area, environment, and gate must be strings"
            )
            continue
        label = f"reporting requirement {'/'.join(key)}"
        keys.append(key)
        rows.setdefault(key, entry)
        problems += _member(f"{label} gate", entry["gate"], GATES, "unknown-gate")
        package = packages.get(entry["package"])
        if package is None:
            problems.append(
                f"unknown-package: {label} names a package the plan carries no record for"
            )
        else:
            if entry["area"] != package.get("area"):
                problems.append(
                    f"malformed-receipt: {label} claims area {entry['area']!r} but its "
                    f"package record says {package.get('area')!r}"
                )
            gates = package.get("gates")
            if isinstance(gates, list) and entry["gate"] not in gates:
                problems.append(
                    f"malformed-receipt: {label} requires a gate its package does not declare"
                )
        record = view.get(entry["environment"])
        if record is None:
            problems.append(
                f"unknown-environment: {label} names an environment outside reporting_environments"
            )
        problems += _reporting_coverage(label, entry, package, record)
        cell = cells.get(key)
        if cell is not None:
            problems += _cell_against_requirement(label, cell, entry["coverage"])
        elif (
            entry["environment"] in dispatch
            and entry["environment"] not in producing
            and package is not None
            and package.get("reporting_only") is not True
        ):
            problems.append(
                f"malformed-receipt: {label} is in a dispatch environment but the plan "
                "carries no cell for it"
            )
    problems += _sorted_unique("reporting_requirements", keys, "cell")
    if not found:
        problems += [
            f"malformed-receipt: cell {'/'.join(key)} has no reporting requirement; "
            "the dispatch view is a projection of the requirements"
            for key in sorted(cells)
            if key not in rows
        ]

    found, entries = _reporting_list("fresh_output_guards", document["fresh_output_guards"])
    problems += found
    producers: list[str] = []
    selected = packages.get(FRESH_OUTPUT_PACKAGE)
    for index, entry in enumerate(entries):
        where = f"resolved plan fresh_output_guards[{index}]"
        shape = _keys(where, entry, FRESH_OUTPUT_GUARD_FIELDS)
        if shape:
            problems += shape
            continue
        producer = entry["producer"]
        if not isinstance(producer, str):
            problems.append(f"malformed-receipt: {where} producer must be an environment name")
            continue
        producers.append(producer)
        problems += _sorted_strings(f"{where} native", entry["native"])
        if producer not in dispatch:
            problems.append(
                f"malformed-receipt: {where} names producer {producer!r}, which "
                + (
                    "the plan carries for reporting only; a guard runs on a dispatch producer"
                    if producer in view
                    else "is not in the plan's environment table"
                )
            )
            continue
        build = dispatch[producer].get("build")
        if not isinstance(build, dict) or "executes" not in build:
            problems.append(
                f"malformed-receipt: {where} names {producer!r}, which produces no archive"
            )
        if selected is None or selected.get("reporting_only") is True:
            problems.append(
                f"malformed-receipt: {where} guards {FRESH_OUTPUT_PACKAGE}, which the plan "
                "does not select for dispatch"
            )
        else:
            native = selected.get("native")
            expected = sorted(native.get(producer, [])) if isinstance(native, dict) else None
            if expected is not None and entry["native"] != expected:
                problems.append(
                    f"malformed-receipt: {where} native differs from {FRESH_OUTPUT_PACKAGE}'s "
                    f"prerequisites for {producer!r}"
                )
    problems += _sorted_unique("fresh_output_guards", producers, "producer")
    return problems


def _reporting_coverage(
    label: str,
    entry: dict[str, Any],
    package: dict[str, Any] | None,
    record: dict[str, Any] | None,
) -> list[str]:
    """Every reason a requirement row's `coverage` is malformed or unsupported."""
    coverage = entry["coverage"]
    problems = _keys(f"{label} coverage", coverage, REPORTING_COVERAGE_FIELDS)
    if problems:
        return problems
    gate = entry["gate"]
    problems += _member(f"{label} mode", coverage["mode"], REPORTING_MODES, "malformed-receipt")
    if record is not None:
        archive_only = _archive_only(record)
        if archive_only is None:
            problems.append(
                f"malformed-receipt: {label} names an environment record with no boolean "
                "archive_only capability"
            )
        elif coverage["mode"] != reporting_mode(gate, archive_only, coverage.get("companions_only") is True):
            problems.append(
                f"malformed-receipt: {label} mode is {coverage['mode']!r}; its gate and "
                f"environment require {reporting_mode(gate, archive_only, coverage.get('companions_only') is True)!r}"
            )
    problems += _str_list(f"{label} target_kinds", coverage["target_kinds"], TARGET_KINDS)
    problems += _sorted_strings(f"{label} companions", coverage["companions"])
    if not isinstance(coverage["features"], str):
        problems.append(f"malformed-receipt: {label} features must be a string")
    invocation = coverage["invocation"]
    shape = _keys(f"{label} invocation", invocation, REPORTING_INVOCATION_FIELDS)
    problems += shape
    if not shape:
        if not isinstance(invocation["check_args"], str):
            problems.append(f"malformed-receipt: {label} invocation check_args must be a string")
        problems += _str_list(f"{label} invocation runner_tools", invocation["runner_tools"])
    gap = coverage["gap"]
    if gap is not None and (not isinstance(gap, dict) or not isinstance(gap.get("governed"), bool)):
        problems.append(
            f"malformed-receipt: {label} gap must be null or a governance record with a boolean 'governed'"
        )
    if isinstance(package, dict):
        if coverage["features"] != package.get("test_args"):
            problems.append(f"malformed-receipt: {label} features differ from its package's test_args")
        if not shape and (
            invocation["check_args"] != package.get("check_args")
            or invocation["runner_tools"] != package.get("runner_tools")
        ):
            problems.append(f"malformed-receipt: {label} invocation differs from its package record")
    # Presence rules: each field exists exactly where its gate can use it.
    for name, applies in (
        ("profile", gate in BUILD_GATES and coverage.get("companions_only") is not True),
        ("backends", gate == "L2"),
        ("dependents", gate == "check"),
    ):
        if applies and name not in coverage:
            problems.append(f"malformed-receipt: {label} requires {name!r} on a {gate} row")
        if not applies and name in coverage:
            problems.append(f"malformed-receipt: {label} carries {name!r}, which a {gate} row cannot use")
    if "profile" in coverage and (not isinstance(coverage["profile"], str) or not coverage["profile"]):
        problems.append(f"malformed-receipt: {label} profile must be a non-empty string")
    if "backends" in coverage:
        problems += _sorted_strings(f"{label} backends", coverage["backends"])
        declared = package.get("l2_backends") if isinstance(package, dict) else None
        if isinstance(declared, list) and isinstance(coverage["backends"], list):
            problems += [
                f"malformed-receipt: {label} requires backend {backend!r}, which its "
                "package does not declare in l2_backends"
                for backend in coverage["backends"]
                if isinstance(backend, str) and backend not in declared
            ]
    if "dependents" in coverage:
        problems += _sorted_strings(f"{label} dependents", coverage["dependents"])
    if "test_filter" in coverage:
        if gate not in filterable_gates(coverage):
            problems.append(
                f"malformed-receipt: {label} carries a {_filter_name(coverage)}, which only "
                f"{_filterable_phrase(coverage)} row narrows"
            )
        if not isinstance(coverage["test_filter"], str) or not coverage["test_filter"].strip():
            problems.append(f"malformed-receipt: {label} test_filter must be a non-empty string")
    if "companions_only" in coverage and (
        coverage["companions_only"] is not True or gate not in ("lint", "L1") or not coverage["companions"]
    ):
        problems.append(
            f"malformed-receipt: {label} companions_only is present only as true, on a lint "
            "or L1 row that names companions"
        )
    if "cargo_gap" in coverage and not (coverage.get("companions_only") is True and gate == "L1"):
        problems.append(
            f"malformed-receipt: {label} carries cargo_gap, which only a companion-only L1 row stands beside"
        )
    return problems


def _cell_against_requirement(label: str, cell: dict[str, Any], coverage: Any) -> list[str]:
    """Every way a dispatch cell disagrees with its requirement row.

    A field the cell carries must equal the requirement's. An executing cell
    also carries every execution input the requirement names; a reused or
    omitted cell may have shed them. A row states what its cell requires before
    reuse, so a cell whose `clippy_evidence` satisfied Clippy has shed its
    target kinds and any companion evidence covered, and is companion-only
    where the row is not.
    """
    if not isinstance(coverage, dict):
        return []
    problems: list[str] = []
    executing = cell.get("execution") == "execute"

    def differs(name: str, cell_value: Any, required: Any) -> None:
        problems.append(
            f"malformed-receipt: {label}: the dispatch cell's {name} {cell_value!r} "
            f"differs from the requirement's {required!r}"
        )

    clippy_satisfied = "clippy_evidence" in cell
    if not clippy_satisfied and cell.get("target_kinds") != coverage.get("target_kinds"):
        differs("target_kinds", cell.get("target_kinds"), coverage.get("target_kinds"))
    names = sorted(
        companion.get("name") for companion in cell.get("companions", [])
        if isinstance(companion, dict) and isinstance(companion.get("name"), str)
    ) if isinstance(cell.get("companions", []), list) else None
    if not clippy_satisfied and names != coverage.get("companions"):
        differs("companions", names, coverage.get("companions"))
    if not clippy_satisfied and cell.get("companions_only") != coverage.get("companions_only"):
        differs("companions_only", cell.get("companions_only"), coverage.get("companions_only"))
    if cell.get("cargo_gap") != coverage.get("cargo_gap"):
        differs("cargo_gap", cell.get("cargo_gap"), coverage.get("cargo_gap"))
    if cell.get("gap") != coverage.get("gap"):
        differs("gap", cell.get("gap"), coverage.get("gap"))
    if cell.get("gate") == "check" and cell.get("dependents", []) != coverage.get("dependents"):
        differs("dependents", cell.get("dependents", []), coverage.get("dependents"))
    for name in ("profile", "backends", "test_filter", "filter_kind", "selectors"):
        if name in cell or (executing and name in coverage):
            if cell.get(name) != coverage.get(name):
                differs(name, cell.get(name), coverage.get(name))
    required = coverage.get("companions")
    if clippy_satisfied and (
        names is None or not isinstance(required, list) or any(name not in required for name in names)
    ):
        problems.append(
            f"malformed-receipt: {label}: the dispatch cell's companions {names!r} "
            f"are not among the requirement's {required!r}"
        )
    return problems


def _release_comparison(document: dict[str, Any]) -> list[str]:
    """Every reason a plan's `release_comparison` disagrees with the plan it rides in.

    The comparison is bound to the plan's head, its reason to its outcome,
    and its verdict to its base; only a conforming result may name the
    environments whose selection it narrowed.
    """
    where = "resolved plan release_comparison"
    value = document["release_comparison"]
    problems = _keys(where, value, RELEASE_COMPARISON_FIELDS)
    if problems:
        return problems
    outcome = value["outcome"]
    problems += _member(f"{where} outcome", outcome, tuple(RELEASE_COMPARISON_REASONS), "malformed-receipt")
    if problems:
        return problems
    problems += _member(f"{where} reason", value["reason"], RELEASE_COMPARISON_REASONS[outcome],
                        "malformed-receipt")
    problems += _sha(f"{where} head", value["head"])
    if value["head"] != document.get("head"):
        problems.append(f"malformed-receipt: {where} head differs from the plan's head")
    decided = outcome != "unavailable"
    for name in ("pr", "base", "verdict"):
        if decided and name not in value:
            problems.append(f"malformed-receipt: {where} is {outcome} and must carry {name}")
    if "verdict" in value and not decided:
        problems.append(f"malformed-receipt: {where} is unavailable and must not carry a verdict")
    if "pr" in value and (type(value["pr"]) is not int or value["pr"] < 1):
        problems.append(f"malformed-receipt: {where} pr must be a positive integer")
    if "base" in value:
        problems += _sha(f"{where} base", value["base"])
    if (value["reason"] == "changelog-input") != ("path" in value):
        problems.append(f"malformed-receipt: {where} carries path exactly on changelog-input")
    if "path" in value and not (isinstance(value["path"], str) and _is_normalized_relative_path(value["path"])):
        problems.append(f"malformed-receipt: {where} path must be a repository path")
    verdict = value.get("verdict")
    if "verdict" in value and decided:
        found = release_verdict_problems(f"{where} verdict", verdict)
        problems += found
        if not found:
            # Only the guard rejects with `guard-rejected`; the other
            # rejections are the planner's own, on a conforming edit.
            expected = "rejected" if value["reason"] == "guard-rejected" else "conforming"
            if verdict["outcome"] != expected:
                problems.append(f"malformed-receipt: {where} {value['reason']} needs a {expected} verdict")
            if verdict["head"] != value["head"] or verdict["base"] != value.get("base"):
                problems.append(f"malformed-receipt: {where} verdict compares other commits")
            if "path" in value and value["path"] not in {p["changelog"] for p in verdict["packages"]}:
                problems.append(f"malformed-receipt: {where} path is not a released package's changelog")
    environments = value["applied_environments"]
    shape = _str_list(f"{where} applied_environments", environments)
    problems += shape
    if not shape:
        declared = document.get("environments")
        planned = {
            env["name"] for env in declared
            if isinstance(env, dict) and isinstance(env.get("name"), str)
        } if isinstance(declared, list) else set()
        if environments != sorted(set(environments)):
            problems.append(f"malformed-receipt: {where} applied_environments must be sorted and distinct")
        if not set(environments) <= planned:
            problems.append(f"malformed-receipt: {where} applied_environments names an unplanned environment")
        if environments and outcome != "conforming":
            problems.append(f"malformed-receipt: {where} applies an {outcome} comparison to the selection")
    return problems


def release_verdict_problems(where: str, verdict: Any) -> list[str]:
    """Every reason `verdict` is not one `release-guard check` result.

    Shape and ordering only: the planner binds the commits it names to its
    own comparison, and a plan binds them to its `release_comparison`.
    """
    problems = _keys(where, verdict, RELEASE_VERDICT_FIELDS)
    if problems:
        return problems
    if type(verdict["schema_version"]) is not int or verdict["schema_version"] != 1:
        problems.append(f"malformed-receipt: {where} schema_version must be 1")
    for name in ("base", "head", "base_tree", "head_tree"):
        problems += _sha(f"{where} {name}", verdict[name])
    outcome = verdict["outcome"]
    problems += _member(f"{where} outcome", outcome, ("conforming", "rejected"), "malformed-receipt")
    packages = verdict["packages"]
    if not isinstance(packages, list):
        problems.append(f"malformed-receipt: {where} packages must be a list")
        packages = []
    for entry in packages:
        found = _keys(f"{where} package", entry, RELEASE_VERDICT_PACKAGE_FIELDS)
        if not found and not all(isinstance(entry[name], str) and entry[name] for name in entry):
            found = [f"malformed-receipt: {where} package {entry!r} must hold non-empty strings"]
        problems += found
    names = [entry["name"] for entry in packages if isinstance(entry, dict) and isinstance(entry.get("name"), str)]
    if len(names) == len(packages) and names != sorted(set(names)):
        problems.append(f"malformed-receipt: {where} packages must be sorted by distinct name")
    paths = verdict["paths"]
    if not isinstance(paths, list) or not all(isinstance(path, str) and path for path in paths):
        problems.append(f"malformed-receipt: {where} paths must be a list of non-empty strings")
    elif paths != sorted(set(paths)):
        problems.append(f"malformed-receipt: {where} paths must be sorted and distinct")
    violations = verdict["violations"]
    if not isinstance(violations, list):
        problems.append(f"malformed-receipt: {where} violations must be a list")
        violations = []
    keys = []
    for entry in violations:
        found = _keys(f"{where} violation", entry, RELEASE_VERDICT_VIOLATION_FIELDS)
        if not found and not (
            isinstance(entry["path"], str)
            and all(isinstance(entry[name], str) and entry[name] for name in ("code", "detail"))
        ):
            found = [f"malformed-receipt: {where} violation {entry!r} must hold a path, code, and detail"]
        problems += found
        if not found:
            keys.append((entry["path"], entry["code"], entry["detail"]))
    if len(keys) == len(violations) and keys != sorted(keys):
        problems.append(f"malformed-receipt: {where} violations must be sorted")
    if outcome == "conforming" and (not packages or not paths or violations):
        problems.append(
            f"malformed-receipt: {where} is conforming and must name packages and paths with no violation"
        )
    if outcome == "rejected" and not violations:
        problems.append(f"malformed-receipt: {where} is rejected and must locate a violation")
    return problems


def _release_scope(document: dict[str, Any], packages: dict[str, Any]) -> list[str]:
    """Every reason a plan's `release_scope` disagrees with the plan it rides in.

    Each list is checked against the plan rather than trusted: a candidate
    holds a package record, an ineligible package holds none, and the
    environments without cells are exactly the table's cell-less ones.
    """
    where = "resolved plan release_scope"
    scope = document["release_scope"]
    problems = _keys(where, scope, RELEASE_SCOPE_FIELDS)
    if problems:
        return problems
    names = scope["packages"]
    shape = _str_list(f"{where} packages", names)
    problems += shape
    if not shape:
        if names != sorted(set(names)):
            problems.append(f"malformed-receipt: {where} packages must be sorted and distinct")
        problems += [
            f"unknown-package: {where} names candidate {name!r}, which holds no package record"
            for name in names
            if isinstance(name, str) and name not in packages
        ]
    refused = scope["ineligible_packages"]
    if not isinstance(refused, list):
        problems.append(f"malformed-receipt: {where} ineligible_packages must be a list")
    else:
        for entry in refused:
            if (
                not isinstance(entry, dict)
                or set(entry) != {"package", "reason"}
                or not isinstance(entry["package"], str)
                or not entry["package"]
                or not isinstance(entry["reason"], str)
                or not entry["reason"]
            ):
                problems.append(
                    f"malformed-receipt: {where} ineligible_packages entry {entry!r} "
                    "must be {package, reason} with non-empty strings"
                )
            elif entry["package"] in packages or (not shape and entry["package"] in names):
                problems.append(
                    f"unknown-package: {where} reports {entry['package']!r} as "
                    "ineligible and must not also select it"
                )
    empty = scope["environments_without_cells"]
    problems += _str_list(f"{where} environments_without_cells", empty)
    if isinstance(empty, list) and isinstance(document.get("environments"), list):
        owned = {
            cell.get("environment")
            for cell in document.get("cells") or []
            if isinstance(cell, dict)
        }
        expected = [
            environment.get("name")
            for environment in document["environments"]
            if isinstance(environment, dict) and environment.get("name") not in owned
        ]
        if empty != expected:
            problems.append(
                f"malformed-receipt: {where} environments_without_cells is {empty!r}, "
                f"but the plan's cell-less environments are {expected!r}"
            )
    return problems


#: The components a coverage entry may carry (`components`), sorted. Mirrors
#: `evidence_client::plan_contract::coverage`.
COVERAGE_COMPONENTS = ("maintenance", "ordinary")


def component_contract(components: dict[str, str]) -> str:
    """The aggregate `contract` of a component map: the identity of its canonical JSON."""
    return identity(canonical(components))


def _digest_map(where: str, value: Any, nonempty: bool) -> tuple[dict[str, str] | None, str | None]:
    """The shared digest-map reader: `(map, None)`, or `(None, problem)`."""
    if not isinstance(value, dict):
        return None, (
            f"malformed-receipt: {where} must be an object mapping ordinary or maintenance "
            "to a coverage contract digest"
        )
    if nonempty and not value:
        return None, f"malformed-receipt: {where} must name at least one component"
    for name, digest in value.items():
        if name not in COVERAGE_COMPONENTS:
            return None, (
                f"malformed-receipt: {where} names unknown component {name!r}; "
                "expected 'maintenance' or 'ordinary'"
            )
        if not isinstance(digest, str) or not re.fullmatch(r"[0-9a-f]{64}", digest):
            return None, f"malformed-receipt: {where} {name} must be 64 lowercase hex digits"
    return dict(value), None


def _entry_components(where: str, entry: dict[str, Any]) -> tuple[dict[str, str] | None, str | None]:
    """A coverage entry's `components` (None when absent), or its problem."""
    if "components" not in entry:
        return None, None
    components, problem = _digest_map(f"{where} components", entry["components"], True)
    if problem is not None:
        return None, problem
    if entry.get("contract") != component_contract(components):
        return None, f"malformed-receipt: {where} contract is not the digest of its components"
    return components, None


def _component_coverage(where: str, value: Any, required: dict[tuple[str, str], dict[str, str]]) -> list[str]:
    """Every reason a row's `component_coverage` does not account for its component-bearing cells."""
    where = f"{where} component_coverage"
    entries: Any = [] if value is _ABSENT else value
    if not isinstance(entries, list):
        return [f"malformed-receipt: {where} must be a list"]
    seen: set[tuple[str, str]] = set()
    for entry in entries:
        if (
            not isinstance(entry, dict)
            or set(entry) != {"package", "gate", "selected", "inherited"}
            or not isinstance(entry["package"], str)
            or not entry["package"]
            or entry["gate"] not in GATES
        ):
            return [
                f"malformed-receipt: {where} entries are exactly "
                "{package, gate, selected, inherited} with a known gate"
            ]
        label = f"{where} {entry['package']}/{entry['gate']}"
        key = (entry["package"], entry["gate"])
        components = required.get(key)
        if components is None:
            return [f"malformed-receipt: {label} is not a required cell with components"]
        selected, problem = _digest_map(f"{label} selected", entry["selected"], False)
        if problem is not None:
            return [problem]
        inherited, problem = _digest_map(f"{label} inherited", entry["inherited"], False)
        if problem is not None:
            return [problem]
        if set(selected) & set(inherited):
            return [f"malformed-receipt: {label} both selects and inherits a component"]
        extra = next((name for name in [*selected, *inherited] if name not in components), None)
        if extra is not None:
            return [
                f"malformed-receipt: {label} names component {extra}, which its required cell does not carry"
            ]
        if any(components.get(name) != digest for name, digest in inherited.items()):
            return [f"malformed-receipt: {label} inherits a component under another digest"]
        if key in seen:
            return [f"malformed-receipt: {label} is listed twice"]
        seen.add(key)
    missing = sorted(key for key in required if key not in seen)
    if missing:
        package, gate = missing[0]
        return [
            f"malformed-receipt: {where} has no entry for {package}/{gate}, whose required cell has components"
        ]
    return []


_ABSENT = object()


def _contract_cells(where: str, cells: Any, components: bool = True) -> list[str]:
    """Every reason `cells` is not a list of distinct `{package, gate, contract}` cells.

    With `components`, an entry may also carry `components`; its `contract`
    is then their aggregate.
    """
    shapes = [{"package", "gate", "contract"}]
    if components:
        shapes.append({"package", "gate", "contract", "components"})
    if not isinstance(cells, list):
        return [f"malformed-receipt: {where} must be a list"]
    problems: list[str] = []
    keys: set[tuple[Any, Any]] = set()
    for cell in cells:
        if (
            not isinstance(cell, dict)
            or set(cell) not in shapes
            or not isinstance(cell["package"], str)
            or not cell["package"]
            or cell["gate"] not in GATES
            or not isinstance(cell["contract"], str)
            or not re.fullmatch(r"[0-9a-f]{64}", cell["contract"])
        ):
            return problems + [
                f"malformed-receipt: {where} entries are exactly "
                "{package, gate, contract} with a known gate and a coverage contract digest"
            ]
        _, problem = _entry_components(f"{where} {cell['package']}/{cell['gate']}", cell)
        if problem is not None:
            return problems + [problem]
        key = (cell["package"], cell["gate"])
        if key in keys:
            problems.append(f"malformed-receipt: {where} repeats {cell['package']}/{cell['gate']}")
        keys.add(key)
    return problems


def _coverage_anchor(
    where: str,
    entry: Any,
    fields: dict[str, bool] = COVERAGE_ANCHOR_FIELDS,
    source_fields: dict[str, bool] = COVERAGE_SOURCE_FIELDS,
    *,
    unbound_certified: bool = True,
) -> list[str]:
    """Every reason `entry` is not one environment's coherent coverage anchor.

    Reason, mode, anchor, and source must agree: an incremental anchor names
    the commit and the run that earned it, and a full-scope fallback names
    neither, so a reader can never mistake a missing history for a short diff.

    `unbound_certified` admits null source digests on a `nightly-certified`
    source: a plan records null when its anchor input supplied none, while an
    anchor input that carries them must carry the real digests.
    """
    problems = _keys(where, entry, fields)
    if problems:
        return problems
    problems += _member(f"{where} environment", entry["environment"], ENVIRONMENTS, "unknown-environment")
    problems += _member(f"{where} mode", entry["mode"], ANCHOR_MODES, "malformed-receipt")
    problems += _member(f"{where} reason", entry["reason"], ANCHOR_REASONS, "malformed-receipt")
    source = entry["source"]
    shape = _keys(f"{where} source", source, source_fields)
    problems += shape
    if not shape:
        problems += _member(f"{where} source kind", source["kind"], ANCHOR_SOURCE_KINDS, "malformed-receipt")
        has_run = source["kind"] != "none"
        if has_run:
            if type(source["run_id"]) is not int or source["run_id"] < 1:
                problems.append(f"malformed-receipt: {where} source run_id must be a positive integer")
            problems += _sha(f"{where} source head", source["head"])
        elif source["run_id"] is not None or source["head"] is not None:
            problems.append(
                f"malformed-receipt: {where} source of kind 'none' carries neither a run_id nor a head"
            )
        problems += _source_digests(f"{where} source", source, unbound_certified)
    if entry["mode"] == "full":
        if entry["anchor"] is not None:
            problems.append(f"malformed-receipt: {where} is a full-scope fallback and cannot carry an anchor")
    else:
        problems += _sha(f"{where} anchor", entry["anchor"])
    shape = ANCHOR_REASON_SHAPES.get(entry["reason"]) if isinstance(entry["reason"], str) else None
    if shape is not None:
        if entry["mode"] != shape[0]:
            problems.append(
                f"malformed-receipt: {where} reason {entry['reason']!r} implies mode {shape[0]!r}, "
                f"not {entry['mode']!r}"
            )
        if isinstance(source, dict) and source.get("kind") != shape[1]:
            problems.append(
                f"malformed-receipt: {where} reason {entry['reason']!r} implies a {shape[1]!r} "
                f"source, not {source.get('kind')!r}"
            )
    for field in ("policy_delta", "inherited_cells", "reopened_cells"):
        cells = entry[field]
        if not isinstance(cells, list):
            problems.append(f"malformed-receipt: {where} {field} must be a list")
            continue
        for cell in cells:
            if (
                not isinstance(cell, dict)
                or set(cell) != {"package", "gate"}
                or not isinstance(cell["package"], str)
                or cell["gate"] not in GATES
            ):
                problems.append(
                    f"malformed-receipt: {where} {field} entries are exactly "
                    "{package, gate} with a known gate"
                )
                break
    if entry["mode"] == "full" and entry["inherited_cells"] not in ([], None) and isinstance(
        entry["inherited_cells"], list
    ):
        problems.append(f"malformed-receipt: {where} is a full-scope fallback and inherits no cells")
    if entry["mode"] == "full" and entry["reopened_cells"] not in ([], None) and isinstance(
        entry["reopened_cells"], list
    ):
        problems.append(f"malformed-receipt: {where} is a full-scope fallback and reopens no cells")
    if isinstance(entry["inherited_cells"], list) and isinstance(entry["reopened_cells"], list):
        inherited = {
            (cell.get("package"), cell.get("gate"))
            for cell in entry["inherited_cells"] if isinstance(cell, dict)
        }
        if any(
            isinstance(cell, dict) and (cell.get("package"), cell.get("gate")) in inherited
            for cell in entry["reopened_cells"]
        ):
            problems.append(f"malformed-receipt: {where} both inherits and reopens a cell")
    if "inherited_probe" in entry and "inherited_probe" in fields:
        problems += _inherited_probe(f"{where} inherited_probe", entry["inherited_probe"], entry)
    if "required_cells" in fields:
        required = entry["required_cells"]
        shape = _contract_cells(f"{where} required_cells", required)
        problems += shape
        if not shape:
            if "component_coverage" in fields:
                components = {}
                for cell in required:
                    found, _ = _entry_components(where, cell)
                    if found is not None:
                        components[(cell["package"], cell["gate"])] = found
                problems += _component_coverage(where, entry.get("component_coverage", _ABSENT), components)
            known = {(cell["package"], cell["gate"]) for cell in required}
            for field in ("policy_delta", "inherited_cells", "reopened_cells"):
                cells = entry[field]
                if isinstance(cells, list) and any(
                    isinstance(cell, dict) and (cell.get("package"), cell.get("gate")) not in known
                    for cell in cells
                ):
                    problems.append(
                        f"malformed-receipt: {where} {field} names a cell absent from required_cells"
                    )
    return problems


def _source_digests(where: str, source: dict[str, Any], unbound_certified: bool) -> list[str]:
    """Every reason `source`'s optional digests do not fit its kind.

    Both or neither: one digest alone binds half an envelope.
    """
    present = [name for name in ANCHOR_SOURCE_DIGESTS if name in source]
    if not present:
        return []
    if len(present) != len(ANCHOR_SOURCE_DIGESTS):
        missing = next(name for name in ANCHOR_SOURCE_DIGESTS if name not in source)
        return [f"malformed-receipt: {where} carries {present[0]} without {missing}"]
    kind = source.get("kind")
    problems: list[str] = []
    for name in ANCHOR_SOURCE_DIGESTS:
        value = source[name]
        if kind != "nightly-certified":
            if value is not None:
                problems.append(
                    f"malformed-receipt: {where} {name} must be null for a {kind!r} source, "
                    f"not {value!r}"
                )
        elif value is None and unbound_certified:
            continue
        elif not isinstance(value, str) or not re.fullmatch(r"[0-9a-f]{64}", value):
            problems.append(
                f"malformed-receipt: {where} {name} must be 64 lowercase hex digits, not {value!r}"
            )
    nulls = [source[name] is None for name in ANCHOR_SOURCE_DIGESTS]
    if kind == "nightly-certified" and any(nulls) and not all(nulls) and not problems:
        problems.append(f"malformed-receipt: {where} digests must be both null or both set")
    return problems


def _inherited_probe(where: str, probe: Any, entry: dict[str, Any]) -> list[str]:
    """Every reason `probe` is not `entry`'s minimal inherited-cell projection.

    Its cells are exactly the row's `inherited_cells`, all in the row's
    environment; its package and build records are exactly those the cells
    name. Fields are checked by name only: the probe is the planner's candidate
    view, and the reader that verifies it validates its content.
    """
    problems = _keys(where, probe, INHERITED_PROBE_FIELDS)
    if problems:
        return problems
    lists = {
        "packages": (PACKAGE_FIELDS, "package"),
        "cells": (CELL_FIELDS, "package"),
        "builds": (BUILD_FIELDS, "key"),
    }
    for name, (fields, identifier) in lists.items():
        items = probe[name]
        if not isinstance(items, list):
            problems.append(f"malformed-receipt: {where} {name} must be a list")
            continue
        for index, item in enumerate(items):
            shape = _keys(f"{where} {name}[{index}]", item, fields)
            if not shape and (not isinstance(item[identifier], str) or not item[identifier]):
                shape = [f"malformed-receipt: {where} {name}[{index}] {identifier} must be a non-empty string"]
            if not shape and name == "cells" and item["gate"] not in GATES:
                shape = [f"malformed-receipt: {where} cells[{index}] gate {item['gate']!r} is not a known gate"]
            if shape:
                problems += shape
                break
    if problems:
        return problems
    cells, packages, builds = probe["cells"], probe["packages"], probe["builds"]
    environment = entry["environment"]
    keys = [(cell["package"], cell["gate"]) for cell in cells]
    if len(set(keys)) != len(keys):
        problems.append(f"malformed-receipt: {where} cells repeat a package/gate")
    inherited = entry["inherited_cells"]
    if isinstance(inherited, list) and all(isinstance(cell, dict) for cell in inherited):
        expected = {(cell.get("package"), cell.get("gate")) for cell in inherited}
        if set(keys) != expected:
            problems.append(
                f"malformed-receipt: {where} cells are {sorted(set(keys))!r}, but the row "
                f"inherits {sorted(expected, key=repr)!r}"
            )
    for cell in cells:
        if cell["environment"] != environment:
            problems.append(
                f"malformed-receipt: {where} cell {cell['package']}/{cell['gate']} is in "
                f"{cell['environment']!r}, not the row's {environment!r}"
            )
    named = {cell["package"] for cell in cells}
    recorded = [record["package"] for record in packages]
    if len(set(recorded)) != len(recorded) or set(recorded) != named:
        problems.append(
            f"malformed-receipt: {where} packages are {recorded!r}, but its cells name "
            f"{sorted(named)!r}"
        )
    referenced = {cell["build"] for cell in cells if "build" in cell}
    keyed = [record["key"] for record in builds]
    if len(set(keyed)) != len(keyed) or set(keyed) != referenced:
        problems.append(
            f"malformed-receipt: {where} builds are {keyed!r}, but its cells reference "
            f"{sorted(referenced, key=repr)!r}"
        )
    return problems


def validate_anchor_input(document: Any) -> list[str]:
    """Every reason `document` is not a valid anchor input for the planner.

    A planning input that cannot be trusted stops resolution; the planner never
    emits a reduced plan from a malformed anchor document.
    """
    if isinstance(document, dict) and "schema_version" in document:
        if not is_version(document["schema_version"], ANCHOR_INPUT_SCHEMA_VERSION):
            return [
                f"unknown-schema-version: anchor input is version {document['schema_version']!r}, "
                f"this tool reads {ANCHOR_INPUT_SCHEMA_VERSION}"
            ]
    problems = _keys("anchor input", document, ANCHOR_INPUT_FIELDS)
    if problems:
        return problems
    entries = document["anchors"]
    if not isinstance(entries, list) or not entries:
        return ["malformed-receipt: anchor input anchors must be a non-empty list"]
    seen: set[Any] = set()
    for entry in entries:
        problems += _keys("anchor input entry", entry, ANCHOR_INPUT_ENTRY_FIELDS)
        if not isinstance(entry, dict) or set(entry) != set(ANCHOR_INPUT_ENTRY_FIELDS):
            continue
        shaped = {key: value for key, value in entry.items() if key != "covered_cells"}
        shaped["policy_delta"] = []
        shaped["inherited_cells"] = []
        shaped["reopened_cells"] = []
        problems += _coverage_anchor(
            "anchor input entry", shaped, CERTIFICATION_ANCHOR_FIELDS, unbound_certified=False
        )
        if entry["environment"] in seen:
            problems.append(f"malformed-receipt: anchor input names {entry['environment']!r} twice")
        seen.add(entry["environment"])
        covered = entry["covered_cells"]
        certified = entry["reason"] == "certified-ancestor"
        if certified != isinstance(covered, list):
            problems.append(
                f"malformed-receipt: anchor input entry {entry['environment']!r} covered_cells is "
                f"{'required' if certified else 'null'} for reason {entry['reason']!r}"
            )
        elif isinstance(covered, list):
            problems += _contract_cells(
                f"anchor input entry {entry['environment']!r} covered_cells", covered
            )
    return problems


def policy_digest(environment: dict[str, Any]) -> str:
    """The identity of what schedules one environment's coverage.

    Only the environment's name and the events that schedule it: a change to
    its capabilities or runner leaves existing certifications valid, while
    adding or removing a scheduling event (the Windows move itself) makes the
    old certification a different artifact name, so it can never be credited
    for coverage it did not claim.
    """
    return identity(canonical({
        "name": environment["name"],
        "events": sorted(environment.get("events") or EVENTS),
    }))


def certification_name(environment: str, head: str, digest: str) -> str:
    """The artifact name a certification is published and looked up by.

    The name carries the environment, the certified head, and the leading
    digits of [`policy_digest`], so finding a candidate needs no download and a
    run certified under another schedule policy is simply absent.
    """
    if environment not in ENVIRONMENTS:
        raise ValueError(f"unknown environment {environment!r}")
    if not _SHA.fullmatch(head) or not re.fullmatch(r"[0-9a-f]{16,64}", digest):
        raise ValueError("certification name requires a full Git object ID and a policy digest")
    return f"ci-coverage-v{CERTIFICATION_SCHEMA_VERSION}-{environment}-{head}-{digest[:16]}"


def validate_certification(document: Any) -> list[str]:
    """Every reason `document` is not a valid coverage certification.

    Version first: a document from another generation reads as version skew,
    never as a pile of missing fields. `certified` is a claim the other fields
    must support, so a certified document with a failed or skipped audit, or
    with fewer accounted cells than... nothing, is refused here rather than at
    the consumer.
    """
    if isinstance(document, dict) and "schema_version" in document:
        if not any(
            is_version(document["schema_version"], version)
            for version in (CERTIFICATION_SCHEMA_VERSION, *HISTORICAL_CERTIFICATION_SCHEMA_VERSIONS)
        ):
            return [
                f"unknown-schema-version: coverage certification is version "
                f"{document['schema_version']!r}, this tool reads {CERTIFICATION_SCHEMA_VERSION}"
            ]
    problems = _keys("coverage certification", document, CERTIFICATION_FIELDS)
    if problems:
        return problems
    for field in ("run_id", "attempt"):
        if type(document[field]) is not int or document[field] < 1:
            problems.append(f"malformed-receipt: coverage certification {field} must be a positive integer")
    if not isinstance(document["workflow_path"], str) or not document["workflow_path"]:
        problems.append("malformed-receipt: coverage certification workflow_path must be a non-empty string")
    problems += _member("coverage certification event", document["event"], EVENTS, "malformed-receipt")
    for field in ("head", "tree"):
        problems += _sha(f"coverage certification {field}", document[field])
    problems += _member(
        "coverage certification environment", document["environment"], ENVIRONMENTS, "unknown-environment"
    )
    if type(document["coverage_policy_version"]) is not int or document["coverage_policy_version"] < 1:
        problems.append(
            "malformed-receipt: coverage certification coverage_policy_version must be a positive integer"
        )
    for field in ("environments_digest", "plan_identity"):
        value = document[field]
        if not isinstance(value, str) or not re.fullmatch(r"[0-9a-f]{16,64}", value):
            problems.append(f"malformed-receipt: coverage certification {field} must be a hex digest")
    anchors = document["anchors_used"]
    if not isinstance(anchors, list) or not anchors:
        problems.append("malformed-receipt: coverage certification anchors_used must be a non-empty list")
    else:
        for entry in anchors:
            problems += _coverage_anchor(
                "coverage certification anchors_used entry", entry,
                CERTIFICATION_ANCHOR_FIELDS, CERTIFICATION_SOURCE_FIELDS,
            )
    if not isinstance(document["certified"], bool):
        problems.append("malformed-receipt: coverage certification certified must be a boolean")
    counts = document["cells"]
    problems += _keys(
        "coverage certification cells", counts, {name: True for name in CERTIFICATION_CELL_COUNTS}
    )
    if isinstance(counts, dict):
        for name in CERTIFICATION_CELL_COUNTS:
            if name in counts and (type(counts[name]) is not int or counts[name] < 0):
                problems.append(
                    f"malformed-receipt: coverage certification cells {name} must be a non-negative integer"
                )
    covered = document["covered_cells"]
    current = is_version(document["schema_version"], CERTIFICATION_SCHEMA_VERSION)
    shape = _contract_cells("coverage certification covered_cells", covered, current)
    problems += shape
    if not shape:
        if isinstance(counts, dict) and all(type(counts.get(n)) is int for n in CERTIFICATION_CELL_COUNTS):
            proven = counts["executing"] + counts["reused"] + counts["inherited"]
            if len(covered) != proven:
                problems.append(
                    f"malformed-receipt: coverage certification covered_cells lists {len(covered)} "
                    f"cells but cells executing + reused + inherited is {proven}"
                )
    audits = document["audits"]
    problems += _keys("coverage certification audits", audits, CERTIFICATION_AUDIT_FIELDS)
    if isinstance(audits, dict) and set(audits) == set(CERTIFICATION_AUDIT_FIELDS):
        if any(type(audits[name]) is not int or audits[name] < 0 for name in audits):
            problems.append("malformed-receipt: coverage certification audits must be non-negative integers")
        elif document["certified"] is True and audits["passed"] != audits["required"]:
            problems.append(
                f"malformed-receipt: coverage certification is certified but {audits['passed']} of "
                f"{audits['required']} required audits passed"
            )
    return problems


def _build_records(document: dict[str, Any], packages: dict[str, Any]) -> list[str]:
    """Every reason the plan's build ownership is invalid, or an empty list.

    The invariants are the specification's Design Decision 1, machine-checked
    before any workflow acts on the plan: one compatible owner per executing
    test cell, no build key with two owners, no dangling reference, no
    unconsumed build, and nothing at all attached to lint or check.
    """
    builds = document.get("builds")
    if not isinstance(builds, list):
        return ["malformed-receipt: resolved plan builds must be a list"]

    problems: list[str] = []
    by_key: dict[str, dict[str, Any]] = {}
    environments = document.get("environments")
    environment_names = {
        environment["name"]
        for environment in environments
        if isinstance(environment, dict) and isinstance(environment.get("name"), str)
    } if isinstance(environments, list) else set()

    for entry in builds:
        problems += _keys("build record", entry, BUILD_FIELDS)
        if not isinstance(entry, dict) or "key" not in entry:
            continue
        key = entry["key"]
        label = f"build {entry.get('package')}/{entry.get('producer')}/{key}"
        if not isinstance(key, str) or not _BUILD_KEY.fullmatch(key):
            problems.append(
                f"malformed-receipt: {label} key is not a 16-digit hex build key; the "
                "key is computed only through `ci-build key`"
            )
            if not isinstance(key, str):
                continue
        if key in by_key:
            problems.append(
                f"malformed-receipt: build key {key} has two owners, "
                f"{by_key[key].get('producer')!r} and {entry.get('producer')!r}; one "
                "key is compiled exactly once"
            )
            continue
        by_key[key] = entry

        if not isinstance(entry.get("package"), str) or entry["package"] not in packages:
            problems.append(
                f"unknown-package: {label} names a package the plan does not select"
            )
        problems += _str_list(
            f"{label} compatible_environments",
            entry.get("compatible_environments"),
            ENVIRONMENTS,
        )
        compatible = entry.get("compatible_environments")
        if isinstance(compatible, list) and all(isinstance(name, str) for name in compatible):
            if compatible != sorted(set(compatible)):
                problems.append(
                    f"malformed-receipt: {label} compatible_environments must be sorted "
                    "and free of duplicates"
                )
            if entry.get("producer") not in compatible:
                problems.append(
                    f"malformed-receipt: {label} producer is not among its own "
                    "compatible_environments"
                )
        if not isinstance(entry.get("producer"), str) or entry["producer"] not in environment_names:
            problems.append(
                f"unknown-environment: {label} names producer "
                f"{entry.get('producer')!r}, which is not in the plan's environment table"
            )
        expected_artifact = (
            f"build-{entry.get('package')}-{entry.get('producer')}-{key}"
        )
        if entry.get("artifact") != expected_artifact:
            problems.append(
                f"malformed-receipt: {label} artifact is {entry.get('artifact')!r}, "
                f"expected {expected_artifact!r}"
            )
        if not isinstance(entry.get("compatibility_reason"), str) or not entry[
            "compatibility_reason"
        ]:
            problems.append(f"malformed-receipt: {label} has no compatibility reason")
        problems += _build_consumers(label, entry, compatible)
        problems += _build_identity(label, entry)

    problems += _build_references(document, by_key)
    return problems


def _build_consumers(
    label: str, entry: dict[str, Any], compatible: Any
) -> list[str]:
    consumers = entry.get("consumers")
    if not isinstance(consumers, list) or not consumers:
        return [
            f"malformed-receipt: {label} has no consumer; a build nothing executes is "
            "removed rather than scheduled"
        ]
    problems: list[str] = []
    seen = []
    for consumer in consumers:
        problems += _keys(f"{label} consumer", consumer, BUILD_CONSUMER_FIELDS)
        if not isinstance(consumer, dict):
            continue
        problems += _member(
            f"{label} consumer gate", consumer.get("gate"), BUILD_GATES, "unknown-gate"
        )
        problems += _member(
            f"{label} consumer environment",
            consumer.get("environment"),
            ENVIRONMENTS,
            "unknown-environment",
        )
        if isinstance(compatible, list) and consumer.get("environment") not in compatible:
            problems.append(
                f"malformed-receipt: {label} is consumed in "
                f"{consumer.get('environment')!r}, which its producer's contract does "
                "not declare compatible"
            )
        seen.append((consumer.get("environment"), consumer.get("gate")))
    # `_member` above already refused a non-name; only names can be ordered.
    names = all(isinstance(part, str) for pair in seen for part in pair)
    if names and seen != sorted(set(seen), key=lambda pair: (str(pair[0]), str(pair[1]))):
        problems.append(
            f"malformed-receipt: {label} consumers must be sorted by "
            "{environment, gate} and free of duplicates"
        )
    return problems


def _build_identity(label: str, entry: dict[str, Any]) -> list[str]:
    identity = entry.get("identity")
    problems = _keys(f"{label} identity", identity, BUILD_IDENTITY_FIELDS)
    if problems or not isinstance(identity, dict):
        return problems
    if identity.get("package") != entry.get("package"):
        problems.append(
            f"malformed-receipt: {label} identity names package "
            f"{identity.get('package')!r}"
        )
    problems += _str_list(f"{label} identity target_kinds", identity.get("target_kinds"), TARGET_KINDS)
    for field in ("cargo_config", "native", "archive_includes", "sidecars"):
        problems += _str_list(f"{label} identity {field}", identity.get(field))
        value = identity.get(field)
        if isinstance(value, list) and value != sorted(value):
            problems.append(f"malformed-receipt: {label} identity {field} must be sorted")
    for field in ("source_commit", "lockfile", "rust", "nextest", "host", "target", "profile", "linker", "archive_format"):
        if not isinstance(identity.get(field), str) or not identity[field]:
            problems.append(
                f"malformed-receipt: {label} identity {field} must be a non-empty string"
            )
    if not isinstance(identity.get("rustflags"), str) or not isinstance(
        identity.get("features"), str
    ):
        problems.append(
            f"malformed-receipt: {label} identity rustflags and features must be "
            "strings; an absent value is the empty string"
        )
    return problems


def _build_references(
    document: dict[str, Any], by_key: dict[str, dict[str, Any]]
) -> list[str]:
    """The cell side of build ownership: every reference and every demand."""
    problems: list[str] = []
    demanded: dict[str, list[tuple[str, str]]] = {key: [] for key in by_key}
    for entry in document.get("cells", []):
        if not isinstance(entry, dict):
            continue
        label = f"cell {entry.get('package')}/{entry.get('environment')}/{entry.get('gate')}"
        reference = entry.get("build")
        executes_a_tier = (
            entry.get("execution") == "execute"
            and entry.get("gate") in BUILD_GATES
            and entry.get("companions_only") is not True
        )
        if reference is None:
            if executes_a_tier:
                problems.append(
                    f"malformed-receipt: {label} will execute but references no build; "
                    "a test execution without one would compile its own"
                )
            continue
        if not executes_a_tier:
            problems.append(
                f"malformed-receipt: {label} references build {reference!r}, but only an "
                "executing L1, L2, or browser cell consumes one"
            )
            continue
        record = by_key.get(reference) if isinstance(reference, str) else None
        if record is None:
            problems.append(
                f"malformed-receipt: {label} references build {reference!r}, which the "
                "plan does not carry"
            )
            continue
        if record.get("package") != entry.get("package"):
            problems.append(
                f"malformed-receipt: {label} references build {reference!r}, which "
                f"compiles {record.get('package')!r}"
            )
        demanded[reference].append((entry.get("environment"), entry.get("gate")))

    for key, record in by_key.items():
        consumers = record.get("consumers")
        if not isinstance(consumers, list):
            continue
        listed = sorted(
            (consumer.get("environment"), consumer.get("gate"))
            for consumer in consumers
            if isinstance(consumer, dict)
        )
        if listed != sorted(demanded[key]):
            problems.append(
                f"malformed-receipt: build {record.get('package')}/{key} lists consumers "
                f"{listed} but the cells referencing it are {sorted(demanded[key])}"
            )
    return problems


def _dependent_seam(package: str, seam: Any) -> list[str]:
    where = f"package {package} dependent_seam"
    if not isinstance(seam, dict):
        return [f"malformed-receipt: {where} must be an object"]
    problems = _keys(where, seam, {"dependents": True, "check_args": True, "native": True})
    if problems:
        return problems
    problems += _str_list(f"{where} dependents", seam["dependents"])
    problems += _str_list(f"{where} native", seam["native"])
    if not seam["dependents"]:
        problems.append(
            f"malformed-receipt: {where} names no dependent; a record with none "
            "to compile carries no seam at all"
        )
    if not isinstance(seam["check_args"], str) or not seam["check_args"]:
        problems.append(f"malformed-receipt: {where} check_args must be a non-empty string")
    return problems


def _cell_backends(
    label: str, entry: dict[str, Any], package: dict[str, Any] | None
) -> list[str]:
    """Every reason a cell's `backends` disagrees with its gate or its package.

    An executing L2 cell with none would make `completion.py` guess what the
    producer had to prove; one on any other cell binds a proof to a gate that
    drives no backend.
    """
    problems: list[str] = []
    executing_l2 = entry.get("execution") == "execute" and entry.get("gate") == "L2"
    if "backends" not in entry:
        if executing_l2:
            problems.append(
                f"malformed-receipt: {label} will execute the L2 tier but names no "
                "required backend; the producer could not know what to prove"
            )
        return problems
    if not executing_l2:
        problems.append(
            f"malformed-receipt: {label} carries required backends but is not an "
            "executing L2 cell"
        )
    backends = entry["backends"]
    if not isinstance(backends, list) or not backends:
        problems.append(
            f"malformed-receipt: {label} backends must be a non-empty list of strings"
        )
        return problems
    problems += _str_list(f"{label} backends", backends)
    declared = package.get("l2_backends") if isinstance(package, dict) else None
    if isinstance(declared, list):
        problems += [
            f"malformed-receipt: {label} requires backend {backend!r}, which its "
            f"package does not declare in l2_backends"
            for backend in backends
            if isinstance(backend, str) and backend not in declared
        ]
    return problems


BLOCKING_KINDS = ("failure", "conflict")
BLOCKING_EVIDENCE_FIELDS = ("kind", "reason", "references")
BLOCKING_REFERENCE_FIELDS = ("identifier", "source")


def blocking_evidence_problems(label: str, value: Any, keys: tuple[str, ...] = ()) -> list[str]:
    """Every reason `value` is not a blocking disposition, located under `label`.

    The one validator for the shape, whether it rides on a plan cell or on an
    entry of `ci-planner apply --blocking-evidence`, which also carries the
    cell `keys`. Members are closed. `references` is nonempty and unique:
    a disposition no observation stands behind cannot block or explain
    anything. Problems carry no rejection code; a plan reader prefixes one.
    """
    if not isinstance(value, dict):
        return [f"{label} must be an object, got {type(value).__name__}"]
    problems = [
        f"{label}/{name} is not a blocking-evidence member"
        for name in sorted(set(value) - set(keys) - set(BLOCKING_EVIDENCE_FIELDS))
    ]
    for name in (*keys, "reason"):
        if not isinstance(value.get(name), str) or not value[name].strip():
            problems.append(f"{label}/{name} must be a nonempty string")
    if value.get("kind") not in BLOCKING_KINDS:
        problems.append(f"{label}/kind must be one of {', '.join(BLOCKING_KINDS)}, got {value.get('kind')!r}")
    references = value.get("references")
    if not isinstance(references, list) or not references:
        return problems + [f"{label}/references must be a nonempty list"]
    seen: set[tuple[Any, ...]] = set()
    for index, reference in enumerate(references):
        where = f"{label}/references/{index}"
        if not isinstance(reference, dict):
            problems.append(f"{where} must be an object, got {type(reference).__name__}")
            continue
        problems += [
            f"{where}/{name} is not a reference member"
            for name in sorted(set(reference) - set(BLOCKING_REFERENCE_FIELDS))
        ]
        for name in BLOCKING_REFERENCE_FIELDS:
            if not isinstance(reference.get(name), str) or not reference[name].strip():
                problems.append(f"{where}/{name} must be a nonempty string")
        identity = tuple(repr(reference.get(name)) for name in BLOCKING_REFERENCE_FIELDS)
        if identity in seen:
            problems.append(f"{where} repeats an earlier reference")
        seen.add(identity)
    return problems


def known_failure_problems(label: str, evidence: Any) -> list[str]:
    if not isinstance(evidence, dict):
        return [f"malformed-receipt: {label} known failure evidence must be an object"]
    problems = []
    for field in ("package", "environment", "gate", "origin", "reason"):
        if not isinstance(evidence.get(field), str) or not evidence[field].strip():
            problems.append(f"malformed-receipt: {label} /{field} must be a nonempty string")
    if evidence.get("outcome") != "fail" or evidence.get("origin") not in ("local", "prior-local"):
        problems.append(f"malformed-receipt: {label} must name a verified off-run failure")
    locator = evidence.get("evidence")
    if (
        not isinstance(locator, dict)
        or not isinstance(locator.get("ref"), str)
        or not locator["ref"].startswith(("r2:", "inbox:"))
        or not isinstance(locator.get("observation"), str)
        or not locator["observation"]
        or not isinstance(locator.get("commit"), str)
        or not re.fullmatch(r"[0-9a-f]{40}", locator["commit"])
    ):
        problems.append(f"malformed-receipt: {label} /evidence must cite an R2 or inbox observation at a full commit")
    return problems


#: The gates a companion-only cell or a maintenance attachment may sit on.
_MAINTENANCE_COMPANION_GATES = ("lint", "L1")
#: A companion record's `maintenance` attachment.
_MAINTENANCE_ATTACHMENT_FIELDS: dict[str, bool] = {"cases": True, "inputs": True}
_CASE_ID = re.compile(r"[a-z0-9_]+")
_ISO_DATE = re.compile(r"[0-9]{4}-[0-9]{2}-[0-9]{2}")


def _maintenance_cell_problems(label: str, entry: dict[str, Any], today: date) -> list[str]:
    """Every reason a cell's companion-only marker, companions, and Cargo gap break the contract.

    Mirrors `evidence_client::plan_contract::maintenance::cell_problems`: a
    `companions_only` cell runs its companions and nothing else; a companion
    carrying `maintenance` is an attachment of a registered maintenance suite;
    a companion-only L1 may carry the governed `cargo_gap` its
    owner's Cargo half stands under.
    """
    problems: list[str] = []
    gate = entry.get("gate")
    marker = entry.get("companions_only") is True
    if "companions_only" in entry:
        if not marker:
            problems.append(
                f"malformed-receipt: {label} carries companions_only, which is present only to assert the cell's "
                "work IS its companions"
            )
        if gate not in _MAINTENANCE_COMPANION_GATES:
            problems.append(f"malformed-receipt: {label} is companions-only, which only a lint or L1 cell can be")
        companions = entry.get("companions")
        if not (isinstance(companions, list) and companions):
            problems.append(
                f"malformed-receipt: {label} is companions-only and names no companion, so it would run nothing at all"
            )
        if gate == "L1" and marker:
            for name in ("profile", "test_filter", "build", "backends"):
                if name in entry:
                    problems.append(
                        f"malformed-receipt: {label} is a companion-only L1 cell and carries {name}, which only "
                        "Cargo work uses"
                    )
            if entry.get("target_kinds") != []:
                problems.append(f"malformed-receipt: {label} is a companion-only L1 cell, so it compiles no target kind")
    if "companions" in entry:
        if not isinstance(entry["companions"], list):
            problems.append(f"malformed-receipt: {label} companions must be a list")
        else:
            for index, companion in enumerate(entry["companions"]):
                problems += _maintenance_attachment_problems(f"{label} companions[{index}]", companion, gate)
    if "cargo_gap" in entry:
        # The gap describes the Cargo half, so a reused or omitted
        # companion-only cell keeps it.
        if not (gate == "L1" and marker):
            problems.append(f"malformed-receipt: {label} carries cargo_gap, which only a companion-only L1 cell stands beside")
        if "gap" in entry:
            problems.append(f"malformed-receipt: {label} carries both gap and cargo_gap; a whole-cell gap runs nothing")
        problems += _cargo_gap_problems(label, entry["cargo_gap"], today)
    return problems


def _maintenance_attachment_problems(label: str, companion: Any, gate: Any) -> list[str]:
    """Every reason one companion record's `maintenance` attachment is malformed."""
    if not isinstance(companion, dict):
        return [f"malformed-receipt: {label} must be an object"]
    if "maintenance" not in companion:
        return []
    where = f"{label} maintenance"
    attachment = companion["maintenance"]
    problems = _keys(where, attachment, _MAINTENANCE_ATTACHMENT_FIELDS)
    if problems:
        return problems
    recipe = companion.get("recipe")
    if not (isinstance(recipe, str) and recipe.strip()):
        problems.append(f"malformed-receipt: {label} is a maintenance attachment with no recipe, so nothing could run it")
    inputs = attachment["inputs"]
    problems += _normalized_path_list(f"{where} inputs", inputs)
    if inputs == []:
        problems.append(f"malformed-receipt: {where} inputs is empty, so its result would be bound to nothing")
    cases = attachment["cases"]
    case_problems = _str_list(f"{where} cases", cases)
    problems += case_problems
    if not case_problems:
        if any(left >= right for left, right in zip(cases, cases[1:])):
            problems.append(f"malformed-receipt: {where} cases must be sorted and unique")
        if any(not _CASE_ID.fullmatch(case) for case in cases):
            problems.append(f"malformed-receipt: {where} cases must be nonempty lowercase identifiers")
        if gate == "lint" and cases:
            problems.append(f"malformed-receipt: {where} lists cases on a lint cell; a syntax check reports one outcome")
        if gate == "L1" and not cases:
            problems.append(
                f"malformed-receipt: {where} lists no case on an L1 cell, so its result could prove no behavior"
            )
    return problems


def maintenance_attachment_problems(label: str, companion: Any, gate: Any) -> list[str]:
    """Every reason one plan companion record's `maintenance` attachment is malformed.

    The dispatch-boundary check a runner or validator applies to the one cell
    it was handed, the same rule the whole-plan validator applies to every cell.
    """
    return _maintenance_attachment_problems(label, companion, gate)


# ---------------------------------------------------------------------------
# Maintenance companion results
#
# The per-cell layout the companion runner writes and every result reader
# (completion, rollup, receipt recorder) reads. Paths are relative to the
# cell's JUnit staging root.
# ---------------------------------------------------------------------------

COMPANIONS_EXPECTED_FILE = "companions-expected.json"
COMPANIONS_RESULT_FILE = "companions.json"
#: The `reason` a maintenance lint (syntax) result carries instead of counts.
MAINTENANCE_SYNTAX_REASON = "a syntax check reports no test count"
MAINTENANCE_CASE_OUTCOMES = ("pass", "fail")
_MAINTENANCE_SUITE_OUTCOMES = ("success", "failure")
_MAINTENANCE_L1_RESULT_FIELDS = ("outcome", "duration_s", "cell", "identity", "counts", "cases")
_MAINTENANCE_LINT_RESULT_FIELDS = ("outcome", "duration_s", "cell", "identity", "reason")
_MAINTENANCE_CASE_FIELDS = ("outcome", "duration_s")


def companion_stage_dir(gate: str, package: str) -> str:
    """The cell's companion directory, relative to its staging root."""
    return f"companions/{gate}/{package}"


def companion_report_path(gate: str, package: str) -> str:
    """The staged `companions.json` a completion record and receipt cite."""
    return f"{companion_stage_dir(gate, package)}/{COMPANIONS_RESULT_FILE}"


def companion_identity(record: dict[str, Any]) -> str:
    """The planned invocation identity of one companion record, as the plan carries it.

    Must equal `evidence-client`'s `identity(&canonical(record))` in
    `qualification/plan.rs::read_companion`.
    """
    return identity(canonical(record))


def companions_expected(cell_label: str, records: list[dict[str, Any]]) -> dict[str, Any]:
    """The `companions-expected.json` document for `records` on one cell."""
    suites: dict[str, Any] = {}
    for record in records:
        entry: dict[str, Any] = {"identity": companion_identity(record), "recipe": record["recipe"]}
        if "maintenance" in record:
            entry["cases"] = list(record["maintenance"]["cases"])
        suites[record["name"]] = entry
    return {"cell": cell_label, "suites": suites}


def _is_duration(value: Any) -> bool:
    return isinstance(value, (int, float)) and not isinstance(value, bool) and value >= 0


def maintenance_listing_problems(
    where: str, listing: Any, cell_label: str, records: list[dict[str, Any]]
) -> list[str]:
    """Every reason a staged `companions-expected.json` is not the plan's listing.

    Only the maintenance attachments in `records` are required: each must be
    listed exactly as the plan carries it (identity, recipe, cases).
    """
    code = "completion-companion-incomplete"
    if not isinstance(listing, dict) or set(listing) != {"cell", "suites"}:
        return [f"{code}: {where} must be an object with exactly 'cell' and 'suites'"]
    problems: list[str] = []
    if listing["cell"] != cell_label:
        problems.append(f"{code}: {where} names cell {listing['cell']!r}, the plan's is {cell_label!r}")
    suites = listing["suites"]
    if not isinstance(suites, dict):
        return problems + [f"{code}: {where} suites must be an object"]
    expected = companions_expected(cell_label, records)["suites"]
    for record in records:
        if "maintenance" not in record:
            continue
        name = record["name"]
        if name not in suites:
            problems.append(f"{code}: {where} does not list the planned maintenance suite {name}")
        elif suites[name] != expected[name]:
            problems.append(
                f"{code}: {where} lists {name} as {suites[name]!r}, the plan carries {expected[name]!r}"
            )
    return problems


def maintenance_result_problems(
    where: str, result: Any, cell_label: str, record: dict[str, Any], gate: str
) -> list[str]:
    """Every reason one maintenance suite's result entry is not a pass of `record`.

    `where` locates the entry (file and suite) in each message. A result passes
    only when it names this cell and the record's identity, its outcome is
    `success`, and, on L1, it reports every planned case exactly once as `pass`
    with counts equal to `{total: n, passed: n, failed: 0, skipped: 0,
    errored: 0}`. A lint (syntax) result carries a reason instead of counts.
    """
    incomplete = "completion-companion-incomplete"
    failed = "completion-companion-failed"
    fields = _MAINTENANCE_L1_RESULT_FIELDS if gate == "L1" else _MAINTENANCE_LINT_RESULT_FIELDS
    if not isinstance(result, dict):
        return [f"{incomplete}: {where} recorded no result object (got {result!r})"]
    problems = [f"{incomplete}: {where} is missing '{name}'" for name in fields if name not in result]
    problems += [f"{incomplete}: {where} has unknown field '{name}'" for name in sorted(result) if name not in fields]
    if problems:
        return problems

    if result["cell"] != cell_label:
        problems.append(f"{incomplete}: {where} names cell {result['cell']!r}, not {cell_label!r}")
    planned_identity = companion_identity(record)
    if result["identity"] != planned_identity:
        problems.append(
            f"{incomplete}: {where} names identity {result['identity']!r}, the plan's record is {planned_identity!r}"
        )
    if not _is_duration(result["duration_s"]):
        problems.append(f"{incomplete}: {where} duration_s must be a non-negative number")
    outcome = result["outcome"]
    if outcome not in _MAINTENANCE_SUITE_OUTCOMES:
        problems.append(f"{incomplete}: {where} outcome {outcome!r} is not one of {list(_MAINTENANCE_SUITE_OUTCOMES)}")

    if gate != "L1":
        reason = result["reason"]
        if not (isinstance(reason, str) and reason.strip()):
            problems.append(f"{incomplete}: {where} reason must say why a syntax check reports no counts")
        if outcome == "failure":
            problems.append(f"{failed}: {where} reported 'failure'")
        return problems

    planned = list(record["maintenance"]["cases"])
    cases = result["cases"]
    if not isinstance(cases, dict) or not cases:
        return problems + [f"{incomplete}: {where} cases must be a nonempty object keyed by case"]
    for case in planned:
        if case not in cases:
            problems.append(f"{incomplete}: {where} reports no result for planned case {case}")
    for case in sorted(cases):
        if case not in planned:
            problems.append(f"{incomplete}: {where} reports case {case}, which the plan does not list")
    tally = {name: 0 for name in COUNT_FIELDS}
    for case in sorted(cases):
        entry = cases[case]
        if not isinstance(entry, dict) or set(entry) != set(_MAINTENANCE_CASE_FIELDS):
            problems.append(f"{incomplete}: {where} case {case} must be exactly {{outcome, duration_s}}")
            continue
        if not _is_duration(entry["duration_s"]):
            problems.append(f"{incomplete}: {where} case {case} duration_s must be a non-negative number")
        case_outcome = entry["outcome"]
        if case_outcome not in MAINTENANCE_CASE_OUTCOMES:
            problems.append(
                f"{incomplete}: {where} case {case} outcome {case_outcome!r} is not one of "
                f"{list(MAINTENANCE_CASE_OUTCOMES)}; a planned case is never skipped"
            )
            continue
        tally["total"] += 1
        if case_outcome == "pass":
            tally["passed"] += 1
        else:
            tally["failed"] += 1
            problems.append(f"{failed}: {where} case {case} failed")

    counts = result["counts"]
    if (
        not isinstance(counts, dict)
        or set(counts) != set(COUNT_FIELDS)
        or not all(type(counts[name]) is int and counts[name] >= 0 for name in COUNT_FIELDS)
    ):
        problems.append(f"{incomplete}: {where} counts must be exactly {list(COUNT_FIELDS)} as non-negative integers")
    elif counts != tally:
        problems.append(f"{incomplete}: {where} counts {counts!r} do not match its case results {tally!r}")
    if outcome == "success" and tally["failed"]:
        problems.append(f"{incomplete}: {where} reports 'success' although a case failed")
    elif outcome == "failure" and not tally["failed"]:
        problems.append(f"{failed}: {where} reported 'failure'")
    return problems


def _cargo_gap_problems(label: str, gap: Any, today: date) -> list[str]:
    """Every reason a `cargo_gap` is not a governed, unexpired capability gap."""
    if not isinstance(gap, dict):
        return [f"malformed-receipt: {label} cargo_gap must be an object, got {gap!r}"]
    problems: list[str] = []
    if gap.get("governed") is not True:
        problems.append(
            f"malformed-receipt: {label} cargo_gap is not governed; only an accepted gap may excuse the Cargo half"
        )
    for name in ("capability", "owner", "reason", "policy"):
        value = gap.get(name)
        if not (isinstance(value, str) and value.strip()):
            problems.append(f"malformed-receipt: {label} cargo_gap {name} must be a nonempty string")
    expiry = gap.get("expiry")
    parsed = _as_date(expiry) if isinstance(expiry, str) and _ISO_DATE.fullmatch(expiry) else None
    if parsed is None:
        problems.append(f"malformed-receipt: {label} cargo_gap expiry must be a YYYY-MM-DD date, got {expiry!r}")
    elif parsed < today:
        problems.append(f"malformed-receipt: {label} cargo_gap expired on {expiry!r}; an expired gap excuses nothing")
    return problems


def _cell_consistency(label: str, entry: dict[str, Any]) -> list[str]:
    """The cross-field rules a reader relies on when acting on a cell."""
    problems: list[str] = []
    execution, origin, state = entry.get("execution"), entry.get("origin"), entry.get("state")
    if not isinstance(entry.get("reusable"), bool):
        problems.append(f"malformed-receipt: {label} reusable must be a boolean")
    if execution == "reuse" and entry.get("reusable") is False:
        problems.append(
            f"malformed-receipt: {label} is reused although no evidence may satisfy it"
        )
    if execution == "reuse" and origin not in ("local", "prior-local"):
        problems.append(
            f"malformed-receipt: {label} is reused but its origin is {origin!r}; "
            "a reused cell is satisfied by local or prior-local evidence"
        )
    if execution == "reuse" and not entry.get("evidence"):
        problems.append(
            f"missing-receipt: {label} is reused but carries no evidence; a reused "
            "cell must name the receipt that satisfied it"
        )
    if execution == "execute" and origin != "ci":
        problems.append(
            f"malformed-receipt: {label} will execute but its origin is {origin!r}"
        )
    if state == "accepted-gap" and not entry.get("gap"):
        problems.append(
            f"malformed-receipt: {label} is an accepted gap with no governing policy "
            "entry; an ungoverned gap can never excuse missing coverage"
        )
    if state == "prohibited" and not entry.get("prohibition"):
        problems.append(
            f"malformed-receipt: {label} is prohibited but names no constraint"
        )
    if state == "prohibited" and execution == "execute":
        problems.append(
            f"malformed-receipt: {label} is prohibited yet scheduled to execute"
        )
    if state == "reused" and execution != "reuse":
        problems.append(
            f"malformed-receipt: {label} is in state 'reused' but its execution is {execution!r}"
        )
    blocking = entry.get("blocking_evidence")
    if "blocking_evidence" in entry:
        problems += [
            f"malformed-receipt: {problem}"
            for problem in blocking_evidence_problems(f"{label} blocking_evidence", blocking)
        ]
        kind = blocking.get("kind") if isinstance(blocking, dict) else None
        if kind == "failure" and state != "known-failure":
            problems.append(f"malformed-receipt: {label} carries failure blocking_evidence but is not a known failure")
        if kind == "conflict" and execution != "execute":
            problems.append(f"malformed-receipt: {label} carries conflict blocking_evidence but does not execute")
    if state == "known-failure":
        if execution != "omit" or origin not in ("local", "prior-local") or entry.get("reusable") is not True:
            problems.append(f"malformed-receipt: {label} known failure must omit a reusable cell with an evidence origin")
    if state == "known-failure" and "blocking_evidence" in entry:
        # The typed form: the verifier's references stand where the legacy
        # locator did, and one cell carries one form, never both.
        if "evidence" in entry:
            problems.append(f"malformed-receipt: {label} known failure carries both evidence and blocking_evidence")
        if not isinstance(blocking, dict) or blocking.get("reason") != entry.get("failure_reason"):
            problems.append(f"malformed-receipt: {label} failure_reason must match its blocking_evidence reason")
    elif state == "known-failure":
        problems += known_failure_problems(label, entry.get("evidence"))
        evidence = entry.get("evidence")
        if not isinstance(evidence, dict) or evidence.get("reason") != entry.get("failure_reason"):
            problems.append(f"malformed-receipt: {label} failure_reason must match its evidence")
        if isinstance(evidence, dict) and any(evidence.get(field) != entry.get(field) for field in ("package", "environment", "gate", "origin", "test_filter")) or (
            isinstance(evidence, dict) and filter_kind_of(evidence) != filter_kind_of(entry)
        ):
            problems.append(f"malformed-receipt: {label} known failure evidence names a different cell or filter")
    elif "failure_reason" in entry:
        problems.append(f"malformed-receipt: {label} failure_reason requires a known failure")
    # A companion-only L1 runs its companions and no nextest selection.
    runs_nextest = (
        execution == "execute" and entry.get("gate") in BUILD_GATES and entry.get("companions_only") is not True
    )
    if runs_nextest and not entry.get("profile"):
        problems.append(
            f"malformed-receipt: {label} will execute but names no nextest profile; "
            "the consumer would have to guess the selection its expected-test "
            "listing and its gate command must share"
        )
    if not runs_nextest and "profile" in entry:
        problems.append(
            f"malformed-receipt: {label} carries a nextest profile but runs no "
            "nextest selection"
        )
    if "requires_node" in entry and not isinstance(entry["requires_node"], bool):
        problems.append(f"malformed-receipt: {label} requires_node must be a boolean")
    if "test_filter" in entry:
        if not isinstance(entry["test_filter"], str) or not entry["test_filter"].strip():
            problems.append(
                f"malformed-receipt: {label} carries an empty test_filter, which "
                "would narrow the tier to nothing"
            )
        if entry.get("gate") not in filterable_gates(entry) or execution not in ("execute", "reuse") and state != "known-failure":
            problems.append(
                f"malformed-receipt: {label} carries a {_filter_name(entry)}, which only "
                f"{_filterable_phrase(entry)} cell that runs or reuses a selection has to narrow"
            )
    return problems


def _reporting_partner(generation: int | None) -> int:
    """The reporting generation a message names when `generation` carries a reporting fact it does not define."""
    if generation in REFINED_PLAN_SCHEMA_VERSIONS:
        return REPORTING_PLAN_SCHEMA_VERSION
    if generation in MAINTENANCE_PLAN_SCHEMA_VERSIONS:
        return PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION
    return EARLIER_REPORTING_PLAN_SCHEMA_VERSION


def _maintenance_generation_problems(document: dict[str, Any], generation: int) -> list[str]:
    """Every maintenance shape a plan of `generation`, which predates them, carries.

    Mirrors `evidence_client::plan_contract::maintenance::generation_problems`:
    a companion-only L1 cell or requirement row, a `maintenance` attachment, a
    `cargo_gap`, and a coverage anchor's `component_coverage` or required cell
    `components`. Members of the wrong type are left to the field checks.
    """
    found: list[tuple[str, str]] = []

    def items(value: Any) -> list[dict[str, Any]]:
        return [item for item in value if isinstance(item, dict)] if isinstance(value, list) else []

    def cell_label(entry: dict[str, Any]) -> str:
        return f"{entry.get('package')}/{entry.get('environment')}/{entry.get('gate')}"

    for entry in items(document.get("cells")):
        label = f"cell {cell_label(entry)}"
        if entry.get("gate") == "L1" and entry.get("companions_only") is True:
            found.append((label, "companions_only"))
        companions = entry.get("companions")
        for index, companion in enumerate(companions if isinstance(companions, list) else []):
            if isinstance(companion, dict) and "maintenance" in companion:
                found.append((f"{label} companions[{index}]", "maintenance"))
        if "cargo_gap" in entry:
            found.append((label, "cargo_gap"))
    for entry in items(document.get("reporting_requirements")):
        coverage = entry.get("coverage")
        if not isinstance(coverage, dict):
            continue
        label = f"reporting requirement {cell_label(entry)} coverage"
        if entry.get("gate") == "L1" and coverage.get("companions_only") is True:
            found.append((label, "companions_only"))
        if "cargo_gap" in coverage:
            found.append((label, "cargo_gap"))
    for entry in items(document.get("coverage_anchors")):
        label = f"coverage anchor {entry.get('environment')}"
        for cell in items(entry.get("required_cells")):
            if "components" in cell:
                found.append((f"{label} required cell {cell.get('package')}/{cell.get('gate')}", "components"))
        if "component_coverage" in entry:
            found.append((label, "component_coverage"))
    return [
        f"malformed-receipt: resolved plan version {generation} {location} carries {member}, which no version "
        f"before {PREDECESSOR_PLAN_SCHEMA_VERSION} defines"
        for location, member in found
    ]


def _items(value: Any) -> list[dict[str, Any]]:
    return [item for item in value if isinstance(item, dict)] if isinstance(value, list) else []


def _refined_generation_problems(document: dict[str, Any], generation: int) -> list[str]:
    """Every change-aware member a plan of `generation`, which predates them, carries.

    Mirrors `evidence_client::plan_contract::refined::generation_problems`.
    Members of the wrong type are left to the field checks.
    """
    found = [("the document", name) for name in REFINED_PLAN_FIELDS if name in document]
    for entry in _items(document.get("packages")):
        found += [(f"package {entry.get('package')}", name) for name in REFINED_PLAN_SHAPES["package"] if name in entry]
    for entry in _items(document.get("cells")):
        label = f"cell {entry.get('package')}/{entry.get('environment')}/{entry.get('gate')}"
        found += [(label, name) for name in REFINED_PLAN_SHAPES["cell"] if name in entry]
        if isinstance(entry.get("evidence"), dict) and "supplied_by" in entry["evidence"]:
            found.append((f"{label} evidence", "supplied_by"))
    for entry in _items(document.get("reporting_requirements")):
        if isinstance(entry.get("coverage"), dict):
            label = f"{entry.get('package')}/{entry.get('environment')}/{entry.get('gate')}"
            found += [
                (f"reporting requirement {label} coverage", name)
                for name in REFINED_PLAN_SHAPES["reporting_coverage"]
                if name in entry["coverage"]
            ]
    return [
        f"malformed-receipt: resolved plan version {generation}: {location} carries {member}, which no version "
        f"before {RESOLVED_PLAN_SCHEMA_VERSION} defines"
        for location, member in found
    ]


def _refined(document: dict[str, Any], packages: dict[str, Any]) -> list[str]:
    """Every reason the change-aware members of a plan that defines them break the contract.

    Mirrors `evidence_client::plan_contract::refined::refined`.
    """
    problems: list[str] = []
    for entry in _items(document["cells"]):
        label = f"cell {entry.get('package')}/{entry.get('environment')}/{entry.get('gate')}"
        problems += _narrowing(label, entry, entry)
        if "native_lint" in entry:
            problems += _native_lint(label, entry, document.get("event"))
        if isinstance(entry.get("evidence"), dict) and "supplied_by" in entry["evidence"]:
            problems += _supplied_by(label, "evidence", entry)
        if "clippy_evidence" in entry:
            problems += _clippy_evidence(label, entry)
    for entry in _items(document.get("reporting_requirements")):
        if isinstance(entry.get("coverage"), dict):
            problems += _narrowing(
                f"reporting requirement {entry.get('package')}/{entry.get('environment')}/{entry.get('gate')}",
                entry["coverage"],
                entry,
            )
    for name, entry in packages.items():
        problems += _refined_inputs(f"package {name}", entry)
    problems += _reductions(document)
    if "restored" in document:
        problems += _restored(document, packages)
    if "lint_suppliers" in document:
        problems += _lint_suppliers(document)
    return problems


def _quotable(value: Any) -> bool:
    """Whether `value` is a name that survives single quotes in a shell and one line of a file."""
    return isinstance(value, str) and value != "" and not any(
        char == "'" or char < " " or "\x7f" <= char <= "\x9f" or "\ud800" <= char <= "\udfff" for char in value
    )


def _escaped(text: str, special: str) -> str:
    return "".join("\\" + char if char in special else char for char in text)


def selector_filter(selectors: list[dict[str, Any]]) -> str:
    """The nextest expression `selectors` stand for, in the order given.

    Mirrors `evidence_client::plan_contract::selectors::selector_filter`.
    """
    terms = []
    for selector in selectors:
        binary = "binary_id(=" + _escaped(selector["binary_id"], "\\),") + ")"
        if selector["match"] == "binary":
            terms.append(f"({binary})")
            continue
        exact = "test(=" + _escaped(selector["test"], "\\),") + ")"
        if selector["match"] == "exact":
            terms.append(f"({binary} & {exact})")
        else:
            pattern = _escaped(selector["test"], "\\.+*?()|[]{}^$#&-~/")
            terms.append(f"({binary} & ({exact} | test(/^{pattern}::/)))")
    return " | ".join(terms)


def _read_selectors(label: str, value: Any) -> tuple[list[dict[str, Any]], list[str]]:
    if not isinstance(value, list) or not value:
        return [], [f"malformed-receipt: {label} selectors must be a non-empty list"]
    problems: list[str] = []
    for index, entry in enumerate(value):
        where = f"{label} selectors[{index}]"
        shape = _keys(where, entry, SELECTOR_FIELDS)
        if shape:
            problems += shape
            continue
        problems += [
            f"malformed-receipt: {where} {name} must be a non-empty string without quotes or control characters"
            for name in ("binary_id", "test")
            if name in entry and not _quotable(entry[name])
        ]
        problems += _member(f"{where} match", entry["match"], SELECTOR_MATCHES, "malformed-receipt")
        if entry["match"] == "binary" and "test" in entry:
            problems.append(f"malformed-receipt: {where} names a test, which a binary selector does not")
        if entry["match"] in ("exact", "family") and "test" not in entry:
            problems.append(f"malformed-receipt: {where} matches {entry['match']} and names no test")
    if not problems:
        keys = [(entry["binary_id"], entry["match"], entry.get("test", "")) for entry in value]
        if keys != sorted(set(keys)):
            problems.append(f"malformed-receipt: {label} selectors must be sorted and unique")
    return value, problems


def filter_kind_of(record: dict[str, Any]) -> str | None:
    """Why `record` is narrowed, or None when it has no `test_filter`.

    A record written before `filter_kind` existed was narrowed to the tests
    that read a changed file.
    """
    return record.get("filter_kind", "test-input") if "test_filter" in record else None


def narrowing_of(record: dict[str, Any]) -> tuple[str, str] | None:
    """The tests `record` is narrowed to and why, or None for a whole tier.

    Two records ran the same selection only when both parts agree.
    """
    return (record["test_filter"], filter_kind_of(record)) if record.get("test_filter") else None


def write_narrowing(cell: dict[str, Any], planned: dict[str, Any]) -> None:
    """Give an observation's `cell` the filter its `planned` cell ran.

    A `test-input` filter is written without its kind, so its records keep
    the bytes and identities they had before there was a second kind.
    """
    if planned.get("test_filter"):
        cell["test_filter"] = planned["test_filter"]
        if filter_kind_of(planned) != "test-input":
            cell["filter_kind"] = planned["filter_kind"]


def filterable_gates(record: dict[str, Any]) -> tuple[str, ...]:
    """The gates `record`'s filter may narrow."""
    return BUILD_GATES if record.get("filter_kind") == "test-code" else ("L1",)


def _filter_name(record: dict[str, Any]) -> str:
    return "test-code test_filter" if record.get("filter_kind") == "test-code" else "test_filter"


def _filterable_phrase(record: dict[str, Any]) -> str:
    return "an L1, L2 or browser" if record.get("filter_kind") == "test-code" else "an L1"


def _narrowing(label: str, record: dict[str, Any], cell: dict[str, Any]) -> list[str]:
    """A `test_filter`, its kind, and the selectors it is derived from stand or fall together.

    `cell` names the environment and gate `record` belongs to.
    """
    problems: list[str] = []
    filtered = "test_filter" in record
    for name in ("filter_kind", "selectors"):
        if filtered and name not in record:
            problems.append(f"malformed-receipt: {label} carries a test_filter and no {name}")
        if not filtered and name in record:
            problems.append(f"malformed-receipt: {label} carries {name} and no test_filter")
    if "filter_kind" in record:
        problems += _member(f"{label} filter_kind", record["filter_kind"], FILTER_KINDS, "malformed-receipt")
        if record["filter_kind"] == "test-input" and cell.get("environment") != TEST_INPUT_CELL[0]:
            problems.append(
                f"malformed-receipt: {label} carries a test-input filter, which only {TEST_INPUT_CELL[0]} runs"
            )
    if "selectors" in record:
        selectors, found = _read_selectors(label, record["selectors"])
        problems += found
        if not found:
            derived = selector_filter(selectors)
            size = len(derived.encode("utf-8"))
            if filtered and record["test_filter"] != derived:
                problems.append(
                    f"malformed-receipt: {label} test_filter is not the expression its selectors stand for"
                )
            if size > TEST_FILTER_LIMIT:
                problems.append(
                    f"malformed-receipt: {label} test_filter is {size} bytes, over the {TEST_FILTER_LIMIT}-byte limit"
                )
    return problems


def _native_lint(label: str, entry: dict[str, Any], event: Any) -> list[str]:
    problems: list[str] = []
    if entry.get("gate") != "lint" or entry.get("environment") != "ubuntu-latest" or event != "pull_request":
        problems.append(
            f"malformed-receipt: {label} carries native_lint, which only a pull request's ubuntu-latest lint cell has"
        )
    suppliers = entry["native_lint"]
    if not isinstance(suppliers, dict) or not suppliers:
        return problems + [f"malformed-receipt: {label} native_lint must be a non-empty object"]
    for name in sorted(suppliers):
        where, verdict = f"{label} native_lint {name}", suppliers[name]
        if name not in NATIVE_LINT_ENVIRONMENTS:
            problems.append(f"unknown-environment: {where} names no environment that can supply Linux lint")
            continue
        shape = _keys(where, verdict, NATIVE_LINT_FIELDS)
        if shape:
            problems += shape
            continue
        state, reason = verdict["state"], verdict.get("reason")
        problems += _member(f"{where} state", state, NATIVE_LINT_STATES, "malformed-receipt")
        if state == "refused" and (not isinstance(reason, str) or not reason.strip()):
            problems.append(f"malformed-receipt: {where} is refused and names no reason")
        if state == "eligible" and "reason" in verdict:
            problems.append(f"malformed-receipt: {where} is eligible and carries a refusal reason")
    return problems


def _clippy_evidence(label: str, entry: dict[str, Any]) -> list[str]:
    """The evidence that satisfied Clippy on a lint cell that still runs its companions."""
    problems: list[str] = []
    if (
        entry.get("gate") != "lint"
        or entry.get("environment") != "ubuntu-latest"
        or entry.get("execution") != "execute"
        or entry.get("companions_only") is not True
    ):
        problems.append(
            f"malformed-receipt: {label} carries clippy_evidence, which only an executing companion-only "
            "ubuntu-latest lint cell has"
        )
    evidence = entry["clippy_evidence"]
    if not isinstance(evidence, dict):
        return problems + [f"malformed-receipt: {label} clippy_evidence must be an object"]
    problems += _member(f"{label} clippy_evidence outcome", evidence.get("outcome"), ("pass",), "malformed-receipt")
    problems += [
        f"malformed-receipt: {label} clippy_evidence {field} is {evidence.get(field)!r}, "
        f"but the cell's is {entry.get(field)!r}"
        for field in ("package", "environment", "gate")
        if evidence.get(field) != entry.get(field)
    ]
    if "supplied_by" in evidence:
        problems += _supplied_by(label, "clippy_evidence", entry)
    return problems


def _supplied_by(label: str, field: str, entry: dict[str, Any]) -> list[str]:
    """`field` is `evidence` on a reused cell, or `clippy_evidence` on one that still executes."""
    supplier = entry[field]["supplied_by"]
    problems = _member(
        f"{label} {field} supplied_by", supplier, NATIVE_LINT_ENVIRONMENTS, "unknown-environment"
    )
    if problems:
        return problems
    suppliers = entry.get("native_lint")
    verdict = suppliers.get(supplier) if isinstance(suppliers, dict) else None
    execution, holder = ("reuse", "a reused") if field == "evidence" else ("execute", "an executing")
    if entry.get("execution") != execution or not isinstance(verdict, dict) or verdict.get("state") != "eligible":
        problems.append(
            f"malformed-receipt: {label} {field} is supplied by {supplier}, which only {holder} cell whose "
            "native_lint calls that environment eligible accepts"
        )
    return problems


def _refined_inputs(label: str, entry: dict[str, Any]) -> list[str]:
    """The files the identity of a package's cells leaves out of, and adds to, its `input_paths`."""
    present = [name for name in ("input_exclusions", "input_additions") if name in entry]
    if not present:
        return []
    problems: list[str] = []
    if len(present) == 1:
        problems.append(
            f"malformed-receipt: {label} carries {present[0]} alone; input_exclusions and input_additions are "
            "written together"
        )
    inputs = entry.get("input_paths")
    if not isinstance(inputs, list) or not all(isinstance(path, str) for path in inputs):
        return problems + [f"malformed-receipt: {label} refines input_paths it does not carry"]
    for name in present:
        found = _normalized_path_list(f"{label} {name}", entry[name])
        if found:
            problems += found
            continue
        excludes = name == "input_exclusions"
        for path in entry[name]:
            if any(path == covering or path.startswith(f"{covering}/") for covering in inputs) != excludes:
                why = "no input path covers" if excludes else "an input path already covers"
                problems.append(f"malformed-receipt: {label} {name} names {path!r}, which {why}")
    return problems


def _reductions(document: dict[str, Any]) -> list[str]:
    """`reductions`, and the `reduced_packages` derived from it."""
    problems: list[str] = []
    linux: set[str] = set()
    entries = document["reductions"]
    if not isinstance(entries, list):
        problems.append("malformed-receipt: resolved plan reductions must be a list")
        entries = []
    keys: list[tuple[str, str, str]] = []
    for index, entry in enumerate(entries):
        where = f"resolved plan reductions[{index}]"
        found = _keys(where, entry, REDUCTION_FIELDS)
        if found:
            problems += found
            continue
        found += _member(f"{where} environment", entry["environment"], ENVIRONMENTS, "unknown-environment")
        found += _member(f"{where} gate", entry["gate"], GATES, "unknown-gate")
        found += _member(f"{where} state", entry["state"], REDUCTION_STATES, "malformed-receipt")
        if not isinstance(entry["package"], str) or not entry["package"].strip():
            found.append(f"malformed-receipt: {where} package must be a non-empty string")
        reasons = entry["reasons"]
        if not isinstance(reasons, list) or not reasons or not all(
            isinstance(reason, str) and reason.strip() for reason in reasons
        ):
            found.append(f"malformed-receipt: {where} reasons must be a non-empty list of non-empty strings")
        if found:
            problems += found
            continue
        key = (entry["package"], entry["environment"], entry["gate"])
        keys.append(key)
        if entry["environment"] == "ubuntu-latest":
            linux.add(entry["package"])
        cell = next(
            (
                cell for cell in _items(document["cells"])
                if (cell.get("package"), cell.get("environment"), cell.get("gate")) == key
            ),
            None,
        )
        label = "/".join(key)
        if entry["state"] == "filtered" and (cell is None or "test_filter" not in cell):
            problems.append(
                f"malformed-receipt: {where} calls {label} filtered, which is no cell with a test_filter"
            )
        # A companion-only cell may stand where the Cargo work was omitted.
        if entry["state"] == "omitted" and cell is not None and cell.get("companions_only") is not True:
            problems.append(f"malformed-receipt: {where} calls {label} omitted, but the plan carries its cell")
    if keys != sorted(set(keys)):
        problems.append("malformed-receipt: resolved plan reductions must be sorted by cell and unique")
    if document["reduced_packages"] != sorted(linux):
        problems.append(
            "malformed-receipt: resolved plan reduced_packages must be the sorted packages reductions names on "
            "ubuntu-latest"
        )
    return problems


def _restored(document: dict[str, Any], packages: dict[str, Any]) -> list[str]:
    """The packages a verified run receipt sent back to Linux scope."""
    names = document["restored"]
    problems = _str_list("resolved plan restored", names)
    if problems:
        return problems
    if not names:
        return ["malformed-receipt: resolved plan restored must be a non-empty list"]
    if names != sorted(set(names)):
        problems.append("malformed-receipt: resolved plan restored must be sorted and unique")
    problems += [
        f"unknown-package: resolved plan restored names {name!r}, which the plan carries no record for"
        for name in names
        if name not in packages
    ]
    if any(entry.get("name") == "ubuntu-latest" for entry in _items(document.get("proven_environments"))):
        problems.append("malformed-receipt: resolved plan restored packages to ubuntu-latest and calls it proven")
    return problems


def _lint_suppliers(document: dict[str, Any]) -> list[str]:
    """The environment records of the native lints the plan schedules nothing for."""
    problems: list[str] = []
    if document.get("event") != "pull_request":
        problems.append("malformed-receipt: resolved plan carries lint_suppliers, which only a pull request's plan has")
    entries = document["lint_suppliers"]
    if not isinstance(entries, list) or not entries:
        return problems + ["malformed-receipt: resolved plan lint_suppliers must be a non-empty list"]
    scheduled = [entry.get("name") for entry in _items(document["environments"])]
    names: list[str] = []
    for index, entry in enumerate(entries):
        where = f"resolved plan lint_suppliers[{index}]"
        found, name = _environment_record(where, entry, NATIVE_LINT_ENVIRONMENTS)
        problems += found
        if name is None:
            continue
        names.append(name)
        if name in scheduled:
            problems.append(f"malformed-receipt: {where} names {name!r}, which the plan also schedules")
    return problems + _sorted_unique("lint_suppliers", names, "environment")


def plan_generation_problem(document: Any) -> str | None:
    """Why a current reader cannot take `document` as a plan generation, or `None`.

    The version and the generation's top-level reporting arrays only: a plan of
    `REPORTING_PLAN_SCHEMA_VERSIONS` carries every one and any other none. For a
    reader that acts on a plan without validating all of it, so a mislabeled
    generation is refused rather than read under the wrong rules.
    """
    if not isinstance(document, dict):
        return "unknown-schema-version: the resolved plan is not an object"
    version = document.get("schema_version")
    generation = next((known for known in READABLE_PLAN_SCHEMA_VERSIONS if is_version(version, known)), None)
    if generation is None:
        return (
            f"unknown-schema-version: resolved plan is version {version!r}, this tool reads "
            f"{', '.join(str(known) for known in READABLE_PLAN_SCHEMA_VERSIONS)}"
        )
    reporting = generation in REPORTING_PLAN_SCHEMA_VERSIONS
    for name in REPORTING_PLAN_FIELDS:
        if reporting and not isinstance(document.get(name), list):
            return f"malformed-receipt: resolved plan version {version} requires the list '{name}'"
        if not reporting and name in document:
            return (
                f"malformed-receipt: resolved plan version {version} carries '{name}', which "
                f"only version {_reporting_partner(generation)} defines"
            )
    return None


def is_version(value: Any, expected: int) -> bool:
    """Whether `value` is exactly the integer `expected`.

    `True == 1` and `2.0 == 2` in Python, so a bare `==` would read a boolean
    or a float as a schema version.
    """
    return type(value) is int and value == expected


def loads_strict(text: str) -> Any:
    """Parse one JSON document, refusing what `json.loads` quietly accepts.

    ## Errors

    Raises ``ValueError`` for a duplicate key (the last would otherwise win),
    for `NaN`/`Infinity`, and for trailing content after the document.
    """

    def unique(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
        document: dict[str, Any] = {}
        for key, value in pairs:
            if key in document:
                raise ValueError(f"duplicate key {key!r}")
            document[key] = value
        return document

    def refuse_constant(name: str) -> Any:
        raise ValueError(f"{name} is not a JSON number")

    return json.loads(text, object_pairs_hook=unique, parse_constant=refuse_constant)


def validate_receipt(document: Any) -> list[str]:
    """Every reason `document` is not a valid version-2 validation receipt.

    A version-1 note is *not* malformed — it is a legacy document with narrower
    reuse rules — so it is reported with the `v1-*` codes instead. The version
    is read before the field set, so a document from another generation reads
    as version skew rather than as a missing field.
    """
    if not isinstance(document, dict) or "schema_version" not in document:
        return _keys("receipt", document, RECEIPT_FIELDS)
    if is_version(document["schema_version"], LEGACY_RECEIPT_SCHEMA_VERSION):
        return [
            "v1-requires-exact-tree: a version-1 receipt carries no per-cell outcome "
            "and is reusable only on exact tree identity, pass-only, whole-environment"
        ]
    if not is_version(document["schema_version"], RECEIPT_SCHEMA_VERSION):
        return [
            f"unknown-schema-version: receipt is version {document['schema_version']!r}, "
            f"this tool reads {RECEIPT_SCHEMA_VERSION} and "
            f"{LEGACY_RECEIPT_SCHEMA_VERSION}"
        ]

    problems = _keys("receipt", document, RECEIPT_FIELDS)
    if problems:
        return problems

    problems += _member(
        "receipt environment", document["environment"], ENVIRONMENTS, "unknown-environment"
    )
    for field in ("base", "head", "tree"):
        problems += _sha(f"receipt {field}", document[field])
    if not _IDENTITY.fullmatch(str(document["scope_identity"])):
        problems.append("malformed-receipt: receipt scope_identity is not a hex identity")
    problems += _member(
        "receipt completion", document["completion"], COMPLETIONS, "malformed-receipt"
    )
    problems += _keys("receipt host", document["host"], HOST_FIELDS)

    if not isinstance(document["cells"], list) or not document["cells"]:
        problems.append("malformed-receipt: receipt cells must be a non-empty list")
        return problems

    seen: dict[tuple[str, str], dict[str, Any]] = {}
    for entry in document["cells"]:
        reports_problems, cell = _cargo_reports_problems(entry)
        problems += reports_problems
        cell_problems = receipt_cell_problems(cell, document["environment"])
        problems += cell_problems
        if not isinstance(entry, dict) or "package" not in entry or "gate" not in entry:
            continue
        label = f"receipt cell {entry['package']}/{document['environment']}/{entry['gate']}"
        key = (entry["package"], entry["gate"])
        if key in seen and canonical(seen[key]) != canonical(entry):
            problems.append(
                f"conflicting-evidence: {label} appears twice with different results"
            )
        seen.setdefault(key, entry)
    return problems


def _cargo_reports_problems(entry: Any) -> tuple[list[str], Any]:
    """A receipt cell's optional `CARGO_REPORTS`, and the cell without it.

    The cell without it is the observation cell the receipt adapter writes,
    so it is checked as one.
    """
    if not isinstance(entry, dict) or CARGO_REPORTS not in entry:
        return [], entry
    reports = entry[CARGO_REPORTS]
    well_formed = (
        isinstance(reports, list)
        and bool(reports)
        and all(isinstance(path, str) and path for path in reports)
        and all(path != entry.get("report") for path in reports)
    )
    problems = (
        []
        if well_formed
        else [
            f"malformed-receipt: receipt cell {CARGO_REPORTS} must be a non-empty list "
            "of report paths other than its report"
        ]
    )
    return problems, {key: value for key, value in entry.items() if key != CARGO_REPORTS}


def receipt_cell_problems(entry: Any, environment: str) -> list[str]:
    """Every reason `entry` is not a valid version-2 receipt cell.

    Shared by the version-2 receipt and the observation, whose `cell` is this
    same contract.
    """
    problems = _keys("receipt cell", entry, RECEIPT_CELL_FIELDS)
    if not isinstance(entry, dict):
        return problems
    if (
        not isinstance(entry.get("package"), str)
        or not entry["package"]
        or not isinstance(entry.get("gate"), str)
    ):
        return problems + ["malformed-receipt: receipt cell names no package and gate"]
    label = f"receipt cell {entry['package']}/{environment}/{entry['gate']}"
    if "test_filter" in entry and (
        not isinstance(entry["test_filter"], str)
        or not entry["test_filter"].strip()
        or entry["gate"] not in filterable_gates(entry)
    ):
        tiers = "L1, L2 or browser" if entry.get("filter_kind") == "test-code" else "L1"
        problems.append(
            f"malformed-receipt: {label} carries a {_filter_name(entry)}, which only a "
            f"non-empty {tiers} narrowing may be"
        )
    if "filter_kind" in entry:
        problems += _member(f"{label} filter_kind", entry["filter_kind"], FILTER_KINDS, "malformed-receipt")
        if "test_filter" not in entry:
            problems.append(f"malformed-receipt: {label} carries filter_kind and no test_filter")
    problems += _member(f"{label} gate", entry["gate"], GATES, "unknown-gate")
    problems += _member(f"{label} outcome", entry.get("outcome"), OUTCOMES, "malformed-receipt")
    problems += _member(f"{label} completion", entry.get("completion"), COMPLETIONS, "malformed-receipt")
    problems += _counts(label, entry.get("counts"))
    if not _IDENTITY.fullmatch(str(entry.get("gate_input_identity"))):
        problems.append(f"malformed-receipt: {label} has no gate-input identity")
    exit_code = entry.get("exit_code")
    if type(exit_code) is not int:
        problems.append(f"malformed-receipt: {label} exit_code must be an integer")
    duration = entry.get("duration_s")
    if (
        isinstance(duration, bool)
        or not isinstance(duration, (int, float))
        or duration < 0
    ):
        problems.append(f"malformed-receipt: {label} duration_s must be a non-negative number")
    if not isinstance(entry.get("report"), str):
        problems.append(f"malformed-receipt: {label} report must be a string")
    problems += _str_list(f"{label} backends", entry.get("backends"))
    build = entry.get("build")
    if build is not None or "build" in entry:
        problems += _keys(f"{label} build", build, RECEIPT_BUILD_FIELDS)
        if isinstance(build, dict):
            for field in ("key", "digest"):
                if not _IDENTITY.fullmatch(str(build.get(field))):
                    problems.append(
                        f"malformed-receipt: {label} build {field} is not a digest"
                    )
    failed = entry.get("failed_tests", [])
    problems += _str_list(f"{label} failed_tests", failed)
    if isinstance(failed, list) and len(failed) > FAILURE_DETAIL_LIMIT:
        problems.append(
            f"malformed-receipt: {label} names {len(failed)} failed tests, over the "
            f"{FAILURE_DETAIL_LIMIT} the receipt carries; truncate and set "
            "failure_detail_truncated"
        )
    if (
        entry.get("outcome") == "fail"
        and entry.get("completion") == "complete"
        and not failed
        and not entry.get("failure_detail_truncated")
    ):
        # Only a COMPLETE failure owes detail. An interrupted or partial
        # gate — a compile failure staging no report, say — has an exit
        # code and nothing to attribute it to, and is rejected for reuse on
        # its completion rather than made unpublishable.
        problems.append(
            f"malformed-receipt: {label} failed but names no failing test; a failure "
            "with no detail cannot be acted on"
        )
    return problems


def observation_identity(observation: dict[str, Any]) -> str:
    """The identity an observation's `observation_id` must equal.

    The canonical form of every other field, so the id names content: two hosts
    cannot publish different observations under one id without the mismatch
    being detectable, and one observation published twice is the same entry.
    """
    return identity(
        canonical({name: value for name, value in observation.items() if name != "observation_id"})
    )


def validate_observation(observation: Any, environment: str) -> list[str]:
    """Every reason `observation` is not a valid member of a collection.

    Structural only: whether the reports exist and whether the inputs match a
    head is the verifier's.
    """
    problems = _keys("observation", observation, OBSERVATION_FIELDS)
    if problems:
        return problems
    label = f"observation {str(observation['observation_id'])[:12]}"
    if not isinstance(observation["observation_id"], str) or not _IDENTITY.fullmatch(
        observation["observation_id"]
    ):
        return [f"malformed-receipt: {label} has no hex observation_id"]
    if observation["observation_id"] != observation_identity(observation):
        problems.append(
            f"observation-id-mismatch: {label} is not the identity of its own content"
        )
    if "retry_of" in observation and (
        not isinstance(observation["retry_of"], str)
        or not _IDENTITY.fullmatch(observation["retry_of"])
    ):
        problems.append(f"observation-link-invalid: {label} retry_of must be an observation id")
    elif observation.get("retry_of") == observation["observation_id"]:
        problems.append(f"observation-link-invalid: {label} retries itself")
    problems += _sha(f"{label} base", observation["base"])
    if not _IDENTITY.fullmatch(str(observation["scope_identity"])):
        problems.append(f"malformed-receipt: {label} scope_identity is not a hex identity")
    problems += _member(
        f"{label} completion", observation["completion"], COMPLETIONS, "malformed-receipt"
    )
    if "features" in observation:
        if not isinstance(observation["features"], str):
            problems.append(f"malformed-receipt: {label} features must be a string")

    producer = observation["producer"]
    problems += _keys(f"{label} producer", producer, OBSERVATION_PRODUCER_FIELDS)
    kind = None
    host: Any = None
    if isinstance(producer, dict):
        kind = producer.get("kind")
        host = producer.get("host")
        problems += _member(
            f"{label} producer kind", kind, OBSERVATION_PRODUCER_KINDS, "malformed-receipt"
        )
        problems += _keys(f"{label} producer host", host, OBSERVATION_HOST_FIELDS)
        if isinstance(host, dict):
            for field in ("os", "kernel"):
                if not isinstance(host.get(field), str) or not host[field]:
                    problems.append(f"malformed-receipt: {label} host {field} must be a string")
            for field in ("label", "report_dir"):
                if field in host and not isinstance(host[field], str):
                    problems.append(f"malformed-receipt: {label} host {field} must be a string")
        required = {
            "hosted": ("workflow", "run_id", "attempt"),
            "seed": ("seed_id",),
        }.get(kind, ())
        problems += [
            f"malformed-receipt: {label} producer {kind} needs '{name}'"
            for name in required
            if name not in producer
        ]
        problems += [
            f"malformed-receipt: {label} producer {name} must be a string"
            for name in ("workflow", "run_id", "seed_id")
            if name in producer and not isinstance(producer[name], str)
        ]
        if "attempt" in producer and (
            type(producer["attempt"]) is not int or producer["attempt"] < 1
        ):
            problems.append(f"malformed-receipt: {label} producer attempt must be a positive integer")

    if kind == "hook":
        if "proof" in observation:
            problems.append(
                f"malformed-receipt: {label} is a hook observation, which proves "
                "through its report counts and carries no proof"
            )
    elif "proof" not in observation:
        if not (isinstance(observation.get("cell"), dict) and observation["cell"].get("outcome") == "fail"):
            problems.append(
                f"observation-proof-missing: {label} is a {kind!r} observation and "
                "names no proof"
            )
    else:
        proof = observation["proof"]
        problems += _keys(
            f"{label} proof",
            proof,
            CASE_ONLY_PROOF_FIELDS if _is_case_only_proof(proof) else OBSERVATION_PROOF_FIELDS,
        )
        if isinstance(proof, dict):
            problems += [
                f"malformed-receipt: {label} proof {name} must be a non-empty string"
                for name in OBSERVATION_PROOF_FIELDS
                if name in proof and (not isinstance(proof[name], str) or not proof[name])
            ]
            if (
                isinstance(observation.get("cell"), dict)
                and observation["cell"].get("outcome") == "pass"
                and "completion_record_digest" not in proof
            ):
                problems.append(
                    f"observation-proof-missing: {label} passed and its proof cites "
                    "no completion record"
                )

    cell = observation["cell"]
    problems += receipt_cell_problems(cell, environment)

    reports = observation["reports"]
    if not isinstance(reports, list):
        problems.append(f"malformed-receipt: {label} reports must be a list")
    else:
        for report in reports:
            problems += _keys(f"{label} report", report, OBSERVATION_REPORT_FIELDS)
            if not isinstance(report, dict):
                continue
            if not isinstance(report.get("path"), str) or not report["path"]:
                problems.append(f"malformed-receipt: {label} report path must be a string")
            if not isinstance(report.get("sha256"), str) or not re.fullmatch(
                r"[0-9a-f]{64}", report["sha256"]
            ):
                problems.append(f"malformed-receipt: {label} report sha256 is not a digest")
            if type(report.get("bytes")) is not int or report["bytes"] < 0:
                problems.append(f"malformed-receipt: {label} report bytes must be a count")
            problems += _member(
                f"{label} report store",
                report.get("store"),
                OBSERVATION_REPORT_STORES,
                "malformed-receipt",
            )
            if (
                report.get("store") == "host-dir"
                and isinstance(host, dict)
                and not host.get("report_dir")
            ):
                problems.append(
                    f"malformed-receipt: {label} cites a host-dir report and its "
                    "host names no report_dir"
                )
        if (
            isinstance(cell, dict)
            and cell.get("completion") == "complete"
            and isinstance(cell.get("report"), str)
            and cell["report"] not in [
                report.get("path") for report in reports if isinstance(report, dict)
            ]
        ):
            problems.append(
                f"observation-report-unavailable: {label} is complete and names "
                f"report {cell['report']!r}, which none of its references cite"
            )
    return problems


def validate_collection(document: Any) -> list[str]:
    """Every reason `document` is not a valid version-3 observation collection.

    The version is read first. Beyond each observation's own validity this
    checks the collection as a whole: ids are unique and sorted, and every
    retry link names another observation of the same cell in this collection
    without forming a cycle.
    """
    if not isinstance(document, dict) or "schema_version" not in document:
        return _keys("observation collection", document, COLLECTION_FIELDS)
    if not is_version(document["schema_version"], COLLECTION_SCHEMA_VERSION):
        return [
            f"unknown-schema-version: collection is version {document['schema_version']!r}, "
            f"this tool reads {COLLECTION_SCHEMA_VERSION}"
        ]
    problems = _keys("observation collection", document, COLLECTION_FIELDS)
    if problems:
        return problems
    problems += _member(
        "collection environment", document["environment"], ENVIRONMENTS, "unknown-environment"
    )
    for field in ("head", "tree"):
        problems += _sha(f"collection {field}", document[field])
    observations = document["observations"]
    if not isinstance(observations, list):
        return problems + ["malformed-receipt: collection observations must be a list"]
    ids: dict[str, dict[str, Any]] = {}
    for observation in observations:
        found = validate_observation(observation, str(document["environment"]))
        problems += found
        if found or not isinstance(observation, dict):
            continue
        if observation["observation_id"] in ids:
            problems.append(
                f"conflicting-evidence: observation {observation['observation_id'][:12]} "
                "appears twice"
            )
        ids[observation["observation_id"]] = observation
    if problems:
        return problems
    if [o["observation_id"] for o in observations] != sorted(ids):
        problems.append("malformed-receipt: collection observations are not sorted by id")
    for observation_id, observation in ids.items():
        target = observation.get("retry_of")
        if target is None:
            continue
        label = f"observation {observation_id[:12]}"
        previous = ids.get(target)
        if previous is None:
            problems.append(f"observation-link-invalid: {label} retries {target[:12]}, which is absent")
            continue
        if _cell_key(previous["cell"]) != _cell_key(observation["cell"]):
            problems.append(
                f"observation-link-invalid: {label} retries an observation of another cell"
            )
        visited = {observation_id}
        cursor: str | None = target
        while cursor is not None:
            if cursor in visited:
                problems.append(f"observation-link-invalid: {label} is on a retry cycle")
                break
            visited.add(cursor)
            cursor = ids[cursor].get("retry_of") if cursor in ids else None
    return problems


def validate_command_collection(document: Any) -> list[str]:
    """Every reason `document` is not a valid version-4 note collection.

    The version-3 collection inside it is judged by `validate_collection`. Of
    `commands` only the shape is judged: `evidence-client` decides whether a
    record's observation, proof, and members are sound.
    """
    if not isinstance(document, dict) or "schema_version" not in document:
        return _keys("observation collection", document, COMMAND_COLLECTION_FIELDS)
    if not is_version(document["schema_version"], COMMAND_COLLECTION_SCHEMA_VERSION):
        return [
            f"unknown-schema-version: collection is version {document['schema_version']!r}, "
            f"this tool reads {COMMAND_COLLECTION_SCHEMA_VERSION}"
        ]
    problems = _keys("observation collection", document, COMMAND_COLLECTION_FIELDS)
    if problems:
        return problems
    problems += validate_collection(without_commands(document))
    commands = document["commands"]
    if not isinstance(commands, list):
        return problems + ["malformed-receipt: collection commands must be a list"]
    previous: str | None = None
    for index, record in enumerate(commands):
        where = f"collection commands[{index}]"
        found, observation_id = _command_record(where, record)
        problems += found
        if observation_id is None:
            continue
        if previous is not None and observation_id == previous:
            problems.append(f"malformed-receipt: {where} repeats observation {observation_id[:12]}")
        elif previous is not None and observation_id < previous:
            problems.append(f"malformed-receipt: {where} is not in observation_id order")
        previous = observation_id
    return problems


def without_commands(document: dict[str, Any]) -> dict[str, Any]:
    """The version-3 collection inside a valid version-4 one."""
    projection = {name: value for name, value in document.items() if name != "commands"}
    return {**projection, "schema_version": COLLECTION_SCHEMA_VERSION}


def _command_record(where: str, record: Any) -> tuple[list[str], str | None]:
    """The shape problems of one command record, and its observation ID when it has one."""
    problems = _keys(where, record, COMMAND_RECORD_FIELDS)
    if problems:
        return problems, None
    observation_id = None
    if not isinstance(record["observation"], dict):
        problems.append(f"malformed-receipt: {where} observation must be an object")
    else:
        found = record["observation"].get("observation_id")
        if isinstance(found, str) and re.fullmatch(r"[0-9a-f]{64}", found):
            observation_id = found
        else:
            problems.append(f"malformed-receipt: {where} observation observation_id is not a digest: {found!r}")
    if not isinstance(record["proof"], dict):
        problems.append(f"malformed-receipt: {where} proof must be an object")
    members = record["members"]
    if not isinstance(members, dict) or not members:
        return problems + [f"malformed-receipt: {where} members must be a non-empty object"], observation_id
    for name in sorted(members):
        if not name or not _is_text(name):
            problems.append(f"malformed-receipt: {where} members has a name that is not non-empty UTF-8 text: {name!r}")
        if not _is_text(members[name]):
            problems.append(f"malformed-receipt: {where} members {name!r} must be UTF-8 text")
    return problems, observation_id


def _is_text(value: Any) -> bool:
    """Whether `value` is a string UTF-8 can spell: no lone surrogate."""
    return isinstance(value, str) and not any("\ud800" <= char <= "\udfff" for char in value)


def _cell_key(cell: dict[str, Any]) -> tuple[str, str, str, str | None]:
    return (cell["package"], cell["gate"], cell.get("test_filter", ""), filter_kind_of(cell))


def validate_scope_receipt(document: Any) -> list[str]:
    """Every reason `document` is not a valid scope receipt, or an empty list.

    Structural validity only: the identity comparison against an event's
    `{base, head, tree}` was the retired verifier's, because only it knew the
    event. The receipt is read now only as history. Each problem begins with a code from [`SCOPE_REJECTIONS`].
    """
    problems = _keys("scope receipt", document, SCOPE_RECEIPT_FIELDS, "scope-malformed")
    if problems:
        return problems
    if document["schema_version"] != SCOPE_RECEIPT_SCHEMA_VERSION:
        return [
            f"scope-schema: scope receipt is version {document['schema_version']!r}, "
            f"this tool reads {SCOPE_RECEIPT_SCHEMA_VERSION}"
        ]
    if not any(is_version(document["plan_schema_version"], known) for known in READABLE_PLAN_SCHEMA_VERSIONS):
        return [
            f"scope-schema: scope receipt carries a version "
            f"{document['plan_schema_version']!r} plan, this tool reads "
            f"{' and '.join(str(known) for known in READABLE_PLAN_SCHEMA_VERSIONS)}"
        ]
    for field in ("base", "head", "tree"):
        problems += [
            problem.replace("malformed-receipt", "scope-malformed", 1)
            for problem in _sha(f"scope receipt {field}", document[field])
        ]
    plan = document["plan"]
    if isinstance(plan, dict) and "schema_version" in plan and plan["schema_version"] != document["plan_schema_version"]:
        return problems + [
            f"scope-malformed: the carried plan is invalid: unknown-schema-version: resolved plan is "
            f"version {plan['schema_version']!r}, the receipt declares generation "
            f"{document['plan_schema_version']}"
        ]
    plan_problems = validate_resolved_plan(plan)
    if plan_problems:
        return problems + [f"scope-malformed: the carried plan is invalid: {plan_problems[0]}"]
    for field in ("base", "head"):
        if plan[field] != document[field]:
            problems.append(
                f"scope-malformed: the carried plan names {field} "
                f"{str(plan[field])[:9]}, the receipt {str(document[field])[:9]}"
            )
    scope = document["scope"]
    if not isinstance(scope, dict):
        return problems + ["scope-malformed: scope receipt scope must be an object"]
    problems += [
        f"scope-malformed: the carried scope projection lacks '{name}'"
        for name in SCOPE_PROJECTION_FIELDS
        if name not in scope
    ]
    dispatched = [entry["package"] for entry in plan["packages"] if entry.get("reporting_only") is not True]
    if not problems and scope["packages"] != dispatched:
        # One projection of one plan: a scope naming other packages than the
        # plan it travels with would fan out work the plan never resolved.
        problems.append(
            "scope-malformed: the carried scope projection names other packages "
            "than the carried plan"
        )
    return problems


def validate_completion_record(document: Any) -> list[str]:
    """Every reason `document` is not a valid completion record, or an empty list.

    Structural only, and deliberately so: whether the record is *true* is the
    producer's question (it wrote the record from the comparison it just ran)
    and whether it is *bound to this run* is the audit's. Each problem begins
    with a code from [`COMPLETION_REJECTIONS`]. The version is read before the
    field set.
    """
    if isinstance(document, dict) and "schema_version" in document and not is_version(
        document["schema_version"], COMPLETION_RECORD_SCHEMA_VERSION
    ):
        return [
            f"completion-manifest-schema: completion record is version "
            f"{document['schema_version']!r}, this tool reads "
            f"{COMPLETION_RECORD_SCHEMA_VERSION}"
        ]
    problems = _keys(
        "completion record", document, COMPLETION_RECORD_FIELDS, "completion-plan-unreadable"
    )
    if problems:
        return problems
    for name in ("run", "package"):
        if not isinstance(document[name], str) or not document[name]:
            problems.append(
                f"completion-plan-unreadable: completion record {name} must be a string"
            )
    if type(document["attempt"]) is not int or document["attempt"] < 1:
        problems.append(
            "completion-plan-unreadable: completion record attempt must be a positive integer"
        )
    problems += _member(
        "completion record environment",
        document["environment"],
        ENVIRONMENTS,
        "completion-cell-unknown",
    )
    problems += _member(
        "completion record gate", document["gate"], GATES, "completion-cell-unknown"
    )
    problems += [
        problem.replace("malformed-receipt", "completion-plan-unreadable", 1)
        for problem in _sha("completion record head", document["head"])
    ]
    if document["complete"] is not True:
        problems.append(
            "completion-plan-unreadable: a completion record exists only when "
            "validation succeeded, so `complete` must be true"
        )
    problems += [
        problem.replace("malformed-receipt", "completion-report-missing", 1)
        for problem in _str_list("completion record reports", document["reports"])
    ]
    return problems


def _counts(label: str, counts: Any) -> list[str]:
    if not isinstance(counts, dict):
        return [f"malformed-receipt: {label} counts must be an object"]
    problems = [
        f"malformed-receipt: {label} counts is missing '{field}'"
        for field in COUNT_FIELDS
        if field not in counts
    ]
    problems += [
        f"malformed-receipt: {label} counts.{field} must be a non-negative integer"
        for field in COUNT_FIELDS
        if isinstance(counts.get(field), int) and counts[field] < 0
    ]
    if not problems:
        parts = sum(counts[field] for field in ("passed", "failed", "skipped", "errored"))
        if parts != counts["total"]:
            problems.append(
                f"malformed-receipt: {label} counts.total is {counts['total']} but its "
                f"parts sum to {parts}"
            )
    return problems


def reusable_cells(receipt: dict[str, Any]) -> tuple[list[dict[str, Any]], list[str]]:
    """Split a valid receipt into the cells that may satisfy plan cells and the
    reasons the rest may not.

    An interrupted whole receipt contributes nothing: the run did not execute
    the tree it claims. An interrupted or failing *cell* inside a complete run
    is rejected alone, leaving its completed passing siblings reusable (spec
    section 3.4).
    """
    problems = validate_receipt(receipt)
    if problems:
        return [], problems
    if receipt["completion"] != "complete":
        return [], [
            f"incomplete-run: the {receipt['environment']} run is "
            f"{receipt['completion']}; no cell of it is reusable"
        ]
    accepted, rejected = [], []
    for cell in receipt["cells"]:
        if cell["completion"] == "complete" and cell["outcome"] == "pass":
            accepted.append(cell)
        elif cell["completion"] == "complete":
            rejected.append(
                f"failed-cell: {cell['package']}/{receipt['environment']}/"
                f"{cell['gate']} failed; failing evidence is diagnostic only"
            )
        else:
            rejected.append(
                f"incomplete-run: {cell['package']}/{receipt['environment']}/"
                f"{cell['gate']} is {cell['completion']}"
            )
    return accepted, rejected


def main() -> None:
    CONTRACT_PATH.parent.mkdir(parents=True, exist_ok=True)
    CONTRACT_PATH.write_text(json.dumps(contract(), indent=2) + "\n", encoding="utf-8")
    print(f"wrote {CONTRACT_PATH.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
