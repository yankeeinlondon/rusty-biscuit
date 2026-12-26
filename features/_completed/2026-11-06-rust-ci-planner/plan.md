---
kind: plan
total_phases: 6
created: 2026-11-19
status: planned
phase: 7
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
- ci-planner/tests/fixtures/reference/capture.py
- ci-planner/tests/fixtures/reference/harness.py
- ci-planner/tests/fixtures/reference/manifest.json
- ci-planner/tests/fixtures/reference/cases/
- ci-planner/tests/fixtures/reference/blobs/
- scripts/ci/test_affected_scope.py
docs_updated_during_phase_1:
- docs/topics/ci-cd.md
- docs/cicd/test-inputs.md
- .github/ci/README.md
docs_created_during_phase_1:
- ci-planner/tests/fixtures/reference/README.md
skills_files_updated_during_phase_1:
- .claude/skills/rust-devops/ci-cd.md
packages:
- repo-deps
- ci-planner
- ci-planner-cli
- evidence-client
- biscuit-hash
- sniff
- evidence-client-cli
- test-toolkit
- claudine-catalog-types
- '@rusty-biscuit/evidence-store'
source_files_during_phase_2:
- Cargo.toml
- biscuit-hash/lib/src/lib.rs
- biscuit-hash/lib/src/xx.rs
- scripts/ci-build.rs
- sniff/lib/src/filesystem/repo/detection.rs
- sniff/lib/src/filesystem/repo/mod.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/canonical.rs
- evidence-client/lib/src/canonical/value.rs
- evidence-client/lib/src/plan_contract.rs
- evidence-client/lib/src/plan_contract/anchors.rs
- evidence-client/lib/src/plan_contract/builds.rs
- evidence-client/lib/src/plan_contract/cells.rs
- evidence-client/lib/src/plan_contract/fields.rs
- evidence-client/lib/src/plan_contract/inventory.rs
- evidence-client/lib/src/plan_contract/release.rs
- evidence-client/lib/src/plan_contract/reporting.rs
- evidence-client/lib/src/plan_contract/support.rs
- evidence-client/lib/src/plan_contract/validate.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/plan_contract.rs
- ci-planner/justfile
- ci-planner/lib/Cargo.toml
- ci-planner/lib/src/lib.rs
- ci-planner/lib/src/apply.rs
- ci-planner/lib/src/decisions.rs
- ci-planner/lib/src/diff.rs
- ci-planner/lib/src/discovery.rs
- ci-planner/lib/src/discovery/graph.rs
- ci-planner/lib/src/discovery/paths.rs
- ci-planner/lib/src/discovery/python.rs
- ci-planner/lib/src/doc.rs
- ci-planner/lib/src/error.rs
- ci-planner/lib/src/host.rs
- ci-planner/lib/src/inputs.rs
- ci-planner/lib/src/inputs/scan.rs
- ci-planner/lib/src/policy.rs
- ci-planner/lib/src/policy/baseline.rs
- ci-planner/lib/src/policy/environments.rs
- ci-planner/lib/src/policy/package.rs
- ci-planner/lib/src/policy/pyfmt.rs
- ci-planner/lib/src/policy/suites.rs
- ci-planner/lib/src/policy/toolchain.rs
- ci-planner/lib/src/projection.rs
- ci-planner/lib/src/projection/outcome.rs
- ci-planner/lib/src/projection/owners.rs
- ci-planner/lib/src/projection/rows.rs
- ci-planner/lib/src/request.rs
- ci-planner/lib/src/selection.rs
- ci-planner/lib/src/selection/anchors.rs
- ci-planner/lib/src/selection/builds.rs
- ci-planner/lib/src/selection/cells.rs
- ci-planner/lib/src/selection/readers.rs
- ci-planner/lib/src/selection/release.rs
- ci-planner/lib/src/selection/schedule.rs
- ci-planner/lib/src/selection/scope.rs
- ci-planner/lib/src/tables.rs
- ci-planner/lib/src/tables/suite_registry.json
- ci-planner/lib/tests/l1/main.rs
- ci-planner/lib/tests/l1/apply.rs
- ci-planner/lib/tests/l1/decisions.rs
- ci-planner/lib/tests/l1/diff.rs
- ci-planner/lib/tests/l1/discovery.rs
- ci-planner/lib/tests/l1/golden.rs
- ci-planner/lib/tests/l1/inputs.rs
- ci-planner/lib/tests/l1/policy.rs
- ci-planner/lib/tests/l1/projection.rs
- ci-planner/lib/tests/l1/reference.rs
- ci-planner/lib/tests/l1/selection.rs
- ci-planner/lib/tests/l1/test_layout.rs
- ci-planner/cli/Cargo.toml
- ci-planner/cli/src/main.rs
- ci-planner/cli/src/output.rs
- ci-planner/cli/src/policy_date.rs
- ci-planner/cli/tests/l1/main.rs
- ci-planner/cli/tests/l1/test_layout.rs
- ci-planner/cli/tests/l1/wiring.rs
docs_updated_during_phase_2:
- docs/dependencies.md
docs_created_during_phase_2:
- ci-planner/README.md
- ci-planner/docs/overview.md
skills_files_updated_during_phase_2:
- .claude/skills/os/windows-paths.md
- .claude/skills/os/SKILL.md
source_files_during_phase_3:
- ci-planner/lib/Cargo.toml
- ci-planner/lib/build.rs
- ci-planner/lib/src/lib.rs
- ci-planner/lib/src/context.rs
- ci-planner/lib/src/context/framing.rs
- ci-planner/lib/src/admission.rs
- ci-planner/lib/src/request.rs
- ci-planner/lib/src/selection.rs
- ci-planner/lib/src/apply.rs
- ci-planner/lib/src/projection.rs
- ci-planner/lib/tests/l1/main.rs
- ci-planner/lib/tests/l1/context.rs
- ci-planner/lib/tests/l1/admission.rs
- ci-planner/cli/src/main.rs
- ci-planner/cli/src/output.rs
- ci-planner/cli/tests/l1/wiring.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/document.rs
- evidence-client/lib/src/contracts/maintenance.rs
- evidence-client/lib/src/git_inputs/mod.rs
- evidence-client/lib/src/git_inputs/policy.rs
- evidence-client/lib/src/plan_contract.rs
- evidence-client/lib/src/plan_contract/transport.rs
- evidence-client/lib/src/plan_publication.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/storage/plans.rs
- evidence-client/lib/src/inbox.rs
- evidence-client/lib/src/inbox/manifest.rs
- evidence-client/lib/src/inbox/payload.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/provenance.rs
- evidence-client/lib/src/provenance/receipt.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/retention.rs
- evidence-client/lib/src/retention/plans.rs
- evidence-client/lib/src/retention/scan.rs
- evidence-client/lib/src/retention/classify.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/release/authorize.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/plan_transport.rs
- evidence-client/lib/tests/l1/plan_publication.rs
- evidence-client/lib/tests/l1/retention_plans.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/cli/src/inbox.rs
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/maintenance.rs
- schemas/ci-evidence.yaml
docs_updated_during_phase_3:
- evidence-client/docs/anchors.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/hosted.md
- evidence-client/docs/inbox.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/overview.md
- evidence-client/docs/promotion.md
- evidence-client/docs/release.md
- evidence-client/docs/retention.md
- evidence-client/docs/storage.md
- docs/cicd/schema-versions.md
- docs/dependencies.md
- ci-planner/README.md
- ci-planner/docs/overview.md
docs_created_during_phase_3:
- evidence-client/docs/plan-transport.md
- ci-planner/docs/plan-reuse.md
skills_files_updated_during_phase_3: []
source_files_during_phase_4:
- .github/actions/setup-ci-planner/action.yml
- .github/actions/setup-ci-planner/install.py
- .github/distribution/rollout.json
- .github/workflows/_area-ci.yml
- .github/workflows/_package-ci.yml
- .github/workflows/area-drift.yml
- .github/workflows/ci.yml
- .github/workflows/evidence-client-bootstrap.yml
- .github/workflows/evidence-ingest.yml
- .github/workflows/evidence-maintenance.yml
- .github/workflows/release-publication.yml
- Cargo.lock
- ci-planner/cli/src/main.rs
- ci-planner/cli/src/output.rs
- ci-planner/cli/tests/l1/wiring.rs
- ci-planner/lib/src/adapter.rs
- ci-planner/lib/src/adapter/resolve.rs
- ci-planner/lib/src/adapter/verification.rs
- ci-planner/lib/src/lib.rs
- ci-planner/lib/src/policy/toolchain.rs
- ci-planner/lib/src/tables.rs
- ci-planner/lib/src/tables/suite_registry.json
- ci-planner/lib/tests/l1/adapter.rs
- ci-planner/lib/tests/l1/main.rs
- ci-planner/lib/tests/l1/policy.rs
- ci-planner/lib/tests/l1/reference.rs
- ci-planner/lib/tests/l1/selection.rs
- ci-planner/tests/fixtures/reference/capture.py
- docs/deployment.yaml
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/plan_candidates.rs
- evidence-client/cli/src/release.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/plan_candidates.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/plan_contract/transport.rs
- evidence-client/lib/tests/l1/plan_transport.rs
- just/ci-local.just
- release-plz.toml
- scripts/Cargo.toml
- scripts/ci-build-archive-tests.rs
- scripts/ci-push/bucket.rs
- scripts/ci-push/capture.rs
- scripts/ci-push/documents.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/git.rs
- scripts/ci-push/host.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/integration/fixture.rs
- scripts/ci-push/integration/launcher.rs
- scripts/ci-push/integration/main.rs
- scripts/ci-push/integration/parity.rs
- scripts/ci-push/integration/push.rs
- scripts/ci-push/integration/workspace.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/planner.rs
- scripts/ci-push/review.rs
- scripts/ci-push/tests/activation.rs
- scripts/ci-push/tests/bucket.rs
- scripts/ci-push/tests/capture.rs
- scripts/ci-push/tests/git.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-push/tests/parity.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/cell_contract.py
- scripts/ci/ci-planner.sh
- scripts/ci/ci_planner_pin.py
- scripts/ci/companion_suites.py
- scripts/ci/distribution.py
- scripts/ci/evidence_cutover.py
- scripts/ci/fixtures/frozen_plans/completion/audit-rows.json
- scripts/ci/fixtures/frozen_plans/completion/biscuit-terminal-cli-l2.json
- scripts/ci/fixtures/pre-push/affected_scope_stub.py
- scripts/ci/fixtures/pre-push/policy/environments.json
- scripts/ci/fixtures/pre-push/workspace/cargo_metadata.py
- scripts/ci/fixtures/pre-push/workspace/metadata.json
- scripts/ci/real_planner.py
- scripts/ci/release_path.py
- scripts/ci/schema.py
- scripts/ci/seed.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_ci_planner_launcher.py
- scripts/ci/test_completion.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_distribution.py
- scripts/ci/test_evidence_reuse.py
- scripts/ci/test_hosted_observations.py
- scripts/ci/test_local_evidence.py
- scripts/ci/test_post_merge_report.py
- scripts/ci/test_release_path.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_seed.py
- scripts/ci/test_setup_ci_planner.py
- scripts/cross-check.sh
- scripts/distribution/build.sh
- scripts/distribution/test_inspect.py
- tools/test-toolkit/Cargo.toml
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
docs_updated_during_phase_4:
- .github/ci/README.md
- .github/ci/schemas/README.md
- ci-planner/README.md
- ci-planner/docs/overview.md
- ci-planner/docs/plan-reuse.md
- ci-planner/tests/fixtures/reference/README.md
- docs/cicd/schema-versions.md
- docs/cicd/test-inputs.md
- docs/dependencies.md
- docs/distribution.md
- docs/releases.md
- docs/topics/ci-cd.md
- evidence-client/docs/cli.md
- evidence-client/docs/hosted.md
- evidence-client/docs/plan-transport.md
- scripts/ci/fixtures/pre-push/README.md
docs_created_during_phase_4:
- ci-planner/docs/installation.md
- scripts/ci/fixtures/frozen_plans/README.md
skills_files_updated_during_phase_4:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_5:
- ci-planner/cli/src/main.rs
- ci-planner/cli/tests/l1/main.rs
- ci-planner/cli/tests/l1/wiring.rs
- ci-planner/justfile
- ci-planner/lib/src/context.rs
- ci-planner/lib/src/diff.rs
- ci-planner/lib/src/discovery.rs
- ci-planner/lib/src/discovery/graph.rs
- ci-planner/lib/src/inputs.rs
- ci-planner/lib/src/inputs/scan.rs
- ci-planner/lib/src/lib.rs
- ci-planner/lib/src/policy.rs
- ci-planner/lib/src/policy/baseline.rs
- ci-planner/lib/src/policy/environments.rs
- ci-planner/lib/src/policy/package.rs
- ci-planner/lib/src/policy/suites.rs
- ci-planner/lib/src/policy/toolchain.rs
- ci-planner/lib/src/projection.rs
- ci-planner/lib/src/request.rs
- ci-planner/lib/src/selection.rs
- ci-planner/lib/src/selection/anchors.rs
- ci-planner/lib/src/selection/builds.rs
- ci-planner/lib/src/selection/cells.rs
- ci-planner/lib/src/selection/readers.rs
- ci-planner/lib/src/selection/release.rs
- ci-planner/lib/src/selection/schedule.rs
- ci-planner/lib/src/selection/scope.rs
- ci-planner/lib/src/tables.rs
- ci-planner/lib/src/tables/suite_registry.json
- ci-planner/lib/tests/l1/admission.rs
- ci-planner/lib/tests/l1/discovery.rs
- ci-planner/lib/tests/l1/inputs.rs
- ci-planner/lib/tests/l1/main.rs
- ci-planner/lib/tests/l1/policy.rs
- ci-planner/lib/tests/l1/reference.rs
- ci-planner/lib/tests/l1/selection.rs
- ci-planner/tests/fixtures/reference/capture.py
- ci-planner/tests/fixtures/reference/harness.py
- claudine/catalog-types/Cargo.toml
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/lib/src/anchors/coverage.rs
- evidence-client/lib/src/anchors/evaluate.rs
- evidence-client/lib/src/git_inputs/just.rs
- evidence-client/lib/src/git_inputs/policy.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/migration/import.rs
- evidence-client/lib/src/migration/mod.rs
- evidence-client/lib/src/migration/notes.rs
- evidence-client/lib/src/plan_contract.rs
- evidence-client/lib/src/plan_contract/cells.rs
- evidence-client/lib/src/plan_contract/transport.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/recording/observe.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/tests/l1/capture.rs
- evidence-client/lib/tests/l1/differential.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/input_identity.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/plan_transport.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/tests/fixtures/differential/capture.py
- evidence-client/tests/fixtures/qualification/capture.py
- evidence-client/tests/fixtures/release-plan/capture.py
- just/ci-local.just
- just/devops.just
- just/distribution.just
- scripts/Cargo.toml
- scripts/ci-push-test-tool.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/integration/parity.rs
- scripts/ci/affected_scope.py
- scripts/ci/build_key.py
- scripts/ci/diff_scope.py
- scripts/ci/fixtures/pre-push/affected_scope_stub.py
- scripts/ci/gate-input-policy.json
- scripts/ci/local_evidence.py
- scripts/ci/plan_fixtures.py
- scripts/ci/post_merge_report.py
- scripts/ci/publish_gaps.py
- scripts/ci/schema.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_artifact_dirs.py
- scripts/ci/test_build_key.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_evidence_reuse.py
- scripts/ci/test_inputs.py
- scripts/ci/test_local_evidence.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_schema.py
- scripts/distribution/run_suites.py
- tools/evidence-store/cli/inventory.ts
- tools/evidence-store/tests/fixtures/parity/collection-hosted-fail.canonical
- tools/evidence-store/tests/fixtures/parity/collection-hosted-fail.json
- tools/evidence-store/tests/fixtures/parity/collection-hosted-pass.canonical
- tools/evidence-store/tests/fixtures/parity/collection-hosted-pass.json
- tools/evidence-store/tests/fixtures/parity/manifest.json
- tools/evidence-store/tests/node/inventory.test.ts
- tools/test-toolkit/src/backend.rs
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- ci-planner/cli/tests/l1/prebuilt_smoke.rs
- ci-planner/lib/tests/l1/workspace_audit.rs
- scripts/ci/test_companion_suites.py
- scripts/ci/test_diff_scope.py
docs_updated_during_phase_5:
- .github/ci/README.md
- .github/ci/schemas/README.md
- CLAUDE.md
- ci-planner/README.md
- ci-planner/docs/overview.md
- ci-planner/tests/fixtures/reference/README.md
- docs/cicd/release-planning.md
- docs/cicd/schema-versions.md
- docs/cicd/test-inputs.md
- docs/dependencies.md
- docs/testing-strategy.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/cutover.md
- evidence-client/docs/differential.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/overview.md
- evidence-client/tests/fixtures/qualification/README.md
- evidence-client/tests/fixtures/release-plan/README.md
- scripts/ci/fixtures/pre-push/README.md
- scripts/ci/fixtures/run-records/replay/README.md
- tools/test-toolkit/README.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
- .claude/skills/os/ci-runners.md
- .claude/skills/rust-devops/ci-cd.md
- .claude/skills/rust-testing/test-speed.md
source_files_during_phase_6:
- evidence-client/lib/tests/l1/retention_plans.rs
- ci-planner/lib/tests/l1/decisions.rs
- scripts/ci-push/tests/orchestration.rs
- features/2026-11-06-rust-ci-planner/deployment/export-patches.sh
- features/2026-11-06-rust-ci-planner/deployment/rehearse.sh
- features/2026-11-06-rust-ci-planner/deployment/bootstrap-hunks.patch
- features/2026-11-06-rust-ci-planner/deployment/bootstrap-holdback.patch
docs_updated_during_phase_6:
- CLAUDE.md
- ci-planner/README.md
- ci-planner/docs/overview.md
- ci-planner/docs/plan-reuse.md
- ci-planner/docs/installation.md
- docs/topics/ci-cd.md
- docs/cicd/test-inputs.md
- docs/cicd/schema-versions.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/release-planning.md
- evidence-client/README.md
- evidence-client/docs/plan-transport.md
- evidence-client/docs/retention.md
- evidence-client/docs/cutover.md
- evidence-client/docs/operations.md
- evidence-client/docs/cli.md
- .github/ci/README.md
- .github/ci/schemas/README.md
- docs/distribution.md
- docs/dependencies.md
docs_created_during_phase_6:
- ci-planner/docs/operations.md
- ci-planner/docs/dependencies.md
- features/2026-11-06-rust-ci-planner/deployment/README.md
skills_files_updated_during_phase_6:
- .claude/skills/rust-devops/ci-cd.md
- .claude/skills/rust-devops/SKILL.md
- .claude/skills/os/ci-runners.md
- .claude/skills/os/windows.md
source_code:
- ci-planner/tests/fixtures/reference/capture.py
- ci-planner/tests/fixtures/reference/harness.py
- ci-planner/tests/fixtures/reference/manifest.json
- ci-planner/tests/fixtures/reference/cases/
- ci-planner/tests/fixtures/reference/blobs/
- scripts/ci/test_affected_scope.py
- Cargo.toml
- biscuit-hash/lib/src/lib.rs
- biscuit-hash/lib/src/xx.rs
- scripts/ci-build.rs
- sniff/lib/src/filesystem/repo/detection.rs
- sniff/lib/src/filesystem/repo/mod.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/canonical.rs
- evidence-client/lib/src/canonical/value.rs
- evidence-client/lib/src/plan_contract.rs
- evidence-client/lib/src/plan_contract/anchors.rs
- evidence-client/lib/src/plan_contract/builds.rs
- evidence-client/lib/src/plan_contract/cells.rs
- evidence-client/lib/src/plan_contract/fields.rs
- evidence-client/lib/src/plan_contract/inventory.rs
- evidence-client/lib/src/plan_contract/release.rs
- evidence-client/lib/src/plan_contract/reporting.rs
- evidence-client/lib/src/plan_contract/support.rs
- evidence-client/lib/src/plan_contract/validate.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/plan_contract.rs
- ci-planner/justfile
- ci-planner/lib/Cargo.toml
- ci-planner/lib/src/lib.rs
- ci-planner/lib/src/apply.rs
- ci-planner/lib/src/decisions.rs
- ci-planner/lib/src/diff.rs
- ci-planner/lib/src/discovery.rs
- ci-planner/lib/src/discovery/graph.rs
- ci-planner/lib/src/discovery/paths.rs
- ci-planner/lib/src/discovery/python.rs
- ci-planner/lib/src/doc.rs
- ci-planner/lib/src/error.rs
- ci-planner/lib/src/host.rs
- ci-planner/lib/src/inputs.rs
- ci-planner/lib/src/inputs/scan.rs
- ci-planner/lib/src/policy.rs
- ci-planner/lib/src/policy/baseline.rs
- ci-planner/lib/src/policy/environments.rs
- ci-planner/lib/src/policy/package.rs
- ci-planner/lib/src/policy/pyfmt.rs
- ci-planner/lib/src/policy/suites.rs
- ci-planner/lib/src/policy/toolchain.rs
- ci-planner/lib/src/projection.rs
- ci-planner/lib/src/projection/outcome.rs
- ci-planner/lib/src/projection/owners.rs
- ci-planner/lib/src/projection/rows.rs
- ci-planner/lib/src/request.rs
- ci-planner/lib/src/selection.rs
- ci-planner/lib/src/selection/anchors.rs
- ci-planner/lib/src/selection/builds.rs
- ci-planner/lib/src/selection/cells.rs
- ci-planner/lib/src/selection/readers.rs
- ci-planner/lib/src/selection/release.rs
- ci-planner/lib/src/selection/schedule.rs
- ci-planner/lib/src/selection/scope.rs
- ci-planner/lib/src/tables.rs
- ci-planner/lib/src/tables/suite_registry.json
- ci-planner/lib/tests/l1/main.rs
- ci-planner/lib/tests/l1/apply.rs
- ci-planner/lib/tests/l1/decisions.rs
- ci-planner/lib/tests/l1/diff.rs
- ci-planner/lib/tests/l1/discovery.rs
- ci-planner/lib/tests/l1/golden.rs
- ci-planner/lib/tests/l1/inputs.rs
- ci-planner/lib/tests/l1/policy.rs
- ci-planner/lib/tests/l1/projection.rs
- ci-planner/lib/tests/l1/reference.rs
- ci-planner/lib/tests/l1/selection.rs
- ci-planner/lib/tests/l1/test_layout.rs
- ci-planner/cli/Cargo.toml
- ci-planner/cli/src/main.rs
- ci-planner/cli/src/output.rs
- ci-planner/cli/src/policy_date.rs
- ci-planner/cli/tests/l1/main.rs
- ci-planner/cli/tests/l1/test_layout.rs
- ci-planner/cli/tests/l1/wiring.rs
- ci-planner/lib/build.rs
- ci-planner/lib/src/context.rs
- ci-planner/lib/src/context/framing.rs
- ci-planner/lib/src/admission.rs
- ci-planner/lib/tests/l1/context.rs
- ci-planner/lib/tests/l1/admission.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/document.rs
- evidence-client/lib/src/contracts/maintenance.rs
- evidence-client/lib/src/git_inputs/mod.rs
- evidence-client/lib/src/git_inputs/policy.rs
- evidence-client/lib/src/plan_contract/transport.rs
- evidence-client/lib/src/plan_publication.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/storage/plans.rs
- evidence-client/lib/src/inbox.rs
- evidence-client/lib/src/inbox/manifest.rs
- evidence-client/lib/src/inbox/payload.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/provenance.rs
- evidence-client/lib/src/provenance/receipt.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/retention.rs
- evidence-client/lib/src/retention/plans.rs
- evidence-client/lib/src/retention/scan.rs
- evidence-client/lib/src/retention/classify.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/release/authorize.rs
- evidence-client/lib/tests/l1/plan_transport.rs
- evidence-client/lib/tests/l1/plan_publication.rs
- evidence-client/lib/tests/l1/retention_plans.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/cli/src/inbox.rs
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/maintenance.rs
- schemas/ci-evidence.yaml
- .github/actions/setup-ci-planner/action.yml
- .github/actions/setup-ci-planner/install.py
- .github/distribution/rollout.json
- .github/workflows/_area-ci.yml
- .github/workflows/_package-ci.yml
- .github/workflows/area-drift.yml
- .github/workflows/ci.yml
- .github/workflows/evidence-client-bootstrap.yml
- .github/workflows/evidence-ingest.yml
- .github/workflows/evidence-maintenance.yml
- .github/workflows/release-publication.yml
- Cargo.lock
- ci-planner/lib/src/adapter.rs
- ci-planner/lib/src/adapter/resolve.rs
- ci-planner/lib/src/adapter/verification.rs
- ci-planner/lib/tests/l1/adapter.rs
- docs/deployment.yaml
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/plan_candidates.rs
- evidence-client/cli/src/release.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/plan_candidates.rs
- just/ci-local.just
- release-plz.toml
- scripts/Cargo.toml
- scripts/ci-build-archive-tests.rs
- scripts/ci-push/bucket.rs
- scripts/ci-push/capture.rs
- scripts/ci-push/documents.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/git.rs
- scripts/ci-push/host.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/integration/fixture.rs
- scripts/ci-push/integration/launcher.rs
- scripts/ci-push/integration/main.rs
- scripts/ci-push/integration/parity.rs
- scripts/ci-push/integration/push.rs
- scripts/ci-push/integration/workspace.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/planner.rs
- scripts/ci-push/review.rs
- scripts/ci-push/tests/activation.rs
- scripts/ci-push/tests/bucket.rs
- scripts/ci-push/tests/capture.rs
- scripts/ci-push/tests/git.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-push/tests/parity.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/cell_contract.py
- scripts/ci/ci-planner.sh
- scripts/ci/ci_planner_pin.py
- scripts/ci/companion_suites.py
- scripts/ci/distribution.py
- scripts/ci/evidence_cutover.py
- scripts/ci/fixtures/frozen_plans/completion/audit-rows.json
- scripts/ci/fixtures/frozen_plans/completion/biscuit-terminal-cli-l2.json
- scripts/ci/fixtures/pre-push/affected_scope_stub.py
- scripts/ci/fixtures/pre-push/policy/environments.json
- scripts/ci/fixtures/pre-push/workspace/cargo_metadata.py
- scripts/ci/fixtures/pre-push/workspace/metadata.json
- scripts/ci/real_planner.py
- scripts/ci/release_path.py
- scripts/ci/schema.py
- scripts/ci/seed.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_ci_planner_launcher.py
- scripts/ci/test_completion.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_distribution.py
- scripts/ci/test_evidence_reuse.py
- scripts/ci/test_hosted_observations.py
- scripts/ci/test_local_evidence.py
- scripts/ci/test_post_merge_report.py
- scripts/ci/test_release_path.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_seed.py
- scripts/ci/test_setup_ci_planner.py
- scripts/cross-check.sh
- scripts/distribution/build.sh
- scripts/distribution/test_inspect.py
- tools/test-toolkit/Cargo.toml
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
- claudine/catalog-types/Cargo.toml
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/lib/src/anchors/coverage.rs
- evidence-client/lib/src/anchors/evaluate.rs
- evidence-client/lib/src/git_inputs/just.rs
- evidence-client/lib/src/migration/import.rs
- evidence-client/lib/src/migration/mod.rs
- evidence-client/lib/src/migration/notes.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/recording/observe.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/tests/l1/capture.rs
- evidence-client/lib/tests/l1/differential.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/input_identity.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/tests/fixtures/differential/capture.py
- evidence-client/tests/fixtures/qualification/capture.py
- evidence-client/tests/fixtures/release-plan/capture.py
- just/devops.just
- just/distribution.just
- scripts/ci-push-test-tool.rs
- scripts/ci/build_key.py
- scripts/ci/diff_scope.py
- scripts/ci/gate-input-policy.json
- scripts/ci/local_evidence.py
- scripts/ci/plan_fixtures.py
- scripts/ci/post_merge_report.py
- scripts/ci/publish_gaps.py
- scripts/ci/test_artifact_dirs.py
- scripts/ci/test_build_key.py
- scripts/ci/test_inputs.py
- scripts/ci/test_schema.py
- scripts/distribution/run_suites.py
- tools/evidence-store/cli/inventory.ts
- tools/evidence-store/tests/fixtures/parity/collection-hosted-fail.canonical
- tools/evidence-store/tests/fixtures/parity/collection-hosted-fail.json
- tools/evidence-store/tests/fixtures/parity/collection-hosted-pass.canonical
- tools/evidence-store/tests/fixtures/parity/collection-hosted-pass.json
- tools/evidence-store/tests/fixtures/parity/manifest.json
- tools/evidence-store/tests/node/inventory.test.ts
- tools/test-toolkit/src/backend.rs
- ci-planner/cli/tests/l1/prebuilt_smoke.rs
- ci-planner/lib/tests/l1/workspace_audit.rs
- scripts/ci/test_companion_suites.py
- scripts/ci/test_diff_scope.py
- features/2026-11-06-rust-ci-planner/deployment/export-patches.sh
- features/2026-11-06-rust-ci-planner/deployment/rehearse.sh
- features/2026-11-06-rust-ci-planner/deployment/bootstrap-hunks.patch
- features/2026-11-06-rust-ci-planner/deployment/bootstrap-holdback.patch
documentation:
- docs/topics/ci-cd.md
- docs/cicd/test-inputs.md
- .github/ci/README.md
- ci-planner/tests/fixtures/reference/README.md
- .claude/skills/rust-devops/ci-cd.md
- docs/dependencies.md
- ci-planner/README.md
- ci-planner/docs/overview.md
- .claude/skills/os/windows-paths.md
- .claude/skills/os/SKILL.md
- evidence-client/docs/anchors.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/hosted.md
- evidence-client/docs/inbox.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/overview.md
- evidence-client/docs/promotion.md
- evidence-client/docs/release.md
- evidence-client/docs/retention.md
- evidence-client/docs/storage.md
- docs/cicd/schema-versions.md
- evidence-client/docs/plan-transport.md
- ci-planner/docs/plan-reuse.md
- .github/ci/schemas/README.md
- docs/distribution.md
- docs/releases.md
- scripts/ci/fixtures/pre-push/README.md
- ci-planner/docs/installation.md
- scripts/ci/fixtures/frozen_plans/README.md
- CLAUDE.md
- docs/cicd/release-planning.md
- docs/testing-strategy.md
- evidence-client/README.md
- evidence-client/docs/cutover.md
- evidence-client/docs/differential.md
- evidence-client/tests/fixtures/qualification/README.md
- evidence-client/tests/fixtures/release-plan/README.md
- scripts/ci/fixtures/run-records/replay/README.md
- tools/test-toolkit/README.md
- .claude/skills/os/ci-runners.md
- .claude/skills/rust-testing/test-speed.md
- docs/cicd/evidence-ingestion.md
- evidence-client/docs/operations.md
- ci-planner/docs/operations.md
- ci-planner/docs/dependencies.md
- features/2026-11-06-rust-ci-planner/deployment/README.md
- .claude/skills/rust-devops/SKILL.md
- .claude/skills/os/windows.md
implemented: true
completed_phase: 6
---

