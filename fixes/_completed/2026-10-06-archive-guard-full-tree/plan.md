---
kind: plan
created: 2026-11-19
status: planned
total_phases: 3
phase: 4
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
- .github/ci/schemas/archive_guard_cases.json
- .github/ci/schemas/contract.json
- .github/workflows/_package-ci.yml
- .github/workflows/ci.yml
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/activation.rs
- evidence-client/cli/tests/l1/capture.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/cli/tests/l1/migration.rs
- evidence-client/cli/tests/l1/producers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/cli/tests/l1/release.rs
- evidence-client/lib/src/activation.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/qualification/advisory.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/lib/src/qualification/execution.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/src/qualification/plan/reporting.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/recording/observe.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/tests/l1/activation.rs
- evidence-client/lib/tests/l1/advisory.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/capture.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/evaluate.rs
- evidence-client/lib/tests/l1/execution.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/input_identity.rs
- evidence-client/lib/tests/l1/lifecycle.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/plan_generations.rs
- evidence-client/lib/tests/l1/promotion.rs
- evidence-client/lib/tests/l1/qualification.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/transport.rs
- evidence-client/tests/fixtures/hosted/emit/fail/envelope.json
- evidence-client/tests/fixtures/hosted/emit/fail/plan.json
- evidence-client/tests/fixtures/hosted/emit/pass/envelope.json
- evidence-client/tests/fixtures/hosted/emit/pass/plan.json
- evidence-client/tests/fixtures/release-plan/plan.json
- just/ci-local.just
- scripts/ci-plan-render.rs
- scripts/ci-plan-tests.rs
- scripts/ci-push/documents.rs
- scripts/ci-push/integration/parity.rs
- scripts/ci-push/tests/activation.rs
- scripts/ci-push/tests/documents.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-rollup-advisory-tests.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/evidence_client.py
- scripts/ci/fixtures/ci-evidence-advisory/advisory-v11-reporting.json
- scripts/ci/fixtures/ci-evidence-advisory/advisory-v9-reporting.json
- scripts/ci/fixtures/pre-push/affected_scope_stub.py
- scripts/ci/fixtures/pre-push/plans/plan-macos-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-macos-two-packages.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-absent.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-reused.json
- scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json
- scripts/ci/plan_fixtures.py
- scripts/ci/release_path.py
- scripts/ci/schema.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_completion.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_evidence_reuse.py
- scripts/ci/test_hosted_observations.py
- scripts/ci/test_local_evidence.py
- scripts/ci/test_publish_gaps.py
- scripts/ci/test_release_path.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_schema.py
- scripts/ci/test_seed.py
- scripts/cross-check.sh
- tools/test-toolkit/Cargo.toml
- tools/test-toolkit/justfile
- tools/test-toolkit/src/archive_guard.rs
- tools/test-toolkit/tests/archive_path_guard.rs
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_1:
- .github/ci/schemas/README.md
- docs/cicd/schema-versions.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
- test-toolkit
- repo-deps
- evidence-client
- evidence-client-cli
source_files_during_phase_2:
- features/2026-11-13-r2-evidence/notes-cleanup.patch
docs_updated_during_phase_2:
- .github/ci/README.md
- docs/cicd/evidence.md
- docs/dependencies.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/cutover.md
- evidence-client/docs/hosted.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/overview.md
- evidence-client/docs/qualification.md
- evidence-client/docs/recording.md
- evidence-client/docs/scope.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
- .claude/skills/os/build-hosts.md
- .claude/skills/os/ci-evidence.md
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_3: []
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
source_code:
- .github/ci/schemas/archive_guard_cases.json
- .github/ci/schemas/contract.json
- .github/workflows/_package-ci.yml
- .github/workflows/ci.yml
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/activation.rs
- evidence-client/cli/tests/l1/capture.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/cli/tests/l1/migration.rs
- evidence-client/cli/tests/l1/producers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/cli/tests/l1/release.rs
- evidence-client/lib/src/activation.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/qualification/advisory.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/lib/src/qualification/execution.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/src/qualification/plan/reporting.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/recording/observe.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/tests/l1/activation.rs
- evidence-client/lib/tests/l1/advisory.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/capture.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/evaluate.rs
- evidence-client/lib/tests/l1/execution.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/input_identity.rs
- evidence-client/lib/tests/l1/lifecycle.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/plan_generations.rs
- evidence-client/lib/tests/l1/promotion.rs
- evidence-client/lib/tests/l1/qualification.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/transport.rs
- evidence-client/tests/fixtures/hosted/emit/fail/envelope.json
- evidence-client/tests/fixtures/hosted/emit/fail/plan.json
- evidence-client/tests/fixtures/hosted/emit/pass/envelope.json
- evidence-client/tests/fixtures/hosted/emit/pass/plan.json
- evidence-client/tests/fixtures/release-plan/plan.json
- just/ci-local.just
- scripts/ci-plan-render.rs
- scripts/ci-plan-tests.rs
- scripts/ci-push/documents.rs
- scripts/ci-push/integration/parity.rs
- scripts/ci-push/tests/activation.rs
- scripts/ci-push/tests/documents.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-rollup-advisory-tests.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/evidence_client.py
- scripts/ci/fixtures/ci-evidence-advisory/advisory-v11-reporting.json
- scripts/ci/fixtures/ci-evidence-advisory/advisory-v9-reporting.json
- scripts/ci/fixtures/pre-push/affected_scope_stub.py
- scripts/ci/fixtures/pre-push/plans/plan-macos-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-macos-two-packages.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-absent.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-reused.json
- scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json
- scripts/ci/plan_fixtures.py
- scripts/ci/release_path.py
- scripts/ci/schema.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_completion.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_evidence_reuse.py
- scripts/ci/test_hosted_observations.py
- scripts/ci/test_local_evidence.py
- scripts/ci/test_publish_gaps.py
- scripts/ci/test_release_path.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_schema.py
- scripts/ci/test_seed.py
- scripts/cross-check.sh
- tools/test-toolkit/Cargo.toml
- tools/test-toolkit/justfile
- tools/test-toolkit/src/archive_guard.rs
- tools/test-toolkit/tests/archive_path_guard.rs
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- features/2026-11-13-r2-evidence/notes-cleanup.patch
documentation:
- .github/ci/schemas/README.md
- docs/cicd/schema-versions.md
- .github/ci/README.md
- docs/cicd/evidence.md
- docs/dependencies.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/cutover.md
- evidence-client/docs/hosted.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/overview.md
- evidence-client/docs/qualification.md
- evidence-client/docs/recording.md
- evidence-client/docs/scope.md
- .claude/skills/os/build-hosts.md
- .claude/skills/os/ci-evidence.md
- .claude/skills/rust-devops/ci-cd.md
implemented: true
completed_phase: 3
---

