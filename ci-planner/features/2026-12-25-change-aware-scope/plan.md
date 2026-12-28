---
kind: plan
total-phases: 7
created: 2026-12-26
status: planned
phase: 8
agent: claude/opus
yolo: 'true'
source_files_during_phase_1:
    - evidence-client/justfile
    - evidence-client/lib/src/git_inputs/mod.rs
    - evidence-client/lib/src/git_inputs/just.rs
    - evidence-client/lib/src/git_inputs/just/closure.rs
    - evidence-client/lib/src/git_inputs/just/graph.rs
    - evidence-client/lib/src/git_inputs/just/lexer.rs
    - evidence-client/lib/src/git_inputs/just/model.rs
    - evidence-client/lib/src/git_inputs/just/parse.rs
    - evidence-client/lib/src/git_inputs/just/shell.rs
    - evidence-client/lib/src/git_inputs/routes.rs
    - evidence-client/lib/src/git_inputs/routes/cfg.rs
    - evidence-client/lib/src/git_inputs/routes/facts.rs
    - evidence-client/lib/src/git_inputs/routes/index.rs
    - evidence-client/lib/src/git_inputs/routes/manifest.rs
    - evidence-client/lib/src/git_inputs/routes/tokens.rs
    - evidence-client/lib/src/git_inputs/routes/tree.rs
    - evidence-client/lib/tests/l1/main.rs
    - evidence-client/lib/tests/l1/common/mod.rs
    - evidence-client/lib/tests/l1/common/files.rs
    - evidence-client/lib/tests/l1/input_manifests.rs
    - evidence-client/lib/tests/l1/input_routes.rs
    - evidence-client/lib/tests/l1/just_closure.rs
    - evidence-client/lib/tests/l1/just_recipes.rs
    - evidence-client/tests/fixtures/just/capture.py
docs_updated_during_phase_1:
    - evidence-client/README.md
    - evidence-client/docs/dependencies.md
    - evidence-client/docs/fixtures.md
    - evidence-client/docs/overview.md
docs_created_during_phase_1:
    - evidence-client/docs/input-routes.md
skills_files_updated_during_phase_1: []
source_files_during_phase_2:
    - .github/ci/schemas/contract.json
    - .github/workflows/_package-ci.yml
    - .github/workflows/_wsl-ci.yml
    - .github/workflows/ci.yml
    - Cargo.lock
    - Cargo.toml
    - ci-planner/cli/src/main.rs
    - ci-planner/cli/tests/l1/wiring.rs
    - ci-planner/lib/Cargo.toml
    - ci-planner/lib/build.rs
    - ci-planner/lib/src/host.rs
    - ci-planner/lib/src/inputs/scan.rs
    - ci-planner/lib/src/lib.rs
    - ci-planner/lib/src/notes.rs
    - ci-planner/lib/src/projection/owners.rs
    - ci-planner/lib/src/selection/anchors.rs
    - ci-planner/lib/src/selection/builds.rs
    - ci-planner/lib/src/selection/cells.rs
    - ci-planner/lib/src/selection/scope.rs
    - ci-planner/lib/tests/l1/adapter.rs
    - ci-planner/lib/tests/l1/admission.rs
    - ci-planner/lib/tests/l1/context.rs
    - ci-planner/lib/tests/l1/decisions.rs
    - ci-planner/lib/tests/l1/inputs.rs
    - ci-planner/lib/tests/l1/main.rs
    - ci-planner/lib/tests/l1/maintenance.rs
    - ci-planner/lib/tests/l1/notes.rs
    - ci-planner/lib/tests/l1/projection.rs
    - ci-planner/lib/tests/l1/reference.rs
    - ci-planner/lib/tests/l1/selection.rs
    - evidence-client/cli/src/readers.rs
    - evidence-client/cli/tests/l1/activation.rs
    - evidence-client/cli/tests/l1/compatibility.rs
    - evidence-client/lib/src/activation.rs
    - evidence-client/lib/src/contracts.rs
    - evidence-client/lib/src/git_inputs/identity.rs
    - evidence-client/lib/src/git_inputs/identity/v1.rs
    - evidence-client/lib/src/git_inputs/just.rs
    - evidence-client/lib/src/git_inputs/just/v1.rs
    - evidence-client/lib/src/git_inputs/mod.rs
    - evidence-client/lib/src/git_inputs/policy.rs
    - evidence-client/lib/src/git_inputs/routes.rs
    - evidence-client/lib/src/git_inputs/routes/index.rs
    - evidence-client/lib/src/git_inputs/routes/manifest.rs
    - evidence-client/lib/src/git_inputs/routes/refine.rs
    - evidence-client/lib/src/migration/import.rs
    - evidence-client/lib/src/plan_contract.rs
    - evidence-client/lib/src/plan_contract/fields.rs
    - evidence-client/lib/src/plan_contract/maintenance.rs
    - evidence-client/lib/src/plan_contract/refined.rs
    - evidence-client/lib/src/plan_contract/reporting.rs
    - evidence-client/lib/src/plan_contract/selectors.rs
    - evidence-client/lib/src/plan_contract/validate.rs
    - evidence-client/lib/src/promotion.rs
    - evidence-client/lib/src/qualification/commands.rs
    - evidence-client/lib/src/qualification/lookup.rs
    - evidence-client/lib/src/qualification/maintenance.rs
    - evidence-client/lib/src/qualification/plan.rs
    - evidence-client/lib/src/qualification/plan/reporting.rs
    - evidence-client/lib/src/qualification/resolve.rs
    - evidence-client/lib/src/recording/staged.rs
    - evidence-client/lib/tests/l1/activation.rs
    - evidence-client/lib/tests/l1/differential.rs
    - evidence-client/lib/tests/l1/generations.rs
    - evidence-client/lib/tests/l1/input_boundaries.rs
    - evidence-client/lib/tests/l1/input_identity.rs
    - evidence-client/lib/tests/l1/main.rs
    - evidence-client/lib/tests/l1/migration.rs
    - evidence-client/lib/tests/l1/plan_contract.rs
    - evidence-client/lib/tests/l1/plan_generations.rs
    - evidence-client/lib/tests/l1/plan_transport.rs
    - evidence-client/lib/tests/l1/promotion.rs
    - evidence-client/lib/tests/l1/qualification.rs
    - evidence-client/lib/tests/l1/recording.rs
    - evidence-client/lib/tests/l1/robustness.rs
    - evidence-client/tests/fixtures/policy/gate-input-policy-v1.json
    - just/ci-local.just
    - scripts/ci-push-test-tool.rs
    - scripts/ci-push/documents.rs
    - scripts/ci-push/integration/evidence_fixture.rs
    - scripts/ci-push/tests/activation.rs
    - scripts/ci-push/tests/capture.rs
    - scripts/ci-push/tests/documents.rs
    - scripts/ci-push/tests/orchestration.rs
    - scripts/ci-rollup-advisory-tests.rs
    - scripts/ci-rollup-tests.rs
    - scripts/ci-rollup.rs
    - scripts/ci/fixtures/pre-push/plans/plan-macos-companion-only.json
    - scripts/ci/fixtures/pre-push/plans/plan-macos-executing.json
    - scripts/ci/fixtures/pre-push/plans/plan-macos-two-packages.json
    - scripts/ci/fixtures/pre-push/plans/plan-wsl-absent.json
    - scripts/ci/fixtures/pre-push/plans/plan-wsl-executing.json
    - scripts/ci/fixtures/pre-push/plans/plan-wsl-reused.json
    - scripts/ci/fixtures/resolved-plan/refined-plan-cases.json
    - scripts/ci/gate-input-policy.json
    - scripts/ci/hosted_observations.py
    - scripts/ci/local_evidence.py
    - scripts/ci/plan-generation.sh
    - scripts/ci/plan_fixtures.py
    - scripts/ci/real_planner.py
    - scripts/ci/schema.py
    - scripts/ci/test_ci_local.py
    - scripts/ci/test_ci_planner_launcher.py
    - scripts/ci/test_cross_check.py
    - scripts/ci/test_evidence_client.py
    - scripts/ci/test_evidence_reuse.py
    - scripts/ci/test_hosted_observations.py
    - scripts/ci/test_local_evidence.py
    - scripts/ci/test_reuse_validation.py
    - scripts/ci/test_schema.py
    - scripts/ci/test_setup_ci_planner.py
    - scripts/cross-check.sh
    - tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_2:
    - .github/ci/README.md
    - .github/ci/schemas/README.md
    - ci-planner/docs/dependencies.md
    - ci-planner/docs/installation.md
    - ci-planner/docs/overview.md
    - ci-planner/docs/plan-reuse.md
    - docs/cicd/evidence.md
    - docs/cicd/schema-versions.md
    - docs/dependencies.md
    - evidence-client/docs/cli.md
    - evidence-client/docs/contracts.md
    - evidence-client/docs/cutover.md
    - evidence-client/docs/hosted.md
    - evidence-client/docs/input-identity.md
    - evidence-client/docs/input-routes.md
    - evidence-client/docs/overview.md
    - evidence-client/docs/qualification.md
    - evidence-client/docs/recording.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/rust-devops/ci-cd.md
packages:
    - evidence-client
    - evidence-client-cli
    - ci-planner
    - ci-planner-cli
    - repo-deps
    - test-toolkit
    - tree-hugger
    - '@rusty-biscuit/evidence-store'
    - biscuit-icon-cli
    - claudine
