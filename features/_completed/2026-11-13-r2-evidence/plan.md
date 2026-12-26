---
kind: plan
created: 2026-11-19
status: planned
phase: 8
total_phases: 7
agent: codex/gpt-6.2-sol
yolo: true
env-allow: []
source_files_during_phase_1:
- darkmatter/cli/tests/l1/schema_validate_yaml.rs
docs_updated_during_phase_1:
- docs/cicd/schema-versions.md
- features/2026-11-13-r2-evidence/caller-ledger.md
- schemas/ci-evidence.yaml
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
- darkmatter
- darkmatter-cli
- evidence-client
- evidence-client-cli
- queue-cli
- release
- release-guard
- repo-deps
- sniff-detection-cli
- test-toolkit
- tree-hugger
- tree-hugger-cli
- unchained-ai-cli
last_completed_attempt:
  phase: 4
  id: 4f643858-4686-47d6-bbab-5f7e9c3cdc48
source_files_during_phase_2:
- .github/ci/evidence-authority.json
- Cargo.lock
- evidence-client/cli/src/forge.rs
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/inbox.rs
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/migration.rs
- evidence-client/cli/src/operator.rs
- evidence-client/cli/src/producers.rs
- evidence-client/cli/src/readers.rs
- evidence-client/cli/src/support.rs
- evidence-client/cli/tests/l1/cutover.rs
- evidence-client/cli/tests/l1/hosted.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/cli/tests/l1/migration.rs
- evidence-client/cli/tests/l1/producers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/lib/Cargo.toml
- evidence-client/lib/src/config.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/cutover_state.rs
- evidence-client/lib/src/contracts/document.rs
- evidence-client/lib/src/contracts/maintenance.rs
- evidence-client/lib/src/contracts/pointers.rs
- evidence-client/lib/src/contracts/promotion_boundary.rs
- evidence-client/lib/src/git_inputs/gix_backend.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/src/github/inbox_objects.rs
- evidence-client/lib/src/inbox.rs
- evidence-client/lib/src/inbox/manifest.rs
- evidence-client/lib/src/inbox/payload.rs
- evidence-client/lib/src/inbox_transport.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/migration/authority.rs
- evidence-client/lib/src/migration/authority/github.rs
- evidence-client/lib/src/migration/import.rs
- evidence-client/lib/src/migration/mod.rs
- evidence-client/lib/src/operator/private.rs
- evidence-client/lib/src/operator/provision.rs
- evidence-client/lib/src/pending.rs
- evidence-client/lib/src/pending/manifest.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/provenance.rs
- evidence-client/lib/src/provenance/receipt.rs
- evidence-client/lib/src/provenance/setup.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/recording.rs
- evidence-client/lib/src/recording/public_proof.rs
- evidence-client/lib/src/recording/public_staging.rs
- evidence-client/lib/src/recording/staged.rs
- evidence-client/lib/src/release/readiness.rs
- evidence-client/lib/src/retention.rs
- evidence-client/lib/src/retention/scan.rs
- evidence-client/lib/src/storage/append.rs
- evidence-client/lib/src/storage/pointer.rs
- evidence-client/lib/tests/l1/append.rs
- evidence-client/lib/tests/l1/common/memory.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/cutover.rs
- evidence-client/lib/tests/l1/differential.rs
- evidence-client/lib/tests/l1/documents.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/inbox_git.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/operator.rs
- evidence-client/lib/tests/l1/pending.rs
- evidence-client/lib/tests/l1/promotion.rs
- evidence-client/lib/tests/l1/provenance.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/transport.rs
- just/ci-local.just
- just/devops.just
- scripts/ci-build-archive-tests.rs
- scripts/ci-plan-render.rs
- scripts/ci-push/bucket.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/host.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/integration/push.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/review.rs
- scripts/ci-push/tests/bucket.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/evidence_client.py
- scripts/ci/seed.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_seed.py
- scripts/cross-check.sh
docs_updated_during_phase_2:
- docs/cicd/schema-versions.md
- docs/dependencies.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/cutover.md
- evidence-client/docs/dependencies.md
- evidence-client/docs/hosted.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/operations.md
- evidence-client/docs/overview.md
- evidence-client/docs/promotion.md
- evidence-client/docs/qualification.md
- evidence-client/docs/recording.md
- evidence-client/docs/retention.md
- evidence-client/docs/storage.md
- schemas/ci-evidence.yaml
docs_created_during_phase_2:
- evidence-client/docs/inbox.md
skills_files_updated_during_phase_2:
- .claude/skills/os/windows.md
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_3:
- .github/actions/setup-release-plz/action.yml
- .github/actions/setup-release-plz/release-plz-0.4.3-draft-report.patch
- .github/ci/schemas/contract.json
- .github/workflows/ci.yml
- .github/workflows/distribute-binaries.yml
- .github/workflows/evidence-ingest.yml
- .github/workflows/release-plz.yml
- .github/workflows/release-publication.yml
- Cargo.lock
- Cargo.toml
- evidence-client/cli/Cargo.toml
- evidence-client/cli/src/release.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/release_manifest.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/release.rs
- evidence-client/lib/src/release/authorize.rs
- evidence-client/lib/src/release/proposal.rs
- evidence-client/lib/src/release/readiness.rs
- evidence-client/lib/src/release/reconcile.rs
- evidence-client/lib/src/release/reviewed.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/robustness.rs
- prompts/release.md
- queue/cli/tests/cli_integration.rs
- release/guard/Cargo.toml
- release/guard/src/main.rs
- release/guard/tests/committed.rs
- release/justfile
- release/lib/Cargo.toml
- release/lib/examples/version_bump_check.rs
- release/lib/src/changelog.rs
- release/lib/src/git.rs
- release/lib/src/lib.rs
- release/lib/src/lockfile.rs
- release/lib/src/manifests.rs
- release/lib/tests/contracts.rs
- schemas/ci-evidence.yaml
- scripts/ci/affected_scope.py
- scripts/ci/distribution.py
- scripts/ci/local_evidence.py
- scripts/ci/release_path.py
- scripts/ci/schema.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_distribution.py
- sniff/cli/tests/l1/snapshots.rs
- sniff/cli/tests/l1/snapshots/l1__snapshots__help_output.snap
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
- tree-hugger/cli/tests/fixtures/golden/symbols.json
- tree-hugger/cli/tests/fixtures/golden/symbols.jsonl
- tree-hugger/cli/tests/symbols/golden.rs
- tree-hugger/lib/src/lib.rs
- tree-hugger/lib/src/shared/schema_v2/mod.rs
- unchained-ai/cli/tests/cli.rs
docs_updated_during_phase_3:
- .github/ci/README.md
- docs/cicd/schema-versions.md
- docs/dependencies.md
- docs/releases.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/dependencies.md
- evidence-client/docs/release.md
docs_created_during_phase_3:
- release/README.md
- release/docs/dependencies.md
- release/docs/guard.md
skills_files_updated_during_phase_3:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_4:
- .github/ci/environments.json
- .github/ci/schemas/contract.json
- .github/workflows/ci-infra-retry.yml
- .github/workflows/ci.yml
- .github/workflows/evidence-client-bootstrap.yml
- .github/workflows/evidence-ingest.yml
- .github/workflows/evidence-maintenance.yml
- .github/workflows/evidence-monitoring.yml
- .github/workflows/pr-health.yml
- .github/workflows/release-publication.yml
- evidence-client/cli/src/actions.rs
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/inbox.rs
- evidence-client/cli/src/maintenance.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/certify.rs
- evidence-client/lib/src/anchors/historical.rs
- evidence-client/lib/src/client.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/hosted/audit.rs
- evidence-client/lib/src/inbox_transport.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/provenance.rs
- evidence-client/lib/src/provenance/receipt.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/inbox_git.rs
- evidence-client/lib/tests/l1/promotion.rs
- evidence-client/lib/tests/l1/provenance.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/tests/fixtures/release-plan/plan.json
- justfile
- schemas/ci-evidence.yaml
- scripts/ci-plan-render.rs
- scripts/ci-plan-tests.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/fixtures/pre-push/affected_scope_stub.py
- scripts/ci/fixtures/pre-push/plans/plan-macos-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-macos-two-packages.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-absent.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-reused.json
- scripts/ci/hosted_observations.py
- scripts/ci/reuse_validation.py
- scripts/ci/schema.py
- scripts/ci/seed.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_reuse_validation.py
- scripts/ci/test_schema.py
- scripts/ci/test_seed.py
- tools/test-toolkit/src/archive_guard.rs
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_4:
- .github/ci/README.md
- .github/ci/schemas/README.md
- CLAUDE.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/schema-versions.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/anchors.md
- evidence-client/docs/cli.md
- evidence-client/docs/hosted.md
- evidence-client/docs/inbox.md
- evidence-client/docs/input-validation.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_5:
- .github/workflows/distribute-binaries.yml
- .github/workflows/evidence-client-bootstrap.yml
- .github/workflows/evidence-cutover.yml
- .github/workflows/evidence-maintenance.yml
- .github/workflows/evidence-monitoring.yml
- evidence-client/cli/src/migration.rs
- evidence-client/cli/src/operator.rs
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/operator.rs
- evidence-client/lib/src/migration/import.rs
- evidence-client/lib/src/operator/provision.rs
- evidence-client/lib/tests/l1/differential.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/tests/fixtures/parity_program.py
- scripts/ci/affected_scope.py
- scripts/ci/evidence_client_pin.py
- scripts/ci/evidence_cutover.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_evidence_cutover.py
- scripts/ci/test_setup_evidence_client.py
- scripts/distribution/build.sh
- scripts/distribution/test_inspect.py
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_5:
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/cutover.md
- evidence-client/docs/installation.md
- evidence-client/docs/operations.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_6:
- .github/workflows/evidence-retirement.yml
- evidence-client/cli/src/operator.rs
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/operator.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/historical.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/migration/authority/github.rs
- evidence-client/lib/src/operator.rs
- evidence-client/lib/src/operator/cloudflare.rs
- evidence-client/lib/src/operator/provision.rs
- evidence-client/lib/src/operator/retirement.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/tests/l1/cutover.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/operator.rs
- scripts/Cargo.toml
- scripts/ci/affected_scope.py
- scripts/ci/evidence_retirement.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_evidence_retirement.py
docs_updated_during_phase_6:
- .github/ci/README.md
- CLAUDE.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/evidence-store.md
- docs/cicd/evidence.md
- docs/cicd/schema-versions.md
- docs/dependencies.md
- docs/distribution.md
- docs/releases.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/cutover.md
- evidence-client/docs/operations.md
- evidence-client/docs/overview.md
- evidence-client/docs/retention.md
- evidence-client/docs/scope.md
docs_created_during_phase_6:
- evidence-client/docs/retirement.md
skills_files_updated_during_phase_6:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_7:
- evidence-client/cli/tests/l1/common.rs
- evidence-client/cli/tests/l1/cutover.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/cli/tests/l1/producers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/lib/tests/l1/differential.rs
- scripts/ci-push/integration/evidence_fixture.rs
docs_updated_during_phase_7: []
docs_created_during_phase_7: []
skills_files_updated_during_phase_7:
- .claude/skills/os/SKILL.md
- .claude/skills/os/windows.md
- .claude/skills/os/wsl.md
source_code:
- .github/actions/setup-release-plz/action.yml
- .github/actions/setup-release-plz/release-plz-0.4.3-draft-report.patch
- .github/ci/environments.json
- .github/ci/evidence-authority.json
- .github/ci/schemas/contract.json
- .github/workflows/ci-infra-retry.yml
- .github/workflows/ci.yml
- .github/workflows/distribute-binaries.yml
- .github/workflows/evidence-client-bootstrap.yml
- .github/workflows/evidence-cutover.yml
- .github/workflows/evidence-ingest.yml
- .github/workflows/evidence-maintenance.yml
- .github/workflows/evidence-monitoring.yml
- .github/workflows/evidence-retirement.yml
- .github/workflows/pr-health.yml
- .github/workflows/release-plz.yml
- .github/workflows/release-publication.yml
- Cargo.lock
- Cargo.toml
- darkmatter/cli/tests/l1/schema_validate_yaml.rs
- evidence-client/cli/Cargo.toml
- evidence-client/cli/src/actions.rs
- evidence-client/cli/src/forge.rs
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/inbox.rs
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/maintenance.rs
- evidence-client/cli/src/migration.rs
- evidence-client/cli/src/operator.rs
- evidence-client/cli/src/producers.rs
- evidence-client/cli/src/readers.rs
- evidence-client/cli/src/release.rs
- evidence-client/cli/src/support.rs
- evidence-client/cli/tests/l1/common.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/cli/tests/l1/cutover.rs
- evidence-client/cli/tests/l1/hosted.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/cli/tests/l1/migration.rs
- evidence-client/cli/tests/l1/operator.rs
- evidence-client/cli/tests/l1/producers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/lib/Cargo.toml
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/certify.rs
- evidence-client/lib/src/anchors/historical.rs
- evidence-client/lib/src/client.rs
- evidence-client/lib/src/config.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/cutover_state.rs
- evidence-client/lib/src/contracts/document.rs
- evidence-client/lib/src/contracts/maintenance.rs
- evidence-client/lib/src/contracts/pointers.rs
- evidence-client/lib/src/contracts/promotion_boundary.rs
- evidence-client/lib/src/contracts/release_manifest.rs
- evidence-client/lib/src/git_inputs/gix_backend.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/src/github/inbox_objects.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/hosted/audit.rs
- evidence-client/lib/src/inbox.rs
- evidence-client/lib/src/inbox/manifest.rs
- evidence-client/lib/src/inbox/payload.rs
- evidence-client/lib/src/inbox_transport.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/migration/authority.rs
- evidence-client/lib/src/migration/authority/github.rs
- evidence-client/lib/src/migration/import.rs
- evidence-client/lib/src/migration/mod.rs
- evidence-client/lib/src/operator.rs
- evidence-client/lib/src/operator/cloudflare.rs
- evidence-client/lib/src/operator/private.rs
- evidence-client/lib/src/operator/provision.rs
- evidence-client/lib/src/operator/retirement.rs
- evidence-client/lib/src/pending.rs
- evidence-client/lib/src/pending/manifest.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/provenance.rs
- evidence-client/lib/src/provenance/receipt.rs
- evidence-client/lib/src/provenance/setup.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/recording.rs
- evidence-client/lib/src/recording/public_proof.rs
- evidence-client/lib/src/recording/public_staging.rs
- evidence-client/lib/src/recording/staged.rs
- evidence-client/lib/src/release.rs
- evidence-client/lib/src/release/authorize.rs
- evidence-client/lib/src/release/proposal.rs
- evidence-client/lib/src/release/readiness.rs
- evidence-client/lib/src/release/reconcile.rs
- evidence-client/lib/src/release/reviewed.rs
- evidence-client/lib/src/retention.rs
- evidence-client/lib/src/retention/scan.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/src/storage/append.rs
- evidence-client/lib/src/storage/pointer.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/append.rs
- evidence-client/lib/tests/l1/common/memory.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/cutover.rs
- evidence-client/lib/tests/l1/differential.rs
- evidence-client/lib/tests/l1/documents.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/inbox_git.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/operator.rs
- evidence-client/lib/tests/l1/pending.rs
- evidence-client/lib/tests/l1/promotion.rs
- evidence-client/lib/tests/l1/provenance.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/robustness.rs
- evidence-client/lib/tests/l1/transport.rs
- evidence-client/tests/fixtures/parity_program.py
- evidence-client/tests/fixtures/release-plan/plan.json
- just/ci-local.just
- just/devops.just
- justfile
- prompts/release.md
- queue/cli/tests/cli_integration.rs
- release/guard/Cargo.toml
- release/guard/src/main.rs
- release/guard/tests/committed.rs
- release/justfile
- release/lib/Cargo.toml
- release/lib/examples/version_bump_check.rs
- release/lib/src/changelog.rs
- release/lib/src/git.rs
- release/lib/src/lib.rs
- release/lib/src/lockfile.rs
- release/lib/src/manifests.rs
- release/lib/tests/contracts.rs
- schemas/ci-evidence.yaml
- scripts/Cargo.toml
- scripts/ci-build-archive-tests.rs
- scripts/ci-plan-render.rs
- scripts/ci-plan-tests.rs
- scripts/ci-push/bucket.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/host.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/integration/push.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/review.rs
- scripts/ci-push/tests/bucket.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/distribution.py
- scripts/ci/evidence_client.py
- scripts/ci/evidence_client_pin.py
- scripts/ci/evidence_cutover.py
- scripts/ci/evidence_retirement.py
- scripts/ci/fixtures/pre-push/affected_scope_stub.py
- scripts/ci/fixtures/pre-push/plans/plan-macos-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-macos-two-packages.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-absent.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-reused.json
- scripts/ci/hosted_observations.py
- scripts/ci/local_evidence.py
- scripts/ci/release_path.py
- scripts/ci/reuse_validation.py
- scripts/ci/schema.py
- scripts/ci/seed.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_distribution.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_evidence_cutover.py
- scripts/ci/test_evidence_retirement.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_reuse_validation.py
- scripts/ci/test_schema.py
- scripts/ci/test_seed.py
- scripts/ci/test_setup_evidence_client.py
- scripts/cross-check.sh
- scripts/distribution/build.sh
- scripts/distribution/test_inspect.py
- sniff/cli/tests/l1/snapshots.rs
- sniff/cli/tests/l1/snapshots/l1__snapshots__help_output.snap
- tools/test-toolkit/src/archive_guard.rs
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
- tree-hugger/cli/tests/fixtures/golden/symbols.json
- tree-hugger/cli/tests/fixtures/golden/symbols.jsonl
- tree-hugger/cli/tests/symbols/golden.rs
- tree-hugger/lib/src/lib.rs
- tree-hugger/lib/src/shared/schema_v2/mod.rs
- unchained-ai/cli/tests/cli.rs
documentation:
- .claude/skills/os/SKILL.md
- .claude/skills/os/windows.md
- .claude/skills/os/wsl.md
- .claude/skills/rust-devops/ci-cd.md
- .github/ci/README.md
- .github/ci/schemas/README.md
- CLAUDE.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/evidence-store.md
- docs/cicd/evidence.md
- docs/cicd/schema-versions.md
- docs/dependencies.md
- docs/distribution.md
- docs/releases.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/anchors.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/cutover.md
- evidence-client/docs/dependencies.md
- evidence-client/docs/hosted.md
- evidence-client/docs/inbox.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/installation.md
- evidence-client/docs/operations.md
- evidence-client/docs/overview.md
- evidence-client/docs/promotion.md
- evidence-client/docs/qualification.md
- evidence-client/docs/recording.md
- evidence-client/docs/release.md
- evidence-client/docs/retention.md
- evidence-client/docs/retirement.md
- evidence-client/docs/scope.md
- evidence-client/docs/storage.md
- features/2026-11-13-r2-evidence/caller-ledger.md
- release/README.md
- release/docs/dependencies.md
- release/docs/guard.md
- schemas/ci-evidence.yaml
implemented: true
completed_phase: 7
---