# Make the archive-path guard scan the full tree

## Summary and Definition of Done

Every archive-path guard invocation checks eligible Rust files on disk in the runtime checkout. The planner
still schedules the companion on the same Ubuntu lint cells. Resolved plan v9 removes the scan-scope member,
and the workflow still requires the resolved plan to dispatch and account for the companion.

- The violation scan catches offenders across the checkout and refuses a zero-file pass in the real-checkout
  driver. The separate raw-form pass still checks that every exemption names a live site.
- Fixture plans prove ordinary and guard-only attachment, eligible deletions, paths outside workspace
  members, excluded inputs, and events without a scheduled Ubuntu lint environment. Guard lint remains
  non-reusable. Failing or unreported required companions block the cell.
- Current plan writers, strict readers, generated contract, and live fixtures agree on v9. A receipt carrying
  v8 misses as `scope-schema`. Existing cell evidence remains subject to its usual qualification rules.
- Both local plan displays report the same guard intent from the same cells. The required suites, native
  Windows cross-check, and full-tree scan output are captured for the final implementation review.

## Phase 1 — Replace the scope handoff

### Necessary Rules

1. **Use v8 as the implementation baseline.** Retain v8's required `reporting_environments`,
   `reporting_requirements`, and `fresh_output_guards` arrays and their semantics. The current checkout
   has v7 in `scripts/ci/schema.py::RESOLVED_PLAN_SCHEMA_VERSION`; Rule 5 of
   `2026-11-06-any-host-evidence` establishes v8 and its historical-read policy, and this fix's pipeline
   placement assigns v9. Start on that prerequisite's delivered tree in the session worktree. The
   Schematic fresh-output guard, reporting view, and later changes to event scheduling and selection
   belong to their respective features.