# Rust CI planner implementation plan

## Summary and Definition of Done

Port the canonical planner to a dedicated Rust library and CLI. Keep selection, qualification, execution constraints, and dispatch projection separately testable. Replace the last production scope-note transport with immutable R2 selection lookups and eligible inbox submissions, using the evidence client's existing authority, trust, qualification, and writer boundaries.

- The Rust planner matches the final Python reference under the same pinned inputs and verifier. Frozen real changes and focused synthetic cases cover event and anchor scheduling, source ownership, dependent checks, narrowed tests, archive producers, gaps, release readiness, and failure paths. Every retired test or helper has a recorded replacement or call-graph evidence.
- The hook, local commands, hosted scope, and release callers switch together. The implementation preserves their command and artifact contracts, including the existing `ci-plan` renderer. An ordinary lookup hit can refresh decisions without Cargo or package discovery. Bad remote candidates cost a recalculation. Invalid request or selection data prevents dispatch.
- Protected ingestion owns plan publication and conflict marking. The existing protected sweep covers lookup records and plan bytes, preserving cited objects. Hosts carry committed selections through the inbox. The gate continues folding blocking job results.
- The implementation finishes with both rollout changes rehearsed, scoped tests passing, executable deployment instructions, and an implementation log. Production completion additionally requires a normal Release asset, four-environment proof, a plan-aware production sweep, and the atomic consumer switch. The production release and merges use the repository's existing process after implementation review.