# R2 evidence implementation plan

## Summary and Definition of Done

Finish the Rust evidence client already in the checkout. Replace per-environment Git-note evidence and the Worker/D1 service with a private Standard R2 bucket. Hosts submit proof through Git. Protected Actions jobs validate and persist proof. The canonical planner can reuse validated inbox evidence before ingestion, and it uses durable evidence afterward. Release readiness opens a draft Release PR from proven commit H. A separately verified acceptance creates commit A, which receives the tags and Releases.

Implementation is ready for review when:

- Host submissions reach the public inbox with only bounded, validated proof. Local and same-repository CI readers resolve inbox and bucket candidates together. Forks execute their scheduled plan. Hosted artifact ingestion and inbox acknowledgment recover from interruption without rerunning successful tests.
- Runtime authority comes from committed main. Conditional writes, independent revision keys, promotion, certification and expiry preserve unresolved outcomes, source identities and release pins through races and restarts.
- The canonical planner retains package-level decisions and area fan-out. Post-merge planning follows the admitted tip, accounts for all four environments, preserves known failures and executes missing proof. Manual re-check recovers a lost run. The merge gate stays a fold of blocking job results.
- The Release PR guard and publication paths prove that verified release-only edits use H's evidence, that tags point to A, and that stale, edited, incomplete and partially published releases are handled as specified.
- Focused offline tests prove the full lifecycle, including migration, rollback rehearsal, reader portability and inventory-pinned retirement. The deployment runbook contains the exact sequence and receipts for live bootstrap, cutover, recovery and retirement. Production state is reported separately from implementation and rehearsal results.