2. **Keep the scanner's existing full-tree path.** Implement `scan(root: &Path) -> Result<ScanReport, GuardError>`
   with `collect_rust_files`, `relative`, `read_source`, and `violations_in` in
   `tools/test-toolkit/src/archive_guard.rs`. Preserve traversal and sorting, including the walker’s
   directory symlink handling and filesystem errors. The escaping *file* symlink test exercises only the
   deleted changed-list containment check. Remove that test with its branch and retain the separate
   full-tree directory escape and cycle tests. Keep `repo_root`, `is_eligible`, the matcher, and
   `ALLOWED`. Count each successfully read file before applying the existing tokenization prefilter.
   `ScanReport` retains `files_checked` and `violations`; format the summary as
   `archive-path guard: mode=full-tree files-checked=N violations=N`.
3. **Enforce positive coverage in the driver.** Inline the call to `scan(&root)` in
   `no_archive_executed_target_bakes_in_a_producer_path`, print the summary, then assert
   `report.files_checked > 0` with the diagnostic `archive-path guard checked zero eligible Rust files`
   before filtering allowed violations. Keep exactly two driver tests. Verify the negative case by
   launching the existing violation test against a temporary runtime checkout in Phase 3. The
   `biscuit_test_harness::manifest_dir!` macro honors runtime `CARGO_MANIFEST_DIR`, and
   `archive_guard::repo_root` looks for `just/devops.just`. An empty temporary tree remains a successful
   zero-file result from the library. The driver's exemption test still uses `raw_live_form_files`
   with `allowlist_problems` because valid runtime-first fallbacks still count as live raw forms.
4. **Return only the trigger reason from selection.** Replace `affected_scope.py::archive_guard_scope`
   with `archive_guard_selection_reason(files: Sequence[str], full_scope: bool, deleted: Sequence[str],
   scheduled: set[str]) -> str | None`. Return `None` without `LINT_ENVIRONMENT` in `scheduled`.
   For full scope return `full-scope request`. Otherwise use the first matching path from
   `normalized_paths([*files, *deleted])` and return `changed path <path>`, or `None` on no match.
   `archive_guard_triggered` already admits both eligible source and exact owned inputs. Sorting the
   union gives one deterministic witness and includes deletions and owned inputs with no eligible
   surviving source. Drop the event and diff-availability arguments. The old branches using them all
   came after positive selection. Keep `change_inventory.deleted` and `--deleted` at every boundary.
5. **Preserve both cell routes.** In `calculate_scope`, call the helper with the names in
   `cell_environments`. Keep the current impacted-owner and owner-policy checks and the
   `suite_ids`/reverse-dependency adjustment. Feed its reason into the existing
   `archive_guard_only_selection` reason template. Remove the transient `guard` entry from
   `select_group` and `merge_selections` and its extraction in `calculate_scope`.
   `merge_selections` already carries the cells independently and still takes the inventory from
   the first incremental group, falling back to the first group. Keep the registry, Just tuple, and
   `tools/test-toolkit/Cargo.toml` manifest binding. The ordinary path in `package_cells` derives
   companions from manifest policy and stands on its own. Use `.github/workflows/release-plz.yml` as the
   negative-trigger fixture. `SUITE_OWNER_PREFIXES` selects ordinary `test-toolkit` work for that
   workflow, and `ArchiveGuardConfigurationInputTests` already proves the exact path triggers no
   guard-specific selection. Use `docs/topics/ci-cd.md` for the documentation case with no lint
   attachment, preserving its existing narrowed-L1 assertion. Keep the exact owned-input list,
   exclusions, and lint non-reusability.
6. **Derive display intent from dispatch cells.** In `scripts/ci-plan-render.rs::Cell`, deserialize
   `companions` as a defaulted `Vec<Companion>` with a required string `name`. Remove `ArchiveGuard`
   from `Plan`. In `render` and `just/ci-local.just`'s `jq` fallback, match
   `gate == "lint"`, `environment == "ubuntu-latest"`, and a companion named `archive-path-guard`.
   An executing match displays “Archive-path guard — full-tree scan of the eligible corpus planned.”
   Otherwise a prohibited match displays “Archive-path guard — full-tree scan prohibited.”
   With neither match display “Archive-path guard — no guard execution planned.” Keep the existing
   cell rendering for the reason and state. `package_cells` attaches companions before applying a
   prohibition, so a prohibited guard remains visible. Use `Prose::render` in Rust. Omitted arrays in
   earlier advisory documents mean empty; legacy top-level scope data is ignored. Both displays
   describe a plan and never a scan result.
