---
kind: plan
created: 2026-11-19
status: planned
total_phases: 3
phase: 4
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
- .github/ci/schemas/contract.json
- ci-planner/lib/src/lib.rs
- ci-planner/lib/src/maintenance.rs
- ci-planner/lib/src/maintenance/sweep.rs
- ci-planner/lib/src/policy.rs
- ci-planner/lib/src/policy/package.rs
- ci-planner/lib/src/policy/suites.rs
- ci-planner/lib/src/selection/anchors.rs
- ci-planner/lib/src/selection/builds.rs
- ci-planner/lib/src/selection/cells.rs
- ci-planner/lib/src/selection/scope.rs
- ci-planner/lib/src/tables.rs
- ci-planner/lib/tests/l1/context.rs
- ci-planner/lib/tests/l1/main.rs
- ci-planner/lib/tests/l1/maintenance.rs
- ci-planner/lib/tests/l1/policy.rs
- evidence-client/lib/src/plan_contract.rs
- evidence-client/lib/src/plan_contract/builds.rs
- evidence-client/lib/src/plan_contract/cells.rs
- evidence-client/lib/src/plan_contract/fields.rs
- evidence-client/lib/src/plan_contract/maintenance.rs
- evidence-client/lib/src/plan_contract/reporting.rs
- evidence-client/lib/src/plan_contract/validate.rs
- evidence-client/lib/tests/l1/plan_contract.rs
- scripts/Cargo.toml
- scripts/ci/schema.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_schema.py
- scripts/sweep-tests.sh
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/kache_recipe_contracts.rs
docs_updated_during_phase_1: []
docs_created_during_phase_1:
- fixes/2026-11-17-too-much-work/baseline-selection.json
- fixes/2026-11-17-too-much-work/change-inventory.json
- fixes/2026-11-17-too-much-work/implementation-log.md
skills_files_updated_during_phase_1: []
packages:
- ci-planner
- ci-planner-cli
- evidence-client
- evidence-client-cli
- repo-deps
- test-toolkit
source_files_during_phase_2:
- .github/ci/schemas/contract.json
- .github/workflows/_package-ci.yml
- .github/workflows/_wsl-ci.yml
- .github/workflows/ci.yml
- ci-planner/cli/src/main.rs
- ci-planner/cli/tests/l1/wiring.rs
- ci-planner/lib/src/projection.rs
- ci-planner/lib/src/projection/outcome.rs
- ci-planner/lib/src/projection/owners.rs
- ci-planner/lib/src/selection/anchors.rs
- ci-planner/lib/src/selection/cells.rs
- ci-planner/lib/src/selection/scope.rs
- ci-planner/lib/tests/l1/adapter.rs
- ci-planner/lib/tests/l1/admission.rs
- ci-planner/lib/tests/l1/coverage_components.rs
- ci-planner/lib/tests/l1/decisions.rs
- ci-planner/lib/tests/l1/main.rs
- ci-planner/lib/tests/l1/maintenance.rs
- ci-planner/lib/tests/l1/projection.rs
- ci-planner/lib/tests/l1/reference.rs
- ci-planner/lib/tests/l1/selection.rs
- evidence-client/cli/tests/l1/activation.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/certify.rs
- evidence-client/lib/src/anchors/coverage.rs
- evidence-client/lib/src/anchors/evaluate.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/anchor_envelope.rs
- evidence-client/lib/src/contracts/original.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/plan_contract.rs
- evidence-client/lib/src/plan_contract/anchors.rs
- evidence-client/lib/src/plan_contract/coverage.rs
- evidence-client/lib/src/plan_contract/fields.rs
- evidence-client/lib/src/plan_contract/maintenance.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/execution.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/maintenance.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/recording/staged.rs
- evidence-client/lib/tests/l1/activation.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/coverage_components.rs
- evidence-client/lib/tests/l1/differential.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/maintenance_evidence.rs
- evidence-client/lib/tests/l1/plan_generations.rs
- evidence-client/lib/tests/l1/plan_transport.rs
- evidence-client/lib/tests/l1/promotion.rs
- just/ci-local.just
- scripts/ci-push/documents.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/tests/activation.rs
- scripts/ci-push/tests/documents.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-rollup-advisory-tests.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/cell_contract.py
- scripts/ci/companion_suites.py
- scripts/ci/completion.py
- scripts/ci/fixtures/pre-push/plans/plan-macos-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-macos-two-packages.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-absent.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-reused.json
- scripts/ci/hosted_observations.py
- scripts/ci/schema.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_companion_suites.py
- scripts/ci/test_completion.py
- scripts/ci/test_consolidation.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_hosted_observations.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_reuse_validation.py
- scripts/ci/test_schema.py
- scripts/ci/workflow_reading.py
- scripts/cross-check.sh
- scripts/sweep-tests.sh
- scripts/sweep.sh
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_2:
- .github/ci/schemas/README.md
- docs/cicd/evidence.md
- docs/cicd/schema-versions.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/cutover.md
- evidence-client/docs/hosted.md
- evidence-client/docs/promotion.md
- evidence-client/docs/qualification.md
- fixes/2026-11-17-too-much-work/implementation-log.md
- fixes/2026-11-17-too-much-work/plan.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
- .claude/skills/os/build-hosts.md
- .claude/skills/os/wsl.md
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_3:
- evidence-client/lib/src/anchors/certify.rs
- fixes/2026-11-17-too-much-work/replay.py
docs_updated_during_phase_3:
- .github/ci/README.md
- .github/ci/schemas/README.md
- ci-planner/docs/overview.md
- ci-planner/docs/plan-reuse.md
- docs/cicd/evidence.md
- docs/cicd/schema-versions.md
- docs/cicd/test-inputs.md
- docs/kache-strategy.md
- docs/topics/ci-cd.md
- evidence-client/docs/anchors.md
- evidence-client/docs/contracts.md
- evidence-client/docs/hosted.md
- evidence-client/docs/overview.md
- evidence-client/docs/recording.md
- fixes/2026-11-17-too-much-work/implementation-log.md
- fixes/2026-11-17-too-much-work/plan.md
docs_created_during_phase_3:
- fixes/2026-11-17-too-much-work/replay-selection.json
skills_files_updated_during_phase_3:
- .claude/skills/rust-devops/ci-cd.md
source_code:
- .github/ci/schemas/contract.json
- .github/workflows/_package-ci.yml
- .github/workflows/_wsl-ci.yml
- .github/workflows/ci.yml
- ci-planner/cli/src/main.rs
- ci-planner/cli/tests/l1/wiring.rs
- ci-planner/lib/src/lib.rs
- ci-planner/lib/src/maintenance.rs
- ci-planner/lib/src/maintenance/sweep.rs
- ci-planner/lib/src/policy.rs
- ci-planner/lib/src/policy/package.rs
- ci-planner/lib/src/policy/suites.rs
- ci-planner/lib/src/projection.rs
- ci-planner/lib/src/projection/outcome.rs
- ci-planner/lib/src/projection/owners.rs
- ci-planner/lib/src/selection/anchors.rs
- ci-planner/lib/src/selection/builds.rs
- ci-planner/lib/src/selection/cells.rs
- ci-planner/lib/src/selection/scope.rs
- ci-planner/lib/src/tables.rs
- ci-planner/lib/tests/l1/adapter.rs
- ci-planner/lib/tests/l1/admission.rs
- ci-planner/lib/tests/l1/context.rs
- ci-planner/lib/tests/l1/coverage_components.rs
- ci-planner/lib/tests/l1/decisions.rs
- ci-planner/lib/tests/l1/main.rs
- ci-planner/lib/tests/l1/maintenance.rs
- ci-planner/lib/tests/l1/policy.rs
- ci-planner/lib/tests/l1/projection.rs
- ci-planner/lib/tests/l1/reference.rs
- ci-planner/lib/tests/l1/selection.rs
- evidence-client/cli/tests/l1/activation.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/certify.rs
- evidence-client/lib/src/anchors/coverage.rs
- evidence-client/lib/src/anchors/evaluate.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/anchor_envelope.rs
- evidence-client/lib/src/contracts/original.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/plan_contract.rs
- evidence-client/lib/src/plan_contract/anchors.rs
- evidence-client/lib/src/plan_contract/builds.rs
- evidence-client/lib/src/plan_contract/cells.rs
- evidence-client/lib/src/plan_contract/coverage.rs
- evidence-client/lib/src/plan_contract/fields.rs
- evidence-client/lib/src/plan_contract/maintenance.rs
- evidence-client/lib/src/plan_contract/reporting.rs
- evidence-client/lib/src/plan_contract/validate.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/execution.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/maintenance.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/recording/staged.rs
- evidence-client/lib/tests/l1/activation.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/coverage_components.rs
- evidence-client/lib/tests/l1/differential.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/maintenance_evidence.rs
- evidence-client/lib/tests/l1/plan_contract.rs
- evidence-client/lib/tests/l1/plan_generations.rs
- evidence-client/lib/tests/l1/plan_transport.rs
- evidence-client/lib/tests/l1/promotion.rs
- fixes/2026-11-17-too-much-work/replay.py
- just/ci-local.just
- scripts/Cargo.toml
- scripts/ci-push/documents.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/tests/activation.rs
- scripts/ci-push/tests/documents.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-rollup-advisory-tests.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/cell_contract.py
- scripts/ci/companion_suites.py
- scripts/ci/completion.py
- scripts/ci/fixtures/pre-push/plans/plan-macos-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-macos-two-packages.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-absent.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-reused.json
- scripts/ci/hosted_observations.py
- scripts/ci/schema.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_companion_suites.py
- scripts/ci/test_completion.py
- scripts/ci/test_consolidation.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_hosted_observations.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_reuse_validation.py
- scripts/ci/test_schema.py
- scripts/ci/workflow_reading.py
- scripts/cross-check.sh
- scripts/sweep-tests.sh
- scripts/sweep.sh
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/kache_recipe_contracts.rs
documentation:
- .claude/skills/os/build-hosts.md
- .claude/skills/os/wsl.md
- .claude/skills/rust-devops/ci-cd.md
- .github/ci/README.md
- .github/ci/schemas/README.md
- ci-planner/docs/overview.md
- ci-planner/docs/plan-reuse.md
- docs/cicd/evidence.md
- docs/cicd/schema-versions.md
- docs/cicd/test-inputs.md
- docs/kache-strategy.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/anchors.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/cutover.md
- evidence-client/docs/hosted.md
- evidence-client/docs/overview.md
- evidence-client/docs/promotion.md
- evidence-client/docs/qualification.md
- evidence-client/docs/recording.md
- fixes/2026-11-17-too-much-work/baseline-selection.json
- fixes/2026-11-17-too-much-work/change-inventory.json
- fixes/2026-11-17-too-much-work/implementation-log.md
- fixes/2026-11-17-too-much-work/plan.md
- fixes/2026-11-17-too-much-work/replay-selection.json
implemented: true
completed_phase: 3
---