source_files_during_phase_3:
    - .gitattributes
    - .github/ci/schemas/contract.json
    - .github/workflows/_package-ci.yml
    - .github/workflows/_wsl-ci.yml
    - ci-planner/lib/src/apply.rs
    - ci-planner/lib/src/decisions.rs
    - ci-planner/lib/src/selection/cells.rs
    - ci-planner/lib/tests/l1/inputs.rs
    - ci-planner/lib/tests/l1/selection.rs
    - evidence-client/cli/src/capture.rs
    - evidence-client/cli/src/producers.rs
    - evidence-client/cli/tests/l1/capture.rs
    - evidence-client/lib/src/contracts.rs
    - evidence-client/lib/src/contracts/attempt_proof.rs
    - evidence-client/lib/src/contracts/cell_record.rs
    - evidence-client/lib/src/contracts/migration_journal.rs
    - evidence-client/lib/src/contracts/original.rs
    - evidence-client/lib/src/contracts/parse.rs
    - evidence-client/lib/src/contracts/pointers.rs
    - evidence-client/lib/src/contracts/promotion_boundary.rs
    - evidence-client/lib/src/contracts/test_filter.rs
    - evidence-client/lib/src/failure_reports/reconcile.rs
    - evidence-client/lib/src/hosted.rs
    - evidence-client/lib/src/inbox/payload.rs
    - evidence-client/lib/src/keys.rs
    - evidence-client/lib/src/migration/import.rs
    - evidence-client/lib/src/pending.rs
    - evidence-client/lib/src/pending/manifest.rs
    - evidence-client/lib/src/plan_contract/cells.rs
    - evidence-client/lib/src/plan_contract/fields.rs
    - evidence-client/lib/src/plan_contract/refined.rs
    - evidence-client/lib/src/plan_contract/reporting.rs
    - evidence-client/lib/src/plan_contract/selectors.rs
    - evidence-client/lib/src/plan_contract/support.rs
    - evidence-client/lib/src/promotion.rs
    - evidence-client/lib/src/qualification/execution.rs
    - evidence-client/lib/src/qualification/lineage.rs
    - evidence-client/lib/src/qualification/lookup.rs
    - evidence-client/lib/src/qualification/maintenance.rs
    - evidence-client/lib/src/qualification/mod.rs
    - evidence-client/lib/src/qualification/plan.rs
    - evidence-client/lib/src/qualification/plan/reporting.rs
    - evidence-client/lib/src/qualification/resolve.rs
    - evidence-client/lib/src/recording.rs
    - evidence-client/lib/src/recording/capture.rs
    - evidence-client/lib/src/recording/capture/session.rs
    - evidence-client/lib/src/recording/observe.rs
    - evidence-client/lib/src/recording/public_proof.rs
    - evidence-client/lib/src/recording/retry.rs
    - evidence-client/lib/src/recording/staged.rs
    - evidence-client/lib/src/retention/classify.rs
    - evidence-client/lib/tests/l1/attempt_proofs.rs
    - evidence-client/lib/tests/l1/capture.rs
    - evidence-client/lib/tests/l1/certify_attempt.rs
    - evidence-client/lib/tests/l1/common/mod.rs
    - evidence-client/lib/tests/l1/evaluate.rs
    - evidence-client/lib/tests/l1/execution.rs
    - evidence-client/lib/tests/l1/failure_reports.rs
    - evidence-client/lib/tests/l1/hosted.rs
    - evidence-client/lib/tests/l1/inbox.rs
    - evidence-client/lib/tests/l1/keys.rs
    - evidence-client/lib/tests/l1/maintenance_evidence.rs
    - evidence-client/lib/tests/l1/migration.rs
    - evidence-client/lib/tests/l1/parity.rs
    - evidence-client/lib/tests/l1/promotion.rs
    - evidence-client/lib/tests/l1/qualification.rs
    - evidence-client/lib/tests/l1/qualified_observations.rs
    - evidence-client/lib/tests/l1/recording.rs
    - evidence-client/lib/tests/l1/release.rs
    - evidence-client/tests/fixtures/parity/manifest.json
    - evidence-client/tests/fixtures/parity/v-cell-filter-kind-alone.json
    - evidence-client/tests/fixtures/parity/v-cell-filter-kind-unknown.json
    - evidence-client/tests/fixtures/parity/v-cell-test-filter-l2.json
    - evidence-client/tests/fixtures/parity/v-cell-test-filter-test-code-browser.json
    - evidence-client/tests/fixtures/parity/v-cell-test-filter-test-code-l1.json
    - evidence-client/tests/fixtures/parity/v-cell-test-filter-test-code-l2.json
    - evidence-client/tests/fixtures/parity/v-cell-test-filter-test-code-lint.json
    - evidence-client/tests/fixtures/parity/v-cell-test-filter-test-input-browser.json
    - evidence-client/tests/fixtures/parity/v-cell-test-filter-test-input-l1.json
    - evidence-client/tests/fixtures/parity/v-cell-test-filter-test-input-l2.json
    - evidence-client/tests/fixtures/parity/v-graph-retry-across-filter-kind.json
    - evidence-client/tests/fixtures/parity_program.py
    - just/ci-local.just
    - just/devops.just
    - schemas/ci-evidence.yaml
    - scripts/ci-push/capture.rs
    - scripts/ci-push/integration/parity.rs
    - scripts/ci-push/tests/capture.rs
    - scripts/ci-rollup-tests.rs
    - scripts/ci-rollup.rs
    - scripts/ci/cell_contract.py
    - scripts/ci/completion.py
    - scripts/ci/fixtures/resolved-plan/refined-plan-cases.json
    - scripts/ci/hosted_observations.py
    - scripts/ci/local_evidence.py
    - scripts/ci/observation_notes.py
    - scripts/ci/schema.py
    - scripts/ci/seed.py
    - scripts/ci/test_ci_local.py
    - scripts/ci/test_completion.py
    - scripts/ci/test_cross_check.py
    - scripts/ci/test_evidence_reuse.py
    - scripts/ci/test_schema.py
    - scripts/ci/test_seed.py
    - scripts/cross-check.sh
    - tools/evidence-store/api/openapi.yaml
    - tools/evidence-store/cli/capture-parity.ts
    - tools/evidence-store/src/contracts/evidence.ts
    - tools/evidence-store/src/contracts/validate.ts
    - tools/evidence-store/tests/fixtures/parity/collection-hosted-fail.canonical
    - tools/evidence-store/tests/fixtures/parity/collection-hosted-fail.json
    - tools/evidence-store/tests/fixtures/parity/collection-hosted-pass.canonical
    - tools/evidence-store/tests/fixtures/parity/collection-hosted-pass.json
    - tools/evidence-store/tests/fixtures/parity/loader-trailing-whitespace.json
    - tools/evidence-store/tests/fixtures/parity/loader-whitespace-only.txt
    - tools/evidence-store/tests/fixtures/parity/manifest.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-filter-kind-alone.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-filter-kind-unknown.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-test-filter-l2.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-test-filter-test-code-browser.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-test-filter-test-code-l1.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-test-filter-test-code-l2.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-test-filter-test-code-lint.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-test-filter-test-input-browser.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-test-filter-test-input-l1.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-test-filter-test-input-l2.json
    - tools/evidence-store/tests/fixtures/parity/v-graph-retry-across-filter-kind.json
    - tools/evidence-store/tests/node/contracts-robustness.test.ts
    - tools/test-toolkit/src/bin/backend-proof.rs
    - tools/test-toolkit/src/evidence.rs
    - tools/test-toolkit/src/lib.rs
    - tools/test-toolkit/tests/backend_requirements.rs
    - tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_3:
    - .github/ci/schemas/README.md
    - docs/cicd/evidence.md
    - docs/cicd/schema-versions.md
    - docs/cicd/test-inputs.md
    - docs/topics/ci-cd.md
    - evidence-client/docs/cli.md
    - evidence-client/docs/contracts.md
    - evidence-client/docs/failure-reports.md
    - evidence-client/docs/hosted.md
    - evidence-client/docs/input-identity.md
    - evidence-client/docs/input-validation.md
    - evidence-client/docs/promotion.md
    - evidence-client/docs/qualification.md
    - evidence-client/docs/recording.md
    - tools/evidence-store/docs/contract-inventory.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_4:
    - .github/workflows/ci.yml
    - Cargo.lock
    - Cargo.toml
    - ci-planner/cli/src/main.rs
    - ci-planner/cli/tests/l1/wiring.rs
    - ci-planner/lib/Cargo.toml
    - ci-planner/lib/build.rs
    - ci-planner/lib/src/adapter.rs
    - ci-planner/lib/src/adapter/checkout.rs
    - ci-planner/lib/src/adapter/resolve.rs
    - ci-planner/lib/src/apply.rs
    - ci-planner/lib/src/context.rs
    - ci-planner/lib/src/context/framing.rs
    - ci-planner/lib/src/decisions.rs
    - ci-planner/lib/src/host.rs
    - ci-planner/lib/src/projection.rs
    - ci-planner/lib/src/projection/outcome.rs
    - ci-planner/lib/src/request.rs
    - ci-planner/lib/src/selection.rs
    - ci-planner/lib/src/selection/anchors.rs
    - ci-planner/lib/src/selection/cells.rs
    - ci-planner/lib/src/selection/changes.rs
    - ci-planner/lib/src/selection/readers.rs
    - ci-planner/lib/src/selection/schedule.rs
    - ci-planner/lib/src/selection/scope.rs
    - ci-planner/lib/src/selection/test_code.rs
    - ci-planner/lib/tests/l1/context.rs
    - ci-planner/lib/tests/l1/inputs.rs
    - ci-planner/lib/tests/l1/main.rs
    - ci-planner/lib/tests/l1/projection.rs
    - ci-planner/lib/tests/l1/selection.rs
    - ci-planner/lib/tests/l1/test_code.rs
    - evidence-client/lib/src/git_inputs/identity.rs
    - evidence-client/lib/src/git_inputs/mod.rs
    - evidence-client/lib/src/git_inputs/routes.rs
    - evidence-client/lib/src/git_inputs/routes/facts.rs
    - evidence-client/lib/src/git_inputs/routes/index.rs
    - evidence-client/lib/src/git_inputs/routes/refine.rs
    - evidence-client/lib/src/git_inputs/routes/tree.rs
    - evidence-client/lib/src/plan_contract/selectors.rs
    - evidence-client/lib/tests/l1/input_routes.rs
    - just/ci-local.just
    - scripts/ci-push/integration/evidence_fixture.rs
    - scripts/ci-push/integration/parity.rs
    - scripts/ci-push/planner.rs
    - scripts/ci-push/review.rs
    - scripts/ci-push/tests/orchestration.rs
    - scripts/ci/reuse_validation.py
    - scripts/ci/test_ci_local.py
    - scripts/ci/test_reuse_validation.py
    - tools/test-toolkit/tests/ci_workflow_contracts.rs
    - tree-hugger/lib/src/blast_radius/mod.rs
    - tree-hugger/lib/src/blast_radius/repository.rs
    - tree-hugger/lib/src/blast_radius/snapshot.rs
    - tree-hugger/lib/src/blast_radius/tests_report.rs
    - tree-hugger/lib/src/change/compare.rs
    - tree-hugger/lib/src/package/references/config.rs
    - tree-hugger/lib/src/package/references/inventory.rs
    - tree-hugger/lib/src/package/references/mod.rs
    - tree-hugger/lib/src/package/references/resolver.rs
    - tree-hugger/lib/src/package/references/rust.rs
    - tree-hugger/lib/src/package/references/rust/facts.rs
    - tree-hugger/lib/src/package/references/rust/listing.rs
    - tree-hugger/lib/src/package/references/rust/placement.rs
    - tree-hugger/lib/src/package/references/test_walk.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/lib/tests/l1/resolution_rust.rs
    - tree-hugger/lib/tests/l1/snapshot.rs
docs_updated_during_phase_4:
    - .github/ci/README.md
    - .github/ci/schemas/README.md
    - CLAUDE.md
    - ci-planner/docs/dependencies.md
    - ci-planner/docs/operations.md
    - ci-planner/docs/overview.md
    - ci-planner/docs/plan-reuse.md
    - docs/cicd/schema-versions.md
    - docs/cicd/test-inputs.md
    - docs/dependencies.md
    - docs/topics/ci-cd.md
    - evidence-client/docs/anchors.md
    - evidence-client/docs/input-routes.md
    - tree-hugger/docs/blast-radius.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/rust-devops/ci-cd.md
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/tree-hugger/api-reference.md
source_files_during_phase_5:
    - .github/ci/schemas/contract.json
    - ci-planner/cli/src/main.rs
    - ci-planner/cli/tests/l1/wiring.rs
    - ci-planner/lib/src/apply.rs
    - ci-planner/lib/src/decisions.rs
    - ci-planner/lib/src/host.rs
    - ci-planner/lib/src/notes.rs
    - ci-planner/lib/src/notes/command.rs
    - ci-planner/lib/src/selection.rs
    - ci-planner/lib/src/selection/cells.rs
    - ci-planner/lib/src/selection/portability.rs
    - ci-planner/lib/src/selection/scope.rs
    - ci-planner/lib/tests/l1/lint_credit.rs
    - ci-planner/lib/tests/l1/main.rs
    - ci-planner/lib/tests/l1/maintenance.rs
    - ci-planner/lib/tests/l1/notes.rs
    - ci-planner/lib/tests/l1/portability.rs
    - ci-planner/lib/tests/l1/selection.rs
    - ci-planner/lib/tests/l1/test_code.rs
    - evidence-client/lib/src/contracts.rs
    - evidence-client/lib/src/contracts/cell_record.rs
    - evidence-client/lib/src/contracts/command.rs
    - evidence-client/lib/src/contracts/command_record.rs
    - evidence-client/lib/src/git_inputs/routes.rs
    - evidence-client/lib/src/git_inputs/routes/cfg.rs
    - evidence-client/lib/src/git_inputs/routes/index.rs
    - evidence-client/lib/src/git_inputs/routes/predicate.rs
    - evidence-client/lib/src/migration/export.rs
    - evidence-client/lib/src/migration/import.rs
    - evidence-client/lib/src/plan_contract/fields.rs
    - evidence-client/lib/src/plan_contract/refined.rs
    - evidence-client/lib/src/plan_contract/reporting.rs
    - evidence-client/lib/src/qualification/commands.rs
    - evidence-client/lib/src/qualification/decision.rs
    - evidence-client/lib/src/qualification/execution.rs
    - evidence-client/lib/src/qualification/lookup.rs
    - evidence-client/lib/src/qualification/maintenance.rs
    - evidence-client/lib/src/qualification/mod.rs
    - evidence-client/lib/src/qualification/plan.rs
    - evidence-client/lib/src/qualification/plan/environment.rs
    - evidence-client/lib/src/recording.rs
    - evidence-client/lib/src/recording/capture.rs
    - evidence-client/lib/src/recording/observe.rs
    - evidence-client/lib/tests/l1/capture.rs
    - evidence-client/lib/tests/l1/command_records.rs
    - evidence-client/lib/tests/l1/execution.rs
    - evidence-client/lib/tests/l1/inbox.rs
    - evidence-client/lib/tests/l1/lint_credit.rs
    - evidence-client/lib/tests/l1/main.rs
    - evidence-client/lib/tests/l1/maintenance_evidence.rs
    - evidence-client/lib/tests/l1/migration.rs
    - evidence-client/lib/tests/l1/qualification.rs
    - just/ci-local.just
    - scripts/ci-push/capture.rs
    - scripts/ci-push/evidence.rs
    - scripts/ci-push/mod.rs
    - scripts/ci-push/tests/capture.rs
    - scripts/ci-push/tests/orchestration.rs
    - scripts/ci-rollup-tests.rs
    - scripts/ci-rollup.rs
    - scripts/ci/completion.py
    - scripts/ci/evidence_cutover.py
    - scripts/ci/fixtures/command-record/macos-lint.json
    - scripts/ci/fixtures/resolved-plan/refined-plan-cases.json
    - scripts/ci/local_evidence.py
    - scripts/ci/observation_notes.py
    - scripts/ci/reuse_validation.py
    - scripts/ci/schema.py
    - scripts/ci/test_ci_local.py
    - scripts/ci/test_completion.py
    - scripts/ci/test_evidence_reuse.py
    - scripts/ci/test_resolved_plan.py
    - scripts/ci/test_reuse_validation.py
    - scripts/ci/test_schema.py
    - tools/evidence-store/cli/inventory.ts
    - tools/evidence-store/tests/node/inventory.test.ts