7. **Use the execution plan for execution only.** The lint job in `_package-ci.yml` keeps its required
   `ci-resolved-plan` download and the `cell_contract.py --plan` step. Its companion runner reads
   `steps.cell.outputs.companion_suites`, and Clippy reads `companions_only`. Remove the
   `BISCUIT_ARCHIVE_GUARD_PLAN` export and its explanatory block from that step and from
   `just/ci-local.just`. Keep the local lint-request and companion checks and require an executing
   Ubuntu lint cell for `guard_planned` so a prohibited cell cannot launch the guard. Retain the
   non-Ubuntu `OUTSTANDING` advisory. Local passes on all hosts remain advisory for the guard;
   the non-reusable cell cannot become a pass through a receipt.
8. **Move strict plan readers and current fixtures together.** Bump `schema.py`, the
   `ci-rollup.rs::PLAN_SCHEMA_VERSION` mirror, `evidence-client/lib/src/contracts.rs::EXISTING`'s
   `resolved-plan` entry, and `evidence-client/lib/src/scope.rs::RESOLVED_PLAN_SCHEMA_VERSION`.
   Remove the field from `scope.rs::RESOLVED_PLAN_FIELDS`; `record_scope` and `verify_scope` use
   that table independently of the generation registry. Advance the prerequisite's current dispatch
   admission in `qualification/plan.rs::Plan` and the current plan projections. Keep historical
   admission only at the historical/compatibility boundaries installed by the prerequisite, with v8
   retaining its reporting and Schematic guard selections. Those readers need no interpretation of the
   removed archive-path scan scope. Required-version readers refuse v8 before field validation.
   Keep the advisory `ci-plan` renderer generation-tolerant. Keep receipt generations and
   input-equivalence semantics. The old inner `plan_schema_version` yields `scope-schema` and one
   fresh resolution rather than an in-place rewrite.
9. **Regenerate live fixtures and preserve frozen evidence.** `test_affected_scope.py::release_plan_fixture`
   compares the live planner's output byte for byte against `evidence-client/tests/fixtures/release-plan/plan.json`.
   Regenerate it through its `capture.py`. Refresh the derivative `hosted/emit/{pass,fail}` plans and
   envelopes together through `hosted/capture_emit.py`; the emitter fixture takes the release plan as
   input and binds its observations to that plan. Preserve the content-addressed
   `evidence-client/tests/fixtures/qualification/{blobs,values}` and their manifests as historical
   replay inputs, along with explicit old-version refusal and historical-read controls. The corpus
   records bytes and outcomes from the original invocation. Never hand-edit its digests.
10. **Preserve notes-mode staging.** Keep `local_evidence.py`, `hosted_observations.py`, and their
    surviving tests on the bootstrap path. The current tree contains no cleanup patch.
    `2026-11-13-r2-evidence` Phase 6 specifies its staged `notes-cleanup.patch`; refresh that
    prerequisite artifact against the v9 files during integration, keeping its retirement edits and
    incorporating this fix in the resulting tree. Rehearse application without applying the retirement
    to the implementation worktree or activating the store. The worker retirement patch targets the
    separate Worker service and has no archive-guard contract to migrate.
11. **Use normal validation for runtime evidence.** Schedule no spike or timing threshold.
    The spec's 3.9 s measures the raw-form pass, and its historical Windows timeouts measured a
    different arrangement preceding the shipped key helper. Take both full-tree test durations from
    the normal nextest run and take the hosted Ubuntu companion's status and timing from the ordinary
    implementation CI run. The latter describes hosted execution; the rig proves the Windows cross-check.

### Input Robustness Matrix

For the generation and companion inputs covered here, invalid shapes yield a located error before
the reader can produce a dispatch, report, or passing evidence. Use complete real-tool plan fixtures
as controls. Mutate one input per case and keep validation at the public reader boundary.

- **Plan generation.** In `schema.validate_resolved_plan`, keep the version-first predicate and use
  `schema.is_version` for exact integer equality. Apply that predicate to the carried
  `plan_schema_version` in `validate_scope_receipt` too. Test missing, null, string, boolean, float, and
  obsolete v8. Missing plan generation uses the existing required-field diagnostic. Present invalid
  generations use `unknown-schema-version`, and a scope receipt with a present invalid carried
  generation misses as `scope-schema`. Use the Rust scope reader's existing exact integer predicate.
  Test v8 with old fields and a missing v9-required field so generation refusal demonstrably wins.