## Phase 1 — Freeze the planning contract

### Necessary Rules

1. **Use the landed predecessor as the baseline.** Start implementation from the R2 handoff after its authority and protected inbox/ingestion transition, with merge-triggered Windows/WSL2 scheduling and the release guard present. The spec calls this R2 Phase 8, while the revised R2 plan has seven implementation phases and a production rollout. Use the R2 authority, protected ingestion, and open-inbox read receipts to identify the handoff. Require R2 authority for deployment. Freeze the last production Python planner and the evidence verifier from that tree together. This planning checkout still has `schedule` in `.github/ci/environments.json`, no evidence-client pin, and the old scope note path. The November 19 revisions and the separate scheduling and release-guard rulings specify the handoff. Record actual handoff tree, verifier version and policy digest in the corpus manifest. Use the table's landed schedule and the admitted request mode. Keep historic schedule data readable where historical readers already use it. Seed with the explicit Windows/WSL2 environment subset.
2. **Split dependencies by responsibility.** Put the library in `ci-planner/lib` and Clap adapter in `ci-planner/cli`, with binary `ci-planner`. Leave `scripts/ci-plan.rs` and `ci-plan-render.rs` as the existing display command. Add the planner dependency only to repo-deps' `local-tools`; the distribution binary has no dependency on repo-deps. Put shared plan wire validation, context/object keys and inbox attachment validation in `evidence-client`, which already owns `qualification::Plan`, `storage::plans` and the protected writer. That crate has no dependency on `ci-planner`. Put selection rules and execution projection in `ci-planner`. Expose the existing sniff area derivation as `sniff::filesystem::repo::package_area_from_manifest_dir`, taking a repository-relative manifest directory. Normalize separators at the plan boundary, map sniff's empty area to the planner's reserved `root`, and reject an actual area named `root`. Evidence is `detection.rs::make_package_area` and Python `package_area`.
3. **Use one discovery boundary.** Expose `prepare_context`, `select`, `validate_selection`, `verify_selection`, `apply_evidence` and `project_workflow` from the library. Use a typed request for ordinary, explicit full, post-merge, and release-readiness paths, with separate trusted committed and local preview entry points. On a selection miss run `cargo metadata --no-deps --offline` once at the selected workspace, validate that its membership and inputs belong to the requested committed snapshot for publishable requests, and use workspace-member target and dependency declarations. Move the committed diff shared by the hook and planner out of `scripts/ci-push/git.rs` into the planner, keeping its gix rename behavior and lexically sorted, de-duplicated changed/deleted/rename-source lists. Hook, hosted and release adapters use the committed diff. `just ci-local` retains worktree and untracked preview semantics through its NUL argument-file boundary. Preserve the three path lists and their space, newline and leading-hyphen cases. Refuse paths that cannot cross the existing portable plan contract with a located error. A missing base follows the caller's existing conservative selection path and has its own identity. Evidence is `git.rs::ChangedPaths`, `diff_scope.py::parse_name_status`, `affected_scope.py::load_metadata`, and `member_dependency_graph`.
4. **Keep schema and hashing compatible.** Preserve the resolved-plan and build-key generations at the handoff, including the predecessor's post-merge plan fields. Add independent version 1 for context, publication envelope, conflict marker and compatibility report. Move planned-key computation from `ci-build.rs::planned_key` to a shared `biscuit-hash` function implementing the same 16-digit lowercase XXH64 over the same UTF-8 material. Use it in the planner, `ci-build key`, and any remaining build-key callers. Keep archive checksums unchanged. Use `evidence_client::canonical::{load_strict,canonical,identity}` for plan/context JSON and SHA-256; emit the canonical plan file without a trailing newline, as Python `main` does. Preserve legacy stdout structures, and keep logs on stderr. Update the schema mirrors together and keep historical readers needed for pinned reports.
5. **Bind a complete context before lookup.** Use `kind: ci_planning_context` and `schema_version: 1` inside the context, then hash its compact canonical JSON without a newline. Bind the forge's stable numeric repository ID, full integration ref, exact base/head/tree, typed diff kind and complete inventory digest, normalized event/request mode and overrides, verified whole-run proof, policy identity, effective approvals, post-merge proof, resolved-plan version and build-key version. Use the verified repository ID supplied by the trusted event or hook context and its resolved integration ref. Anonymous/local-only requests without that identity calculate without shared lookup or publication. The diff digest covers tagged lists for changed paths, deletions and rename sources. Explicit full, verified empty and unavailable-base cases have distinct tags. Partial path lists and dirty previews never publish. Use the trusted event/push context to recompute these fields before admitting a submission. Evidence is the spec's *Reusing a published plan safely* and the insufficient exact-revision tuple in `evidence-client/lib/src/scope.rs`.
6. **Fingerprint the implementation and the policy actually used.** Generate an embedded, target-independent selection-code digest at build time from a sorted repository-relative list of the planner and directly shared selection algorithm source files and their dependency/version declarations. Register every file with Cargo's rebuild tracking. Context policy identity also covers the actual gate-input policy, environments, baseline, sidecars, release configuration, toolchain, lockfile, Just/archive and test-index inputs used by the request. Committed tree identity covers member manifests and other tracked source inputs transitively. Dirty previews never use the committed cache. Hash paths and content with deterministic framing, independent of checkout path, build timestamp and executable bytes. Keep `scripts/ci/gate-input-policy.json` the single policy file. Before qualifying evidence require its actual digest to match the verifier's declared digest, as `git_inputs/policy.rs::policy_digest` binds verifier decisions. A mismatch keeps cells executing and produces a diagnostic. Emit a compatibility report with plan read/write versions, envelope, inbox protocol, gate-input policy version and build-key version, plus implementation and embedded policy digests. Check contract compatibility before dispatch. Policy data edits obtain distinct contexts.
7. **Key on effective approvals.** Use the trusted UTC policy date, with inclusive expiry and the following day as the first post-expiry boundary. Compute the effective gap and skip digest before lookup from the exact environment table and baseline, the two files that declare these approvals. Keep the evaluated date and earliest next boundary in the envelope. Bind member exclusion declarations through the head tree and include the complete member exclusion expiry snapshot in the version-1 envelope, including exclusions on unselected members. The protected verifier verifies this snapshot against the committed inputs before publication. The reader checks it at the current date without running Cargo. A same-state date change keeps the key. An expired approval or exclusion forces fresh validation and the existing located policy error. Evidence is `load_environments`, `validate_expiry`, `load_skip_policy`, and `package_ci_policy`.
8. **Keep post-merge selection fresh.** Recompute push-to-main and admitted manual re-check selection, even when the same context has a published record. Current `VerificationResult::consulted` lists object versions and known absences but proves neither the complete inbox listing nor current submitter eligibility. Use the prerequisite's verified whole-run and anchor APIs and its fresh inbox-aware verifier. Build per-anchor diff groups, recompute coverage contracts, reopen inherited blockers, and fall back to full requirements for each scheduled environment with unusable anchor or unverifiable inherited proof. Bind exact accepted anchor/certification/plan digests, inherited/reopened keys and verifier evidence provenance into the resulting publication context. Explicit manual full and release-readiness select independently. An event label alone never proves work. A trusted release-comparison request is recalculated and excluded from shared selection admission. The predecessor's `release::check` and changelog test/embedded-input veto still control the comparison, using committed objects and the exact verified comparison tuple. Guard errors keep ordinary scope. Evidence is `coverage_anchor_groups`, `apply_policy_delta`, `inherited_blockers`, and release-process rules 13 and 15.
9. **Accept only bound decisions.** `verify_selection` constructs the evidence client's `VerificationRequest` from a validated selection, an explicit repository/scope/head and the ordered selected-cell list. It returns an opaque `VerifiedDecisions` bound to exact selection bytes, context digest, verifier scope and ordered cell keys. `apply_evidence` checks those bindings, gate-input policy identity, exact decision order and length, and existing cell reuse eligibility before any mutation. Only the `Accepted` decision for that cell supplies reuse. The accepted-evidence array can include a companion L1 decision used to qualify a check and cannot authorize additional reuse. Across processes pass the selection and its request context and perform verification inside the receiving command. Remove raw `--accepted-cells`/rejections and naked proven-event interchange at production seams; carry the existing proof inputs and obtain the bound result there. This avoids treating unsigned serialized verifier output as trusted. Apply bans after evidence and reject only remaining forbidden work according to the caller's existing mode. Preserve the hook's constraint, archive-only and mode decisions. Evidence is `qualification::{VerificationRequest,VerificationResult,CellState}`, `apply_accepted_cells`, and `review.rs::check_constraints`.
10. **Define remote lookup admission.** Store canonical pristine selection bytes at `rb/plans/sha256/{selection-sha256}`, and use the spec's envelope and key `rb/plans/context/sha256/{context-sha256}.json`. Keep the final resolved plan, with overlays, as the existing workflow artifact and store it by exact digest wherever existing anchor/promotion/release writers cite it. The reader checks authority, marker, envelope version, complete context, exact bytes, trusted provenance, plan invariants and current approvals. Compare eligible open inbox claims with one another and with R2 before use. With no read credentials, the eligible inbox is the lookup source. With a configured source, transient/authorization/partial-list errors force recalculation. An untrusted ref cannot create a conflict. Bound reads to 8 MiB per selection or lookup, using existing client retry/discovery budgets. Refresh point reads and ref identities using the client consistency boundary before accepting a candidate. Treat authoritative absence, unavailable, invalid, conflict, stale proof and policy mismatch as named misses. Resolve authority once per request. `paused`, `notes` after cutover, an unknown value and authority read errors disable shared reuse/publication. Keep artifacts and apply bans on the resulting work.
11. **Publish under protected ingestion.** Add an optional versioned selection attachment to the R2 inbox contract and permit a submission with that attachment and zero outcome cells. Use the existing canonical manifest ID, trust/lease checks, and tested head parent. Use a fresh submission ID for later results. Preserve the hook's `mod.rs` publication point before its `ScopeOnly` return and before gates. An admitted default-branch scope run uploads a separate pristine-selection artifact. Ingestion verifies exact repository, workflow/run/attempt, ref, head/tree, selection digest and context using the protected admission path. Refuse PR artifacts as shared selection sources. Readers and writers use the same inbox verification. The protected writer derives provenance, stores bytes first, creates the lookup with create-if-absent, and acknowledges only after durable success or durable conflict marking. Same context/digest and different provenance is an idempotent success. Different digests leave the original lookup intact; write `rb/plans/conflicts/sha256/{context-sha256}.json` immutably with both digests and verified source IDs. Read back after ambiguous writes and use the existing lease for acknowledgment. Keep final plans and results on publication error. Evidence is `storage/plans.rs::{put_plan,get_plan}`, `storage/pointer.rs`, the R2 inbox rulings and the spec's publication rule.
12. **Extend the existing retention certificate.** Group validated context lookups by repository, integration ref, event/mode and exact integration base. A strict descendant head in that group establishes supersession. Use the verified workflow start or eligible inbox ref creation time carried with producer provenance for the earliest such descendant as the start of the 14-day period, and persist the observed supersession in the sweep inventory so deletion of an intermediate successor cannot reset it. Use the retention verifier's ancestry and complete, paginated scans. Mark current anchor, promotion and release manifest citations even for digest-only plan bytes, plus every retained context reference. Remove eligible lookups before unreferenced bytes. Use the existing two-sweep, at-least-24-hours unreferenced rule for bytes, including orphaned uploads. Recheck references, versions and listings before deletion; require protected writers to reverify and repair cited bytes before acknowledging, using the existing R2 retry protocol. Keep immutable conflict markers as fences for their context identities. Unknown references, unreadable objects, incomplete inventories and uncertain ancestry protect affected plans. Record partial deletions for the next sweep through the existing certificate. Evidence is `retention.rs::{Round,scan_promotions,scan_releases}`, `retention/classify.rs::supersedes`, the three `put_plan` callers in anchors/promotion/release, and R2 cleanup coordination.
13. **Remove the companion runner's selection dependency.** Keep Python `companion_suites.py::run_one` for executing recipes and collecting counts. Pass the ordered full `cell.companions` records already present in the plan via `cell_contract.py`, `_package-ci.yml` and `just/ci-local.just`. Retain the name projection used for archive guards. Validate the carried records before launching any suite. Resolve commands from those records and preserve the output and counts-placeholder contract. This removes the production import of Python `companion_records` and `SUITE_REGISTRY` without introducing a second registry. Retain `diff_scope.py` only for worktree NUL argument transport and tests of that byte protocol. Port the selection-specific `test_inputs.py` scanner to Rust and retire its production Python entry path.
14. **Retire selection dead code with explicit coverage.** Drop Python's global/Just/lockfile blanket selection diagnostics `global_trigger`, `gate_triggers` and `lockfile_impacted_names` from the planner port. The scan of production callers found no scheduling caller; `calculate_scope.select_group` grants full scope only on explicit requests or anchor recovery. Preserve live gate-input qualification and Just analysis in `evidence-client/lib/src/git_inputs/{policy,identity,just}.rs`. Preserve archive guard ownership and its narrow selection branch. Remove `tomllib`-unavailable compatibility needed by the former Python companion import, and note-era scope APIs and CLI commands from live paths. Keep historical migration/test fixtures, moving executable capture scripts off retired imports to frozen artifacts and documenting their reference revision. The retained Python completion/schema/release tooling remains in its existing area.
15. **Ship an assets-only planner with a two-change deployment.** Use `release-plz.toml`, `scripts/ci/release_path.py::APPROVED_RELEASE_SET`, `scripts/ci/distribution.py::{ASSETS_ONLY,ROSTER,PACKAGE_TARGETS}` and `docs/deployment.yaml` to register only `ci-planner-cli`. Use the four existing macOS/GNU Linux targets and floors, with every package-manager channel disabled. Preserve the Windows-only asset exception for evidence-client. Build the library and CLI for native Windows from source and use the GNU x86_64 binary on WSL2. Create `.github/ci/ci-planner-pin.json` and `.github/actions/setup-ci-planner` using the existing evidence-client install/checksum/provenance pattern and a planner compatibility report. Pin the evidence-client release that provides plan-aware ingestion and retention as well. Split the changes as deployable bootstrap and atomic cutover. Rehearse both during implementation using fixture assets and protected fake-store workflows. Production uses the existing Release App path after bootstrap merges and the release is approved under existing release rules. Merge the actual verified pins with the cutover. No source fallback in CI; install/compatibility failure stops before dispatch. Preserve worktree-aware hook freshness and local source bootstrap. Keep plan pin/registry source inputs attached to their owner/contract tests, without changing environment scheduling.
16. **Treat validation and deployment separately.** Implementation runs all six phases on its starting worktree, with no production merge, release approval or secret provisioning between them. Record the missing live capabilities and leave the two reviewed deployment changes reproducible. The spec requires a main merge before the first release and a plan-aware production retention run before automatic publication. Satisfy those requirements during the production sequence at the end of Phase 6. Keep the scope note live in the bootstrap change and leave historical refs untouched in the cutover. Roll back with one coordinated adapter change that keeps R2 verification and uses fresh Python-calculated scope without scope-note reuse or publication. Rehearse that rollback prospectively with the pinned predecessor so it cannot restore stale qualification.