# Select CI work by the behavior a change can affect

## Summary and Definition of Done

Register `scripts/sweep.sh` and its Bash fixtures as maintenance inputs in the
Rust CI planner. An ordinary sweep-only change produces one Ubuntu syntax lint
cell and one fixture L1 cell per scheduled Bash environment. It produces zero
owner Clippy, Rust test archives, direct-dependent checks, or unrelated
companions. A mixed diff keeps the union of its ordinary Rust work, document
readers, and maintenance checks, with one cell per package, environment, and
gate. Full-workspace and release-readiness requests include the applicable
checks. A Bash run in WSL2 proves the WSL2 cell.

The same resolved plan controls local and hosted execution. Every required
case has a machine-readable result and a passing cell has a valid completion
record. Missing, extra, skipped, or failing cases cannot earn passing
evidence. The verifier binds script execution to its environment and current
contract, and an anchor covering old Rust work cannot certify newly added
script checks. Unchanged document-only receipt rules and archive-guard
triggers remain covered by regression tests.

Completion includes a replay of the saved PR #154 change inventory before
evidence reuse, a comparison of planned and reported test identities and
build requirements, one timing sample from normal focused validation, and
current documentation. The implementation log carries these results, any
behavior corrections, and the remaining Python runner inventory for the
successor. All phases run without a review gate.