- **Strict loaders.** Keep existing duplicate-key and invalid/trailing-JSON rejection in the Python
  `schema.loads_strict` and Rust evidence `load_strict` entry points. Reuse loader cases in the
  schema and reader suites. The rollup reader and the advisory Rust renderer use serde JSON.
  Test duplicate keys for the named fields they deserialize and trailing garbage through the shared
  serde loader path. JSON comments and trailing commas are invalid; unknown advisory members,
  including the retired scope member in historical input, are ignored by the renderer.
- **Advisory companion shape.** Through `ci_plan_render::render_document`, missing `companions`
  and `[]` both mean no attachment. Explicit null, a wrong container type, a mixed valid/invalid
  element list, and an entirely invalid element list fail. A companion name is required; null and
  wrong types fail, and `""` matches no registered guard. Exercise a missing name and an empty name,
  duplicate `companions` or `name`, and a valid guard record with other companion fields.
  The `jq` fallback projects planner-admitted data. Default only an omitted array in its projection
  and check parity on valid, absent, and prohibited cases. Keep any CLI wiring coverage to a valid
  control and an invalid case per exercised loader.
- **Existing inventory and evidence shapes.** Keep the current `deleted` and receipt matrices.
  Removing the scope member removes its field matrix. Audit touched readers for defaults on
  load-bearing fields, absent/null conflation, dropped list elements, and discarded parse errors.

### Wave 1 — Disjoint implementation slices

Each slice can run in a separate non-interactive session. Keep file ownership within the named slice and
run the combined suites after the slices join.

- [x] **Simplify scanner**
  - Own `tools/test-toolkit/src/archive_guard.rs`, its matcher fixtures, `tests/archive_path_guard.rs`,
    `Cargo.toml`, and the package Just recipe. Implement Rules 2–3. Remove `GuardPlan`, `ScanMode`,
    `PLAN_ENV`, `PLAN_KEY`, `PLAN_SCHEMA_VERSION`, `PLAN_SCOPE_FIELDS`, `backticked`,
    `unscannable_spelling`, and the changed-list/plan-only `GuardError` variants, display arms, and
    error sources. Review comments in `src/lib.rs`, which exposes the module without re-exporting
    removed types.
  - Replace mode comparisons and retired reader/path-list fixtures with one scan of a tree containing
    violations in two distinct eligible files, a clean prefilter-negative file that counts as checked,
    and an excluded file that does not count. Assert ordered violations, a positive exact count, and
    the mode-free summary. Add the empty library fixture and retain the filesystem-error, traversal,
    eligibility, matcher, and raw exemption tests. Keep `--no-capture` and update its comment. Keep
    `serde_json` in `[dependencies]`; `fake_editor.rs` uses it for report I/O.
- [x] **Preserve planner selection**
  - Own `scripts/ci/affected_scope.py` and `test_affected_scope.py`. Implement Rules 4–5 and remove the
    top-level scope from `calculate_scope`'s result. Remove only the retired corpus's
    `SUITE_OWNER_PATHS` entry; keep shared `contract.json` ownership. Update the comments around
    `ARCHIVE_GUARD_SUITE`, `ARCHIVE_GUARD_OWN_INPUTS`, `archive_guard_eligible`,
    `calculate_scope`'s deletion input, and `archive_guard_only_selection`.
  - Convert `ArchiveGuardScopeTests` to `ArchiveGuardSelectionTests` and exercise the reason helper
    directly. Use the owner-present `ArchiveGuardOnlyCellTests` and `ArchiveGuardConfigurationInputTests`
    for lint-cell assertions. Keep independent inventory assertions in the planner tests.
    Pin an in-member change, an out-of-member change, each owned input, exclusions and build scripts,
    a deletion-only trigger, a rename destination and inventory, full scope, nightly without Ubuntu,
    and a push whose Linux work has already been proved. Assert one guard-only lint cell with
    `companions_only: true`, one companion, and zero owner Clippy, dependent compile, build or extra
    test work. For ordinary owner lint assert one attachment, absent `companions_only`, and both
    true and false trigger cases. Keep the no-reuse, registry, and normalization checks.