17. **Fix the CLI seams.** Use `ci-planner select` for ordinary, full, seed and release-readiness selection. Keep the predecessor's active `--repo`, `--base`, `--head`, `--event`, `--all`, `--all-environments`, `--environment`, `--anchors`, `--release-packages-file`, `--resolved-plan`, `--plan-out`, and path flags on that subcommand. Carry trusted run facts through the predecessor's admitted request/proof contract. Use `ci-planner apply --selection FILE --context FILE` to verify and reproject a pristine carried selection and `ci-planner project --plan FILE` for pure validation and projection of an already-resolved execution plan. Use `ci-planner compatibility --json` for the pinned install check. Keep JSON-only stdout and the legacy workflow projection default on selection, with plain usage/input errors at exit 2 and runtime errors at exit 1. Use biscuit-terminal for human diagnostics and the repository's same-directory atomic replacement path for plan writes. Evidence is Python `parse_args` and `main`, the two branches in `just/ci-local.just`, and the existing setup evidence-client contract. A standalone local execution plan supplies local instructions only. Hosted and hook proof must bind the plan they verified.
18. **Set audit scope.** Preserve the whole-run/validation and anchor interfaces owned by R2. Rename the old planner paths in the shared policy to the concrete replacement scope, validation, and projection inputs that the existing gates read. Keep input roles and gate ownership equal to the recorded predecessor contract. Do not add a global source trigger. Prove the tiny affected-package scope of pin-only changes and distinguish published compatibility coverage from parity coverage of the candidate source. The checked-in gate policy already lists `affected_scope.py` in both global-gate and orchestration roles, while `calculate_scope.select_group` is source-driven.