docs_updated_during_phase_5:
    - .github/ci/README.md
    - .github/ci/schemas/README.md
    - CLAUDE.md
    - ci-planner/docs/overview.md
    - docs/cicd/evidence.md
    - docs/cicd/schema-versions.md
    - docs/topics/ci-cd.md
    - evidence-client/docs/contracts.md
    - evidence-client/docs/cutover.md
    - evidence-client/docs/input-routes.md
    - evidence-client/docs/input-validation.md
    - evidence-client/docs/overview.md
    - evidence-client/docs/qualification.md
    - evidence-client/docs/recording.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/os/ci-evidence.md
    - .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_6:
    - biscuit-icon/cli/tests/cli.rs
    - ci-planner/cli/tests/l1/prebuilt_smoke.rs
    - ci-planner/cli/tests/l1/wiring.rs
    - ci-planner/justfile
    - ci-planner/lib/src/host.rs
    - ci-planner/lib/src/inputs.rs
    - ci-planner/lib/src/inputs/recipes.rs
    - ci-planner/lib/src/inputs/scan.rs
    - ci-planner/lib/src/maintenance.rs
    - ci-planner/lib/src/maintenance/sync_recipe.rs
    - ci-planner/lib/src/policy.rs
    - ci-planner/lib/src/policy/package.rs
    - ci-planner/lib/src/selection/release.rs
    - ci-planner/lib/src/selection/scope.rs
    - ci-planner/lib/src/tables.rs
    - ci-planner/lib/tests/l1/inputs.rs
    - ci-planner/lib/tests/l1/main.rs
    - ci-planner/lib/tests/l1/maintenance.rs
    - ci-planner/lib/tests/l1/policy.rs
    - ci-planner/lib/tests/l1/recipes.rs
    - ci-planner/lib/tests/l1/selection.rs
    - ci-planner/lib/tests/l1/test_code.rs
    - ci-planner/lib/tests/l1/workspace_audit.rs
    - ci-planner/tests/fixtures/example/case.json
    - ci-planner/tests/fixtures/example/change.patch
    - ci-planner/tests/fixtures/example/replay.py
    - claudine/lib/build.rs
    - claudine/lib/src/composition/inventory.rs
    - claudine/lib/src/composition/inventory/tests.rs
    - claudine/lib/src/composition/inventory/walk.rs
    - claudine/lib/src/composition/schema/bundle.rs
    - claudine/lib/tests/l1/claudine_schemas_embedded.rs
    - claudine/lib/tests/l1/installed_registration.rs
    - claudine/lib/tests/l1/tts_phase5_contract.rs
    - scripts/Cargo.toml
    - tools/test-toolkit/Cargo.toml
    - tools/test-toolkit/tests/ci_workflow_contracts.rs
    - tools/test-toolkit/tests/just_recipes/main.rs
    - tools/test-toolkit/tests/kache_recipe_contracts.rs
docs_updated_during_phase_6:
    - .github/ci/README.md
    - .github/ci/schemas/README.md
    - CLAUDE.md
    - ci-planner/README.md
    - ci-planner/docs/operations.md
    - ci-planner/docs/overview.md
    - docs/cicd/test-inputs.md
    - docs/distribution.md
    - docs/topics/ci-cd.md
docs_created_during_phase_6: []
skills_files_updated_during_phase_6:
    - .claude/skills/just/SKILL.md
    - .claude/skills/rust-devops/ci-cd.md
    - .claude/skills/rust-testing/ci-execution.md
source_files_during_phase_7:
    - .github/ci/candidate-misses.toml
    - .github/workflows/ci.yml
    - ci-planner/cli/src/main.rs
    - ci-planner/cli/tests/l1/wiring.rs
    - ci-planner/lib/src/adapter.rs
    - ci-planner/lib/src/selection/test_code.rs
    - ci-planner/lib/src/selection/test_code/shipped.rs
    - ci-planner/lib/tests/l1/candidates.rs
    - ci-planner/lib/tests/l1/main.rs
    - ci-planner/lib/tests/l1/test_code.rs
    - scripts/ci-rollup-candidates-tests.rs
    - scripts/ci-rollup-candidates.rs
    - scripts/ci-rollup-tests.rs
    - scripts/ci-rollup.rs
    - scripts/ci/fixtures/candidate-selection/candidate-selection.json
    - tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_7:
    - .github/ci/README.md
    - CLAUDE.md
    - ci-planner/docs/operations.md
    - ci-planner/docs/overview.md
    - docs/cicd/schema-versions.md
    - docs/topics/ci-cd.md
    - evidence-client/docs/input-validation.md
docs_created_during_phase_7: []
skills_files_updated_during_phase_7:
    - .claude/skills/os/ci-evidence.md
    - .claude/skills/rust-devops/ci-cd.md