- [x] **Migrate plan generation**
  - Own `scripts/ci/schema.py`, `test_schema.py`, `test_resolved_plan.py`, `plan_fixtures.py`,
    the schema JSON files, pre-push fixture directory and parity test, `ci-rollup{,-tests}.rs`,
    and evidence-client contract/reader code and tests. Implement Rules 8–9 and the matrix. Remove
    `_archive_guard`, `ARCHIVE_GUARD_FIELDS`, `ARCHIVE_GUARD_MODES`, their exported metadata,
    `archive_guard_cases.json`, and the retired field from current fixture builders, including the Rust
    CLI and library `l1/readers.rs` and all five pre-push `plan-*.json` files and
    `affected_scope_stub.py`. Use the owning version constant where the fixture already imports the
    owner; use literal v9 in frozen current hook JSON.
  - In `ci-rollup.rs`, share a version-first resolved-plan loader between `rollup` and `summarize`,
    using the same version-probe pattern as `parse_rollup`. Keep version enforcement for
    `plan_expected_cells` and preserve companion completion tests. Add an explicit v8 refusal with
    a conflicting field shape through the loader. Keep `plan_fields_match_the_frozen_contract`
    and `evidence-client/lib/tests/l1/generations.rs` agreement and remove only the retired Rust
    scanner mirror check. Convert the current scope receipt control to v9 and the version-skew
    case to v8. Remove `test_the_real_workspace_plan_carries_a_valid_guard_scope` and
    `test_the_guard_scope_survives_a_persist_read_persist_cycle` from `test_resolved_plan.py`;
    keep registry and recipe coverage.
- [x] **Update execution consumers**
  - Own `_package-ci.yml`, `just/ci-local.just`, `scripts/ci-plan-render.rs`,
    `ci-plan-tests.rs`, `test_ci_local.py`, and `tools/test-toolkit/tests/ci_workflow_contracts.rs`.
    Implement Rules 6–7. Keep the existing local companion runner and report path. Change the local
    companion stub to record arguments and invocation count without reading a scope file. Assert lint
    selection, one canonical invocation, no invocation without lint or without an executing guard
    attachment, skipped Clippy for guard-only lint, and the non-Ubuntu advisory. The workflow
    deletion/rename fixture continues to assert the inventory and arguments.
  - Delete the three macro-generated `the_shipped_planner_emits_a_*_plan_the_guards_reader_accepts`
    tests, `the_shipped_planner_omits_deletions_and_the_reader_refuses_an_unexpected_absence`,
    `shipped_plan`, `shipped_plan_cases!`, its case registry and completeness test,
    `the_guard_scope_field_set_matches_the_frozen_contract`,
    `the_guards_reader_agrees_with_the_shared_scope_corpus`, and the scanner-specific
    `the_plan_schema_version_matches_the_frozen_contract`. Retain `python_interpreter` and the
    eligibility and owned-input contracts.
  - Change `a_guard_only_selection_runs_the_guard_and_nothing_else` to check the required download,
    `cell_contract.py --plan`, and consuming the resolved companion output. Keep the Clippy/status
    assertions. Refocus `no_guard_consumer_derives_its_own_source_scope` on the absence of consumer
    diffs. Preserve `every_selection_boundary_declares_its_deletions_to_the_planner`,
    `the_guards_lint_recipe_and_its_just_tuple_name_the_same_recipe`,
    `a_failing_archive_path_guard_blocks_the_merge_through_the_existing_fold`, and the required
    completion/status contracts.

**Checkpoint.** The scanner, scheduler, versioned contract, execution, and presentation changes
are integrated. Guard selection is observable from cell records and both displays.

## Phase 2 — Reconcile evidence fixtures and documentation

### Wave 2 — Independent integration slices

- [x] **Refresh evidence fixtures**
  - Remove retired scope data from current plan builders in `scripts/ci/test_{evidence_reuse,cross_check,local_evidence,hosted_observations}.py`
    and the generations exercised by their prerequisite-installed Rust counterparts. Keep both the
    active and staged notes-mode scenarios covered under Rule 10. The retained Python runtime readers
    consume the schema owner; keep their interfaces and replace their current-generation fixture data.
    Leave validation-receipt bytes and their compatibility cases in place.
  - Run `python3 scripts/ci/schema.py` from the root, verify its generated `contract.json` diff, then run
    `python3 -I evidence-client/tests/fixtures/release-plan/capture.py` and
    `python3 -I evidence-client/tests/fixtures/hosted/capture_emit.py` in that order. Verify superseded
    scope fields are gone from the regenerated current plans and preserve unrelated fixture generations.
    Review the prerequisite's staged cleanup against these changes after the documentation slice joins.