- [x] **Capture reference**
  - Add the live-policy, compatibility and dead-code inventory to the implementation log, organized by the Python functions and caller files in the rules above. Map each `test_affected_scope.py` test group and affected runner contract to a retained assertion or a recorded redundancy. Finish this inventory before porting.
  - Extend the existing differential and release-plan corpus with self-contained real-push cases using the captured metadata, file/tree reads, policy date, argv, three path lists, anchors and fixed verifier outputs. Freeze canonical plan and projected output. Existing starting points are `evidence-client/tests/fixtures/differential/{manifest.json,objects.pack,tapes.json,python.json}` and `tests/fixtures/release-plan` in that area. Record the exact reference commit, per-input digests and the expected corrected behavior of historical bugs.
  - Freeze `a816f1447` as a synthetic changed library plus unchanged direct consumer without examples or benches. Assert the proven push has no Linux dependent check. Pair it with a WSL2 execution row and Linux archive-only owner. Preserve frozen comparison coverage for release-readiness and release guard refusal.

- [x] **Document contract**
  - Write the current planning rules in `docs/topics/ci-cd.md`, `docs/cicd/test-inputs.md` and the CI contract guide before moving them. Describe the new selection/publication path as planned until cutover. List the loaders and matrix cases below in the test map.
  - Record the reference scope, exact active versions, predecessor interfaces and case counts. Reading call sites and counting case overlap are capture work. The startup contract is a Phase 5 child-invocation test. The spec supplies no timing threshold and requires only a one-host observation, so schedule no benchmark or separate spike.