## Phase 1 — Pin selection and register ownership

### Necessary Rules

1. **Use the Rust planner cutover as the implementation baseline.** Take the
   selection and projection symbols from the landed `ci-planner/lib`,
   the CLI from `ci-planner/cli`, and shared wire and proof validation
   from `evidence-client`. Port none of the new selection policy to
   `affected_scope.py`. The prerequisite plan retires that file and
   `test_inputs.py` after parity and moves their production consumers to
   `select`, `project_workflow`, and the bound verifier. Use the Python symbols
   cited here as verified seams for their Rust equivalents. Start from the
   full-tree archive guard and the landed environment table, as the spec's
   Pipeline Placement requires. Keep supplemental runner changes on the
   surviving Python adapters for the Python-retirement successor.

2. **Pin the example to Git, then replay the same inventory.** Use base
   `3f3910c389999715b7abbd03d36f08b0e0d81308`, head
   `2373e587c027a7d47023552054386366f4876ab1`, and merge
   `39ec96b8c629152655ba1113fed2cdff919fdc48`. Both the parent diff and the
   merge's first-parent diff identify exactly four modified paths
   (`.claude/skills/kache/SKILL.md`, `docs/kache-strategy.md`, `justfile`,
   `scripts/sweep.sh`) with empty deletion and rename-source lists. The
   `justfile` diff edits two comment lines above `sweep`. A read-only run
   of `affected_scope.py --resolved-plan --event pull_request` with that
   inventory and these revisions on the planning checkout emitted five
   executing cells and four test archives. The cells were Ubuntu lint
   and Ubuntu/macOS L1 for `repo-deps`, plus one narrowed Ubuntu L1 each
   for `darkmatter` and `test-toolkit`. The Ubuntu repo-deps L1 had 21
   companions. Treat this as a planning-checkout cross-check. The
   implementation's before comparison uses the prerequisite's pinned
   unmodified Rust planner and its policy snapshot, since the set of CI
   companions and the event table can change during the prerequisite.

3. **Claim the suite through existing Cargo metadata.** Add `sweep` to
   `scripts/Cargo.toml` under `package.metadata.ci.tests.companion-suites`;
   `repo-deps` already claims companions there. Put its canonical record in
   `ci-planner/lib/src/maintenance/sweep.rs`, under a `maintenance` module
   that feeds the existing suite registry. Add a maintenance entry kind to
   that registry with exact trigger paths, gate commands, gate-specific
   applicable environment sets, case IDs, and supporting input paths. Other
   registry entries retain their current selection rules. The sweep triggers
   are `scripts/sweep.sh`, `scripts/sweep-tests.sh`, and the sweep registry
   record's source file. Include those files, the owner manifest claim, shared
   companion runner and completion validator, and the workflow/adapters that
   execute the relevant checks in the evidence inputs. The shared registry,
   owner manifest, and CI adapters retain their ordinary source/CI ownership.
   A registry or claim edit itself selects the registered checks through its
   exact trigger or the owner's ordinary selection. This preserves the
   spec's distinction between maintenance files and files implementing CI.

4. **Match exact paths before directory ownership, then union actual
   obligations.** Use normalized, case-sensitive repository-relative
   paths across changed, deleted, and rename-source lists. Reject duplicate
   suite IDs, duplicate path claims across maintenance records, unknown
   owners, unclaimed suites, gate/environment duplicates, unknown
   environments, and a missing or non-file required input. Validate against
   the same snapshot used to plan. A surviving registration whose required
   path was removed or renamed without an updated record fails with that
   path in the diagnostic. A rename that updates the record selects via
   its destination and the registry edit. Suppress only directory-derived
   broad selection for the two Bash files. Keep independent CI ownership
   and discovered shipped embeds, test readers, transclusions, and declared
   cross-package source readers. Current `source_paths_by_package` and
   `suite_owner_paths` are separate paths into selection, and
   `test_input_references` and `select_test_inputs` supply independent
   consumers. The only shipped invocations found for `sweep.sh` are the
   root maintenance recipe and the Linux sweep launcher, outside Rust
   product code. Keep unregistered `scripts/check-comments.sh` and surviving
   `scripts/ci/completion.py` as broad-ownership controls. Keep the full-tree
   archive guard's eligible-source and owned-input triggers on Ubuntu,
   including deletion, with one attachment in an ordinary lint cell or one
   guard-only cell.