source-code:
    - .gitattributes
    - .github/ci/candidate-misses.toml
    - .github/ci/schemas/contract.json
    - .github/workflows/_package-ci.yml
    - .github/workflows/_wsl-ci.yml
    - .github/workflows/ci.yml
    - Cargo.lock
    - Cargo.toml
    - biscuit-icon/cli/tests/cli.rs
    - ci-planner/cli/src/main.rs
    - ci-planner/cli/tests/l1/prebuilt_smoke.rs
    - ci-planner/cli/tests/l1/wiring.rs
    - ci-planner/justfile
    - ci-planner/lib/Cargo.toml
    - ci-planner/lib/build.rs
    - ci-planner/lib/src/adapter.rs
    - ci-planner/lib/src/adapter/checkout.rs
    - ci-planner/lib/src/adapter/resolve.rs
    - ci-planner/lib/src/apply.rs
    - ci-planner/lib/src/context.rs
    - ci-planner/lib/src/context/framing.rs
    - ci-planner/lib/src/decisions.rs
    - ci-planner/lib/src/host.rs
    - ci-planner/lib/src/inputs.rs
    - ci-planner/lib/src/inputs/recipes.rs
    - ci-planner/lib/src/inputs/scan.rs
    - ci-planner/lib/src/lib.rs
    - ci-planner/lib/src/maintenance.rs
    - ci-planner/lib/src/maintenance/sync_recipe.rs
    - ci-planner/lib/src/notes.rs
    - ci-planner/lib/src/notes/command.rs
    - ci-planner/lib/src/policy.rs
    - ci-planner/lib/src/policy/package.rs
    - ci-planner/lib/src/projection.rs
    - ci-planner/lib/src/projection/outcome.rs
    - ci-planner/lib/src/projection/owners.rs
    - ci-planner/lib/src/request.rs
    - ci-planner/lib/src/selection.rs
    - ci-planner/lib/src/selection/anchors.rs
    - ci-planner/lib/src/selection/builds.rs
    - ci-planner/lib/src/selection/cells.rs
    - ci-planner/lib/src/selection/changes.rs
    - ci-planner/lib/src/selection/portability.rs
    - ci-planner/lib/src/selection/readers.rs
    - ci-planner/lib/src/selection/release.rs
    - ci-planner/lib/src/selection/schedule.rs
    - ci-planner/lib/src/selection/scope.rs
    - ci-planner/lib/src/selection/test_code.rs
    - ci-planner/lib/src/selection/test_code/shipped.rs
    - ci-planner/lib/src/tables.rs
    - ci-planner/lib/tests/l1/adapter.rs
    - ci-planner/lib/tests/l1/admission.rs
    - ci-planner/lib/tests/l1/candidates.rs
    - ci-planner/lib/tests/l1/context.rs
    - ci-planner/lib/tests/l1/decisions.rs
    - ci-planner/lib/tests/l1/inputs.rs
    - ci-planner/lib/tests/l1/lint_credit.rs
    - ci-planner/lib/tests/l1/main.rs
    - ci-planner/lib/tests/l1/maintenance.rs
    - ci-planner/lib/tests/l1/notes.rs
    - ci-planner/lib/tests/l1/policy.rs
    - ci-planner/lib/tests/l1/portability.rs
    - ci-planner/lib/tests/l1/projection.rs
    - ci-planner/lib/tests/l1/recipes.rs
    - ci-planner/lib/tests/l1/reference.rs
    - ci-planner/lib/tests/l1/selection.rs
    - ci-planner/lib/tests/l1/test_code.rs
    - ci-planner/lib/tests/l1/workspace_audit.rs
    - ci-planner/tests/fixtures/example/case.json
    - ci-planner/tests/fixtures/example/change.patch
    - ci-planner/tests/fixtures/example/replay.py
    - claudine/lib/build.rs
    - claudine/lib/src/composition/inventory.rs
    - claudine/lib/src/composition/inventory/tests.rs
    - claudine/lib/src/composition/inventory/walk.rs
    - claudine/lib/src/composition/schema/bundle.rs
    - claudine/lib/tests/l1/claudine_schemas_embedded.rs
    - claudine/lib/tests/l1/installed_registration.rs
    - claudine/lib/tests/l1/tts_phase5_contract.rs
    - evidence-client/cli/src/capture.rs
    - evidence-client/cli/src/producers.rs
    - evidence-client/cli/src/readers.rs
    - evidence-client/cli/tests/l1/activation.rs
    - evidence-client/cli/tests/l1/capture.rs
    - evidence-client/cli/tests/l1/compatibility.rs
    - evidence-client/justfile
    - evidence-client/lib/src/activation.rs
    - evidence-client/lib/src/contracts.rs
    - evidence-client/lib/src/contracts/attempt_proof.rs
    - evidence-client/lib/src/contracts/cell_record.rs
    - evidence-client/lib/src/contracts/command.rs
    - evidence-client/lib/src/contracts/command_record.rs
    - evidence-client/lib/src/contracts/migration_journal.rs
    - evidence-client/lib/src/contracts/original.rs
    - evidence-client/lib/src/contracts/parse.rs
    - evidence-client/lib/src/contracts/pointers.rs
    - evidence-client/lib/src/contracts/promotion_boundary.rs
    - evidence-client/lib/src/contracts/test_filter.rs
    - evidence-client/lib/src/failure_reports/reconcile.rs
    - evidence-client/lib/src/git_inputs/identity.rs
    - evidence-client/lib/src/git_inputs/identity/v1.rs
    - evidence-client/lib/src/git_inputs/just.rs
    - evidence-client/lib/src/git_inputs/just/closure.rs
    - evidence-client/lib/src/git_inputs/just/graph.rs
    - evidence-client/lib/src/git_inputs/just/lexer.rs
    - evidence-client/lib/src/git_inputs/just/model.rs
    - evidence-client/lib/src/git_inputs/just/parse.rs
    - evidence-client/lib/src/git_inputs/just/shell.rs
    - evidence-client/lib/src/git_inputs/just/v1.rs
    - evidence-client/lib/src/git_inputs/mod.rs
    - evidence-client/lib/src/git_inputs/policy.rs
    - evidence-client/lib/src/git_inputs/routes.rs
    - evidence-client/lib/src/git_inputs/routes/cfg.rs
    - evidence-client/lib/src/git_inputs/routes/facts.rs
    - evidence-client/lib/src/git_inputs/routes/index.rs
    - evidence-client/lib/src/git_inputs/routes/manifest.rs
    - evidence-client/lib/src/git_inputs/routes/predicate.rs
    - evidence-client/lib/src/git_inputs/routes/refine.rs
    - evidence-client/lib/src/git_inputs/routes/tokens.rs
    - evidence-client/lib/src/git_inputs/routes/tree.rs
    - evidence-client/lib/src/hosted.rs
    - evidence-client/lib/src/inbox/payload.rs
    - evidence-client/lib/src/keys.rs
    - evidence-client/lib/src/migration/export.rs
    - evidence-client/lib/src/migration/import.rs
    - evidence-client/lib/src/pending.rs
    - evidence-client/lib/src/pending/manifest.rs
    - evidence-client/lib/src/plan_contract.rs
    - evidence-client/lib/src/plan_contract/cells.rs
    - evidence-client/lib/src/plan_contract/fields.rs
    - evidence-client/lib/src/plan_contract/maintenance.rs
    - evidence-client/lib/src/plan_contract/refined.rs
    - evidence-client/lib/src/plan_contract/reporting.rs
    - evidence-client/lib/src/plan_contract/selectors.rs
    - evidence-client/lib/src/plan_contract/support.rs
    - evidence-client/lib/src/plan_contract/validate.rs
    - evidence-client/lib/src/promotion.rs
    - evidence-client/lib/src/qualification/commands.rs
    - evidence-client/lib/src/qualification/decision.rs
    - evidence-client/lib/src/qualification/execution.rs
    - evidence-client/lib/src/qualification/lineage.rs
    - evidence-client/lib/src/qualification/lookup.rs
    - evidence-client/lib/src/qualification/maintenance.rs
    - evidence-client/lib/src/qualification/mod.rs
    - evidence-client/lib/src/qualification/plan.rs
    - evidence-client/lib/src/qualification/plan/environment.rs
    - evidence-client/lib/src/qualification/plan/reporting.rs
    - evidence-client/lib/src/qualification/resolve.rs
    - evidence-client/lib/src/recording.rs
    - evidence-client/lib/src/recording/capture.rs
    - evidence-client/lib/src/recording/capture/session.rs
    - evidence-client/lib/src/recording/observe.rs
    - evidence-client/lib/src/recording/public_proof.rs
    - evidence-client/lib/src/recording/retry.rs
    - evidence-client/lib/src/recording/staged.rs
    - evidence-client/lib/src/retention/classify.rs
    - evidence-client/lib/tests/l1/activation.rs
    - evidence-client/lib/tests/l1/attempt_proofs.rs
    - evidence-client/lib/tests/l1/capture.rs
    - evidence-client/lib/tests/l1/certify_attempt.rs
    - evidence-client/lib/tests/l1/command_records.rs
    - evidence-client/lib/tests/l1/common/files.rs
    - evidence-client/lib/tests/l1/common/mod.rs
    - evidence-client/lib/tests/l1/differential.rs
    - evidence-client/lib/tests/l1/evaluate.rs
    - evidence-client/lib/tests/l1/execution.rs
    - evidence-client/lib/tests/l1/failure_reports.rs
    - evidence-client/lib/tests/l1/generations.rs
    - evidence-client/lib/tests/l1/hosted.rs
    - evidence-client/lib/tests/l1/inbox.rs
    - evidence-client/lib/tests/l1/input_boundaries.rs
    - evidence-client/lib/tests/l1/input_identity.rs
    - evidence-client/lib/tests/l1/input_manifests.rs
    - evidence-client/lib/tests/l1/input_routes.rs
    - evidence-client/lib/tests/l1/just_closure.rs
    - evidence-client/lib/tests/l1/just_recipes.rs
    - evidence-client/lib/tests/l1/keys.rs
    - evidence-client/lib/tests/l1/lint_credit.rs
    - evidence-client/lib/tests/l1/main.rs
    - evidence-client/lib/tests/l1/maintenance_evidence.rs
    - evidence-client/lib/tests/l1/migration.rs
    - evidence-client/lib/tests/l1/parity.rs
    - evidence-client/lib/tests/l1/plan_contract.rs
    - evidence-client/lib/tests/l1/plan_generations.rs
    - evidence-client/lib/tests/l1/plan_transport.rs
    - evidence-client/lib/tests/l1/promotion.rs
    - evidence-client/lib/tests/l1/qualification.rs
    - evidence-client/lib/tests/l1/qualified_observations.rs
    - evidence-client/lib/tests/l1/recording.rs
    - evidence-client/lib/tests/l1/release.rs
    - evidence-client/lib/tests/l1/robustness.rs
    - evidence-client/tests/fixtures/just/capture.py
    - evidence-client/tests/fixtures/parity/manifest.json
    - evidence-client/tests/fixtures/parity/v-cell-filter-kind-alone.json
    - evidence-client/tests/fixtures/parity/v-cell-filter-kind-unknown.json
    - evidence-client/tests/fixtures/parity/v-cell-test-filter-l2.json
    - evidence-client/tests/fixtures/parity/v-cell-test-filter-test-code-browser.json
    - evidence-client/tests/fixtures/parity/v-cell-test-filter-test-code-l1.json
    - evidence-client/tests/fixtures/parity/v-cell-test-filter-test-code-l2.json
    - evidence-client/tests/fixtures/parity/v-cell-test-filter-test-code-lint.json
    - evidence-client/tests/fixtures/parity/v-cell-test-filter-test-input-browser.json
    - evidence-client/tests/fixtures/parity/v-cell-test-filter-test-input-l1.json
    - evidence-client/tests/fixtures/parity/v-cell-test-filter-test-input-l2.json
    - evidence-client/tests/fixtures/parity/v-graph-retry-across-filter-kind.json
    - evidence-client/tests/fixtures/parity_program.py
    - evidence-client/tests/fixtures/policy/gate-input-policy-v1.json
    - just/ci-local.just
    - just/devops.just
    - schemas/ci-evidence.yaml
    - scripts/Cargo.toml
    - scripts/ci-push-test-tool.rs
    - scripts/ci-push/capture.rs
    - scripts/ci-push/documents.rs
    - scripts/ci-push/evidence.rs
    - scripts/ci-push/integration/evidence_fixture.rs
    - scripts/ci-push/integration/parity.rs
    - scripts/ci-push/mod.rs
    - scripts/ci-push/planner.rs
    - scripts/ci-push/review.rs
    - scripts/ci-push/tests/activation.rs
    - scripts/ci-push/tests/capture.rs
    - scripts/ci-push/tests/documents.rs
    - scripts/ci-push/tests/orchestration.rs
    - scripts/ci-rollup-advisory-tests.rs
    - scripts/ci-rollup-candidates-tests.rs
    - scripts/ci-rollup-candidates.rs
    - scripts/ci-rollup-tests.rs
    - scripts/ci-rollup.rs
    - scripts/ci/cell_contract.py
    - scripts/ci/completion.py
    - scripts/ci/evidence_cutover.py
    - scripts/ci/fixtures/candidate-selection/candidate-selection.json
    - scripts/ci/fixtures/command-record/macos-lint.json
    - scripts/ci/fixtures/pre-push/plans/plan-macos-companion-only.json
    - scripts/ci/fixtures/pre-push/plans/plan-macos-executing.json
    - scripts/ci/fixtures/pre-push/plans/plan-macos-two-packages.json
    - scripts/ci/fixtures/pre-push/plans/plan-wsl-absent.json
    - scripts/ci/fixtures/pre-push/plans/plan-wsl-executing.json
    - scripts/ci/fixtures/pre-push/plans/plan-wsl-reused.json
    - scripts/ci/fixtures/resolved-plan/refined-plan-cases.json
    - scripts/ci/gate-input-policy.json
    - scripts/ci/hosted_observations.py
    - scripts/ci/local_evidence.py
    - scripts/ci/observation_notes.py
    - scripts/ci/plan-generation.sh
    - scripts/ci/plan_fixtures.py
    - scripts/ci/real_planner.py
    - scripts/ci/reuse_validation.py
    - scripts/ci/schema.py
    - scripts/ci/seed.py
    - scripts/ci/test_ci_local.py
    - scripts/ci/test_ci_planner_launcher.py
    - scripts/ci/test_completion.py
    - scripts/ci/test_cross_check.py
    - scripts/ci/test_evidence_client.py
    - scripts/ci/test_evidence_reuse.py
    - scripts/ci/test_hosted_observations.py
    - scripts/ci/test_local_evidence.py
    - scripts/ci/test_resolved_plan.py
    - scripts/ci/test_reuse_validation.py
    - scripts/ci/test_schema.py
    - scripts/ci/test_seed.py
    - scripts/ci/test_setup_ci_planner.py
    - scripts/cross-check.sh
    - tools/evidence-store/api/openapi.yaml
    - tools/evidence-store/cli/capture-parity.ts
    - tools/evidence-store/cli/inventory.ts
    - tools/evidence-store/src/contracts/evidence.ts
    - tools/evidence-store/src/contracts/validate.ts
    - tools/evidence-store/tests/fixtures/parity/collection-hosted-fail.canonical
    - tools/evidence-store/tests/fixtures/parity/collection-hosted-fail.json
    - tools/evidence-store/tests/fixtures/parity/collection-hosted-pass.canonical
    - tools/evidence-store/tests/fixtures/parity/collection-hosted-pass.json
    - tools/evidence-store/tests/fixtures/parity/loader-trailing-whitespace.json
    - tools/evidence-store/tests/fixtures/parity/loader-whitespace-only.txt
    - tools/evidence-store/tests/fixtures/parity/manifest.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-filter-kind-alone.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-filter-kind-unknown.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-test-filter-l2.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-test-filter-test-code-browser.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-test-filter-test-code-l1.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-test-filter-test-code-l2.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-test-filter-test-code-lint.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-test-filter-test-input-browser.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-test-filter-test-input-l1.json
    - tools/evidence-store/tests/fixtures/parity/v-cell-test-filter-test-input-l2.json
    - tools/evidence-store/tests/fixtures/parity/v-graph-retry-across-filter-kind.json
    - tools/evidence-store/tests/node/contracts-robustness.test.ts
    - tools/evidence-store/tests/node/inventory.test.ts
    - tools/test-toolkit/Cargo.toml
    - tools/test-toolkit/src/bin/backend-proof.rs
    - tools/test-toolkit/src/evidence.rs
    - tools/test-toolkit/src/lib.rs
    - tools/test-toolkit/tests/backend_requirements.rs
    - tools/test-toolkit/tests/ci_workflow_contracts.rs
    - tools/test-toolkit/tests/just_recipes/main.rs
    - tools/test-toolkit/tests/kache_recipe_contracts.rs
    - tree-hugger/lib/src/blast_radius/mod.rs
    - tree-hugger/lib/src/blast_radius/repository.rs
    - tree-hugger/lib/src/blast_radius/snapshot.rs
    - tree-hugger/lib/src/blast_radius/tests_report.rs
    - tree-hugger/lib/src/change/compare.rs
    - tree-hugger/lib/src/package/references/config.rs
    - tree-hugger/lib/src/package/references/inventory.rs
    - tree-hugger/lib/src/package/references/mod.rs
    - tree-hugger/lib/src/package/references/resolver.rs
    - tree-hugger/lib/src/package/references/rust.rs
    - tree-hugger/lib/src/package/references/rust/facts.rs
    - tree-hugger/lib/src/package/references/rust/listing.rs
    - tree-hugger/lib/src/package/references/rust/placement.rs
    - tree-hugger/lib/src/package/references/test_walk.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/lib/tests/l1/resolution_rust.rs
    - tree-hugger/lib/tests/l1/snapshot.rs
documentation:
    - .github/ci/README.md
    - .github/ci/schemas/README.md
    - CLAUDE.md
    - ci-planner/README.md
    - ci-planner/docs/dependencies.md
    - ci-planner/docs/installation.md
    - ci-planner/docs/operations.md
    - ci-planner/docs/overview.md
    - ci-planner/docs/plan-reuse.md
    - docs/cicd/evidence.md
    - docs/cicd/schema-versions.md
    - docs/cicd/test-inputs.md
    - docs/dependencies.md
    - docs/distribution.md
    - docs/topics/ci-cd.md
    - evidence-client/README.md
    - evidence-client/docs/anchors.md
    - evidence-client/docs/cli.md
    - evidence-client/docs/contracts.md
    - evidence-client/docs/cutover.md
    - evidence-client/docs/dependencies.md
    - evidence-client/docs/failure-reports.md
    - evidence-client/docs/fixtures.md
    - evidence-client/docs/hosted.md
    - evidence-client/docs/input-identity.md
    - evidence-client/docs/input-routes.md
    - evidence-client/docs/input-validation.md
    - evidence-client/docs/overview.md
    - evidence-client/docs/promotion.md
    - evidence-client/docs/qualification.md
    - evidence-client/docs/recording.md
    - tools/evidence-store/docs/contract-inventory.md
    - tree-hugger/docs/blast-radius.md
completed-phase: 7
implemented: true
---

# Change-aware CI scope

## Summary and Definition of Done

Implement the [functional specification](./spec.md). `ci-planner` learns which Rust files only tests compile, runs just the affected tests for them on pull requests, credits verified local lint, compares Just recipes by what they execute, and reports (without acting on) a smaller selection for shipped changes. Full coverage is restored after merge.

The spec has five phases. This plan uses seven, because the consumers of partial results must be complete before the planner writes the first one:

| Plan phase | Spec phase | Result |
| --- | --- | --- |
| 1. Input routes and recipe interpretation | 1 | Two pure, tested libraries; no selection or identity change |
| 2. Identity cutover and plan generations | 1 | Refined identities in both readers; generations 14 and 15 |
| 3. Partial-result consumers | 2 | Every runner, listing, audit and evidence reader handles a filtered cell in any tier |
| 4. Test-only selection and restoration | 2 | Narrowing switched on for pull requests |
| 5. Local lint credit | 3 | Linux passes, then native passes for portable packages |
| 6. Just triggers, script registration, acceptance | 4 | The example replay meets the spec |
| 7. Candidate source selection and closure | 5 | Advisory report; documents and skills agree with the code |

The work is done when all of the following are observable:

- A pull request that changes only test code plans the affected tests, Linux lint, and no compile check of consumers. A mixed file, an unresolved route, or an incomplete search plans affected binaries or the ordinary package, and the plan says why.
- A filtered result satisfies only the same package, environment, tier, selection kind, exact tree and exact filter. No full, release, recovery or post-merge plan contains a `test-code` filter.
- A narrowed pull request merged on the identical tree and base still runs the ordinary Linux cells of each reduced package under `notes`. Under `r2` each environment recomputes from its own anchor.
- Python and Rust return the same identity bytes for the same committed inputs. A test edit in `darkmatter` leaves the identity of `darkmatter-lsp` unchanged.
- A qualifying lint pass is credited with its native environment shown. Companions, the archive-path guard and maintenance syntax checks still execute.
- `just example-replay` in `ci-planner/` reproduces the frozen example: no `check` cell, `claudine-gen` L2, `darkmatter` browser or `schematic` cell; exact `claudine-gen` L1 filter; every difference from 22 executing cells explained per cell in the log.
- `just reference-replay` passes with the original Python captures unmodified.
- Every topic page, skill and `CLAUDE.md` rule touched by the change describes the landed behavior.

### How to run this plan

- Tasks in one wave are independent and may run concurrently. A wave starts after the previous wave's tasks are complete.
- Record progress in `./implementation-log.md` under `## Phase N`, including each measurement a task names.
- Nothing in this plan triggers a hosted run, changes the evidence authority, publishes a release, or edits a pin. Those are deployment steps after the review.
- Work a human may want to judge is built, relied on, and listed in [Items for the review](#items-for-the-review).

## Phase 1 — Input routes and recipe interpretation

Deliver the target index and the shared recipe comparison as pure libraries, with no production caller yet.

### Necessary Rules

These rules govern all seven phases.

1. **One implementation of routes and recipes, in `evidence-client`.** Both live under `evidence-client/lib/src/git_inputs/` as `routes/` and `just/`. Evidence: identity must classify files at an older commit, so the evidence reader needs the code; `ci-planner/lib/Cargo.toml` already depends on `evidence-client`, and the reverse would be a cycle. `evidence-client` already links `toml` and `gix`. It gains no dependency on `tree-hugger` or `sniff`.

2. **Python delegates to Rust.** `local_evidence.py::gate_input_identity` stops hashing and asks the planner binary through a new subcommand, `ci-planner notes-helper`. The helper reads one JSON request per line on stdin and writes one JSON answer per line until end of input, so one process serves a whole verification. Evidence: a second Rust tokenizer and Just parser in Python could drift, and the spec demands byte-for-byte agreement; the scope job in `.github/workflows/ci.yml` already exports `BISCUIT_CI_PLANNER` (lines 657–675), and `scripts/ci/ci-planner.sh calc` resolves a binary for local callers. Python's `parse_just_recipes`, `just_recipe_closure`, `just_sources_at_ref`, `just_gate_inputs` and the `LS_TREE_BATCH` loop are deleted.

3. **The observation publisher receives identities from the scope job.** `publish-observations` in `ci.yml` has no planner or Rust toolchain. The scope job writes `gate-input-identities.json`, one identity per planned cell (including the maintenance identities of `hosted_observations.py::maintenance_gate_identity`), beside the plan artifact. `hosted_observations.py publish` takes `--identities FILE`, refuses a file whose head or plan digest differs, and records no observation for a cell the file omits. This costs one small file; building a planner in that job would cost minutes.

4. **A strict test-only predicate.** The route index evaluates `cfg` expressions as a tree. A module or item *requires* test when its expression is `test`, an `all(...)` with at least one requiring member, or an `any(...)` whose every member requires test. Everything else, including `any(test, unix)`, `not(...)` and `cfg_attr`-controlled items, admits a non-test build. The existing `cfg_test` in `ci-planner/lib/src/inputs/scan.rs` accepts any bracket naming `test` and keeps its behavior for the reader scan.

5. **What the route index follows.** From each target root it follows `mod`, `#[path]`, `include!`, `include_str!` and `include_bytes!`, with literal paths and `concat!(env!("CARGO_MANIFEST_DIR"), "…")`. Every other argument form, a `mod` or include produced by a macro, an unreadable file, and an unbalanced token stream mark that target `incomplete` with a named reason. Target kinds: `lib`, `bin`, `test`, `example`, `bench`, build script and proc macro. Only `test` targets and items requiring `cfg(test)` are test routes; all other kinds are shipped. An `include_str!` of a non-Rust file is a leaf and is classified the same way.

6. **Manifests come from the commit.** `routes/manifest.rs` reads `Cargo.toml` files from the committed tree with `toml`: workspace members and exclusions, targets, auto-discovery (`autobins`, `autotests`, …), `edition`, `required-features`, features, workspace dependency inheritance, `[target.*]` tables, and `[package.metadata.ci.tests]`. `cargo metadata` cannot describe a historical tree without a checkout. A conformance test compares the head index with `cargo metadata` for every workspace package.

7. **Classification is per consuming package and per file.** The result for `(package, file)` is `Shipped`, `TestOnly`, `NotCompiled`, or `Unknown(reason)`. A file is `TestOnly` when every route in every target of that package is a test route and none of the package's targets is incomplete. An incomplete target makes each file it could reach `Unknown`: files under the package directory, and files outside it that any workspace target routes to.

8. **A target disabled everywhere.** A test target creates no requirement when its `required-features` are not all enabled by the package's CI feature set in any tier. The CI set is derived from `[package.metadata.ci.tests]` (`features`, `all-features`, tiers) by the planner's existing policy reader. `prompt-tests` is the known case.

9. **Recipe interpretation is a parser over committed text.** The scope job has no `just`, and running `just` could evaluate backticks. `git_inputs/just/` parses imports (including `import?`), `mod`, aliases, settings, assignments, `export`, parameters and defaults, dependencies (before and after `&&`) with arguments, attributes, linewise bodies and shebang bodies. Its unit tests compare it with `just --dump --dump-format json` over frozen fixtures under `evidence-client/tests/fixtures/just/`, copied from this repository's `justfile` and `just/*.just` at planning HEAD plus one file per syntax form.

10. **What a recipe contributes.** For each gate, start from the policy's entry recipes and resolve in the scope where each name is defined: later definitions and the root file override imported ones exactly as `just` does under `allow-duplicate-recipes` and `allow-duplicate-variables`; `mod` recipes stay in their own scope (`util::name`).
    - **Included:** the resolved recipe's header, parameters, defaults, dependencies and body bytes; every attribute except the ignored list below, unknown ones too; every setting of its module; every exported variable; every variable referenced by an included line or another included variable, with its expression text.
    - **Ignored:** `group`, `doc` and `private` attributes, `_`-prefix visibility, comment lines outside bodies, blank lines outside bodies, unused recipes, aliases, imports and non-exported variables, and `#` lines in a linewise body where `set ignore-comments` is on.
    - **Kept:** every line of a shebang body, and `#` lines of a linewise body otherwise, since `just` passes them to the shell.

11. **Nested calls.** Inside a body, `just NAME`, `just MODULE::NAME`, and the same after `exec`, `@`, `eval "$(`, `$(`, `&&`, `||`, `;` and `|` add that recipe. A call with `--justfile`, `-f`, `-d` or a preceding `cd` in the same line, or with a recipe name containing `$`, `{{`, or a glob, is dynamic. A dynamic call, parse failure, missing import, or unresolved name includes the complete bytes of every Just file in the import graph for that gate. Evidence that this keeps the gain: at planning HEAD the lint closure has 4 recipes and the test closure 20, none has a dynamic call, and the example changes none of them.

12. **Algorithm version lives in the policy file.** `scripts/ci/gate-input-policy.json` moves to `schema_version: 2` with a new member `"identity_algorithm": 2`. `GateInputPolicy::from_bytes` accepts only version 2 in production. The hashed text begins with the line `gate-input/v2`, so no old digest can equal a new one. Digests use `biscuit_hash::sha256_hash_bytes`.

13. **Frozen version-1 corpora stay replayable.** `evidence-client/tests/fixtures/qualification/` and the differential corpus were captured from retired Python and cannot be regenerated from HEAD. The version-1 matcher moves unchanged to `git_inputs/just/v1.rs`, compiled only under the existing `test-fixtures` feature, and the replay installs a frozen copy of the version-1 policy through `policy::install_for_replay`. Nextest gives each test its own process, so the override cannot leak. The Python v1 tests in `test_evidence_reuse.py::JustRecipeIdentityTests` are replaced by delegation tests.

14. **Exclusions and additions.** A cell's identity covers the package's existing `input_paths` and gate globals, minus each *individual dependency file* that is `TestOnly` for its owner, not compiled by this cell's package, and not covered by a required path, plus every compiled file outside `input_paths`. The cell's own package directory is never reduced. Required paths are manifests, `Cargo.lock`, build scripts, `source-inputs`, embeds, shared modules and archive includes. The verifier recomputes exclusions at both commits; the plan's list is compared with the head recomputation, and a difference refuses equivalence.

15. **Fallback in identity.** An `Unknown` classification keeps the file. A missing Git object returns the existing `InputIdentity::Unproved`, which denies equivalence.

16. **Plan generations 14 and 15.** Generation 14 replaces 12 as the default and 15 replaces 13 for an `active` activation, once for the whole feature. 12 and 13 become the readable predecessors; 10 and 11 stay readable and writable on request because the reference replay requests 10. All new fields and all new selection exist only from 14, so captured plans stay byte-identical. Later phases extend the same unreleased pair.

17. **New plan fields.**

    | Field | Where | Meaning |
    | --- | --- | --- |
    | `filter_kind` | filtered cell and row | `test-input` or `test-code`; required with `test_filter`, forbidden without it |
    | `selectors` | filtered cell and row | sorted, unique `{binary_id, match, test}`; `match` is `exact`, `family` or `binary`; `test` is absent for `binary` |
    | `input_exclusions`, `input_additions` | package entry | sorted repository-relative files from rule 14 |
    | `reductions` | plan | sorted `{package, environment, gate, state, reasons}`; `state` is `filtered` or `omitted` |
    | `reduced_packages` | plan | sorted packages whose Linux work was reduced |
    | `restored` | plan | packages a verified run receipt sent back to ordinary Linux scope |
    | `native_lint` | Linux lint cell of a pull request | per supplier environment, `eligible` or a named refusal |
    | `supplied_by` | cell evidence | native environment of a credited lint pass |

    `test_filter` is derived text: validators rebuild it from `selectors` and refuse a mismatch.

18. **Selector text.** `exact` renders `test(=NAME)`; `family` renders `(test(=NAME) | test(/^NAME::/))` with regex metacharacters escaped; both are intersected with `binary_id(=ID)`. `binary` renders `binary_id(=ID)`. In `=` forms, `\`, `)` and `,` are escaped as nextest requires. Terms are joined with ` | `, wrapped in parentheses and intersected with the tier expression in one `-E`. A selector containing `'`, a control character or a newline widens to its binary, because `_wsl-ci.yml` passes the filter in a single-quoted literal.

19. **Expression limit: 16,384 bytes.** Windows caps a command line at 32,767 characters and the archive wrapper, tier expression and build arguments share it. Over the limit, all named tests of that cell widen to their binaries. Still over it, the package returns to ordinary selection. The existing `AREA_ROW_SET_BUDGET` and `TOTAL_ROW_SET_BUDGET` checks follow the same order before they fail.

20. **Planner snapshots.** `ci-planner/lib/src/host.rs` gains a `SourceTree` trait (sorted file list, read by path) and `Tools::source_tree(revision)`, whose default answer is `Unavailable`. Production wraps sniff's `CommittedTreeSnapshot`; a worktree preview reads tracked and nonignored files and is already `Unpublishable::WorktreePreview`. The corpus replay keeps the default and so takes ordinary scope.

21. **Tree Hugger entry point.** Add `tree_hugger::blast_radius::snapshot::analyze(SnapshotRequest) -> SnapshotReport`. It takes two committed package views, the changed paths, and depth. It reuses `PackageInventory::capture_base`, `compare_units`, `pair_moves` and `package_references_with_tests`, and reads no live disk, ignore file, configuration or cache. The report adds the crate-root and module facts and `callers_uncertain` that are crate-private today. `ci-planner` depends on it with `default-features = false, features = ["lang-rust"]` and passes depth 3.