The seven phases are the non-interactive implementation and rehearsal sequence. The production rollout at the end is the post-review operating sequence. This preserves the spec's explicit ownership of production credentials, protected merges and destructive retirement without putting a person between implementation phases. The draft Release PR's acceptance is production behavior exercised with fixtures in this plan.

## Phase 1 — Establish the implementation baseline

### Necessary Rules

1. **Keep the existing Rust client.** Start from `evidence-client/{lib,cli}`, its workspace membership, contract and differential corpora, and the existing caller ledger and implementation log beside this plan. Qualifying proof for unchanged code carries forward. The log records completed contract, storage, caller and migration work, and failed live bootstrap/cutover attempts. Its old phase numbers and the archived plan's host-writer, nightly and direct-release assumptions have no execution authority. The November 19 frontmatter rulings govern the remaining changes.
2. **Use one authority document.** Commit `.github/ci/evidence-authority.json` initially as `{"kind":"cutover_state","schema_version":1,"state":"notes","reason":"Bootstrap and migration staging"}`. Reuse the strict `CutoverState` contract in `contracts/cutover_state.rs`. Resolve the exact main ref of the configured canonical GitHub repository (ID `1131837348`), then load that commit's file. Require full commit IDs. Use GitHub's ref/contents reads pinned to that SHA for hosted callers and the same method for online local callers. Cache only successfully validated canonical-main readings, atomically under the owner-restricted client directory, with repository ID and commit. Only transport unreachability on a local host permits use of that cache. A live missing file, unauthorized or malformed response, unsupported version or inconsistent ref/object pauses even with a cached value. Hosted failures pause. An unavailable reader never infers notes from missing credentials. Replace `migration::read_authority`, `cli/src/support.rs::authority`, `operator cutover`, `scripts/ci/evidence_client.py::read_authority`, and `scripts/ci-push/bucket.rs::Bucket::read`. Import/export get the same explicit authority reading. Remove the old control key and any R2 control writes.
3. **Separate authority and storage availability.** `config.rs::family` maps empty environment values to unset before grouping. A wholly unset family is absent. Partial or invalid configured families and conflicting populated families report errors using safe field names. Local config accepts Object Read only and keeps existing Unix/Windows/WSL2 protections. CLI readers use the existing pin when present and the trusted source bootstrap path before the pin lands. The Python launcher passes repository context through and removes its `is_configured` authority shortcut. Each planning request resolves authority once and reuses the result. Before the first hosted write and before acknowledgment, the protected command rechecks authority. `notes` keeps the note production path, `paused` schedules conservatively and retains sources, and `r2` enables inbox and durable evidence. A no-bucket R2 reader still checks the inbox. Explicit protected migration commands may fill R2 during pause without enabling normal ingestion or reuse. Evidence is `config::load`, its two credential families, and the authority-signal and secrets-before-merge rulings.
4. **Check setup policy and runtime provenance with their own identities.** Repository-admin setup checks the full active `evidence-inbox` ruleset over `refs/heads/evidence/inbox/**`, with creation, update and deletion restrictions and Repository admin as the sole bypass. Verify the matching main merge bypass and record it in the immutable setup receipt. Preflight the actual same-repository hosted planner, host reader and protected ingestion reader and record positive reads before activation. Runtime checks repository ID `1131837348` and active rule types on the exact candidate branch. Follow ref-filtered repository activity pagination and bind the latest branch lifetime's creation to the full ref, accepted commit and stable actor ID. Reject a later update or ambiguous creation and recheck the ref after validation. Query `GET /repos/{owner}/{repo}/collaborators/{login}/permission` and require matching `user.id`, `user.type == "User"` and `permission == "admin"`. Runtime readers rely on the protected setup policy for bypass identities. Use same-repository workflow `GITHUB_TOKEN` in hosted planning and ingestion, and `GH_TOKEN`, then `GITHUB_TOKEN`, then non-interactive `gh auth token --hostname github.com` for host readers. An SSH push credential establishes Git access only. Missing, denied or conflicting facts make the candidate unavailable with a capability diagnostic. Independent durable evidence remains eligible. [Activity endpoint](https://docs.github.com/en/rest/repos/repos#list-repository-activities) · [Repository permission](https://docs.github.com/en/rest/collaborators/collaborators#get-repository-permissions-for-a-user) · [Ruleset visibility](https://docs.github.com/en/rest/repos/rules#get-a-repository-ruleset)
5. **Acknowledge a verified ref lifetime with an exact Git lease.** Use the fine-grained `EVIDENCE_INBOX_ACK_TOKEN` of a current repository admin, scoped to Contents write on this repository and stored only in `evidence-operator`. Key immutable ingestion and refusal acknowledgments by submission ID and creation activity ID. The ingestion record binds the full ref, verified commit and verified cells. Write it only after all cited records and bytes are discoverable. Before deletion recheck authority, durable acknowledgment and ref identity. Delete with an explicit lease `<full-ref>:<verified-commit>` and confirm absence. A moved ref, unavailable durable read or authorization failure prevents deletion. An already absent ref with matching durable acknowledgment is closed. On protected manual recovery, a permanently invalid payload, confirmed ineligible actor or definitively closed-unmerged PR for a deleted source ref qualifies for refusal after 14 days from creation. The same deadline applies to a failed source push only after complete exact-ref and PR lookups confirm no matching source or eligible PR. Keep an eligible or open matching PR pending and retain ambiguous or unavailable sources. Report their age and byte totals. Before lease deletion persist an immutable refusal acknowledgment with submission ID, full ref, exact commit, creation activity ID, timestamp and reason. A later source push may retry that saved ID after a verified refusal and confirmed ref absence. Evaluate the new creation activity as a fresh lifetime. A matching ingestion acknowledgment makes retry a no-op. An absent previously used ref with an unreadable or missing acknowledgment is indeterminate and cannot be recreated. [Branch deletion rules](https://docs.github.com/en/rest/repos/rules#create-a-repository-ruleset)
6. **Fix the inbox protocol.** Add `evidence-client/lib/src/inbox.rs` and CLI `inbox submit`, `inbox inspect`, `inbox ingest`. Use strict version-1 `inbox_submission` with repository ID, exact tested ref, head, tree, producing environment, original collection digests, planned cell coordinates and input descriptors, and sorted attachment digest and byte counts. The ref ID is lowercase SHA-256 of canonical manifest bytes through `biscuit-hash`. A synthetic commit has the tested head as its sole parent and contains only `manifest.json`, referenced original collections under `collections/`, and referenced immutable report/proof objects under `blobs/sha256/`. Require an empty-expectation `--force-with-lease=<full-ref>:` and reconcile an ambiguous response by reading and verifying the exact canonical manifest and tree already at that ref. Never update it. Reject unused members, invalid modes including symlinks and submodules, extra parents, traversal, duplicate names/member IDs, missing content and digest or size mismatch. Reuse the 256 KiB collection and record cap, 1 MiB control-document cap, 64 MiB member cap and 512 MiB aggregate hosted archive ceiling as absolute bounds. Count distinct payload blobs. Validate tree metadata and sizes before opening payloads. `hosted.rs`, `recording.rs` and `contracts/document.rs` supply these validators and limits. Git object reads and synthetic object writes use gix. Explicit fetch/push uses non-interactive Git transport, isolated from normal fetch refspecs.
7. **Publish only generated public proof.** Stage a structured public JUnit projection in the producer before digesting it: retain allowlisted suite/case names verified against the selected test listing, statuses and counts, omit properties, paths, custom messages, captured streams and failure text. Keep existing required JUnit structure and trusted test-name/count semantics via `recording::staged` and `contracts::proofs`. Publish command-gate proof only as the existing typed invocation and status with fixed recipe names and planned package identifiers. Exclude argv dumps, process output, absolute paths and environment payloads. Record relative proof names and fixed producer/environment metadata. Generate completion digests and new observation IDs against the staged public bytes. Previously recorded v3 IDs and bytes remain immutable. An earlier local-only result with unsafe bytes cannot be submitted under an altered ID. Preserve it locally, report the member and require a new proof run for that submission. Validate the allowlist and structural projection again on read, reject unsafe names and user-controlled free text, and keep the original unsanitized logs local. The public-transport ruling and the current recorder's digest binding require the projection before recording. Add tests for credential-shaped fixtures, captured output and private paths without including actual secrets.
8. **Route producers through Git in R2 mode.** `scripts/ci-push/evidence.rs::{publish_validation,stage_bundle}`, `scripts/ci-push/bucket.rs`, `.githooks/pre-push{,-dispatcher}`, `cli/src/producers.rs::{publish_hook,publish_rig,retry_upload}`, `scripts/cross-check.sh` and `scripts/ci/seed.py::{pin_revision,verifier_for}` use one manifest and submitter. Attempt create-only submission before the ordinary source push, with the tested commit as parent. Scope recursion bypass to validated inbox-only internal pushes. Keep the scope-note path and original note-era proof. In R2 mode, a transport error reports submission failure and retains the staged bundle and ID. The existing gate outcome alone decides whether the ordinary push continues. A landed source push with no inbox proof leaves unproved cells scheduled. An accepted ref whose source did not land stays pending until the exact tested source or an eligible merged context is confirmed. While paused, stage locally and replay after activation. Replace production `retry-upload` with `inbox submit` against the saved bundle. Reuse its original ID and create-only lease, reconcile an already accepted matching ref without another push, and apply Rule 5 when the ref is absent. Retries reuse saved proof and never require host S3 writes or new test execution.
9. **Match eligible scope before merging candidates.** Main submissions require a tested main tip or verified ancestor. Branch submissions require the canonical repository and exact ref, with an original head reachable from its verified branch tip or a verified same-repository merged PR context. An open PR gets main, its own PR and branch, and matching inbox candidates. Main gets its records and eligible verified merged contexts. Recompute input identity at original and requested heads from the requested closure. Preserve exact-tree no-closure fallback, same-environment matching and all four producing environments for narrowed reads. Read inbox before R2. Across at most three discovery rounds share one planning-request budget of 100 candidate refs and 512 MiB of total downloaded proof, including retries. Keep Rule 6's per-submission and per-member bounds. Retry moving or vanished refs and changed consulted indexes with the evaluator's existing bounded freshness checks. A cap or failed lookup reports an unavailable source and executes cells still unproved. Resolve qualified groups together with unchanged lineage, retry and failure ordering. When durable ordering cannot be read, report verified pending failures and schedule work for pending passes. A successful absence lookup can establish an empty durable lane. Preserve a newer unresolved durable failure even when the inbox supplies a pass. Wire `qualification::{lookup,resolve}`, `cli/src/readers.rs`, `evidence_client.py::verify` and `affected_scope.py::{evidence_authority,blocking_inherited_cells}`. Inbox matches serve planning. Anchors and release require durable proof.
10. **Separate attempt identity from integrity.** Use an OS-random UUIDv4 in lowercase simple form, generated once per fresh CAS attempt and never reused across appends, compactions or process restarts. A transport retry of the same create compares canonical bytes. `CellIndex` and `MainPointer` retain their existing key, SHA-256 and size fields. Their validators accept the new revision key shape and verify scope, cell and inputs from the parsed key separately from the digest. Write envelope version 2 for new pointer/index and sweep shapes. Keep read-only v1 digest-key support for frozen contracts and historical manifests. There is no production revision migration because the November 19 ruling records an empty evidence bucket. Replace integrity-derived lookups in `storage/append.rs`, `recording.rs::read_record`, `promotion.rs`, `qualification/lookup.rs`, `retention.rs`, `release/readiness.rs` and `migration/import.rs`. The existing `Keys::revision`, `parse_revision` and `contracts/pointers.rs::revision_problems` currently couple those values.
11. **Use two completed sweeps for both objects.** Add paginated unreferenced-revision entries to the sweep manifest alongside blobs. Delete an orphan only when two complete sweeps at least 24 hours apart saw the same unreferenced object version. Use the existing sealed-snapshot eligibility and 14-day grace rules independently. Hold all release, legacy, promotion and live grace citations. Bound first index publication of a created revision to one hour measured from its first create attempt, with the existing bounded request retries. Discard that attempt on expiry and regenerate from the current index. Outstanding request budgets must fit inside that window. Recheck the affected index before deleting a revision. A lost CAS reconciles via the current index without adopting an older orphan. The one-use key, bounded publication lifetime and two-sweep window remove the recycled-key race in `retention.rs::{scan_revisions,compact}`. Revalidate blob presence after publishing an index and repair from the incoming source. A remaining missing blob removes passing qualification and preserves failure metadata. [R2 conditional write semantics](https://developers.cloudflare.com/r2/api/s3/conditional-operations/)
12. **Port the historical WSL2 audit fallback.** Keep current behavior through note-era bootstrap and make it available to protected historical anchor recovery after the Python deletion. Port `reuse_validation.py::{legacy_audits_passed,resolve_anchors}`'s legacy branch beside `anchors/certify.rs::{count_audits,run_jobs}`. Require a successful reachable historical scheduled run, an environment scheduled in the policy committed at that run, no certification for any scheduled environment, and at least one audit job with every audit successful. Preserve pagination limits and fail closed on incomplete pages. Report it as historical recovery context with no invented covered cells. R2 anchors still require a durable verified certification to advance. The Python function and its existing call in `resolve_anchors` demonstrate a live dependency worth preserving until Python removal.
13. **Keep one scheduling and certification path.** Apply the relevant owned integration from `2026-11-06-merge-triggered-os-runs` in Phase 4. Keep notes bootstrap operational on the staged branch. The first implementation merge can remove CI's nightly once the manual re-check recovers missed ingestion/promotion under R2 and can prove the exact bootstrap revision under notes. `ci.yml` uses `ci-post-merge`, never cancels an active push or `recheck`, and re-admits current main at run start. A separate explicit full dispatch keeps existing full-scope semantics. Remove the CI schedule and its current environment policy entries, preserve historical schedule readers, and keep unrelated schedules. `evidence-maintenance.yml` and `evidence-monitoring.yml` become protected dispatches. Keep `ci.yml` push `branches: [main]`. Add `'evidence/inbox/**'` to `pr-health.yml`'s existing push `branches-ignore: [main]` so ordinary branch pushes still run PR health. Keep `pull_request_target` metadata-only. CI completion and protected manual recovery drive ingestion. Main-only protected preplanning promotes completed PR ranges before final planning. The same resolved plan drives execution and per-environment certification. Keep fail-forward run admission/outcome records even with no report. `2026-11-06-os-failure-reports` owns the run record field semantics.
14. **Generate proposals with release-plz, then guard them.** Use the pinned `release_path.py update` (`release-plz update`) and `calculation_report` in an isolated checkout of H to derive the default package set and material before requesting the canonical release plan. Keep `release-plz-` branch naming. Add a protected proposal record under `rb/release-proposals/{head}.json` binding repository, H/tree, branch, GitHub PR number, App identity and the sorted selected packages. Use a deterministic per-H branch and create-only record; reconcile a lost PR response using the exact head ref, verified App author, base and draft provenance. Supersede any stale draft only after verifying those facts. Maintain the existing write concurrency group for draft, acceptance and partial-batch recovery. Same-H retries preserve author edits. Persist the generated new changelog entry as the release notes source. The owning release-process design specifies bounded Z.ai drafting with deterministic release-plz notes on missing credentials, bad response or timeout. Notes generation receives committed package changes only and no evidence writer or App key.
15. **Apply the parsed guard at the canonical planner and publisher.** Put the `release` library and the `release-cli` package exposing the `release-guard` binary in `release/{lib,cli}`, register them in the root workspace, and add the area’s canonical Just recipes. Use the owner spec's parsed TOML and changelog comparison, committed trees through gix and versioned verdict, with exit codes 0/1/2 for conforming/rejected/error. Verify App PR identity against the protected proposal record. Require H as integration base, exact PR head, accepted merge provenance and A/tree equal to the accepted PR head's tree. Permit only the specified member version, related internal dependency/lockfile and new changelog edits. Refuse any external dependency change, unrelated config, mode change or embedded/read changelog. Add the four version-pinned test repairs from the owner spec before applying reuse. Only the affected range attributable to verified release edits is suppressed. Older anchor debt, full dispatch and ordinary PRs use ordinary planning. A rejected Release PR gets a failed guard result and has no alternate publication route. `affected_scope.py` records the verdict in its canonical plan. CI reports that result for the exact PR head. Publication recomputes H-to-A with trusted code. Evidence is the owner spec's “How CI and publication use the verdict,” and the current checkout has no guard.
16. **Authorize A with H's evidence.** Reconcile incomplete releases first. `release::readiness` queries durable main cell indexes at H through the canonical release plan, requiring a nonempty qualifying pass set on all four environments and retaining Linux-only lint and actual compile seams. Keep old manifest readers. Write the next manifest and authorization generation with H/tree, A/tree, verified PR, guard digest/verdict, plan/policy, cells and verified record/blob citations. Snapshot and verify exact record bytes. Recheck all consulted present/missing keys and current main at A immediately before preparing authorization. Refresh on changes with the existing bounded retries. Before any batch tag/Release exists, repeat checks at restart and CAS the single batch selector to a replacement attempt where necessary. After the first matching authorized tag, finish only that pinned batch at A even after main moves. Verify previous-tag ancestry immediately before each tag. Recover a Release for an existing matching tag, refuse any conflicting inventory, record results separately, and require distribution to verify the selected attempt and actual result. `release/{authorize,reconcile,publication}.rs`, `release_path.py::{publish,_release_one}` and `distribution.py` already own these seams. Keep crates.io disabled and existing distribution channel policy.
17. **Use protected jobs and explicit deployment capabilities.** The author's account-owned `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` authorize provisioning and account-level inspection, including lifecycle policy. Preflight Workers R2 Storage Edit, Account API Tokens Read and Write, and Account Analytics Read before journaling the operation or making changes. Keep the management credential outside Actions. Produce an immutable redacted setup receipt binding canonical repository and exact setup-time main SHA, account and bucket identities, private Standard settings, sealed-only 14-day lifecycle provenance, environment and ruleset IDs and verified capability outcomes. At runtime acceptance verify its immutable identity and digest, exact resource binding and setup source SHA. Keep repository `EVIDENCE_R2_READ_*` and optional host Object Read separate from the main-only `evidence-operator` writer `EVIDENCE_R2_*` used for ingestion, migration and recurring object maintenance. In protected jobs map `CLOUDFLARE_METRICS_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` only to account usage, `EVIDENCE_INBOX_ACK_TOKEN` only to inbox deletion, and temporary `CLOUDFLARE_RETIREMENT_API_TOKEN` only to inventory-pinned legacy retirement. Keep `RELEASE_APP_PRIVATE_KEY` in `client-bootstrap` and `evidence-operator` for their distinct publication jobs, with repository variables `RELEASE_APP_ID` and `RELEASE_APP_BOT_LOGIN`. Producer runs and forks receive no bucket writer. Workflow-run and manual ingestion share trusted-main validation of GitHub run/attempt, repository and fork status, workflow, PR or admitted main head/tree, plan and archive/member digests. Treat candidate artifacts as data. Local inspection and dry runs use read capabilities. Protected jobs own production evidence writes. Bind every protected dispatch and receipt to the exact admitted main SHA and source run IDs in the production sequence below.
18. **Resolve retirement scope.** Remove the service's exact `evidence-store-development` Worker, D1 and bucket (empty it first), and verified service-exclusive account token IDs. Record `evidence-store-restore-test` as absent from the November 19 inventory and verify on replay. The Worker's rate-limit configuration goes with the Worker. Preserve the production bucket, the unrelated `rusty-biscuit` D1, historical and scope notes, and every unrelated credential. Drop repository variable `EVIDENCE_STORE_ENDPOINT`. Follow the readiness spec's `acceptance-repo` ruling and archive the unused private `evidence-store-acceptance` repository after the zero-reference check. The author handles user-owned token revocation and the archive during production rollout. No repository-delete capability is required.
19. **Use existing measurements.** The spec's note sample and Free-budget inventory answer the performance question. Include no performance spike or wider benchmark. Do the specified one disposable-prefix real conditional-write check using the existing `real_` acceptance path through `just test-real` with `EVIDENCE_CLIENT_REAL_R2_REQUIRED=1` and the same transport as the published binary. A match records the receipt. A mismatch fails the runtime contract and leaves notes active pending a transport fix. No unsafe fallback is available. Count failed conditional PUTs in Class A as well as successes. Capacity recomputes projected growth, physical operations and account-wide usage with a 70% alert and explicit unavailable state. [Cloudflare R2 pricing](https://developers.cloudflare.com/r2/pricing/)
20. **Use the verified phase driver in worktree mode.** From the repository root run `claudine compose prompts/_implement/implement-plan.md plan=features/2026-11-13-r2-evidence/plan.md`. Use the sibling spec and existing implementation log, the current Phase 1 pointer and the default worktree mode. Keep `env-allow: []` and use stand-ins during implementation. Each phase appends its commands and evidence and records a result matching the live attempt. The driver owns advancement and completion flags after verification. Restart with the same invocation so the driver reconciles the journal. Preserve the existing log and qualifying evidence. This sequence leaves source commits, pushes, publications and live mutations to separately authorized operations after review.

### Wave 1 — Baseline and fixtures

- [x] **Reconcile baseline**
  - Record the starting tree, the existing public entry points, the old and new authority/read/write routes, and the exact historical receipts still eligible. Update the existing caller ledger with the forward route and removal owner for every entry, including `ci-rollup` and `ci-plan-render` locators, whole-run reuse, scope notes, note migration and distribution proof. Keep checks already proved on unchanged paths.
  - Pin the regression test fixtures for hosted, host and legacy observations from existing corpora. Add a short checklist mapping spec acceptance to the tasks below. Load the rust-devops, rust-testing, os, just, and biscuit-hash skills for implementation.

- [x] **Freeze generations**
  - Own `schemas/ci-evidence.yaml` and the schema version table. Record the interface changes listed in the rules and the versioned proposal, authority-reading, sweep, verdict, authorization, and resolved-plan generations. Preserve collection 3, v1/v2 receipts, original proof loaders and unrelated contracts.
  - Inventory the existing bootstrap/pin, legacy service and operator command files. Freeze the reported legacy resource names and historical fixture byte attributes for retirement testing.

**Checkpoint.** The ledger maps every producer, reader, metadata caller and legacy removal to an implementing task and verification target. Fixtures preserve original identity and old readable generations.

## Phase 2 — Build authority, inbox and revision primitives

### Wave 2 — Independent implementations

- [x] **Read main authority**
  - Implement a shared injected main-ref/file resolver in the evidence-client library. Add strict cache round-trip and online/offline behavior. Own `migration/mod.rs`, `contracts/cutover_state.rs`, `config.rs`, `cli/src/support.rs`, the operator authority renderer and the committed signal. Keep optional store status separate from authority.
  - Add fixtures for a PR attempting to select its own state, a corrupt newer main value, disconnected cache use and no cache, empty hosted secrets and a required writer's missing capability.

- [x] **Encode public inbox**
  - Implement the protocol and public proof projection from Rules 6–7. Own the library inbox manifest/transport-independent validation and producer-side proof staging. Return a validated submission with its exact ref, commit, source and bounded byte provider. No protected write occurs here.
  - Prove deterministic manifests, commit reachability, exact report/proof bindings and refusal before transport. Exercise create-only races, legitimate size refusal and a path/traversal payload. Share the strict validation with consumers.

- [x] **Decouple revision keys**
  - Own pointers, keys, append, retention, and each durable read's revision binding named in Rule 10. Preserve bounded conditional append and exact ETag semantics. Compact using a fresh attempt ID. Reused v1 revisions remain valid read-only inputs and are never republished by their old key. Update sweep manifests, classifications and complete scans for the two-sweep model.
  - Use the scripted store/clock and loopback S3 fake. Interleave append, cleanup, crash before CAS, lost response and compaction producing earlier bytes. Show live citations survive, unreferenced revisions and blobs are pruned after two complete sweeps, and raced blob loss can never yield a pass.

### Wave 3 — Provenance and candidate integration

- [x] **Verify inbox provenance**
  - Extend `cli/src/forge.rs` and `actions.rs` for typed GitHub attribution/permission/ref facts and map them to the library verifier. Use one verifier for local readers, planners and ingestion. Separate protected setup policy inspection from runtime role verification under Rule 4. Follow cursor pagination and share the 100-ref, 512 MiB budget across at most three discovery rounds. Expose pending, refused and unavailable separately.
  - Use fixtures for a confirmed admin, revoked role, unavailable permission, ambiguous creation, a recreated ref lifetime and a ref moved during validation. Record an ingested submission's ref/commit, actor ID, policy facts and content ID before acknowledgment.

- [x] **Qualify inbox candidates**
  - Wire producer and consumer entry points from Rules 8–9 after the inbox API lands. Keep normal R2 discovery to exact point reads. Qualify original groups across sources with unchanged retry graph and report availability behavior. Update local summaries and locators with inbox ref/commit and R2 revision identity.
  - Assert that a newer unresolved failure survives across sources, narrowed reuse stays scoped and the acknowledged-ref race changes sources without losing proof. Test verified inbox failures, pending passes with unreadable durable ordering and passes with verified durable absence. Exercise cap exhaustion across rounds, failed transport with a successful ordinary push, initial source-push failure followed by landing, same-ID replay and paused local staging. Assert the ordinary gate result and absence of a second test run.

**Checkpoint.** The in-process fixtures and a local bare Git remote prove pre-push staging, attribution and local reuse, exact Git leases, conservative authority, and storage/retention races. Only hermetic transports are used in this phase.

## Phase 3 — Implement the release approval boundary

### Wave 4 — Independent release work

- [x] **Build release guard**
  - Implement the owning release-process guard and test version changes in `queue/cli/tests/cli_integration.rs`, `unchained-ai/cli/tests/cli.rs`, `sniff/cli/tests/l1/snapshots.rs`, and `tree-hugger/cli/tests/symbols/golden.rs`. Keep code, configuration, external dependency identities and tracked test inputs load-bearing. Add the opt-in temporary-copy version bump check specified by that design.
  - Exercise parsed manifest/lockfile edits, renamed and target-specific internal requirements, first changelog creation, historical changelog mutation and embedded changelog refusal. Prove stable paths, verdict provenance and the CLI exit mapping.

- [x] **Stage draft proposals**
  - Own the release-plz calculation, proposal record and draft lifecycle in `release_path.py`, `release-plz.yml` dry-run compatibility and a new `prompts/release.md`. Expose read-only candidate selection at H and an explicit protected proposal creation operation. Read generated versions from the calculation and final notes from the accepted changelogs. Verify package selection equality before authorizing edited versions.
  - With a fake forge and deterministic notes backend, show a passing H opens one draft, stale drafts close, late main movement prevents opening a stale draft, repeated checks preserve edits, and a declined notes request leaves deterministic notes.

### Wave 5 — Accepted release integration

- [x] **Pin accepted releases**
  - Integrate verified H/A comparisons into `affected_scope.py`, `cli/src/release.rs`, library release services, `release_path.py` publication and `distribution.py` distribution proof. Build `release-guard` from trusted committed source in hosted evaluation and share its typed verdict across the planner's result and its reporting check. Invoke it again in publication.
  - Keep one canonical release-scope plan at H and require it before drafting or re-evaluating an unstarted accepted release. Keep `just release-ready` read-only via the existing release readiness command. For each package, use the accepted changelog entry and point tag/Release at A. Keep the in-flight recovery and old manifest readers.
  - Test generated-only, edited-content and third-party-change cases, old anchor debt and explicit full validation, four-environment absence/gap/conflict, final-tip/index movement, stale or spoofed proposal, existing wrong tags, and restart before and after the first tag. Failures in pinning or guard checks precede all tag/Release writes.

**Checkpoint.** A fake forge observes this order through public entry points: readiness at H, one draft, verified acceptance at A, durable pins, final authorization, tag, Release and result. Any unauthorized case has zero publication writes.

## Phase 4 — Wire protected CI and recovery

### Wave 6 — Independent hosted services

- [x] **Drain protected inputs**
  - Own `evidence-ingest.yml`, `cli/src/hosted.rs` and `lib/src/hosted.rs` plus the inbox ingestion adapter. Drain on verified CI completion and protected dispatch. Validate artifacts before writing, include failed same-repository runs, keep forks outside ingestion, and acknowledge an inbox ref only after all its cells and digests read back durably. Record old pending byte totals and partial outcomes. Report expired artifacts as missing proof. Keep a recoverable artifact/source until durable acknowledgment.
  - Leave unestablished branch contexts queued. Reconcile late PR data against verified merged history even after an earlier boundary completed. Use Rule 5 for immutable success and refusal acknowledgments and exact-commit deletion. Test the 14-day boundary, pending and unavailable retention, durable read loss and moved refs, and a fresh creation after a terminal refusal. Manual recovery requires `expected-main`. CI completion and protected dispatch are the ingestion triggers.

- [x] **Port audit fallback**
  - Own historical anchor discovery from Rule 12, preserving independent certification and the canonical recovery selection on missing/invalid anchors. Keep run attempt and environment records, including lost-runner and failed build with missing reports. Add protected audit/retention receipts.
  - Test the legacy scheduled run with both audit naming styles, no jobs, skipped audit, malformed/nonterminal pagination, a certification on a different environment and missing committed policy. Reuse existing audit/job fixtures and certify current R2 environments independently.

### Wave 7 — Canonical workflow integration

- [x] **Connect admitted planning**
  - Own `ci.yml`, `pr-health.yml`, `.github/ci/environments.json`, `ci-infra-retry.yml`, `affected_scope.py` event selection, and their contract tests. Install the authority reader in the bootstrap and pinned path. Keep the pre-pin notes route executable from trusted source. Preserve the bootstrap workflow’s exact successful `ci.yml` push-run lookup and note proof at the bootstrap source SHA. The notes-mode re-check may recover missed data and the current head, but does not replace that bootstrap run provenance. Bind promotion to the admitted H and recover from the last completed promotion boundary, tracking consulted PR/branch/inbox versions. Check inbox before selecting work, reconcile lost ingestion on manual re-check, and preserve the current PR layout and merge gate.
  - Set manual dispatch `mode: recheck` by default and preserve explicit `mode: full`. Admit main's latest tip at queue start. Process all four environments in post-merge work, including missing Linux/macOS proof after fork merges. Preserve the one shared WSL2 archive producer and protected gap/failure reporting. Gate anchor advancement on completed durable evidence per environment.
  - Wire `release-publication.yml` after protected ingestion regardless of certification outcome, and to its protected manual dispatch. Route accepted release merges through guard verification and the already-authorized recovery path. Draft creation and release-level failures stay outside `ci-gate` other than the dedicated release guard check for Release PRs.
  - Prove push/dispatch concurrency, fork isolation, stale re-check admission, provenance and permission scopes via workflow contracts under `tools/test-toolkit` and the repo-deps companion suites. Show workflow_run execution uses trusted code and no write job trusts a candidate action, script or checkout. Extend `tools/test-toolkit/tests/ci_workflow_contracts.rs` alongside `pr_health_and_ci_agree_on_which_pull_requests_are_in_scope` to assert that CI admits main pushes only, PR health admits ordinary branch pushes, both exclude `evidence/inbox/**`, and `pull_request_target` stays metadata-only.

**Checkpoint.** Workflow fixtures exercise host → PR plan → hosted/inbox ingestion → admitted promotion → canonical residual work → independent anchor certification → release readiness. Re-check proves the lost-run recovery currently served by nightly. No new full-scope diagnostic run is added.

## Phase 5 — Prepare deployment and rehearse cutover

### Wave 8 — Independent operator preparation

- [x] **Package bootstrap path**
  - Own `evidence-client-bootstrap.yml`, `distribute-binaries.yml`, `scripts/ci/evidence_client_pin.py` and `setup-evidence-client/{action.yml,install.py}`. Preserve the existing one-time tag `evidence-client-cli-v0.1.0`, five-target asset scope (Linux/macOS arm64 and x86_64 plus native Windows x86_64 MSVC), and WSL2 use of the installed Linux binary without Cargo.
  - Keep the real pin absent until trusted assets exist. Test with fake assets, checksum and target errors, compatibility/version mismatch, archive member errors and partial setup. Produce a bootstrap runbook ordered by exact merged revision, notes proof, protected build and publication, verified asset download, then separate pin merge. Keep staged workflow steps from requiring a nonexistent pin during notes bootstrap.

- [x] **Prepare protected operations**
  - Own `cli/src/operator.rs`, `lib/src/operator/`, `evidence-maintenance.yml`, `evidence-monitoring.yml`, and new `evidence-cutover.yml`. Preserve author-side provisioning inspection and verify the immutable setup receipt in protected runtime acceptance. Define `evidence-cutover.yml` with required `expected-main` and `operation=acceptance|export-rehearsal|inventory|import|compare|export`. Acceptance takes the immutable setup receipt reference and digest. Import and export require `inventory-run-id`. Compare requires `inventory-run-id` and `import-run-id` from the same inventory. Inventory pins admitted head, exact plan, final note refs and source digests without migration writes. Verify required workflow, repository, environment, result, head and lineage of every cited run before an effect. Perform monitoring with the metrics credential and retention with the scoped writer. Scope disposable live test writes to `rb/acceptance/<run-id>/`.
  - Use Rule 17 capabilities to separate author setup from protected operations. Check exact identities and capabilities before journaling or mutation, distinguish configured from proven, and report projected growth and account usage with the 70% alert and explicit unavailable state. Run the single conditional-write acceptance with the protected writer and receipt the create-only write, exact-ETag replacement, stale rejection and cleanup. Keep account-wide metrics separate from per-run diagnostics. Local availability probes remain non-interactive and never reveal credential values.

### Wave 9 — Prepare and prove migration

- [x] **Rehearse authority switch**
  - Reuse `migration/{import,export,originals}.rs`, the migration journal and differential harness. Prove notes→paused→r2 through Git refs in a fixture. Pause all note publishers, retain artifacts/submissions, drain in-flight writers and freeze final refs, head, plan and proof sources. Import the latest qualifying pass and unresolved failures/conflicts, preserving original observations and retry predecessors. Keep v1 whole-environment, exact-tree and pass-only. Resolve modern failures first. Leave open PR notes historical.
  - Compare Python and Rust on the same pinned inputs and proof bytes. Preserve separate expected-change fixtures for inbox, blob availability and promotion. Journal imports, duplicate/rejected/expired/unavailable proof, retained failure metadata, immutable IDs and final refs. A changed ref/head invalidates the old reconciliation receipt and resumes incremental reconciliation at the new pin. Zero unexplained decision mismatches is required.
  - Resume across interruption before and after activation, reconcile retained sources, show an R2-only failure still blocks qualification, and rehearse rollback/export into isolated notes with post-cutover failures present. The cutover workflow reports the receipt permitting the next authority PR and does not edit main itself.

**Checkpoint.** Hermetic bootstrap, operator and migration paths report the expected states and recover from injected interruptions. The production runbook distinguishes built/published/installed assets and smoke proof and prepared/reconciled/activated migration. Every live receipt slot remains explicitly outstanding until observed.

## Phase 6 — Consolidate callers and stage retirement

### Wave 10 — Disjoint cleanup

- [x] **Consolidate Python callers**
  - Keep thin launcher `evidence_client.py`, canonical planner, distribution and release wrappers, and schema/projection duties still in use. Prepare `notes-cleanup.patch` under the active feature directory containing deletion of replaced `local_evidence.py`, `observation_notes.py`, `hosted_observations.py`, `reuse_validation.py` and `evidence_index.py`. Apply and test it in an isolated fixture/temporary copy with R2 authority. The branch used for production bootstrap preserves the notes-only inputs until the R2 activation receipt exists.
  - Move the remaining scope/whole-run use, audit compatibility, local inspection and history fixtures to Rust before removing imports. Update `scripts/Cargo.toml` companion registrations, `affected_scope.py::SUITE_REGISTRY`, `just/ci-local.just`, hook fixtures and `test_evidence_index.py` coverage. Keep `refs/notes/ci-local/scope` and explicit migration/export readers. Audit all tracked and hidden workflow/script callers for legacy environment-note reads and writes.

- [x] **Stage exact retirement**
  - Add `operator retire-worker-store` with `inventory`, `verify` and `apply` operations. Define protected `evidence-retirement.yml` dispatch with `operation=inventory|apply` and required `expected-main`. Apply also requires the exact protected `inventory-run-id` and rechecks the current head and resource identities before deletion. Use a strictly parsed inventory with account, resource type, exact name/ID, ownership evidence and must-survive list. Require the reconciled migration, R2 recovery, current release pin and zero active legacy caller receipts. Use the short-lived retirement credential only for legacy inventory and journaled apply. Preflight Worker, D1, R2 bucket and object-deletion capabilities against the verified account and exact targets.
  - Use fake Cloudflare/GitHub inventory for exact-match delete, already absent, ownership mismatch, nonempty bucket, interrupted retry, exclusive token vs shared token, and proof that production and unrelated D1 survive. Stage and test `worker-retirement.patch` under the active feature directory for `tools/evidence-store/`, its workflow, root just recipe and comment, its pnpm workspace/importer and unused lock entries, and Worker-only `.gitattributes` paths. Preserve frozen Rust fixtures. Regenerate the lock with the pinned pnpm tool and run frozen-lock validation in the temporary copy.

### Wave 11 — Current documentation

- [x] **Document operator paths**
  - Update the evidence client's README and affected topics, `docs/cicd/{evidence,evidence-store,evidence-ingestion,schema-versions}.md`, CI/release/pre-push/distribution guides, `.github/ci/README.md`, dependency documentation and the rust-devops skill. Update stale nightly and evidence-authority passages in `AGENTS.md` and the corresponding `CLAUDE.md` guidance. Keep notes behavior documented while it is staged. Include the post-cutover documentation in the cleanup patch, and preserve the old evidence-store guide's URL as the R2 guide.
  - Explain host submission and reuse, authorization and expiry, approval and publication, the manual re-check, rollback and exact retirement for a developer new to this repository. Include Mermaid flows for inbox acknowledgment, retention/CAS and the H-to-A release path. Reference canonical docs from caller skills and publish changed caller skills through their area recipe where present.

**Checkpoint.** Both staged removal patches apply and verify after the transition they serve. The bootstrap tree still supports notes; the activated rehearsal tree has no production environment-note caller or Worker dependency after its corresponding cleanup.

## Phase 7 — Verify integrated implementation

### Wave 12 — Integrated acceptance

- [x] **Verify affected scope**
  - Run root `just test evidence-client evidence-client-cli repo-deps test-toolkit` and the corresponding owning guard and version-pinned package recipes (`just test release release-cli queue-cli unchained-ai-cli sniff-detection-cli tree-hugger-cli`). Run `just test-githooks`, distribution/workflow/schema companion checks and focused lint. Use the rust-testing L1 protocol with no terminal/browser focus. Select the affected cells and use qualifying exact-scope evidence before re-executing changed or missing proof.
  - Use the OS skill's configured transport and canonical Just/nextest on macOS, Linux, Windows and WSL2. Keep GNU/Windows compile evidence separate from native execution and use archive execution for WSL2. Exercise Unicode, path/permissions and installed CLI behavior. Keep unavailable live or OS evidence explicit in the rollout receipts. Run the input matrix below and audit test-input fixture ownership.

### Wave 13 — Implementation closure

- [x] **Close implementation record**
  - Record each completed wave, exact checkpoints and scope, evidence reused versus recorded, test results, deliberate differences from the superseded implementation, patch locations, protected dispatch inputs, and the outstanding production receipts. Validate the full post-review sequence with a fake forge, test Git refs and S3 fake. Review output includes the proposal contents and stale/accepted behavior, diagrams, migration comparison report, retirement inventory and both staged removal patches.
  - Mark implementation ready for review only after every implementation/rehearsal checkpoint passes. Keep production acceptance open until the rollout receipts exist. Leave the feature in its active directory.

**Checkpoint.** The integrated verification report covers every applicable implementation assertion, and the rehearsed deployment sequence identifies each pending live receipt.

### Input Robustness Matrix

Default outcome for every invalid shape is a located public error identifying the file/object and field path or byte/line location. It launches nothing, grants no reuse, writes no evidence and publishes nothing from the bad input. A failed remote candidate produces a refusal or unavailable decision and independent unresolved cells remain scheduled. Validate a whole submission or retirement inventory before its first write. Use the same outcomes through the crate's public request path.

| Validator or loader | Control and exceptions to the default |
| --- | --- |
| Strict JSON used by authority, inbox, pointers, sweeps, migration, proposals, guard verdict/authorization and operator inventory | Use one valid generated fixture per contract and one invalid integration case for every field wired to a shared validator. Test duplicate keys at root and nested depth, trailing/concatenated content, invalid encoding, JSON-specific null and byte/depth bounds once through the loader; reject comments and trailing commas. Unknown versions are version errors. Known old contracts read only through their explicit generation adapters. |
| Required canonical strings, enums, IDs, digests and counts | Missing, null, wrong-type and empty identifiers fail. Nonnegative counts accept zero where the contract permits, while sizes of actual immutable members are positive. Verify exact namespace, safe ref syntax, supported environment and the version-specific revision key shape. |
| Shared collections and entry validators | Exercise absent, null, wrong whole type, wrong one/every entry and explicit empty once per collection validator. Positive manifests require selected cells and their referenced collections. An empty unreferenced sweep set represents a completed scan with nothing eligible. An explicitly empty release candidate list means no draft. Required release cells cannot be empty for any environment. Duplicate IDs, unused members and unsorted keys fail integrity validation. Optional legacy unavailable attachment state has its explicit tagged representation. |
| Git object/tree and public report readers | Valid synthetic commit with one tested parent and valid projected JUnit control. Test a missing, additional, wrong-mode or oversize member, truncation, wrong digest, extra parent and unlisted archive content. Cover XML invalid/trailing content, entity/DTD refusal, unapproved attributes/names, output and private-property rejection through the submission API. Retain only valid generated projections. |
| Forge and storage response readers | Good ref, activity, role, run, pagination and object controls. Distinguish authoritative absence from invalid, unauthorized, partial, stale, or transport-unavailable facts. Missing remote byte content never makes a pass. A fully consumed empty activity result refuses provenance. A vanished ref triggers bounded rediscovery and then unavailability. |
| Environment and private configuration | A complete variable family works, a wholly unset/empty family is unconfigured, and a partial family or conflicting populated families reports variable names only. Missing optional reader config still permits authority and inbox reads. Missing required job credentials produce a capability error. Refuse unsafe permission/mode and invalid config file before I/O to its endpoint. |
| Release guard TOML and lockfile loaders | Use real package/config and lockfile fixtures with one mutation per case. TOML duplicate keys and trailing invalid content fail. TOML comments and legal formatting parse. Exercise load-bearing package version, member, local-vs-external dependency, source/checksum, lockfile formats and edge validators once each. Unknown/unresolved required package identities fail. Preserve valid non-release fields and reject any changed value beyond the parsed guard's allowlist. |

For each distinct loader, use in-process public results for the shape coverage and one CLI control plus one or two invalid cases to prove surfaced location and no launch/write. Each field wired to the same validator gets a positive control and one invalid shape beyond the shared validator's full exercise. Audit `#[serde(default)]`, `Option<T>` conflating missing and null, `filter_map(.. as_str())`, `unwrap_or_default()` and `.ok()` on load-bearing parsing. A finding includes the other shapes covered by that validator and loader. Use fixture repositories and fake endpoints only for matrix tests.

### Production rollout after review

1. Author setup verifies the canonical repository, account and private Standard production bucket, adds only the missing sealed-only 14-day lifecycle rule when that is the sole mismatch, and installs Rule 17's environments, ruleset and scoped credentials. Verify full ruleset and matching main bypass and positive reads with all three runtime identities. Record the immutable redacted setup receipt and the merged bootstrap-code main SHA. Remove the obsolete management secret from Actions after checking references. Keep notes authoritative.
2. On that bootstrap SHA require a successful `ci.yml` main push run with verified notes proof for all four environments and hosted lint/check. Reuse qualifying same-tree proof and seed only missing cells. Dispatch `distribute-binaries.yml` on main with `mode=bootstrap`, then `evidence-client-bootstrap.yml` on main with the exact distribution `bundle-run-id`. Both run heads must equal the bootstrap SHA. Record both run IDs, the certificate, one-time tag `evidence-client-cli-v0.1.0` and five asset digests. For an existing tag use distribution `mode=recover` with the same certificate and bundle provenance. Verify version and compatibility on macOS, Linux, native Windows and toolchain-free WSL2. Generate the pin from verified release, distribution and compatibility data and merge it separately.
3. At the exact post-pin main SHA record the protected `evidence-monitoring.yml` run and the `evidence-cutover.yml` run for `operation=acceptance`, with `expected-main` and the immutable setup receipt. Verify the run and checked-out head before using each result. Record positive and rejected credential checks, retention, capacity, release pins and isolated inbox and conditional-write receipts. Run exactly one protected `EVIDENCE_CLIENT_REAL_R2_REQUIRED=1 just test-real` in `evidence-client` with the writer. Record isolated import/comparison and `operation=export-rehearsal` run IDs and their exact head. Fence all note publishers, including hosted and host hook/seed/rig paths, and preserve pending bundles. Keep notes until these prerequisites pass.
4. Merge an authority-only `paused` PR. Drain in-flight note writers. With `expected-main` set to the admitted paused SHA, dispatch `operation=inventory`, then `operation=import` with its `inventory-run-id`, then `operation=compare` with that ID and `import-run-id`. Record all three source runs and exact note refs, plan and proof digests. Keep unresolved failures and missing reports in the journal. If a head or ref changes, repeat from inventory with the new pins. Recheck the pins before activation and revoke old host writer tokens once their retained work is accounted for.
5. Merge an authority-only `r2` PR after parity and runtime receipts pass. With `expected-main` set to the admitted R2 SHA, replay retained inputs and record the protected manual re-check run for a missed ingestion; verify an R2-only unresolved failure and certifications from durable evidence per environment. Verify release authorization independently through the accepted Release PR guard. Rollback starts with a new paused SHA and protected `operation=inventory` and `operation=export` linked by `inventory-run-id`. Reconcile all post-activation evidence and restore staged notes readers before merging notes authority again. After successful recovery land the tested Python cleanup and retire the bootstrap route once its immutable provenance is recorded.
6. After recovery, current pins and zero live references are proved on main, dispatch protected retirement inventory with `operation=inventory` and the exact `expected-main` SHA. Dispatch `operation=apply` with the same head and the exact `inventory-run-id`. Record both run IDs, ownership and capabilities, prior absence or deletion, and survival of the production bucket, unrelated D1 and historical notes. Keep mismatched resources untouched with a journaled outcome. Remove `EVIDENCE_STORE_ENDPOINT` and land the tested Worker-removal patch after the deletion receipt. The author revokes the temporary and legacy user tokens and archives the unused acceptance repository. Record the final Free-plan state.