**Checkpoint.** The Python reference replay is reproducible without a live service. Every known policy branch and production caller has an owner and expected result.

### Input Robustness Matrix

Every invalid shape produces a located public error before dispatch or publication from that input. A bad remote lookup candidate produces a located miss and starts a fresh validated calculation. Check version before validating fields. Reuse a validator's full mutation suite across fields, then give every load-bearing field one positive fixture use and one invalid mutation. Each mutation changes only one field. Read the public library result in-process. For each loader exposed through a CLI, use one good and at most two invalid wiring cases to prove location, empty runnable output and zero launched work. Take controls from real generated metadata, plans, inbox and retention records, and checked-in policy.

| Loader or field validator | Exercise and exceptions |
| --- | --- |
| Shared strict JSON loader | Exercise duplicate keys at root and nested depth, bad encoding, trailing or concatenated content, BOM, nonfinite numbers, comments and trailing commas, and configured byte/depth limits. Test the single shared loader through a public plan parse. Reuse it for Cargo stdout, environments, sidecars, gate policy, anchor/proof inputs, inbox/context/conflict, plan, release list, compatibility and pin through their owning public entry points. Versions are exact integers and unsupported versions fail early. |
| TOML loader | Use the same strict TOML parser for baseline, manifests read directly, toolchain, release config, and lockfiles read as structured data. Cargo remains the authority for workspace manifests as reflected in metadata. Exercise duplicate keys/table redefinition, trailing invalid syntax, valid comments and date syntax. An absent or zero-byte baseline yields the existing empty skip policy. A documented empty policy with the supported version and no skip entries is also valid. An existing unreadable baseline produces a located error. Missing toolchain selection follows the predecessor's default only where its reader defines one. |
| Required identifiers, paths, digests and scalar values | Exercise absence, explicit null, wrong type and empty for strings and IDs. Enforce canonical digest spelling and length, permitted enum values, usable repo-relative paths, date shape, numeric ranges and finite values. Approval expiry is valid through the named date. Retain zero where the contract admits zero counters or an empty diff, and require positive lengths for stored immutable objects. |
| Optional/defaulted and nullable fields | Exercise absence separately from explicit null. Absent package CI fields take the defaults in `validate_package_ci`. An absent environment `events` or empty array uses the existing schedule-everywhere semantics, including the historical explicit null form accepted by the predecessor reader. Optional plan projections retain their versioned absence semantics. The lookup's inapplicable proof slots and absent next boundary use explicit null. A missing applicable proof remains unproved. |
| Collections and records | Exercise wrong whole type, one invalid member, all invalid members, missing and null, and explicit empties for each shared item validator. A release candidate list of zero names resolves an empty release plan. Lists for zero cells, zero rows, and a verified zero-decision request are valid. Root workspace inventory, metadata member references, target/dependency records and required build contracts retain their existing shape and integrity rules. Reject duplicate cells, list keys, package IDs and invalid cross-references before projecting. Check collected companion recipes and args before launching any command. |
| Paths and argument framing | Test the real NUL argument tail with spaces, newline, leading hyphen, deletions, and rename sources. A single terminator after the final record is valid. A truncated final record, absent operand, invalid decoding and unsupported path fail with the argument location. A valid empty diff still has the `--` record. Validate relative path containment and NUL separation before reading metadata or running a gate. |
| Evidence and retention responses | Use real valid fake-store documents and fixture Git objects. Test a missing candidate separately from corrupt bytes, partial listing, absent provenance, unauthorized reads and stale ETags. The first is a miss, and unusable evidence schedules required work. Valid empty inventory means a complete sweep found nothing. Unknown contents or references retain affected objects. Reuse R2's existing inbox Git tree/member matrix for the new selection attachment, with a selection-only control. |
| Configuration and execution constraints | Reuse the shared evidence authority/credential loader. A wholly unset credential family leaves storage unconfigured and keeps eligible inbox reads; explicit partial or conflicting families report existing configuration errors. A missing constraints store means no bans. A malformed active document follows the existing located refusal, and a valid ban is enforced only for still-owed work. Test known, expired and malformed entries through the planner request, and again through the retained local check command for wiring. |

Audit load-bearing uses of `#[serde(default)]`, `Option<T>`, `filter_map` with `as_str`, `unwrap_or_default()` and parse-result `.ok()`. For a defect, audit the remaining shapes for that validator and its loader in the same pass.

## Phase 2 — Build the selection core