22. **Implementation digest.** `ci-planner/lib/build.rs` adds the directories `evidence-client/lib/src/git_inputs`, `tree-hugger/lib/src` and `tree-hugger/lib/queries`; the files `tree-hugger/lib/Cargo.toml`, `scripts/ci/gate-input-policy.json`, and `sniff/lib/src/filesystem/git/committed_tree.rs`; and the `Cargo.lock` stanzas of `tree-sitter` and `tree-sitter-rust`.

23. **No git writes to the repository.** Fixtures that need commits create them in temporary repositories with fixed identities and dates. Implementers leave committing to the run's orchestrator and never bypass signing.

### Tasks

#### Wave 1 — independent foundations

- [x] **Baseline capture**
    - Run `just test` and `just reference-replay` in `ci-planner/`, `just test` in `evidence-client/`, and `python3 scripts/ci/suite_runner.py` for `test_evidence_reuse.py`, `test_local_evidence.py` and `test_reuse_validation.py`, in parallel.
    - Record counts, failures present before the change, and durations in the log.
- [x] **Source tree view**
    - Define `GitTreeView` in `git_inputs/routes/tree.rs` over the existing `GitObjects` trait, with batch blob reads and a per-process cache keyed by blob ID.
    - Risk: a full index reads about 7,200 Rust files. Reading each blob once per process bounds two commits that share most blobs.
- [x] **Recipe parser**
    - Implement rule 9 in `git_inputs/just/{lexer,model,parse}.rs` with located problems.
    - Create the fixture corpus and the conformance test against `just --dump`.
    - Complexity: Just strings (raw, cooked, indented triple forms, backticks), line continuations and `{{ }}` inside bodies.

#### Wave 2 — interpretation (needs wave 1)

- [x] **Committed manifests**
    - Implement rule 6 and its `cargo metadata` conformance test.
    - Risk: workspace globs, renamed dependencies and `path` overrides. Each has a fixture.
- [x] **Recipe closure**
    - Implement rules 10 and 11 as `resolve(graph, entries) -> Closure`, where `Closure` is `Refined(lines)` or `Whole { files, reason }`.
    - Test each included, ignored and kept item with one edit from a real fixture. Include a shebang edit, a `#` data line in a script, an exported unused variable and an unknown attribute.

#### Wave 3 — the index (needs wave 2)

- [x] **Route index**
    - Implement rules 4, 5 and 7 in `git_inputs/routes/{tokens,cfg,index}.rs`. Take the tokenizer approach from `scan.rs`; leave that file untouched.
    - Return for every file its routes, each with package, target, kind, module path, and requiring `cfg`.
- [x] **Repository examples**
    - Assert the spec's three examples on frozen miniature copies: `tiny.png` is shipped for `biscuit-terminal-cli`; `composition/schema/tests.rs` is test-only for `claudine`; `parity_helpers.rs` is test-only for both `biscuit-terminal` and `biscuit-visualized`.
    - Add mixed file, `cfg(any(test, unix))`, `cfg(all(test, unix))`, nested test module, `#[path]` outside the package, shared fixture included by a benchmark, and macro-generated `mod`.

#### Wave 4 — measurement (needs wave 3)

- [x] **Index timing**
    - Add a developer-only `just route-index REV` recipe in `evidence-client/` that prints counts and elapsed time.
    - Record release-build time for HEAD and for HEAD plus its parent. Required: under 30 seconds for two commits. Over that, tokenize files in parallel with a sorted merge, which leaves output unchanged, and record the new time.

### Validation checkpoint

- `just test` and `just lint` pass in `evidence-client/`; conformance tests cover all 86 packages and every Just fixture.
- No production caller exists yet: `just reference-replay` and the identity corpora are unchanged.

## Phase 2 — Identity cutover and plan generations

### Rules for this phase

- The identity change, both readers and the policy version land together. No state exists in which Python and Rust use different algorithms.
- Generation mirrors move in one change: `schema.py`, `evidence_client::contracts`, `plan_contract` version sets, `qualification/plan.rs::PlanGeneration`, `ci-planner/lib/src/projection/owners.rs`, `scripts/ci-push/documents.rs`, `ci-rollup.rs`, the literals in `ci.yml`, `cross-check.sh` and `ci-local.just`, the pre-push and resolved-plan fixtures, and `contract.json` regenerated with `python3 scripts/ci/schema.py`.
- Hosted scope requests 14 only when the installed planner's compatibility document lists it as writable, and otherwise 12. No planner pin exists today, so CI builds the branch's planner; this check keeps a later, older pin working at ordinary scope.

### Tasks

#### Wave 1

- [x] **Policy version 2**
    - Apply rule 12 to the JSON, `policy.rs` and `MEMBERS`. Update the planning context and the compatibility fields that carry the policy version.
    - Python loads the same file only for tables it still uses, and refuses any version but 2.
- [x] **Frozen version 1**
    - Apply rule 13. Both corpora replay with zero changed expectations.
- [x] **Generation bump**
    - Add 14 and 15 with every field of rule 17 defined, validated in Rust and Python, and mirrored in the `tools/evidence-store` validator where it reads cells.
    - New fields are written empty or absent until the phase that fills them. Filters remain L1-only in this phase.

#### Wave 2 (needs wave 1)

- [x] **Refined identity**
    - Replace `gate_entries` with the closure of rule 10, and apply rules 14 and 15 in `identity.rs`. Keep `ls-tree` lines as the unit of hashing.
    - Update every caller: `qualification/{lookup,commands,resolve,maintenance}.rs`, `promotion.rs`, `recording/staged.rs`, `migration/import.rs`. Migration imports never credit a version-1 digest.
- [x] **Plan exclusions**
    - The planner writes `input_exclusions` and `input_additions` from the same library at head. `input_paths`, build keys, dependency discovery and native prerequisites read only the unrefined list.

#### Wave 3 (needs wave 2)

- [x] **Notes helper**
    - Add `ci-planner notes-helper` with the `identity` request `{commit, package, gate, plan_digest, paths, additions, exclusions}` and answers `{identity}` or `{unproved, reason}`. Unknown members, a second value on a line, or a wrong type answer with a located error and end the process with status 2.
    - Python starts it once, closes it at exit, and treats a crash, a missing answer or a nonzero status as "no equivalence".
- [x] **Published identities**
    - Implement rule 3 in `ci.yml`, `hosted_observations.py` and its tests, plus the workflow contract in `ci_workflow_contracts.rs`.

#### Wave 4 (needs wave 3)

- [x] **Boundary tests**
    - In temporary repositories, assert through both readers: a `darkmatter`-shaped test edit changes only its owner; a shared helper edit changes both consumers; a test file that becomes shipped changes the identity without a byte change; an embedded image edit changes the identity; a missing object denies equivalence; the example's Just edits change nothing; a used variable, an execution attribute, and a `_test` body edit change every test gate.
- [x] **Phase documents**
    - Update `evidence-client/docs/{input-identity,contracts,overview,cli}.md`, `docs/cicd/schema-versions.md`, `docs/cicd/evidence.md`, `ci-planner/docs/{overview,plan-reuse,dependencies}.md`, `.github/ci/README.md`, `.github/ci/schemas/README.md`, and the `rust-devops` skill.

### Validation checkpoint

- `just test` passes in `ci-planner/` and `evidence-client/`; `just _test repo-deps` and `just _test test-toolkit` pass; the Python suites of Phase 1's baseline plus `test_schema.py`, `test_resolved_plan.py`, `test_hosted_observations.py` and `test_ci_local.py` pass.
- `just reference-replay` passes. Expected differences are Rust-owned amendments in `lib/tests/l1/reference.rs`, each labeled schema or selection.
- `just ci-local --plan` prints a generation-14 plan for this branch.

## Phase 3 — Partial-result consumers

The planner still writes only today's Linux L1 `test-input` filters. This phase makes every consumer accept a filtered cell in L1, L2 and browser, tested with hand-built plans.

### Rules for this phase

- **Each recipe takes its own cell's filter.** `_tier_filter` in `just/devops.just` reads `BISCUIT_TEST_NARROW` in the L1, L2 and browser arms and intersects it with the tier expression. `_test_l2` and `_test_browser` follow `_test`: `--no-tests=fail` when narrowed, and the variable unset before nextest starts so children never see it.
- **Listing proves membership.** `completion.py` checks each `selectors` entry against the expected listing: `exact` needs that name, `family` needs the name or a `NAME::` case, `binary` needs a nonempty binary. One missing member fails even when others match. The listing uses the same features, build and filter as the run.
- **Kind is part of the key.** `InputDescriptor::Narrowed` in `evidence-client/lib/src/keys.rs` gains `kind`, as does `Selection::Tests` in `attempt_proof.rs`. A stored record without a kind reads as `test-input`, so it can never satisfy a `test-code` cell.
- **Cross-host credit stays with `test-input`.** `test-code` requires the same environment. WSL2 requires a verified relocated archive for both.
- **A record names its native environment.** `capture begin` and `recording.rs` accept `--native-environment` when no cell exists for that environment, bound to the planned cell the result may satisfy. This closes a gap found while planning: a macOS run of a Linux `test-input` cell cannot be recorded for `r2` today, since `scripts/ci-push/capture.rs::selection` binds only host-environment cells.
- **A partial result never becomes full.** Certification, promotion, readiness and check-cell satisfaction refuse any observation with a filter.

### Tasks

#### Wave 1

- [x] **Recipe filters**
    - Edit `just/devops.just` (`_tier_filter`, `_test`, `_test_l2`, `_test_browser`, `_expected_manifest`) and pass `selectors` into the expected manifest.
    - Tests: contract tests in `test-toolkit`, plus a small fixture crate run through each recipe with a parameterized test, an empty match and one missing selector. L2 and browser fixtures must not take window focus.
- [x] **Contract validators**
    - Lift the L1-only rule for `test-code` from generation 14 in `schema.py`, `plan_contract/{reporting,cells}.rs`, `contracts/original.rs`, `qualification/plan/reporting.rs`, `schemas/ci-evidence.yaml` and `tools/evidence-store/src/contracts/validate.ts`. `test-input` stays Linux L1 only.
    - Replace the parity fixture `v-cell-test-filter-l2.json` with one case per tier and kind.
- [x] **Evidence kind**
    - Carry `kind` through `keys.rs`, `lookup.rs`, `resolve.rs`, `execution.rs`, `promotion.rs`, `pointers.rs`, `promotion_boundary.rs`, `cell_record.rs`, `attempt_proof.rs`, `inbox/payload.rs`, `migration/import.rs`, `pending*`, `recording/*`, `hosted.rs`, and the retry identities in `original.rs`, `lineage.rs`, `recording/retry.rs`, `observation_notes.py` and `schema.py`.
    - Risk: a missed site silently drops the kind. Make the Rust field non-optional so the compiler lists every constructor.

#### Wave 2 (needs wave 1)

- [x] **Hosted dispatch**
    - Pass the filter, kind and selectors to every tier in `_package-ci.yml` (list, capture, run, verify), `_wsl-ci.yml`, `cell_contract.py` and the row projection in `ci-planner/lib/src/projection/rows.rs`. Update the pinned contracts.
- [x] **Local execution**
    - `just/ci-local.just` selects the filter by package, environment *and* tier in place of one per package, runs narrowed L2, and prints a browser cell as not run locally, as today. Update `scripts/ci-push/capture.rs`, `scripts/cross-check.sh` and `seed.py`.
- [x] **Completion and audit**
    - Add the membership check to `completion.py`. Show kind, affected tests and `reductions` in `ci-rollup.rs`, including a tier with no remaining row.
- [x] **Native recording**
    - Add the native-environment binding and test the macOS-for-Linux `test-input` record end to end through the local store.

#### Wave 3 (needs wave 2)

- [x] **Refusal matrix**
    - Table-driven tests: each of package, environment, tier, kind, tree and filter changed alone refuses credit; a full cell and a check cell refuse partial evidence; a full pass satisfies a full request; the existing `test-input` cross-host credit still holds.
- [x] **Phase documents**
    - Update `docs/cicd/{test-inputs,evidence,schema-versions}.md` and `evidence-client/docs/{qualification,recording,contracts,hosted,promotion}.md`.

### Validation checkpoint

- The Phase 2 checks pass again, with `test_completion.py` and `just test` in `tools/evidence-store/`.
- A hand-built generation-14 plan with narrowed L1, L2 and browser cells runs on this host, produces complete records, and fails after one selector is misspelled.

## Phase 4 — Test-only selection and restoration

### Rules for this phase