5. **Use Ubuntu for syntax and all three Bash systems for behavior.** The
   registry commands are `bash -n scripts/sweep.sh` for Ubuntu `lint` and
   `bash scripts/sweep-tests.sh <case>` for L1 on `ubuntu-latest`,
   `macos-latest`, and `wsl2-ubuntu`. Ubuntu is the existing lint
   environment, and the same Bash 3.2-compatible code is exercised by
   the fixture matrix on macOS. Intersect the registry sets with the
   effective event schedule and release/package selection. Native Windows
   has a separate PowerShell implementation with its own cap. The Linux
   runner selected only as a WSL archive producer remains build-only.
   Attach maintenance suites to the owner's ordinary selected gates as
   well as the registered diff, explicit full, and owner release-readiness
   paths. Build the union before converting it into cells. Maintain the
   normal broad Cargo gates, direct-dependent seams, and CI companions
   for ordinary owner source. The current owner requires a toolchain and
   WSL2 lacks it. For mixed WSL2 selection, carry that governed Cargo
   capability gap as `cargo_gap` on the executable companion-only L1 cell.
   Reuse the gap policy fields and expiry, display the accepted Cargo gap
   alongside the required Bash result, and preserve its existing neutral
   publication with the Cargo-only reason. The cell's execution outcome is
   the required Bash result. Existing whole-cell gaps keep their semantics.

6. **Extend the existing cell contract.** Keep `companions_only: true` as
   a present-only marker and admit it for L1 as well as lint. Use the
   existing `companions` records and give each maintenance attachment
   a `maintenance` object with sorted normalized `inputs` and sorted
   `cases`. Lint's case list is empty. Require nonempty cases for L1 and
   one executable recipe per attachment. The same projected companion
   dict supplies the runtime command and the expected cases. An executing
   companion-only L1 has empty `target_kinds` and no build, Cargo profile,
   test filter, backend, or Cargo-specific provisioning. A narrowed Rust
   reader can share that L1 identity on Ubuntu: clear `companions_only`,
   retain the Cargo filter, and execute both components. An ordinary full
   Cargo L1 in the same environment subsumes the narrowed reader. Extend
   the resolved-plan generation to landed predecessor generation + 1. The
   dispatch meaning of `companions_only` changes and current build/profile
   validators assume L1 consumes a Cargo archive. Preserve historical
   reader paths. Keep existing validation-receipt and completion-record
   generations and fields. Permit a companion branch of hosted test proof
   with the existing listing and completion digest fields and optional
   Cargo-only provenance. Require the current nextest version and target
   together for Cargo proof, and omit both for companion-only proof using
   the attached case listing and completion as provenance. Preserve all
   historically accepted proof shapes. Change no environment or build-key
   generation.

7. **Tighten actual document readers and keep their filters end to end.**
   The planning-checkout test-toolkit filter contains exact predicates for
   `a_cell_with_no_build_record_refuses_instead_of_compiling_in_place`,
   `areas_json_is_gone_and_has_no_readers`,
   `no_reader_facing_document_or_recipe_names_a_retired_ci_entity`, and
   `no_shipped_reader_consumes_a_retired_environment_list_projection` in
   `ci_workflow_contracts`, plus an exact
   `justfile_carries_no_stale_kache_policy_text` in `kache_recipe_contracts`
   and five whole-binary predicates (`kache_ensure_contracts`,
   `kache_host_contracts`, `kache_init_contracts`, `kache_recipe_contracts`,
   `kache_status_contracts`). This accounts for ten units expanding to
   individual tests. `test_inputs.py::_unit` widens helper reads to
   `binary_id`; `cell_contract.py::contract`, the listing and execution
   steps in `_package-ci.yml`, and `just/devops.just::_tier_filter`,
   `_expected_manifest`, and `_test` carry and intersect the same filter.
   `just/ci-local.just` passes it to the separate narrowed invocation.
   Keep that handoff and prove it against real listing and JUnit identities.
   Move the `kache_recipe_contracts.rs::recipe` root read to its six tests,
   passing borrowed Just text into `recipe`. Keep the existing seventh
   text-policy test. In `ci_workflow_contracts.rs`, pass the root text
   directly from `init_owns_the_kache_host_setup_through_the_ensure_step`
   to `justfile_corpus` and make the test's read discoverable with
   `fs::read_to_string(repo_root().join("justfile"))`. Keep the dynamic
   imports it checks.
   Use `fs::read_to_string(repo_root().join("justfile"))` in the direct root readers
   `kache_has_a_single_version_floor`, `packages_declaring_native_deps_are_provisioned_from_the_closure`,
   `just_commit_is_deterministic_under_ci`, and
   `distribution_suites_run_through_the_registered_companion_recipe`. Keep the four
   already-exact predicates. Preserve the four remaining whole-binary
   selectors: the `repo_inputs` helpers in the Kache ensure, host, init,
   and status suites supply `KacheHostFixture`, whose constructor copies
   the complete root justfile for its real recipe runs. The whole-binary
   units cover those fixture consumers, including invocations that test a
   different host outcome. Confirm these reader edges against the landed
   scanner. Keep the two Darkmatter tests in
   `darkmatter/lib/tests/l1/shipped_schema_corpus.rs`,
   `shipped_markdown_inline_schemas_parse_passively` and
   `shipped_markdown_named_type_references_resolve`. Both need a test
   archive in hosted execution. Keep the opt-in
   `real_kache_worktree_restore` out of this selection.