- [x] **Establish interfaces**
  - Add the workspace members and area Just recipes. Set up the typed request and result modules, strict shared plan reader, and reusable build-key and sniff area APIs from Rules 2–4. Put the common contract in `evidence-client/lib/src/plan_contract.rs`, with the exact-byte/version reader used by `qualification::Plan` and plan transport. Define all public interfaces before parallel work. Set golden canonical byte vectors for Unicode, numeric shape, key order, plan/context digests and build keys.
  - Port plan validation from `schema.py::validate_resolved_plan` for supported live generations. Check cross-references, package/area identities, cell-bearing environments, duplicate keys and rows, check target/feature constraints, archive build links, exclusions, approvals and release projections. Keep archived plan handling explicit in existing historical consumers.

### Wave 1 — Input and policy modules

- [x] **Load discovery**
  - Own `discovery.rs` and the gix diff module. Wrap Cargo metadata behind an injectable discovery boundary. Preserve shadow-workspace rejection, declared target kinds, optional/default/all-feature resolution, graph and renamed dependency handling, target-independent build closure, and direct reverse dependency attribution. Port the `member_dependency_graph` and `_solve_member_graph` cases. Check repo discovery and path normalization with sniff and gix fixtures and compare committed diffs against `git diff --name-status -z` on the existing exact-ID/similarity cases.
  - Keep tool lookup and invocation observable in tests. Strictly validate metadata before selection. For committed reads, bind the checkout and metadata to the requested revision, use its exact tree for policy/input reads, and reject changes affecting publishable inputs. Disable network access for Cargo metadata.

- [x] **Port input ownership**
  - Own `inputs.rs` and its scanner modules. Port `source_paths_by_package`, `suite_owner_paths`, `test_input_references`, `select_test_inputs` and `test_inputs.py::scan` with the literal, module, tier and transclusion rules of the reference. Cover renamed and deleted inputs, shipped embeds, helper-binary blast radius, frozen prompt reads, declared cross-package source inputs, and paths no current consumer reads.
  - Preserve archive guard input ownership and the archive-only selection path. Validate the existing guard and companion contracts with their real fixture sets. Keep the gate-input file's qualification ownership in the evidence client.

- [x] **Port policy readers**
  - Own `policy.rs`. Port `load_environments`, `load_skip_policy`, `validate_suite_registry`, `validate_package_ci`, and the sidecar/archive validators. Keep declared native/runtime predicates and prerequisite runners, companion registry recipes/counts, custom feature/tier inputs, and unimplemented package discovery. Preserve expiry and existing error semantics. Exercise the matrix controls and mutations through the public selection API.

- [x] **Port projections**
  - Own `projection.rs`. Port `attach_rows`, `classify_preflight`, `row_sets`, `build_owner_matrix`, `build_slices`, `estimate_jobs` and `legacy_scope_document`. Recompute projections after overlays. Preserve the 256-row matrix limit, 16 KiB per-area row budget and 512 KiB total row budget. Reject bad rows before writing artifacts or runnable outputs. Compare preflight, runner assignments, build owners and legacy outputs against frozen plans.

### Selection integration

- [x] **Assemble selection**
  - After Wave 1, wire `select` in `selection.rs` from `calculate_scope`, `package_cells`, `schedule_environments`, `producing_environments`, `derive_build_records` and `prune_build_records`. Select package/environment/gate cells and derive area groups. Preserve source-driven selection, unchanged direct dependent reporting and Linux check-only compilation, archive-only producer roles, governed gaps, exclusion records, narrowing, and archive contracts.
  - Implement fresh post-merge computation and release readiness using the verified inputs from Rule 8. Use the predecessor's in-process release guard, preserve its trusted comparison admission, changelog-input veto and projection, and validate the named readiness list separately. Keep the release authorization caller's own evidence check. Test missing/corrupt anchors, partial coverage, new inbox blockers, expiry, recheck/push equivalence, full dispatch, explicit seed environments, and invalid combinations.
  - Wire decision binding, outcomes, re-projection and constraints from Rule 9. Exercise transplanted or incomplete results, absent policy proof, rejected evidence after an earlier pass, nonreusable dependent checks, preserved gaps, and an accepted L1 satisfying only its eligible check. Verify a failure leaves the input selection artifact unchanged.

**Checkpoint.** Replay every frozen semantic field and every retained branch against the pinned verifier. Record intentional corrections with their evidence and close every remaining difference before adapter work.

## Phase 3 — Implement shared plan transport

- [x] **Implement context**
  - Add context, envelope, conflict marker and compatibility codecs in the shared contract. Use the spec's exact key paths and 8 MiB bound. Record earliest policy boundary, approved payload identity and producer provenance without introducing a field into the existing resolved-plan artifact. Add vectors that prove order independence, excluded producer/time metadata, valid same-state date reuse, and distinct diff/override/base/event/policy/proof states.
  - Implement lookup admission in the planner and the shared inbox validation in the evidence client. Validate all same-context eligible candidates before overlaying decisions. Check the transferred selection against canonical context, head and tree, policy/approval state, and dispatch invariants. A miss calculates through the same `select` entry point and reports its reason. Keep Cargo behind the miss path.

### Wave 2 — Protected publication and cleanup

- [x] **Publish selections**
  - Own `evidence-client/lib/src/storage/plans.rs`, selection keys and the protected inbox/hosted ingestion adapters. Extend the existing manifest with the validated selection attachment, keep result-only submissions compatible, and stage a standalone pristine-selection artifact from trusted hosted scope. Use Rule 11 ordering, conditional writes and trusted provenance. Check current authority and the capacity decision at the existing writer boundary. Reverify bytes and marker status before acknowledgment.
  - Exercise fake-store failures before and after the lookup write, lost responses, repeats, same-digest concurrent producers and conflicting digests, invalid scope/revision, untrusted submitter, forged PR artifact, branch movement, permission refusal and conflict survival after exact-lease acknowledgment. Preserve a branch on a non-durable attempted write. Prove an open trusted selection is found before ingestion and the published selection is found after acknowledgment.

- [x] **Sweep selections**
  - Own `evidence-client/lib/src/retention*` and the existing protected maintenance command. Extend its sweep classification, inventory and certificate with plan coverage using Rule 12. Carry forward release and promotion references and read coverage-anchor pointers. Reuse the existing ancestry/cache and time-window machinery. Pin maintenance to a compatible evidence-client release and expose the certificate's plan coverage in its job/artifact.
  - Cover same-head plans, unrelated histories, two successors, exact-base boundaries, a cited digest-only plan, the 14-day boundary, orphan uploads, partial listing, late citations and retry after partial deletion. Interleave fake-store writer and sweeper actions deterministically. Check that a legitimately pruned lookup misses and schedules exactly the work fresh selection requires.

**Checkpoint.** Shared lookup, publication and retention pass with fake store and inbox fixtures. Writer authority remains scoped to the protected job. A marker disables reuse after the conflicting branch disappears.

## Phase 4 — Prepare bootstrap and switch adapters

- [x] **Prepare bootstrap**
  - Package `ci-planner-cli` through the existing release/distribution pathway and package the new protected evidence-client commands in its existing release. Add the independent planner compatibility report, pin generator/checker and setup action, using the evidence-client asset provenance and SHA-256 flow. Pair launcher validation and owner/compatibility tests with tracked pin paths through the existing source-input rules. Keep the bootstrap workflow on Python selection and keep scope notes active in that change.
  - Rehearse release eligibility, both package registrations and tagged/current roster checks. Prove the four-target archive manifest and package-manager exclusions, exact tag/commit/checksum/compatibility rejection, and compatible operations without a toolchain. Use a tagged fixture release and fake provenance for implementation tests. Record the bootstrap change before wiring the cutover.

### Wave 3 — Adapter migration

- [x] **Switch host hook**
  - Own `scripts/ci-push/{review,documents,evidence,git,mod}.rs`, related tests, `.githooks/pre-push` and the hook's worktree launcher boundary. Replace both Python invocations in `review_context` and the intermediate accepted/rejections JSON plumbing with in-process calls. Feed the same committed planning tuple and preserve push target, base fallback, per-ref decisions, archive guard, reporting, constraints and modes. Replace `record_scope`/`publish_scope` with the selection-only inbox submit at the existing publication point. Keep test/result submission on its existing R2 path. Delete scope-note fetch, save and push wiring. Keep `ci-plan` rendering and hook freshness behavior.

- [x] **Switch local tools**
  - Own `just/ci-local.just`, `scripts/ci/seed.py`, `scripts/cross-check.sh`, `scripts/ci/companion_suites.py` and their fixtures. Replace calculation and carried-plan calls with the `ci-planner` CLI. Keep `--plan`, `--plan-in`, `--plan-out`, offline review, dirty previews, filter/mode/exit contracts and named-package execution. For `--plan-in` and `BISCUIT_CI_PLAN_IN`, validate and project the already-reviewed execution plan and keep the existing local rerun rule for reused failures. Recheck local bans on work this command will execute. For `--plan` with a verifiable committed selection, obtain fresh bound decisions before displaying it. Worktree execution stays conservative. Evidence is the carried-plan branch and separate committed preview verifier in `just/ci-local.just`. Preserve the seed's state and archive-only producer selection using the explicit environment subset. Preserve cross-check's exact revision and archive test inputs. Feed local companion execution full carried records from the plan.
  - Preserve source-build freshness for local calculation. Resolve a compatible already-built binary before launching a carried-plan operation. Test the latter directly with a prebuilt binary and no Cargo; the host launcher is allowed to compile the current tooling when missing or stale.