- **When narrowing applies.** The event is `pull_request`, the diff is a complete base-to-head comparison, both snapshots are available, and the plan is generation 14 or later. `--all`, release, recovery, anchor, push and dispatch requests never narrow. `ci:all-os` narrows on all four environments.
- **Change inventory.** Additions and edits classify at head, deletions at base, renames at both. A file's effective class for a package is the strongest over both sides: `Shipped`, then `Unknown`, then `TestOnly`.
- **Per-package outcome.** Any `Shipped` or `Unknown` change gives that package ordinary selection. An `Unknown` owner also gives ordinary selection to every possible consumer. A package whose changes are all `TestOnly` narrows on its own, whatever happens to other packages.
- **Per change and per target.** Each changed file yields one of three outcomes per consuming target, and the union is taken only afterwards:

    | Outcome | Condition | Work |
    | --- | --- | --- |
    | Tests | Every unit changed is accounted for; every reached test is `Placed`; no limit, skip, parse recovery, name-only match or uncertain caller | `exact` or `family` selectors |
    | Binaries | The compiling targets are known, and any condition above fails, or the change is file-level, a move, or a deleted test, or no test was reached | `binary` selector for each compiling head target, in every tier it can contribute to |
    | Package | The targets are incomplete, or a removed target has no head target with the same name and kind | Ordinary selection with compile checks |

- **Parameterized tests.** `#[rstest]`, and any attribute macro on a test other than `#[test]` and `#[tokio::test]`, uses `family`. A macro that Tree Hugger does not recognize as a test leaves the change in the *Binaries* row.
- **Tiers.** L1 is planned when a selected test or binary belongs to it. L2 and browser are planned when a selected name matches the tier's name rule, or a selected binary is built by that tier's features and contains a name matching the rule. A `cfg` on a selected test other than `test` widens it to its binary.
- **Lint.** Linux lint stays for every narrowed package.
- **Shared modules outside a package directory.** Tree Hugger's scope is one package directory, so a consumer reaching the file from outside gets the *Binaries* row.
- **Combining.** One cell per key. A full tier absorbs filters; a `binary` selector absorbs tests of that binary; `test-code` absorbs `test-input`. A `test-input` selector joins only the Linux L1 cell. Companions, the archive guard, compile requirements and consumer checks merge as today, and the reverse-dependency compile decision is made after the merge.
- **Time limit.** Analysis has a 240-second wall-clock budget checked between packages. Crossing it discards every narrow result, plans ordinary scope, and marks the selection unpublishable with a new `Unpublishable::AnalysisUnavailable`. Deterministic search limits widen with their own reason and stay publishable. No duration enters canonical output.
- **Run receipt version 2.** The scope job uploads `ci-validation-v2-{tree}-{base}-{head}` holding `{schema_version, tree, base, head, run_id, attempt, reduced_packages, digest}`. `digest` is SHA-256 of the canonical document without that member. `reduced_packages` comes from the selection before evidence, joined in Phase 5 by packages whose Linux lint a native pass satisfied.
- **Reading the receipt.** `reuse_validation.py` keeps its tree, base, prior-run and superseded-run checks, then downloads the body and requires matching name fields, digest and run ID, and an attempt no later than the successful run's. It includes the digest in `proof_digest`. Any failure gives ordinary Linux recovery. An empty list keeps today's shortcut.
- **Restoration.** A nonempty list is passed as `--reduced-packages-file FILE`, valid only with `--proven-event` and `--whole-run-proof`. The planner schedules `ubuntu-latest` as a separate full-anchor group filtered to those packages, leaves Linux out of the proven environments, and fills `restored`. A listed package missing at head is a plan error that falls back to ordinary Linux recovery.

### Tasks

#### Wave 1

- [x] **Snapshot analysis**
    - Implement rule 21 in `tree-hugger/lib/src/blast_radius/snapshot.rs`. Order all output by path and position. Test that an untracked file, an ignore rule and a changed checkout leave the report unchanged, and that thread count does too.
- [x] **Planner snapshots**
    - Implement rule 20 and the dependency and digest changes of rules 21 and 22. Add a test that changing one Tree Hugger query changes the digest.
- [x] **Receipt writer and reader**
    - Implement the version-2 receipt in `reuse_validation.py`, its workflow steps and `test_reuse_validation.py`. Version 1 grants no Linux omission.

#### Wave 2 (needs wave 1)

- [x] **Change classification**
    - Add `ci-planner/lib/src/selection/changes.rs`, mapping the change inventory and both route indexes to per-package classes. Feed `scope.rs` so test-only files leave `source_ids` and `reverse_dependents`. Source paths in the ordinary branch are unchanged.
- [x] **Test selection**
    - Add `ci-planner/lib/src/selection/test_code.rs` for the outcome table, tier assignment, selector building and the limit of rule 19.
- [x] **Restoration scope**
    - Add the option, the restored group in `scope.rs`, `schedule.rs` and `anchors.rs`, and `validate_resolved_plan` checks that Linux is never both proven and restored.

#### Wave 3 (needs wave 2)

- [x] **Cell merging**
    - Extend `cells.rs::merge_narrowed_reader` and the evidence filter rules. Fill `reductions` and `reduced_packages` before evidence is applied.
- [x] **Enable narrowing**
    - Connect the new selection for generation 14 and later. Print each package's outcome and reason in the scope summary and `just ci-local --plan`.

#### Wave 4 (needs wave 3)

- [x] **Boundary fixtures**
    - Temporary-repository tests for: mixed file, new target, deleted test, cross-package rename, removed binary, disabled `prompt-tests` target, helper used by several tests, one unresolved change beside a successful search, each widening condition, time limit, over-long expression, `ci:all-os`, partial path list, and a Linux `test-input` with macOS `test-code` in one package.
    - One cell carrying a helper selection, a document reader and a maintenance check retains all three.
- [x] **Restoration tests**
    - Identical tree with nonempty, empty, absent, old, edited and wrong-attempt receipts; a dropped browser tier is restored in full; restored packages reach schedule, build, dispatch and coverage audit; `paused` credits nothing; `r2` recomputes from anchors and never inherits a partial pass.
- [x] **Phase documents**
    - Update `ci-planner/docs/{overview,plan-reuse,operations,dependencies}.md`, `docs/cicd/{test-inputs,evidence,schema-versions}.md`, `docs/dependencies.md`, `tree-hugger/docs/blast-radius.md`, the `tree-hugger` and `rust-devops` skills, and the CI sections of `CLAUDE.md`. `docs/cicd/test-inputs.md` gets a Mermaid flow and one worked example per outcome.

### Validation checkpoint

- All Phase 3 checks and `just test` in `tree-hugger/` pass; `just reference-replay` passes.
- On this branch, `ci-planner select` over a synthetic one-assertion commit in `darkmatter` plans one narrowed L1 per scheduled environment and Linux lint. Record analysis time per package in the log.

## Phase 5 — Local lint credit

### Rules for this phase

- **Linux first.** The existing command record (`local_activities` in `scripts/ci-push/evidence.rs`, `local_command` in `recording/capture.rs`) is the proof. Qualification adds the missing argument comparison: today the arguments are recorded and never compared. Package, inputs, target triple, toolchain, features, target kinds, `dev` profile, configuration and `-D warnings` must all match.
- **Notes carry the proof.** Git-note receipt version 3 adds a required `commands` list, sorted, of command records, empty when none passed. Versions 1 and 2 remain readable and grant no lint credit. `notes-helper` gains a `command` request, so Python asks the Rust qualifier and holds no lint rules.
- **Which notes refs are read.** For a Linux lint cell the reader checks `refs/notes/ci-local/ubuntu-latest`, `macos-latest` and `windows-latest`. `wsl2-ubuntu` is not a supplier: a native WSL2 run never proves that environment, so its records cannot be trusted for its label.
- **What always executes.** The archive-path guard, maintenance syntax checks, and any companion without its own qualifying result. The lint cell then remains as a checks-only cell with Clippy omitted.
- **Portable packages.** `ci-planner/lib/src/selection/portability.rs` compares the package and its workspace dependency closure on the supplier triple and `x86_64-unknown-linux-gnu`. Every `cfg` predicate in compiled files, test targets included, must evaluate to the same known value on both; `[target.*]` tables must select the same dependencies and features. A build script, an unknown `cfg`, an incomplete route or a difference refuses with a reason naming the file and predicate. Registry crates are compared by locked version, source and enabled features. A `cfg!` macro is treated like the attribute.
- **Pull requests only.** `native_lint` is written only for that event. Every other plan refuses a non-Linux lint record.
- **Labels.** Accepted native credit sets `supplied_by`. The plan and run report print, for example, `lint satisfied by macos-latest (local)`. The stored record is not altered.
- **Restoration.** The receipt writer adds each package credited by a native pass to `reduced_packages`, so an identical-tree push schedules its Linux lint.

### Tasks

#### Wave 1

- [x] **Argument comparison**
    - Extend `qualification/commands.rs::invocation_mismatch` with typed refusals, and test one changed flag, feature, target kind, profile, toolchain, wrapper setting and incomplete run at a time.
- [x] **Portability analysis**
    - Implement the comparison and its reasons over fixture packages: portable; Linux-only `cfg`; target-specific dependency; portable package with a non-portable dependency; build script; custom `cfg`.
- [x] **Receipt version 3**
    - Update `schema.py`, `contracts/original.rs`, `observation_notes.py`, their fixtures and version constants.

#### Wave 2 (needs wave 1)

- [x] **Linux credit**
    - Connect command proofs under `notes` through the hook, receipt, helper and scope job. Under `r2` use the activation decision and existing verified path; under `paused` grant nothing.
- [x] **Native capture**
    - Record a Mac or Windows lint pass with Phase 3's native-environment binding in `scripts/ci-push/{mod,evidence}.rs`, `capture.rs` and `recording.rs`. Schedule no lint cell for that environment.

#### Wave 3 (needs wave 2)

- [x] **Native credit**
    - Join eligibility and record in Rust qualification and `cells.rs`, set `supplied_by`, and render it in `ci-rollup.rs` and `just ci-local --plan`.
- [x] **Post-merge lint**
    - Extend the receipt list and test that an identical-tree push schedules Linux lint for a credited portable package and for a refused one.

#### Wave 4 (needs wave 3)

- [x] **Portable count**
    - Print the count and reasons with a developer recipe, `just lint-portability`, and record them in the log. A rough planning script found 15 of 86; differences from it need no correction.
- [x] **Phase documents**
    - Correct the hosted-only statements in `evidence-client/docs/qualification.md` and `docs/cicd/evidence.md`, and the command record description in `docs/cicd/schema-versions.md`. Update `evidence-client/docs/recording.md`, the `os` and `rust-devops` skills, and add the lint exception to `CLAUDE.md`'s evidence rule.

### Validation checkpoint

- Tests cover: a Linux pass credited; mismatched flags refused; a failed companion still scheduled; the archive guard still executing; a portable Mac pass labeled and credited; a non-portable one refused with a named reason.
- `just test` in `ci-planner/` and `evidence-client/`, `just _test repo-deps`, and the receipt and observation Python suites pass.

## Phase 6 — Just triggers, script registration, acceptance

### Rules for this phase

- **Same comparison everywhere.** Triggers call Phase 1's `resolve` on both snapshots and compare the closures. `Whole`, a missing recipe on either side, or unavailable snapshots keep the broad trigger.
- **Distribution.** For `just/distribution.just`, the entry is the recipe registered for the `distribution` suite in `tables/suite_registry.json` (`distribution-test`). Equal closures drop the `repo-deps` owner trigger for that path.
- **Test audit.** For `tools/test-audit/justfile`, the entries are the wrappers `typecheck` and `test`. Equal closures drop the `test-toolkit` trigger for that file alone. Other paths under `tools/test-audit/` keep the prefix trigger.
- **Independent roles stay.** `.github/` prefixes, `ARCHIVE_GUARD_OWN_INPUTS` (including `tools/test-toolkit/justfile`) and package-directory ownership are evaluated separately and are not narrowed.
- **Declaration.** `just-recipes` joins `CI_TEST_FIELDS`. Every entry needs exactly `path`, `binary`, `test` and `recipes`. The path must be a tracked Just file, the binary a test target of the declaring package, the test a name found in that binary at head, and the recipes nonempty and present. A malformed entry is an invalid-policy error; a stale but well-formed one keeps the broad trigger with a reason. The declaration removes only that test's read of that path; its other reads remain.
- **The `just_recipes` binary.** Add `tools/test-toolkit/tests/just_recipes/main.rs`. Tests obtain recipe bodies through `just --dump --dump-format json`, which runs no recipe, and drop comment lines from linewise bodies.

    | Moves in | From | Declared recipes |
    | --- | --- | --- |
    | `install_recipe_enables_image_feature` | `biscuit-icon/cli/tests/cli.rs` | `install` in `biscuit-icon/justfile` |
    | `notification_recipes_keep_their_background_cli_contract` | `claudine/lib/tests/l1/tts_phase5_contract.rs` | `_speak`, `_say` and `_play_background` in `just/notify.just` |
    | `just_commit_is_deterministic_under_ci` | `ci_workflow_contracts.rs` | `commit` in `justfile` |
    | `an_archive_consumer_hands_native_programs_native_paths` | `ci_workflow_contracts.rs` | `_ci_build_verify` in `just/devops.just` |
    | the six recipe tests | `kache_recipe_contracts.rs` | `install-kache` (three tests), `_ensure-kache` (two), `kache-status` (one), all in `justfile` |
    | `justfile_carries_no_stale_kache_policy_text` | `kache_recipe_contracts.rs` | none: it reads arbitrary text, so any edit selects it |

    Tests that also read workflows, sidecars or Rust sources stay where they are, as do tests that execute recipes.