8. **Make the fixture self-contained and keep the current success boundary.**
   Use Bash for `scripts/sweep-tests.sh`. The registry supplies the case
   IDs and the script accepts exactly one named case through a case dispatch.
   The script runs the actual `scripts/sweep.sh` in a fixture-controlled
   environment. Stub `cargo`, `df`, `du`, and `tmutil` with Bash scripts;
   use real fixture-local `find`, `awk`, and `rm`. Keep an isolated orphan
   scan and external sentinel. Use an explicit empty environment with
   controlled PATH, absolute fixture-owned HOME, XDG directories,
   CARGO_HOME, CARGO_TARGET_DIR, cwd, and TMPDIR. Assert cargo's actual
   arguments and order, resulting files, and trapped snapshot invocation.
   `sweep.sh` currently uses a bare `df | awk` assignment under
   `set -euo pipefail`. On process failure clear the capture and run the
   120 GB fallback, even when the command emitted numeric partial output.
   Parse digit-only floor values as base-10, accept leading zeros, and
   reject values over `8796093022207` GiB before any cleanup, avoiding
   arithmetic overflow in KiB. Omitted and explicitly empty floor use
   the existing 100 GiB default from `${SWEEP_MIN_FREE_GIB:-100}`; malformed
   or out-of-range `df` data takes the existing unavailable branch.
   Treat a valid free-space value as an unsigned decimal within Bash's
   signed KiB range. Preserve supported cap, age, and incremental overrides.

9. **Bind reuse through the existing evidence client.** Use one shared
   maintenance gate identity function in evidence-client for producer
   recording, qualification, and lookups. Hash the canonical gate mode,
   Cargo filter when present, and sorted maintenance attachment identities
   with the committed content identity of their declared exact input paths.
   For a mixed cell include the ordinary Cargo gate input identity as
   well. Use the existing `gate_input_identity` receipt field and identity
   lookup namespace, with a domain tag for this computation. The plan's
   attachment identity comes from `qualification/plan.rs::read_companion`,
   which already hashes the canonical attachment. Use the existing canonical
   JSON and hashing helpers. A maintenance L1 looks up only its own
   environment and verifies the recorded identity even for an exact tree.
   Use the existing receipt's `report` field to identify its canonical
   primary maintenance report, the reserved filename `companions.json`
   in the cell's stage. Set that primary report for mixed receipts too,
   and cite all component reports in hosted observation references.
   Reject a maintenance receipt when the plan requires only ordinary
   work, including exact-tree and removed-registration replays. Ordinary
   receipt writers use their existing nextest report names and qualified
   old receipts remain readable with their original bytes.
   A mixed cell with a Cargo filter additionally requires exact tree and
   exact filter. Document-only L1 continues using the existing cross-host
   exact-tree route. Add this maintenance branch to
   `qualification/{lookup,resolve,mod}.rs`; keep proof adjudication there.
   Old owner L1, old companion-only results, or a receipt from another
   Bash host cannot satisfy a new or mixed maintenance cell. Keep ordinary
   lint execution non-reusable, including sweep syntax lint, under the
   current rule in `qualification::decide`. Release readiness can reuse a
   qualifying hosted lint command proof through
   `qualification/commands.rs::resolve_command_proofs` using the same
   input identity and invocation match. Preserve that distinction in the
   docs. Keep the ordinary no-reuse rule for mixed cells carrying a legacy
   non-reusable companion. Use the existing run, artifact, attribution, and failure lineage
   rules for script results. No companion-only result supplies Rust
   compile coverage or checkout-wide proof.

10. **Bind planning and anchor coverage separately.** Extend the
    prerequisite's selection-code digest and planning context policy
    identity to include the maintenance registry and scoped input policy.
    Old cached selection misses under the new policy and plan generation.
    Add `components` to current coverage entries for maintenance-bearing
    keys, containing `ordinary` and `maintenance` digest strings. Omit an
    unrequired component, including ordinary Cargo work under a governed
    Cargo gap. Derive the ordinary digest with unchanged legacy
    `coverage_contract` logic over the ordinary cell before attaching
    maintenance. Derive the maintenance digest from execution requirements,
    applicable environments, and each maintenance attachment's committed
    input identity. The aggregate `contract` is the canonical hash of the
    component map. Unrelated keys keep their existing digest and entry
    shape. Bump current coverage certification by one for the new
    relied-on entry contract, admit the predecessor generation for
    historical proof, and preserve coverage-policy admission for that
    historical generation. Keep the store keyed by the existing cell.

    In `apply_policy_delta`'s Rust replacement, use the currently required
    component digests and the verified anchor. An old whole-cell digest
    equal to today's ordinary digest proves that component alone. A
    current aggregate proves each matching component after validation of
    its aggregate digest. Schedule the union of the diff-selected
    obligations and required components absent from that prior proof. A
    diff-selected component executes or reuses current qualifying evidence
    under the ordinary planner rules even when the anchor has that
    component. A sweep-only diff therefore keeps the focused cell on a
    covered ordinary component; an uncovered ordinary component schedules
    its full gate as anchor policy debt. Carry the actual selected and
    inherited component digests per affected key in the resolved anchor
    projection. The certifier in `evidence-client/lib/src/anchors/certify.rs`
    currently copies the required hash by cell key. Require matching
    selected components backed by execution or reuse, or matching
    components from the bound prior anchor, before certifying the current
    full contract. Reject a missing component for full certification.
    A pure helper result or a narrowed Cargo filter cannot become proof
    of ordinary full Cargo coverage. Preserve the existing reopen-on-
    blocker rule for inherited obligations.