- [x] **Switch hosted scope**
  - Own `ci.yml` scope, whole-run/proof and promotion projection paths, `release-publication.yml` readiness and comparison, `_package-ci.yml` and `cell_contract.py`. Replace the full-workspace and ordinary planner invocations, note lookup, and separate apply call with the pinned adapter and bound qualification. Pass existing trusted event, admission, ref, merge proof, anchor and release comparison inputs. Preserve output names, artifact layout and job result folding, including release-guard behavior. Add a separate trusted-run selection handoff to `evidence-ingest.yml`. Use protected authority and plan-aware evidence-client pins there and in maintenance. Keep prebuilt planner installation outside native Windows jobs. Feed package companion execution whole carried records. Update surviving authority callers to the existing shared command and remove planner-specific note paths from the Python evidence adapter.
  - The R2 handoff retires `evidence-client-bootstrap.yml` after its immutable provenance is captured. The cutover has no bootstrap workflow invocation. Keep the bootstrap fixture solely as historical proof of the first evidence-client asset. Do not add a special release path for the planner.

### Adapter integration

- [x] **Join adapters**
  - After Wave 3, update `scripts/ci-rollup.rs` plan reader diagnostics and doc comments, build-key contracts, `area-drift.yml`, gap publication, relevant tool and launch scripts, and the workflow contracts in `tools/test-toolkit/tests/ci_workflow_contracts.rs` and the repo-deps integration suite. Preserve the existing area-drift independent comparison. Point all planning-only registry ownership at the new Rust modules. Update `scripts/shipped_schemas.py` and the schemas coordinator contract for the added context formats and retired scope receipt. Move tests in `test_ci_local.py`, `test_completion.py`, `test_cross_check.py`, `test_evidence_reuse.py`, `test_hosted_observations.py`, `test_local_evidence.py` and `test_resolved_plan.py` to retained assertions against fixture artifacts, eliminating Python planner imports. Use frozen plans for retained Python completion, runner and schema fixture construction. Use the real Rust adapter for the end-to-end recipe, seed, cross-check and hook contracts. Remove all Python planner imports from both groups.
  - Run workflows with fixture pins and canonical plans for both deployment changes. Verify the bootstrap still uses the old planner everywhere and the cutover uses the new planner everywhere. Preserve exact-plan artifact references through post-merge certification and release authorization.

**Checkpoint.** A fixture push, local command and hosted scope command produce the same canonical plan for the same inputs. No production adapter in the cutover still invokes a Python planner or scope-note transport.

## Phase 5 — Prove parity and remove Python scope

- [x] **Prove executable paths**
  - Run one-host prebuilt smoke with Cargo, rustc and legacy helper shims set to fail and log every invocation. A valid published ordinary hit and an evidence-only carried-plan operation must succeed with zero toolchain/discovery/key-helper subprocesses. Change current evidence from a pass to a qualified failure and check the executing row returns with zero selection calls. On an explicit cold miss allow only the intended metadata invocation and assert no workspace compilation. Repair any unexpected dependency and pass the invocation contract before declaring parity. This is a deterministic acceptance test with no startup timing threshold.
  - Exercise real hook, local and hosted adapter paths in hermetic fixtures. A malformed request or failed recalculation emits no dispatch and fails the scope step. A missing/corrupt remote selection with usable request inputs recalculates. Assert current evidence can remove or restore a cell without changing the pristine selection; apply local bans after the refresh. Check stdout contract, diagnostics, atomic writes, oversized plans/projections and provenance rejection. Test admission of trusted runs and selection-only submissions and refusal during paused authority without losing artifacts.

- [x] **Retire planner**
  - Remove `scripts/ci/affected_scope.py` and `test_affected_scope.py` after parity and caller migration. Remove `test_inputs.py` and its old scanner tests after transferring their semantic coverage. Remove `build_key.py` and its Python-only boundary tests after moving deterministic key coverage to the shared Rust helper and `ci-build key` contract, the old hook planner stub, scope note fixtures tied to live adapters, note-only `evidence-client/lib/src/scope.rs` APIs and their CLI wiring, and the scope-note runtime glue in `local_evidence.py`. Keep schema/migration fixtures consumed as historical data. Remove the remaining scope-note runtime inventory branch in `tools/evidence-store/cli/inventory.ts` through the R2 retirement boundary and remove the scope classification from `evidence-client/lib/src/migration/notes.rs` after the one-time import. Freeze the original migration evidence for historical tests. Remove or replace the planner import in every retained companion, completion, seed, release and hook test recorded in Phase 1.
  - Remove Python runner references from `just/ci-local.just`, `scripts/Cargo.toml` suite ownership metadata, and the shared gate-input policy's retired paths. Update generated schema mirrors only through their owning generator. Use `git grep` and `rg --hidden` over workflows, hooks, recipes, sources and Python imports, plus the cutover fixture, to demonstrate no live `affected_scope.py` invocation and no scope-note fetch/read/write. Keep only labeled historical fixture references.

- [x] **Verify coverage**
  - Run canonical area `just test` and `just lint` for ci-planner and evidence-client, plus focused nextest/Just checks for repo-deps, test-toolkit workflow/schema contracts, affected distro/release companion contracts, and the sniff/hash helper slices. Use the rust-testing Test Toolkit and L1 fake services without credentials or GUI focus. Preserve repository input literals for narrowed tests. Run each area suite once after its parallel slices are integrated. Do not add full-workspace CI or new gates.
  - Verify both new packages on macOS, Linux, native Windows and WSL2 using qualifying per-cell evidence where present; use existing source/host and archive paths for missing proof. Attach the result by exact tree and environment. Keep hosted release-readiness proof separate from local rehearsal proof. Audit the Input Robustness Matrix and the bindings of every CLI loader.

**Checkpoint.** Final adapter rehearsal and focused verification pass. The implementation log accounts for every mismatch, removed rule or test, and both deployment boundaries.

## Phase 6 — Finish docs and rehearse production rollout

- [x] **Document operations**
  - Update the planner/evidence area READMEs and topic docs, `docs/topics/ci-cd.md`, `docs/cicd/{test-inputs,schema-versions,evidence-ingestion,release-planning}.md`, `.github/ci/{README.md,schemas/README.md}`, `docs/distribution.md`, dependency docs, and rust-devops, sniff and os guidance. Describe cache miss reasons, the separation between stored selection and runnable output, lookup and conflict recovery, protected sweeping, hook modes, seed/recheck behavior, the pin update and release recovery. Add a Mermaid flow for ordinary lookup through re-projection and publication. Remove planned markers when behavior lands. Update root operating guidance and any changed caller skills through their canonical sources and publish recipes.
  - Record the Rust public command help, schema versions, exact parity results, diagnostics and any departures from the spec, along with the notices and deployment evidence named below. Check the final plan for scope or test coverage invented by the implementation.

- [x] **Rehearse deployment**
  - Save reproducible bootstrap and cutover changes for review. Use a temporary Git index to export bootstrap and cutover patches against the starting worktree's agreed handoff baseline. The ordinary index stays untouched. Rehearse from a fixture copy of the handoff tree through bootstrap, trusted asset/pin installation, protected sweep certificate, cutover, conflict retry and coordinated rollback. Keep production refs, credentials and publications untouched during rehearsal.
  - In the implementation log attach the deployable change boundaries, mock asset and certificate checks, exact rollback diff and test commands, verified portability and the status of live prerequisites. Name the configured R2 authority/ingestion capability, protected maintenance environment, release App secret presence (`RELEASE_APP_ID`, `RELEASE_APP_BOT_LOGIN`, `RELEASE_APP_PRIVATE_KEY`), and asset floors without printing any secret. A missing live capability stays visible in the production checklist. The rehearsal uses bounded fixtures and completes independently.
  - Finish in the active directory with the implementation ready for review. Keep live production acceptance tied to the receipts below.

**Checkpoint.** Both rollout changes, the rollback and production instructions have been exercised against controlled fixtures. The review receives the complete code and deployment sequence.

### Production acceptance sequence

1. Verify the R2 handoff and protected writer capability. Land the bootstrap change on `main` with the old planner and scope note still active. Gather qualifying four-environment L1 evidence for both new packages at the release tree, using the existing post-merge and seed paths for outstanding cells. The existing release process verifies release readiness and publishes the distribution after acceptance of its Release PR.
2. Generate the planner and plan-aware evidence-client pins from actual published asset provenance; verify the four planner assets, the advertised compatibility and floor, and a toolchain-free smoke. Use the compatible evidence-client maintenance asset in the protected production sweep and retain its certificate showing complete plan coverage. Automatic plan publication begins only after that certificate is recorded.
3. Land the verified pins and all consumer and scope transport switches in one cutover change. Verify the first trusted default-branch run, an ordinary PR plan, and a scope-only inbox submission through durable admission and acknowledgment. Check that the hook, local and CI results agree for the same context, scope-note refs remain historical, and CI keeps the existing artifact and gate behavior. A failed install or bad recalculation fails scope before dispatch. Recover publication or ingestion through the existing protected retry path. Use the rehearsed R2-only rollback for a consumer cutover failure.