- [x] **Update current documentation**
  - Update `.github/ci/README.md`, `.github/ci/schemas/README.md`, `docs/topics/ci-cd.md`,
    `docs/dependencies.md`, `evidence-client/docs/scope.md`, and
    `.claude/skills/rust-devops/ci-cd.md`. Explain the two companion routes, the full eligible tree
    and exclusions, the workflow's required execution plan, non-reusable lint, and the advisory
    local run. Describe environment selection in terms of scheduled environments. Remove retired
    corpus ownership and stale JSON dependency rationale. The `tools/test-toolkit` README covers
    toolkit gates and does not document the scan API; the scanner module docs carry the API change.
  - Set the resolved-plan current version and mirror list in `docs/cicd/schema-versions.md` and add the
    v9 row naming `2026-10-06-archive-guard-full-tree`. Record the dropped scope and scanner mirror,
    retained deletion inventory, and version-first scope-receipt miss. Preserve historical rows.
    Make the schema README the current plan field reference and keep the archived-execution recipe
    in the CI guide.

- [x] **Rehearse staged retirement**
  - After Wave 2, refresh `notes-cleanup.patch` on the Phase 1–2 file versions per Rule 10. Recreate its
    diff in a disposable fixture copy using the prerequisite's stated retirement edits. Apply-check and
    exercise the staged R2 copy's focused reader, schema, and plan-projection tests with fixture authority.
    Confirm both copies use v9, preserve the scope-note path, and start no production storage operations.

**Checkpoint.** Current fixtures and generated/versioned contracts agree. The bootstrap tree and the
staged retirement result use the same plan contract.

## Phase 3 — Verify behavior and portability

- [x] **Audit retired references**
  - From the root, search tracked and hidden source, tests, scripts, fixtures, and current docs for
    `BISCUIT_ARCHIVE_GUARD_PLAN`, `GuardPlan`, archive-guard `ScanMode`,
    `archive_guard_cases`, the retired JSON key, version constants, and hard-coded plan generations.
    Review results by path. The module name, historical specs and schema rows, frozen historical
    evidence bytes, and explicit old-generation controls are expected. Confirm the generated contract
    and release fixture match their generators, and use `git diff --check`.
- [x] **Run required suites**
  - In `scripts/ci`, run `python3 -m unittest discover`. In `tools/test-toolkit`, run
    `just archive-path-guard`, `just test`, and `just lint`. From the root, run
    `just test repo-deps evidence-client` with default `local-tools` and `just test-githooks`.
    Use the normal nextest recipes and retain their timeout and retry limits.
  - Capture the guard's file count and both test durations from the canonical nextest run.
    Use `cargo nextest list -p test-toolkit --test archive_path_guard --list-type binaries-only
    --message-format json` to locate the built driver. Run that binary with
    `--exact no_archive_executed_target_bakes_in_a_producer_path --nocapture` and a child-only
    `CARGO_MANIFEST_DIR` set to a temporary directory containing just the marker
    `just/devops.just`. Assert a failing status, `mode=full-tree files-checked=0`, and the
    zero-coverage diagnostic. This exercises the same driver without adding a third test or modifying
    the real checkout.
- [x] **Verify required environments**
  - Use the `os` skill and run `just cross-check test-toolkit --os windows` from the root for the
    required Windows rig check. The prerequisite retains the default archive mode on the native
    Windows host, which tests relocation as required here. Review `just ci-local --plan` before an implementation push.
    For every required cell, reuse qualifying passing evidence on that environment and execute
    the cells without such evidence under normal event scheduling and recorded execution bans.
    Preserve the prerequisite's native versus relocated archive assertions. Request no full-workspace
    run or `ci:all-os` override for this fix.
  - Capture the selected Ubuntu lint companion's `mode=full-tree files-checked=N` with `N > 0`,
    test timings with the prefilter, companion status, and completion result from normal CI.
    The failure and missing-result tests must each prove that the required cell is blocked.
    Distinguish rig, local, and hosted observations, and include any hosted observation outstanding
    at implementation handoff without claiming it passed. Report the validation and relevant
    implementation decisions once after the final phase.