11. **Use normal focused validation for the timing sample.** Capture one
    macOS sample during Phase 3 from the planned companion routes, recording
    host, arm64/x86_64, tool versions, cache state, elapsed time, and
    whether shared binaries were already available. The spec supplies
    21m21s historical strict validation and explicitly rules out a separate
    spike, multiple timing hosts, repetitions, and a speed threshold.
    Separate environment coverage runs still prove actual Bash behavior.

### Input Robustness Matrix

Invalid configurations, plans, and report inputs produce a located error,
launch no remaining work, and publish no passing completion or evidence.
Validate complete inputs before launching anything at each dispatch boundary.
Use the real workspace plan and successful runner output as controls. Mutate
one load-bearing input at a time through `ci_planner`'s public selection or
projection and the public runner, completion, and evidence reader boundaries.

- The existing Cargo metadata loader supplies the claim array. Omission and
  an empty array express no claims for ordinary packages. A registry owner
  with an absent or empty claim fails registry validation. Null, wrong field
  shape, mixed and all-invalid elements, an empty suite name, duplicates,
  and unknown names fail with manifest and field location. Apply the
  shared array/identifier tests once and a control and wrong-type wiring
  case to other list fields using that validator. The compiled Rust registry
  itself needs semantic validation for missing files, duplicate trigger
  ownership, and environment names, with no additional text loader.
- At plan dispatch, omission of `maintenance` means an ordinary companion.
  Present null, wrong container, missing members, invalid list elements,
  duplicates, path escapes, noncanonical paths, and empty required lists
  fail. Empty lint case lists are required, and L1 lists are nonempty.
  A missing `companions_only` means ordinary execution. An explicit
  null, false, wrong type, unsupported gate, empty/missing companions,
  or Cargo-only execution fields on a marked cell fail. Test `cargo_gap`
  absence, valid governed gap, invalid shape and expiry, and rejection on
  cells outside the mixed capability-gap route. Validate coverage `components`
  through the shared digest-map reader. Omission preserves legacy coverage
  entries, and a present map requires at least one canonical digest,
  recognized member names, and a matching aggregate. Test null, wrong
  types, an empty map, missing coverage, and tampered digests at the
  certification boundary. Use generation-first
  refusal for stale dispatch documents.
- Use strict JSON for case listings, result maps, and plan data. Reject
  duplicate keys, trailing content, comments, and trailing commas once
  per JSON loader. Use Cargo's TOML loader for Cargo input, pin one
  duplicate-key case and invalid trailing input there, and retain valid
  TOML comments and inline arrays. Case reports require the exact listed
  identities once each, valid outcomes, consistent counts, and matching cell
  and attachment provenance. Absence, empty maps, null, wrong types and
  bad elements, a missing or extra case, a skipped case, inconsistent totals,
  and a failure cannot produce a pass. A syntax attachment requires success
  and a reason in place of counts. A legacy ordinary companion keeps its
  existing result shape.
- Test floor input once through the actual sweep script. Omitted and empty
  use the default, zero and leading zeros are valid, and negative, decimal,
  nonnumeric and oversized strings exit 2 before any destructive command.
  A malformed, empty, overflowing, or failed `df` query uses the pressure
  cap and completes. Require in-process coverage for the shared Rust
  validators and one positive and one located refusal through each touched
  CLI loader. For Bash, the isolated subprocess is its public result.
  Audit touched readers for permissive `serde(default)`, absent/null
  conflation, filtered invalid members, and dropped parse errors.

### Wave 1 — Baseline and reader inventory

- [x] **Capture baseline**
  - Own `fixes/2026-11-17-too-much-work/change-inventory.json` and the baseline
    section of the implementation log. Save the revisions, normalized path
    lists, and PR mode from Rule 2. Record the prerequisite planner version,
    source revision, environment table digest, execution cells, filtersets,
    companion names, and build records from a pristine selection with
    evidence overlay and shared lookup disabled. Use the saved inventory
    with the same effective request for the after replay. Retain a separate
    `justfile`-only projection.
- [x] **Narrow reader edges**
  - Own the two `tools/test-toolkit/tests` files identified in Rule 7.
    Update caller reads and comments, preserve all assertions, and verify
    reachable readers via the prerequisite's test-input selector. Exercise
    a transclusion, a shipped embed, a declared cross-package source-input
    reader, and internal prompt exclusions in the existing scanner cases.
    Preserve deleted and renamed test-reader lookups.

- [x] **Register sweep checks**
  - After Wave 1, add the typed entry, metadata claim, resolved-plan contract,
    and selection union, including the exact Phase 2 case IDs. Use temporary candidate-tree copies for invalid
    registration and inventory fixtures. Add controls for script-only,
    fixture-only, registry-only, Rust-only, CI-only, independent PowerShell,
    mixed source, mixed document input, full, owner release-readiness,
    addition/deletion/rename, archive-guard and event scheduling. Assert
    unique cells, exact suite sets, and build/native prerequisites. The
    physical fixture script is delivered in Phase 2; use the registry
    fixture tree's own checked test path for Phase 1 tests. Refresh the
    planner's embedded policy identity and context compatibility test.