- **The image-feature check** finds the `cargo install` command line of the `install` recipe and requires `--features image` among its arguments. A comment or another recipe holding the flag does not satisfy it.
- **Script registration.** `ci-planner/lib/src/maintenance/sync_recipe.rs` registers `scripts/sync-recipe.sh` with one `ubuntu-latest` lint gate, `bash -n scripts/sync-recipe.sh`, and no cases. `scripts/Cargo.toml` claims it. Supporting inputs are the sweep suite's list without `_wsl-ci.yml`.
- **Example fixture.** `ci-planner/tests/fixtures/example/` holds:
    - `change.patch`: the difference between `d16b27b5d` and the tree from `git merge-tree --write-tree -X theirs d16b27b5d 23bf50dd0`, with `claudine/cli/tests/prompts/shipped_implement_router.rs` deleted as on the branch, and `scripts/ci/affected_scope.py` and `scripts/ci/test_affected_scope.py` left out. The three modify/delete conflicts are the only ones that remain under `-X theirs`.
    - `case.json`: source revisions, base tree, resulting tree, policy date, event, exclusions, and the required, executing and accepted-gap cells.
- **Example replay.** `just example-replay` takes the working files' tree through a temporary index, applies the patch with `--3way` in a temporary repository, commits both sides there, and plans a pull request with no evidence or bans. `--record` rewrites `case.json`. It is a developer recipe and no CI job runs it, because it needs the full source tree; hermetic tests cover each rule.

### Tasks

#### Wave 1

- [x] **Owner triggers**
    - Extend `suite_owner_paths` and its call in `scope.rs`. Test a comment, group and doc edit (no trigger) and a command, dependency and attribute edit (trigger) for both files.
- [x] **Recipe declarations**
    - Parse `just-recipes` in the package policy reader and apply it in the test-input scan, including a change in an imported file.
- [x] **Register script**
    - Add the suite and claim together: `policy/suites.rs::ownership_problems` refuses every plan once the record file exists unclaimed. Add tests parallel to sweep's, leaving `repo_deps()` and its fixtures alone, and check `test_ci_local.py`'s sweep plans for the second lint attachment.
- [x] **Move text tests**
    - Create the binary, move the tests, and delete each original in the same change. Add a negative test for the image flag in a comment.

#### Wave 2 (needs wave 1)

- [x] **Declare readers**
    - Add the declarations to `tools/test-toolkit/Cargo.toml` and test that an unrelated recipe edit selects none, a declared one selects its test, and a deleted recipe selects it.
- [x] **Example replay**
    - Build the fixture and recipe, record the case, and assert the spec's acceptance bullets in code.
    - Write a per-cell table in the log explaining every difference from 22. A required check is never removed to reach the figure.

#### Wave 3 (needs wave 2)

- [x] **Phase documents**
    - Update `docs/cicd/test-inputs.md` (roles, declarations, worked example), `.github/ci/README.md`, `.github/ci/schemas/README.md`, `ci-planner/docs/{overview,operations}.md`, and the `rust-testing`, `just` and `rust-devops` skills.

### Validation checkpoint

- `just example-replay` meets every acceptance bullet and runs twice with identical output.
- A script-only edit to `sync-recipe.sh` plans one checks-only Linux lint cell with no Cargo work.
- `just test` in `ci-planner/`, `biscuit-icon/` and `claudine/`, and `just _test test-toolkit` pass.

## Phase 7 — Candidate source selection and closure

### Rules for this phase

- **Separate document.** `ci-planner select --candidate-out FILE` writes `candidate-selection.json`, `schema_version` 1, keyed by plan digest and head. For each shipped package it lists environment, tier, binary, candidate tests, search limits and the selection after widening, using Phase 4's outcome table. The plan and its digest do not mention it.
- **Its own budget.** Candidate analysis has 120 seconds, separate from Phase 4's limit. Crossing it, or any analysis failure, writes `unavailable` with a reason per package and has no effect on publication of the plan.
- **Shape of the comparison.** `ci-rollup summarize --candidate-selection FILE` joins the document with result slices of the same plan and build, and places each failed test in one state:

    | State | Meaning |
    | --- | --- |
    | inside candidates | the search named the test |
    | caught by widening | outside the candidates, inside the final selection |
    | possible miss | outside the final selection |
    | confirmed miss | a possible miss that a reviewed entry attributes to the change |
    | not comparable | missing report, unsupported target, unexecuted test, build failure, or no per-test detail |

- **Reviewed causes.** `.github/ci/candidate-misses.toml` (`schema_version = 1`) holds entries with `run`, `package`, `environment`, `gate`, `binary`, `test`, `cause` and `attributed` (true or false). It starts empty. An entry matching nothing in the run is ignored by the report.
- **Advisory by construction.** The scope step and the summary step both use `continue-on-error`, the artifact is uploaded beside `ci-evidence-advisory`, no job is added, and no reader outside `ci-reporting` opens the file.

### Tasks

#### Wave 1

- [x] **Candidate document**
    - Implement the option and writer. Test that enabling it leaves plan bytes identical, and that unavailable analysis is explicit.
- [x] **Miss ledger**
    - Implement the TOML reader in `ci-rollup.rs` with located errors. A malformed ledger prints its error in the report and suppresses "confirmed" labels only.

#### Wave 2 (needs wave 1)

- [x] **Report section**
    - Render the comparison after the evidence coverage section, with counts for each state and unavailable packages listed by name. Test every state, including a shipped edit with a failure outside the final selection.
- [x] **Workflow wiring**
    - Add the option, artifact and summary argument to `ci.yml`, with contract tests for `continue-on-error` and for `ci-gate` having no dependency on it.

#### Wave 3 (needs wave 2)

- [x] **Promotion conditions**
    - Document in `ci-planner/docs/operations.md` what a future proposal must show: how silent gaps are found (a new function in `simplified-schema` at `5a62dca7d` reached no test and reported no limit), how callers in other packages are counted, and how macOS failures are covered when no post-merge run sees them. Name no feature or fix.
- [x] **Drift pass**
    - Read each page listed in earlier phases against the code. Check comments and doc comments of every changed symbol. Confirm no `docs/` page names this feature, and run the caller-skill publication check for each area whose `docs/use-skills/` changed.
- [x] **Whole-change verification**
    - In parallel groups: `just lint` and `just test` in `ci-planner/`, `evidence-client/`, `tree-hugger/`, `biscuit-icon/` and `claudine/`; `just _test repo-deps` and `just _test test-toolkit`; `tools/evidence-store` tests; all `scripts/ci/test_*.py` suites; `just reference-replay`; `just example-replay`.
    - Run `just cross-check ci-planner --os windows --mode native` the same for `evidence-client`, and both packages with `--os wsl`, the rig leg that supplies Linux evidence. A rig that cannot be reached is recorded in the log as unverified for that OS, with the command to run later.
    - Record `git show origin/main:.github/ci/ci-planner-pin.json` (absent at planning time) and the output of `evidence_client.py authority` for the deployment notes.

### Validation checkpoint

- Every bullet in [Summary and Definition of Done](#summary-and-definition-of-done) and every row of the spec's boundary table has a named passing test or recorded output in the log.

## Input Robustness Matrix

This feature adds or changes six readers. **Default outcome: a located error that names the file and field, with no partial acceptance.** The exceptions are the last column.

| Reader | Location | When the input is refused |
| --- | --- | --- |
| Gate-input policy v2 | `policy.rs::from_bytes` | Hard error |
| `just-recipes` metadata | planner package policy reader | Hard error for shape; broad trigger for stale content |
| Plan fields of rule 17 | `plan_contract`, `schema.py`, `validate.ts` | Hard error |
| Run receipt v2 | `reuse_validation.py` and the planner's list reader | Ordinary Linux recovery |
| Git-note receipt v3 | `schema.py`, `contracts/original.rs` | No credit; the cell stays scheduled |
| Miss ledger | `ci-rollup.rs` | Error shown in the report; confirmed labels suppressed |

Committed manifests (rule 6) and Just files (rule 9) are source inputs, not configuration. An unreadable one yields `Unknown` or `Whole` with its reason.

### Field shapes

Test these once per field validator. Fields that share a validator share its rows.

| Shape | Outcome | Exceptions |
| --- | --- | --- |
| Absent | Refused when required | `selectors` and `filter_kind` absent is valid without `test_filter`; `just-recipes` absent means no declarations; `kind` absent in a stored evidence record reads as `test-input` |
| Explicit null | Refused | TOML has no null |
| Wrong type, whole field | Refused | none |
| Wrong type, one list element | Refused, pointing at the element | none |
| Wrong type, every element | Refused, pointing at the first | none |
| Empty list or string | Refused for `selectors`, `recipes`, `path`, `binary`, `test`, `cause` | An empty `reduced_packages`, `commands`, `input_exclusions` or `reductions` is valid and means none |
| Unsorted or duplicate list | Refused for plan and receipt lists | `recipes` is a set: order is free, duplicates refused |
| Unknown member | Refused | none |

### Document shapes

Test these once per loader.

| Shape | JSON (`load_strict`, `loads_strict`) | TOML |
| --- | --- | --- |
| Duplicate key | Refused | Refused by the parser |
| Trailing content | Refused | Refused |
| Unsupported `schema_version` | Refused | Refused |
| Format-specific syntax | `NaN`, a lone surrogate, and a float where an integer is required are refused | A dotted key and an inline table equal to the ordinary form are accepted |
| Not UTF-8, over the size limit | Refused | Refused |

### How to test

- Test in process at each reader's public function. Start the CLI once per reader, only to show that its error reaches stderr with the right exit status.
- Start from one real, valid fixture. Each cell of the matrix makes one edit to it, and an unedited control row must pass, so a refusal cannot come from an unrelated defect.
- Add the readers' rows in the phase that lands them: policy and plan fields in Phase 2, run receipt in Phase 4, note receipt in Phase 5, `just-recipes` in Phase 6, ledger in Phase 7.
- Before each checkpoint, search the changed readers for `#[serde(default)]`, `Option<T>` that merges absent with null, `filter_map(.. as_str())`, `unwrap_or_default()`, `.ok()`, and Python `.get(key) or default`. Each hit is replaced by a located refusal or matches an exception above.
- A review finding on one cell of this matrix must list the state of every other cell in the same row and column.

## Risks and how the plan contains them

| Risk | Containment |
| --- | --- |
| A test-only file is wrongly classified and shipped code goes unchecked | Strict `cfg` predicate; any incomplete target yields `Unknown`; both snapshots count; full Linux suites after merge |
| The search misses a caller without reporting a limit | Zero reached tests always widens to binaries; post-merge restoration runs the full suite |
| Partial evidence leaks into a full requirement | Kind and filter are in the key and proof; one refusal test per attribute; consumers land before the writer |
| The new identity makes stored evidence unusable | Intended: old digests are incomparable, exact-tree evidence keeps working, and records are not deleted |
| The scope job slows down | Per-blob cache, index shared by identity and selection, fixed budgets, times in the log |
| The parser disagrees with `just` | Conformance test against `just --dump`; anything unrecognized includes whole files |
| Analysis code changes but a published selection is reused | Rule 22 adds the linked sources and grammar versions to the digest |

## Items for the review

The implementation completes all of these. They are choices a human may want to look at afterwards:

- Python delegates identity and lint qualification to the planner binary (rule 2), in place of a second implementation.
- The example fixture is replayed by a developer recipe and not by CI, since it needs the full source tree.
- Registry crates are compared by locked version and features when deciding lint portability. A registry crate whose own code differs by target could in principle change what lint reports; Linux lint after the merge catches it.
- The number of portable packages, and whether it repays the exception's complexity.
- The per-cell explanation of the example's executing count against the estimate of 22.
- Any OS leg recorded as unverified in Phase 7.