**Checkpoint.** Focused projections pin the complete work requirements,
reader predicates, and the scheduled environment intersection. The saved
baseline can be replayed without executing any historical workflow.

## Phase 2 — Wire focused execution and evidence

### Wave 2 — Fixture and completion work

- [x] **Exercise sweep policy**
  - Own `scripts/sweep{,-tests}.sh` and fixture setup. Implement cases
    `space_above_floor`, `space_at_floor`, `space_below_floor`,
    `space_malformed`, `space_empty`, `space_query_failed`,
    `incremental_at_budget`, `incremental_over_budget`,
    `incremental_one_kind`, `incremental_empty`, `incremental_per_target`,
    `configuration_overrides`, `configuration_invalid_floor`, and
    `other_passes_preserve_artifacts`. Use these exact names from the
    registry entry defined in Phase 1. Cover each cache kind in the
    single-kind case and give both individual cache kinds sub-budget
    sizes in the combined-over-budget case. Give two targets different
    totals under one root. Include whitespace in a fixture-owned path.
    Check `--installed`, `--time`, and one correct `--maxsize` invocation
    in order and check the snapshot stub and external sentinel. Run all
    cases using the stock macOS Bash 3.2 and the Linux Bash executable.
    Fix defects demonstrated by these fixtures within the covered paths
    and log observable behavior changes.
- [x] **Validate companion results**
  - Own `scripts/ci/{companion_suites,completion,schema}.py`, their test
    suites, and generated wire documentation inputs. Add the maintained
    result validators and the rollup changes in this slice, reserving
    release and hosted observation changes for Wave 3. Have the runner take
    an admitted cell's complete companion records. Stage the canonical
    listing as `companions-expected.json` and results as `companions.json`
    in the per-cell staging directory. Remove the adapter's
    remaining suite-name-to-command/environment resolution for already
    resolved cells. Project its plan-derived expected case JSON before
    running one process for each named case. Write atomic result JSON
    with cell, planned invocation identity, case outcomes, durations,
    and aggregate counts. Preserve syntax's explicit no-count reason and
    the existing execution path for ordinary legacy companions.
  - Teach `completion.py::validate` and its Rust consumer to check every
    required companion result against the canonical records. For a pure
    companion L1 use the case listing and case results, with no nextest
    manifest. In mixed cells require both a canonical nextest listing
    and the exact companion results. Reference the staged case report in
    the existing completion `reports` array; compare staged paths in
    `ci-rollup.rs::{attach_completions,check_completion,companion_problems}`.
    Preserve the completion artifact identity. Retain failure status and
    reports for diagnosis, write completion only after coverage passes,
    and make a missing companion report fail even after successful Cargo
    or Bash exit. Keep an exact status result per cell and case counts
    in the existing companion status summary.

### Wave 3 — Execution and proof consumers

- [x] **Route hosted execution**
  - After Wave 2, own `ci.yml`, `_area-ci.yml`, `_package-ci.yml`,
    `_wsl-ci.yml`, and the landed Rust replacement of `cell_contract.py::contract`.
    Emit the companion records and explicit Cargo/archive decisions
    from cell projection. Derive build records, build owners, native libs,
    preflight runner/tool needs, and nextest/profile installation from
    actual requirements. Preserve guard-only lint's nextest requirement.
    A Bash-only row needs checkout, Bash, and the existing lightweight
    runner/completion tools. Skip Cargo metadata, Clippy, native Rust
    packages, owner archive transfer, and nextest on that row. Separate
    common planner/tool bootstrap cost in reporting. Keep row keys and
    arm the existing status/completion steps for both routes.
  - Keep WSL rows in `_wsl-ci.yml`. Boot and verify the WSL2 guest, stage
    source and admitted plan, run Bash inside the unprivileged guest, and
    transfer its reports back. Condition guest and host archive setup,
    sidecars, archive-only native prereqs, and nextest on the projected
    need. Cover a WSL2 guest cell with a skipped build job and no Ubuntu
    producer. For a row with Cargo plus a companion, stage both before
    completion and propagate failure from each component. Keep the existing area
    audit and `ci-gate` fold.
- [x] **Route local execution**
  - After Wave 2, own `just/ci-local.just`, `scripts/ci-push` execution
    and its shell/CLI test fixtures. Have local preview and carried-plan
    execution consume the same per-cell projection as hosted. Keep the
    existing host detection, lint/test switches, explicit packages,
    failed-reuse retry, and constraint decisions. Run Bash attachments
    only for an executing matching environment, and display outstanding
    cells from other environments. Keep the full-tree guard's existing
    non-Ubuntu advisory and the document-only cross-host invocation.
    Apply the nextest filter to both listing and execution for the
    narrowed Rust component. A shared cell gets one stage directory and
    one combined completion verdict. Keep recipe exits and interrupts
    visible to the pre-push wrapper.
  - Remove the unconditional CI-infrastructure self-test loop from
    plan-driven execution. Run registered CI suites when the active
    cell names them through the shared runner. Leave prerequisite-retained
    local-only `test_consolidation.py` and `test_evidence_index.py`
    callable directly, and preserve their regression coverage through
    their existing dedicated validation paths. An ordinary sweep-only
    command executes no CI-planner suite, and a CI implementation change
    continues to run the owner's selected suites or prerequisite Rust
    replacements. Stage committed-hook results for evidence and retain
    dirty-preview results as local feedback.
- [x] **Qualify companion proof**
  - After Wave 2, own `evidence-client` producers and verifier. Extend
    `recording/staged.rs::{record_cells,cell_identity}` to read the
    plan-bound case staging and aggregate it once with any Rust report.
    Extend `hosted.rs::build_envelope` to admit the proven case-only
    shape and retain report, listing, and completion digests through
    collection and attachment retention. Preserve the standard nextest
    proof and additionally require the case report for mixed cells.
    Keep useful failed-case attribution through the current failure
    observation path. Apply Rule 9 in lookup, candidate binding, receipt
    qualification, check substitution, and readiness commands. Prove
    applicable same-environment reuse, changed script/fixture/runner/
    registration miss, exact-tree old invocation refusal, wrong-host
    refusal, provisional completion refusal, historical receipt control,
    reverse-direction refusal against a plain L1 plan, including after
    removing the maintenance registration,
    and mixed narrowed cell behavior through the existing verifier.
  - Implement Rule 10 in the existing anchor builder and certifier.
    Add an old anchor that proved full Rust L1 with no sweep attachment,
    an unchanged current anchor, a changed applicability/check contract,
    a pure focused run, a mixed run and the WSL2 governed Cargo gap.
    Assert the actual covered contract for each. Keep release-readiness
    companion checks and the protected evidence publishing boundary.

- [x] **Join producer contracts**
  - After Wave 3, integrate overlapping projection and schema mirrors.
    Update the landed version owner, generated `contract.json`,
    `ci-rollup.rs` reader, evidence-client admission and generation tests,
    live pre-push fixture plans, and the active release/hosted capture
    fixtures in their generator order. Preserve frozen historical bytes.
    Exercise the normal local runner and the hosted step path against the
    same good focused plan, then repeat with one deliberately failing
    case and one missing report. Assert failed status propagates through
    the real completion/audit boundary, and the existing fold blocks a
    blocking event. Use controlled fixture projections, with no new
    full-workspace workflow run. Check zero Clippy, Cargo build, nextest,
    native prerequisite, and archive invocations for a Bash-only row
    using failing/logging stand-ins after shared tool bootstrap.

**Checkpoint.** Local and hosted producers consume one plan and publish a
passing completion only after all required components are proven. Both
positive and failing focused paths reach the existing evidence boundary.

## Phase 3 — Verify and document the result

### Wave 4 — Replay and documentation

- [x] **Replay named changes**
  - Own the comparison and timing portions of the implementation log.
    Replay the saved PR inventory, the isolated `justfile` edit, and
    script-only, fixture-only, ordinary Rust, CI implementation, and mixed
    counterexamples before evidence overlay. Report per-environment cell
    keys, companion case identities, expected and observed nextest
    identities/counts, and owner/consumer builds. The example retains the
    two narrowed archives, drops the two owner archive builds, and
    replaces owner Cargo lint/L1 with focused checks. Compare lookup-free
    local and hosted projections with the same event and inventory.
  - For `justfile`, compare the selected nextest identities through
    `_expected_manifest`, actual filtered `_test`, and staged JUnit by
    binary and case, reporting cardinalities for the four remaining
    whole-binary predicates. Include the historical 109 figure as the
    spec's observed count and label the replay's exact controlled counts
    separately. Record the one-host timing sample specified in Rule 11 with
    `/usr/bin/time -p` around the normal macOS companion runner for its
    projected sweep L1 cell.
- [x] **Document ownership rules**
  - Own `docs/cicd/test-inputs.md`, `docs/topics/ci-cd.md`,
    `.github/ci/{README.md,schemas/README.md}`,
    `docs/cicd/schema-versions.md`, `docs/kache-strategy.md`,
    `evidence-client/docs/recording.md`, and
    `.claude/skills/rust-devops/ci-cd.md`. Explain registration with the sweep
    example, exact path/deletion semantics, gate and environment selection,
    completion and report rules, and environment-bound evidence compared
    with the existing document reader exception. Show the selection-to-proof
    flow in a compact Mermaid diagram in the CI topic. Document the
    sweep's unavailable-space and decimal floor handling. Keep package
    READMEs as overviews. List the touched Python adapters and Bash fixture command for the
    final handoff inventory.

- [x] **Verify required coverage**
  - After Wave 4, run canonical `just test` and `just lint` in the landed
    CI planner and evidence-client areas, focused repo-deps and
    test-toolkit nextest contracts through their Just recipes, and the
    hook and surviving Python contracts through `just test-githooks`
    and `python3 -m unittest discover -s scripts/ci`. Validate the
    Bash fixture route through the normal companion runner on macOS,
    Linux, and WSL2, reusing qualifying proof per cell and obtaining
    missing proof under the effective schedule. Use the OS skill's
    configured Linux/WSL rigs with `BatchMode=yes` for focused fixture
    runs and the existing cross-check/CI route for affected Cargo
    cells. Exercise the native Windows plan/reader contracts through
    the affected Cargo validation path and assert no Bash sweep cell
    on native Windows. Use the effective event schedule, with no
    `ci:all-os` label or full-scope dispatch. Keep rig proof,
    local runner observations, and actual hosted artifact evidence
    distinguishable.
  - Run `git diff --check`. Check the schema mirrors, input matrix,
    exact expected and observed identities, missing-result failures, and
    absence of retired planner dependencies. Record the remaining
    non-Rust runners, corrected behavior, and validation evidence in the
    implementation log. Leave the fix in its active directory, ready for
    review after the final phase.

**Checkpoint.** The recorded replay shows why each selected cell exists and
which compilation was removed. Current documentation and validation cover
the landed behavior.