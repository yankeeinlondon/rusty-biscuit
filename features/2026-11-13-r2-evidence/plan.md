---
kind: plan
total_phases: 9
created: 2026-11-15
status: planned
phase: 10
agent: codex/gpt-6.1-sol
yolo: true
source_files_during_phase_1:
- Cargo.toml
- Cargo.lock
- justfile
- scripts/Cargo.toml
- docs/deployment.yaml
- evidence-client/justfile
- evidence-client/lib/Cargo.toml
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/canonical.rs
- evidence-client/lib/src/client.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/error.rs
- evidence-client/lib/src/git_inputs.rs
- evidence-client/lib/src/inspection.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/migration.rs
- evidence-client/lib/src/operator.rs
- evidence-client/lib/src/pending.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/qualification.rs
- evidence-client/lib/src/recording.rs
- evidence-client/lib/src/release.rs
- evidence-client/lib/src/retention.rs
- evidence-client/lib/src/reuse.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/src/storage.rs
- evidence-client/lib/tests/l1/client_seams.rs
- evidence-client/lib/tests/l1/fixture_corpora.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/test_layout.rs
- evidence-client/cli/Cargo.toml
- evidence-client/cli/src/main.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/test_layout.rs
- evidence-client/tests/fixtures/capture_parity.py
- evidence-client/tests/fixtures/parity_program.py
- evidence-client/tests/fixtures/qualification/capture.py
- evidence-client/tests/fixtures/parity/
- evidence-client/tests/fixtures/hosted-cell/
- evidence-client/tests/fixtures/qualification/
docs_updated_during_phase_1:
- docs/dependencies.md
- docs/cicd/schema-versions.md
docs_created_during_phase_1:
- evidence-client/README.md
- evidence-client/docs/overview.md
- evidence-client/docs/fixtures.md
- evidence-client/docs/dependencies.md
- evidence-client/tests/fixtures/qualification/README.md
- features/2026-11-13-r2-evidence/caller-ledger.md
skills_files_updated_during_phase_1: []
packages:
- evidence-client
- evidence-client-cli
- repo-deps
- biscuit-hash
- test-toolkit
source_files_during_phase_2:
- Cargo.lock
- biscuit-hash/lib/Cargo.toml
- biscuit-hash/lib/src/lib.rs
- biscuit-hash/lib/src/sha256.rs
- evidence-client/lib/Cargo.toml
- evidence-client/lib/src/canonical.rs
- evidence-client/lib/src/canonical/loader.rs
- evidence-client/lib/src/canonical/python.rs
- evidence-client/lib/src/canonical/value.rs
- evidence-client/lib/src/client.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/adapter.rs
- evidence-client/lib/src/contracts/attachment.rs
- evidence-client/lib/src/contracts/cell_record.rs
- evidence-client/lib/src/contracts/command.rs
- evidence-client/lib/src/contracts/document.rs
- evidence-client/lib/src/contracts/original.rs
- evidence-client/lib/src/contracts/parse.rs
- evidence-client/lib/src/contracts/pointers.rs
- evidence-client/lib/src/contracts/proofs.rs
- evidence-client/lib/src/git_inputs.rs
- evidence-client/lib/src/git_inputs/mod.rs
- evidence-client/lib/src/git_inputs/gix_backend.rs
- evidence-client/lib/src/git_inputs/identity.rs
- evidence-client/lib/src/git_inputs/just.rs
- evidence-client/lib/src/git_inputs/ls_tree.rs
- evidence-client/lib/src/git_inputs/objects.rs
- evidence-client/lib/src/git_inputs/policy.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/qualification.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/lineage.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/client_seams.rs
- evidence-client/lib/tests/l1/documents.rs
- evidence-client/lib/tests/l1/evaluate.rs
- evidence-client/lib/tests/l1/input_identity.rs
- evidence-client/lib/tests/l1/keys.rs
- evidence-client/lib/tests/l1/parity.rs
- evidence-client/lib/tests/l1/qualification.rs
- evidence-client/lib/tests/l1/robustness.rs
- evidence-client/tests/fixtures/qualification/manifest.json
- evidence-client/tests/fixtures/robustness/
- schemas/ci-evidence.yaml
- scripts/ci/affected_scope.py
- scripts/ci/gate-input-policy.json
- .gitattributes
- evidence-client/tests/fixtures/hosted-cell/
- evidence-client/tests/fixtures/parity/loader-trailing-whitespace.json
- evidence-client/tests/fixtures/parity/loader-whitespace-only.txt
docs_updated_during_phase_2:
- biscuit-hash/README.md
- docs/dependencies.md
- docs/cicd/schema-versions.md
- evidence-client/README.md
- evidence-client/docs/overview.md
- evidence-client/docs/fixtures.md
- evidence-client/docs/dependencies.md
docs_created_during_phase_2:
- evidence-client/docs/contracts.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/qualification.md
- evidence-client/docs/input-validation.md
skills_files_updated_during_phase_2:
- .claude/skills/biscuit-hash/library-api.md
- .claude/skills/rust-devops/ci-cd.md
- .claude/skills/os/SKILL.md
source_files_during_phase_3:
- Cargo.lock
- biscuit-hash/lib/src/lib.rs
- biscuit-hash/lib/src/sha256.rs
- evidence-client/lib/Cargo.toml
- evidence-client/lib/src/client.rs
- evidence-client/lib/src/config.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/cell_record.rs
- evidence-client/lib/src/contracts/maintenance.rs
- evidence-client/lib/src/error.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/pending.rs
- evidence-client/lib/src/pending/manifest.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/recording.rs
- evidence-client/lib/src/retention.rs
- evidence-client/lib/src/retention/classify.rs
- evidence-client/lib/src/retention/scan.rs
- evidence-client/lib/src/storage.rs
- evidence-client/lib/src/storage/append.rs
- evidence-client/lib/src/storage/r2.rs
- evidence-client/lib/tests/l1/append.rs
- evidence-client/lib/tests/l1/common/memory.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/common/s3_fake.rs
- evidence-client/lib/tests/l1/documents.rs
- evidence-client/lib/tests/l1/evaluate.rs
- evidence-client/lib/tests/l1/keys.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/pending.rs
- evidence-client/lib/tests/l1/recording.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/robustness.rs
- evidence-client/lib/tests/l1/transport.rs
- evidence-client/tests/fixtures/retention/certification-report.json
- evidence-client/tests/fixtures/robustness/evidence-client-config.json
- evidence-client/tests/fixtures/robustness/inventory-page.json
- evidence-client/tests/fixtures/robustness/pending-acknowledgments.json
- evidence-client/tests/fixtures/robustness/pending-bundle.json
- evidence-client/tests/fixtures/robustness/retention-certificate.json
- evidence-client/tests/fixtures/robustness/sweep-manifest.json
- evidence-client/tests/fixtures/robustness/sweep-pointer.json
- schemas/ci-evidence.yaml
docs_updated_during_phase_3:
- docs/cicd/schema-versions.md
- docs/dependencies.md
- evidence-client/README.md
- evidence-client/docs/overview.md
- evidence-client/docs/dependencies.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/qualification.md
docs_created_during_phase_3:
- evidence-client/docs/storage.md
- evidence-client/docs/recording.md
- evidence-client/docs/retention.md
skills_files_updated_during_phase_3:
- .claude/skills/biscuit-hash/library-api.md
source_files_during_phase_4:
- Cargo.lock
- .github/ci/schemas/contract.json
- .github/distribution/rollout.json
- release-plz.toml
- schemas/ci-evidence.yaml
- scripts/ci/affected_scope.py
- scripts/ci/distribution.py
- scripts/ci/release_path.py
- scripts/ci/schema.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_distribution.py
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
- evidence-client/justfile
- evidence-client/cli/Cargo.toml
- evidence-client/cli/src/forge.rs
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/release.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/release.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/certify.rs
- evidence-client/lib/src/anchors/coverage.rs
- evidence-client/lib/src/client.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/anchor_envelope.rs
- evidence-client/lib/src/contracts/promotion_boundary.rs
- evidence-client/lib/src/contracts/release_manifest.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/release.rs
- evidence-client/lib/src/release/authorize.rs
- evidence-client/lib/src/release/publication.rs
- evidence-client/lib/src/release/readiness.rs
- evidence-client/lib/src/retention.rs
- evidence-client/lib/src/reuse.rs
- evidence-client/lib/src/storage.rs
- evidence-client/lib/src/storage/plans.rs
- evidence-client/lib/src/storage/pointer.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/client_seams.rs
- evidence-client/lib/tests/l1/documents.rs
- evidence-client/lib/tests/l1/evaluate.rs
- evidence-client/lib/tests/l1/keys.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/promotion.rs
- evidence-client/lib/tests/l1/qualification.rs
- evidence-client/lib/tests/l1/recording.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/robustness.rs
- evidence-client/lib/tests/l1/transport.rs
- evidence-client/tests/fixtures/qualification/manifest.json
- evidence-client/tests/fixtures/release-plan/capture.py
- evidence-client/tests/fixtures/release-plan/plan.json
- evidence-client/tests/fixtures/release-plan/release-packages.json
- evidence-client/tests/fixtures/retention/certification-report.json
docs_updated_during_phase_4:
- .github/ci/schemas/README.md
- docs/cicd/schema-versions.md
- docs/dependencies.md
- docs/distribution.md
- docs/releases.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/contracts.md
- evidence-client/docs/dependencies.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/overview.md
- evidence-client/docs/qualification.md
- evidence-client/docs/retention.md
- evidence-client/docs/storage.md
docs_created_during_phase_4:
- docs/cicd/release-planning.md
- evidence-client/docs/anchors.md
- evidence-client/docs/promotion.md
- evidence-client/docs/release.md
- evidence-client/tests/fixtures/release-plan/README.md
skills_files_updated_during_phase_4:
- .claude/skills/rust-devops/ci-cd.md
- .claude/skills/rust-devops/SKILL.md
source_files_during_phase_5:
- .github/ci/environments.json
- .github/workflows/_package-ci.yml
- .github/workflows/_wsl-ci.yml
- .github/workflows/ci.yml
- .github/workflows/distribute-binaries.yml
- .github/workflows/evidence-ingest.yml
- .github/workflows/evidence-maintenance.yml
- .github/workflows/release-plz.yml
- .github/workflows/release-publication.yml
- Cargo.lock
- evidence-client/cli/src/actions.rs
- evidence-client/cli/src/forge.rs
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/maintenance.rs
- evidence-client/cli/src/operator.rs
- evidence-client/cli/src/producers.rs
- evidence-client/cli/src/readers.rs
- evidence-client/cli/src/release.rs
- evidence-client/cli/src/reuse_actions.rs
- evidence-client/cli/src/support.rs
- evidence-client/cli/tests/l1/cutover.rs
- evidence-client/cli/tests/l1/hosted.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/cli/tests/l1/producers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/cli/tests/l1/release.rs
- evidence-client/justfile
- evidence-client/lib/Cargo.toml
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/certify.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/cutover_state.rs
- evidence-client/lib/src/error.rs
- evidence-client/lib/src/git_inputs/gix_backend.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/inspection.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/migration.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/recording.rs
- evidence-client/lib/src/recording/staged.rs
- evidence-client/lib/src/release.rs
- evidence-client/lib/src/release/readiness.rs
- evidence-client/lib/src/release/reconcile.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/client_seams.rs
- evidence-client/lib/tests/l1/cutover.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/producers.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/tests/fixtures/hosted/
- evidence-client/tests/fixtures/qualification/
- just/ci-local.just
- scripts/Cargo.toml
- scripts/ci-plan-render.rs
- scripts/ci-plan-tests.rs
- scripts/ci-push/bucket.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/host.rs
- scripts/ci-push/integration/launcher.rs
- scripts/ci-push/integration/push.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/review.rs
- scripts/ci-push/tests/bucket.rs
- scripts/ci-push/tests/mod.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/distribution.py
- scripts/ci/evidence_client.py
- scripts/ci/release_path.py
- scripts/ci/seed.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_distribution.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_seed.py
- scripts/cross-check.sh
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
docs_updated_during_phase_5:
- CLAUDE.md
- .github/ci/README.md
- docs/cicd/release-planning.md
- docs/cicd/schema-versions.md
- docs/dependencies.md
- docs/distribution.md
- docs/releases.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/anchors.md
- evidence-client/docs/dependencies.md
- evidence-client/docs/fixtures.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/overview.md
- evidence-client/docs/promotion.md
- evidence-client/docs/recording.md
- evidence-client/docs/release.md
- evidence-client/docs/retention.md
docs_created_during_phase_5:
- docs/cicd/evidence-ingestion.md
- evidence-client/docs/cli.md
- evidence-client/docs/cutover.md
- evidence-client/docs/hosted.md
- evidence-client/docs/inspection.md
- evidence-client/docs/scope.md
skills_files_updated_during_phase_5:
- .claude/skills/rust-devops/SKILL.md
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_6:
- .github/actions/setup-dist/action.yml
- .github/actions/setup-evidence-client/action.yml
- .github/actions/setup-evidence-client/install.py
- .github/distribution/build-images.json
- .github/distribution/rollout.json
- .github/workflows/distribute-binaries.yml
- .github/workflows/evidence-client-bootstrap.yml
- .github/workflows/evidence-monitoring.yml
- docs/deployment.yaml
- evidence-client/justfile
- evidence-client/cli/src/operator.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/operator.rs
- evidence-client/lib/src/config.rs
- evidence-client/lib/src/operator.rs
- evidence-client/lib/src/operator/cloudflare.rs
- evidence-client/lib/src/operator/inventory.rs
- evidence-client/lib/src/operator/journal.rs
- evidence-client/lib/src/operator/private.rs
- evidence-client/lib/src/operator/provision.rs
- evidence-client/lib/src/operator/usage.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/operator.rs
- evidence-client/lib/tests/l1/real_conditional_writes.rs
- evidence-client/tests/fixtures/qualification/manifest.json
- scripts/Cargo.toml
- scripts/ci/affected_scope.py
- scripts/ci/distribution.py
- scripts/ci/evidence_client_pin.py
- scripts/ci/release_path.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_distribution.py
- scripts/ci/test_setup_evidence_client.py
- scripts/distribution/build.sh
- scripts/distribution/inspect_archive.py
- scripts/distribution/install_check.sh
- scripts/distribution/test_inspect.py
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
docs_updated_during_phase_6:
- docs/cicd/evidence-ingestion.md
- docs/distribution.md
- docs/releases.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/overview.md
- evidence-client/docs/release.md
- evidence-client/docs/retention.md
- evidence-client/docs/storage.md
docs_created_during_phase_6:
- evidence-client/docs/installation.md
- evidence-client/docs/operations.md
skills_files_updated_during_phase_6:
- .claude/skills/os/windows.md
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_7:
- Cargo.toml
- .gitattributes
- evidence-client/justfile
- evidence-client/lib/Cargo.toml
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/migration_journal.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/migration.rs
- evidence-client/lib/src/migration/mod.rs
- evidence-client/lib/src/migration/notes.rs
- evidence-client/lib/src/migration/originals.rs
- evidence-client/lib/src/migration/import.rs
- evidence-client/lib/src/migration/export.rs
- evidence-client/lib/src/recording.rs
- evidence-client/lib/src/pending.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/git_inputs/identity.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/differential.rs
- evidence-client/lib/tests/l1/evaluate.rs
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/migration.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/migration.rs
- evidence-client/tests/fixtures/differential/
docs_updated_during_phase_7:
- evidence-client/README.md
- evidence-client/docs/cutover.md
- evidence-client/docs/cli.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/storage.md
- evidence-client/docs/overview.md
- evidence-client/docs/fixtures.md
- evidence-client/docs/qualification.md
docs_created_during_phase_7:
- evidence-client/docs/differential.md
skills_files_updated_during_phase_7:
- .claude/skills/os/macos.md
source_files_during_phase_8: []
docs_updated_during_phase_8: []
docs_created_during_phase_8: []
skills_files_updated_during_phase_8: []
source_files_during_phase_9: []
docs_updated_during_phase_9: []
docs_created_during_phase_9: []
skills_files_updated_during_phase_9: []
---

# R2 evidence implementation plan

## Summary and Definition of Done

Replace per-environment Git-note evidence and the experimental Worker/D1 service with one private R2 authority. Build the missing `evidence-client` Rust library and CLI, preserve the existing evidence contract and qualification rules, add conditional cell indexes over immutable revisions, and retain original report/proof references through verified content-addressed attachments. Move host, rig, hosted, recovery, inspection, promotion, retention, anchor, and release-readiness callers together. Connect the post-merge queue to promotion and direct, evidence-authorized release publication.

Success means:

- Host evidence skips exactly compatible PR cells; all eligible prefixes contribute failures as well as passes. Ordinary reads use bounded point lookups, including the four-environment narrowed exception, without listing history.
- Concurrent append, crash recovery, compaction, and cleanup preserve every unresolved observation and required retry predecessor. Missing blobs disqualify passes while failure metadata remains visible. Retention preserves the latest qualifying pass per cell, unresolved history, and release pins; released snapshots receive a 14-day grace period.
- Protected ingestion imports same-repository PR artifacts without executing candidate code or exposing write credentials to PR jobs. Promotion handles squash/rebase merges, replaced pending runs, and restart from the last completed promotion boundary.
- The canonical planner owns selection. Post-merge execution preserves its area fan-out and per-package cells, certifies environments independently, and runs required Linux/macOS work whose evidence is missing, including after fork merges. `ci-gate` remains a policy-free merge gate.
- Readiness resolves release-scope cells on all four environments, rejects gaps, pins exact verified bytes, and authorizes publication at the final verified main tip. Existing per-package tags/Releases recover idempotently; binary distribution retains its separate approvals.
- Checksummed, version-specific binaries run on macOS, Linux, native Windows, and toolchain-free WSL2 before the coordinated switch. Migration reconciles original IDs, rejected/unavailable records, pending uploads, and final note refs. No production environment-note reader/writer remains afterward; scope notes remain.
- Current documentation and skills describe R2, the Worker implementation and its exclusive Cloudflare resources are retired, and production remains on the Free plan. Focused offline tests, four-environment runtime evidence, one disposable-prefix live conditional-write check, and a durable implementation log substantiate completion.

Run phases in order, with no human checkpoint between them. Waves are globally numbered; tasks sharing a wave may use subagents with the file ownership specified below. Every subagent brief must state that the entire session tree is non-interactive. A checkpoint is an automated assertion, not a request for approval. Failed prerequisites produce a nonzero result and resumable state; independent tasks continue, but dependent activation/deletion never proceeds on a failed assertion. No interactive credential setup, editor, permission prompt, source commit, source push, branch/worktree creation, `cargo fmt`, or lifecycle-directory move is part of this plan.

Operational deployment, credential provisioning, bootstrap publication, cutover, and resource retirement use unattended credentials supplied to the executing session and their explicit command boundaries. Missing credentials are an infrastructure failure, not an invitation to weaken policy or ask a mid-plan question. This plan produces implementation and operational artifacts for the review after the final phase. The present planning session changes only this plan.

## Phase 1 — Freeze contracts and establish boundaries

### Necessary Rules

1. **One integrated implementation.** `evidence-client/` does not exist in this checkout; `scripts/Cargo.toml` owns `repo-deps`, and `tools/evidence-store/` now exists. Create `evidence-client/{lib,cli,docs,tests/fixtures}` with packages `evidence-client` and `evidence-client-cli`, initial version `0.1.0`, binary `evidence-client`, and shared Just recipes. This plan replaces the obsolete Worker-specific storage tasks in the plan for `2026-11-06-rust-evidence-client`; implement its required verifier/adapter/bootstrap portions here once. Keep the Python planner and scope-note transport. Evidence: Cargo workspace membership, `scripts/Cargo.toml`, the client spec's package ruling, and this spec's Outcome and dependent-spec table.

2. **Module and API ownership.** Library modules are `contracts`, `canonical`, `git_inputs`, `qualification`, `keys`, `storage`, `recording`, `pending`, `promotion`, `retention`, `anchors`, `release`, `scope`, `reuse`, `inspection`, `migration`, and `operator`. Export `EvidenceClient`, `RepositoryContext`, `VerificationRequest`, `VerificationResult`, `CellDecision`, `EvidenceError`, and validated document types. Use async library operations with injected `ObjectStore`, `GitObjects`, `Forge`, `Clock`, and local-byte sources; the CLI creates the runtime and prints, and `repo-deps` uses a single blocking facade around the library. Fix core methods as `evaluate(&VerificationRequest) -> Result<VerificationResult, EvidenceError>`, `append(&PendingBundle) -> Result<AppendResult, EvidenceError>`, `promote(&PromotionRequest) -> Result<PromotionBoundary, EvidenceError>`, `certify_retention(&RetentionRequest) -> Result<RetentionCertificate, EvidenceError>`, `release_ready(&ReleaseRequest) -> Result<ReadinessReport, EvidenceError>`, and `authorize_release(&ReleaseRequest) -> Result<PreparedPublication, EvidenceError>`; these are async methods on `&self`. Requests own validated plans and explicit repository/head/scope context, never a plan inferred from the current directory. Evaluation returns exactly one decision per requested cell plus accepted/rejection/blocker projections. Expose SDK-independent storage methods `get`, `put_create`, `put_match`, `head`, `list_page`, and `delete`, using owned key/ETag types and a streaming body with an explicit byte limit. Use `async-trait` for object-safe injected async traits. No module independently selects tests. Evidence: `local_evidence.py::{verify_cells,blocking_evidence,_resolve}` exposes these projections, and `affected_scope.py::blocking_inherited_cells` needs them while planning.

3. **Direct S3 transport.** Use `object_store` 0.14.2's AWS backend, pinned through `Cargo.lock`, with default features disabled and `aws-base`, `reqwest`, and `ring` enabled. Configure `AmazonS3Builder`, explicit bucket credentials/endpoint, region `auto`, path-style requests, and `S3ConditionalPut::ETagMatch`. Supply an HTTP connector using the existing reqwest 0.13.2 line with `rustls-no-provider` and an explicit rustls 0.23 ring `ClientConfig`/WebPKI roots through `tls_backend_preconfigured`; keep SDK request signing in its ring provider. Do not enable the `aws` convenience feature, which pulls aws-lc into this new path; the `os` skill records a native-Windows aws-lc random-seeding abort under parallel load. Wrap conditional create/update and streaming reads/listings behind `storage::ObjectStore`; no hand-written SigV4, Worker API, OIDC roles, D1, change feed, service snapshots, or server-side verifier remains. Preserve ETags as opaque quoted strings, including in the adapter. Use an in-process scripted store for interleavings and a loopback S3 HTTP fake for actual transport/header tests. Evidence: [R2 conditional writes](https://developers.cloudflare.com/r2/api/s3/conditional-operations/) support atomic PutObject conditions; [the backend's conditional mode](https://docs.rs/object_store/0.14.2/object_store/aws/enum.S3ConditionalPut.html) supports these headers. The published 0.14.2 Cargo manifest and 0.13.2 reqwest source confirm these feature/connector seams and a Rust 1.85 minimum, below this repository's 1.98.1 pin. The HTTP fake must assert exact wire conditions rather than relying on an SDK default.

4. **Frozen JSON identity.** Port `schema.py::{canonical,identity,observation_identity}`, `observation_notes.py::receipt_observations`, and `tools/evidence-store/src/contracts/{loader,canonical,validate,adapter,proofs,parse}.ts`. Preserve the existing lossless number semantics, arbitrary integer tokens, Python float rendering, ASCII escapes, Unicode code-point key order, and exclusion of `observation_id` from its own hash. Use a lossless JSON representation, with an iterative/depth-bounded loader; ordinary `serde_json::Value` is not the identity representation. Freeze the existing parity manifest and bytes before deleting the Worker. Add `biscuit-hash`'s optional `sha256` feature with `sha256_hash_bytes(&[u8]) -> String` and `sha256_hash_reader(impl Read) -> io::Result<String>`, implemented with `sha2` 0.10.9 and lowercase hex. Do not change its existing JSON canonicalizer or default features. Evidence: those contract symbols and `biscuit-hash/lib/src/lib.rs`, which currently has no SHA-256 export.

5. **Stable document generations.** Keep collection 3, receipt 2/read 1, scope receipt 1, certification 1, expected listing 2, completion 1, resolved plan 7, and results 5. Add version-1 `cell_record`, `cell_index`, `main_pointer`, `attachment_manifest`, `promotion_boundary`, `anchor_envelope`, `release_manifest`, `publication_result`, `retention_certificate`, `sweep_manifest`, `pending_bundle`, `migration_journal`, `cutover_state`, and CLI decision/pin documents. Each new document has `kind` and `schema_version`; reject unsupported versions before field validation. Extend `schemas/ci-evidence.yaml` and `docs/cicd/schema-versions.md`; retain original observation bytes and original v3 collection identity separately from the wrapper's identity. Existing required evidence display fields survive, with credential-free `r2:rb/<index-key>#<observation-id>` locators and optional revision metadata. Evidence: the current version table and `_accepted_candidate`, plus this spec's separately versioned envelope requirement.

6. **Record structure.** A cell record contains repository ID, scope, cell key, input-key descriptor, `groups`, and attachments. Each group carries the original v3 collection ID, environment/head/tree, and retained observations; record the original collection digest separately from the digest of a retained subset. Keep retry predecessors in that original group, including history-only predecessors; never combine equal-input collections into one retry graph. Attachments bind observation ID, reference kind, original reference/digest, blob digest/key, and byte length. Missing imported bytes are represented explicitly as unavailable, never a fabricated blob reference. Indexes contain the exact revision key, canonical SHA-256, and byte count. Sort groups/observations/attachments deterministically and deduplicate identical IDs only with identical bytes and compatible original contexts. Evidence: `Collection` in `contracts/evidence.ts`, `validateCollection`'s retry graph, and Object layout's cell-record/attachment rules.

7. **Bounded documents and requests.** Original collections and canonical record revisions each have a 262,144-byte limit; never split a retry group to fit or drop unresolved observations. Retained subsets are validated for their own graph/context while preserving original member bytes. Reuse the existing 64 MiB report/member bound from `hosted_observations.py::MEMBER_LIMIT`; stream blob verification. Bound new control documents at 1 MiB and partition release/maintenance inventories into content-addressed 1 MiB pages referenced by their root document. Use JSON nesting limit 1,000 with iterative parsing. SDK requests have 60-second timeouts and at most five attempts for transport/429/503 errors, capped exponential jitter at 30 seconds and Retry-After at 60 seconds; CAS append gets five merge rounds, evaluation freshness three rounds. Exhaustion reports unavailable. Evidence: spec's explicit record bound, `contracts/api.ts::CLIENT_RETRY`, and existing hosted archive bounds. Capacity figures already settle the performance question: no performance spike or multi-host benchmark is included.

8. **Keys and encoding.** Repository segment is `rb`, bound to GitHub repository ID `1131837348` and `yankeeinlondon/rusty-biscuit` in configuration. Encode every variable UTF-8 path segment using RFC 3986 percent encoding, uppercase escapes, preserving only ASCII letters/digits and `- _ ~`; encode periods too, eliminating dot segments. Never double-decode. Branch digest is SHA-256 of canonical `["github.com", source_repository_id, "refs/heads/<full-name>"]`; filter digest is SHA-256 of the exact filter UTF-8 bytes. Both use `biscuit-hash`. Input descriptors are `gate_input_identity`, `tree-<tree>`, or `narrowed/<filter-digest>/tree-<tree>`. Revision names are canonical record SHA-256, making identical retries deterministic; an existing identical revision is reconciled as the same write, but differing bytes under that key are a visible integrity error. Evidence: Identity and Pull-request isolation, `gate_input_identity` and `cell_input_paths`; immutable revision uniqueness is satisfied by content identity without random collision management.

9. **Committed input equivalence.** Port `local_evidence.py::{gate_global_inputs,planner_gate_of,just_sources_at_ref,just_gate_inputs,gate_input_identity,cell_input_paths}` with Git tree-entry bytes and recipe closure preserved. Use `sniff` for discovery and `gix` 0.90.0 for committed objects/ancestry, matching `scripts/Cargo.toml`; never substitute checkout bytes. Move shared gate-input policy constants into `scripts/ci/gate-input-policy.json`, consumed by Rust identity and Python selection, and bind that policy into the verifier digest. At read time recompute at original and requested heads using the requested closure. Unknown/empty declared closure permits exact-tree only; missing required Git objects leaves equivalence unproved. Remove annotated-ancestor candidate scanning from normal readers, while retaining ancestry/boundary qualification of discovered candidates. Evidence: `gate_input_identity`, `_qualification`, and this spec's explicit replacement of candidate discovery, not reuse policy.

10. **Resolution and freshness.** Main readers query `main/` only. Verified same-repository PR readers query main, the PR number, and the source branch digest, collecting all candidates before qualification. Narrowed requests probe each of the four known producing environments at the same filter/tree key; never credit that result toward a full-tier release cell. Port `_resolve`, `_read_collection`, `_plan_keys`, `_observation_refusal`, `_planned_features`, and `_supersedes`: ancestry or valid same-original-context retries order attempts, not timestamps or lookup order. Failures remain visible without report bytes; only digest-verified report/proof bytes can earn a pass. Cache verified blobs only within an evaluation. The decision records every consulted index's ETag or absence and rechecks all of them before application, including failed/missing prefixes; a change triggers bounded reevaluation. This is a final version check, not a transactional bucket snapshot or a lock against future writes. Evidence: `_resolve`, `_report_problem`, `_proof_problem`, and spec's lookup and freshness boundaries.

11. **Write protocol.** Persist the original immutable bundle and bytes before upload under `${BISCUIT_CI_EVIDENCE_DIR:-~/.rusty-biscuit/ci-evidence}/pending-upload/rb/<bundle-id>/`. Use locked bundles and atomic manifest replacement with durability flushes at bundle boundaries. Write blobs create-only, immutable revision create-only, index create-or-CAS, and pointer last; verify blob existence again after successful index publication and restore missing blobs from the pending bundle. Duplicate delivery compares immutable bytes. A lost response rereads/remerges the same IDs; a negative GET never licenses overwriting an unknown in-flight write. Oversized merges fail before index replacement and keep the pending bundle. Missing objects, authorization errors, malformed records, incompatible versions, and transport failures remain distinct. Evidence: Write rules and `scripts/ci-push/evidence.rs::publish_validation`'s existing retain-before-publish boundary.

12. **Legacy and non-evidence duties.** Import v1 into `legacy/<environment>/<tree>.json` envelopes containing unchanged receipt/context; probe only the exact requested tree after resolving modern failures. V1 stays pass-only, whole-environment, never equivalent-input/narrowed. Preserve scope-record/scope-verify and `refs/notes/ci-local/scope`, whole-run validation artifacts, the 90-minute bounded reuse wait, and local inspection of unpublished runs or unavailable Git commits. Port these portions of `local_evidence.py`, `reuse_validation.py`, and `evidence_index.py` before retiring their modules. Evidence: `_read_legacy`, `verify_scope`, `find_validation`, `check_validation`, `certification_document`, and `evidence_index.py::collect`.

13. **Trust and credentials.** Use explicit `EVIDENCE_R2_{ENDPOINT,BUCKET,ACCESS_KEY_ID,SECRET_ACCESS_KEY}` for protected writers, separate `EVIDENCE_R2_READ_*` for PR/read-only jobs, and an owner-restricted host configuration/credential file under `~/.rusty-biscuit/evidence-client/`. Unix mode must deny group/other access; Windows ACL must restrict access to the owner and required system administration principals. Reject insecure storage, including WSL drvfs files that cannot enforce mode bits. Use native `FileReference` resolution for local CLI references; never resolve a foreign original report path as a reader-host path. Do not discover AWS credentials through ambient instance metadata or print credentials. Trusted hosts write PR/branch observations; rigs write main observations only at a verified ancestor of `origin/main`. Only protected code advances anchors, release pins, or destructive maintenance. These client rules cannot prevent fabrication by a bucket-token holder. Evidence: Tokens and trust, `seed.py::pin_revision`, `os` skill's drvfs/access-control guidance, and bucket-token authority.

14. **Protected ingestion.** Add `.github/workflows/evidence-ingest.yml` using `workflow_run` on completion of Continuous integration, with protected default-branch checkout and pinned CLI; no candidate checkout, candidate action, dependency installation from an artifact, or artifact execution. Validate workflow/run ID and attempt, repository and source repository, PR number, verified head/tree, planned cell, artifact archive digest and every report/proof digest. Read run/artifact/PR metadata from GitHub, not from payload claims; validate all members before publication. Same-repository PRs ingest even complete failures; fork artifacts are not automatically ingested. Preserve current artifact names from `hosted_observations.py::{junit_artifact,completion_artifact,observation_artifact}`. Recovery uses the same validator, with explicit run-ID pagination and provenance checks. Evidence: `ci.yml::publish-observations`, which currently only publishes scheduled runs, and `hosted_observations.py::{collect_run,_envelope_problem,load_envelopes}`.

15. **Promotion and queue ownership.** Integrate the queue/event changes owned by `2026-11-06-merge-triggered-os-runs` in the workflow wave, recording that ownership in the implementation log rather than leaving them as an unimplemented prerequisite. Use one post-merge workflow-level concurrency group, `cancel-in-progress: false`, one active and one replaceable pending request; admit current main before final planning. Promotion first enumerates all merged PRs since the latest completed ancestor promotion boundary, exhausts GitHub pages, verifies merge ancestry, and reads matching PR/branch keys. Squash/rebase heads enter main only through verified promotion provenance and committed input comparison, retaining original ancestry/retries. Direct pushes with no PRs complete an empty promotion boundary. Write `promotions/<H>.json` create-only only after all candidates have been processed; an absent record is a miss, but API/storage errors prevent completion. Promotion boundaries are distinct from environment anchors. Evidence: this spec's promotion algorithm and the existing scheduling spec's queue ruling.

16. **Canonical release planning.** Extend `affected_scope.py` with `--release-packages-file` to accept the validated candidate package list and resolve a release-readiness plan through its existing selection, `package_cells`, reverse-dependency, dependent-seam, build, and policy logic. This mode considers all four environments independent of PR/push event filtering; it does not mutate environment capabilities. Candidate publication packages are untagged manifest versions enabled by `release-plz.toml`; consumers reported by the planner expand evidence scope, not publication scope. Preserve the temporary release allowlist except the explicitly approved evidence-client bootstrap package: set `APPROVED_RELEASE_SET` to `git-wt-cli`, `sniff-detection-cli`, and `evidence-client-cli`, opt in the latter's release config, and replace `publication_candidates`'s requirement to bump exactly the entire set with selection of the untagged enabled subset at H. Keep `version_changes` for preparation diagnostics, not publication scope. Report any required gap or an environment with no required cells as not ready. Keep unchanged consumers in the owning check cell, without synthetic cells. Persist plans as `plans/sha256/<digest>` through the client, supplying the cited bytes for anchors/releases; this settles the storage integration without porting the planner. Evidence: `package_cells`, `dependent_seam`, `reverse_dependency_map`, `release_path.py::{load_release_config,publication_candidates}`, the current `release = false` allowlist, and the release-scope/gaps rulings.

17. **Release preparation scope.** Remove `release-plz-pr` and the merged-proposal-only publication trigger. Keep the read-only dry-run calculation and expose deterministic, non-interactive preparation through the existing `release-update`/calculation helper; ordinary PRs supply versions/changelogs. Do not implement the separate interactive AI/editor release-preparation experience here. Keep ordinary evidence rules for version edits: this change does not enable the release-edit reuse exemption or attempt its prerequisite version-pinned test repairs. Evidence: Where versions come from, `release_path.py::{_command_update,calculation_report}`, and the release-process spec's explicitly prerequisite-gated `release-edit-reuse` ruling.

18. **Publication boundary and recovery.** Implement readiness/pinning/authorization in `evidence-client::release`; keep `release_path.py::{inventory,classify,publish,_release_one,package_release_config}` as release-plz/GitHub execution machinery, accepting only a verified authorization document from the client. Pin record snapshots first; then final-check main plus all consulted versions and create immutable `releases/<tag>.json` once, including the authorization and paged plan/evidence bindings. Never edit that manifest to add authorization later. Recheck immediately before the first release side effect; changed inputs invalidate unused authorization and force fresh evaluation. A prepared tag whose head became stale before any tag was created remains retained and cannot be reassigned to another head; report `stale-prepared-release`, requiring a new version through the ordinary PR flow. Once any batch tag exists, recover its authorized head and inventory without requiring it still be main tip; verify each package's previous release tag is an ancestor before tagging. All publication/dispatch/recovery jobs share `r2-release-publication` with cancellation disabled. Store publication results separately with conditional append. Evidence: release-authorization-boundary ruling, immutable prepared manifests, and existing `classify`/`publish` per-package recovery semantics.

19. **Retention without a service.** Classification uses the same ancestry/retry resolver over complete listed metadata and release/promotion/legacy references; no pointer-age heuristic, 45-day rule, credential role service, or global maintenance generation. Compact a live record by CAS to its retained groups and publish sealed released snapshots under `superseded/<date>/...`; start grace at successful classification/sealing. Current indexes remain stable entry points, including empty compacted records, so prefix cleanup never deletes an index that a delayed writer can still append to. PR-close requests initiate compaction and released-revision cleanup, not recursive deletion of a mutable prefix. A merged PR requires durable promotion acknowledgment; late uploads remain retained and get classified on the next sweep. Retention certificates bind the exact input versions and preservation set. Changed versions invalidate the certificate and require recalculation. Delete only retention-released, unindexed revisions; newly uploaded, unclassified orphan revisions are not deletion candidates. Evidence: supersession rules, no-lost-append requirement, and conditional revision/index design. Keeping tiny stable indexes avoids introducing a publisher-quiescence service.

20. **Fail-safe blob collection.** Keep durable `maintenance/sweeps/<sweep-id>` manifests and a CAS sweep pointer. A complete sweep exhausts all relevant listings and validates every indexed revision, release snapshot, promotion boundary, and legacy record, plus sealed snapshots still in grace. Any unreadable page/root cancels deletion. Sweep two deletes only blobs unreferenced in both complete sweeps at least 24 hours apart; tests advance the injected clock rather than sleep. Prepared manifests and pinned blobs never expire. A raced missing blob is repaired by post-write verification or yields unproved coverage, never a pass; failure metadata survives. Evidence: cleanup-coordination ruling and Supersession and expiry. The existing Worker retention DAG checks are porting references; its SQL jobs/locks are retired, not transplanted.

21. **Anchor certification.** Store existing v1 certification bytes in an `anchor_envelope` together with cited plan/evidence identities; conditionally advance only equal/descendant certification heads. Port `reuse_validation.py::{certification_document,run_certification,resolve_anchors}` qualification, required coverage contracts, policy delta, and failure-reopening behavior; use R2 rather than successful-workflow discovery for live anchors. Missing/invalid/unavailable anchors select canonical full recovery, never an empty range. Gaps do not establish coverage; partial/canceled/failing producers cannot advance an anchor. Evidence: those functions and `affected_scope.py::{apply_policy_delta,blocking_inherited_cells}`.

22. **Bootstrap before activation.** First published pin is `evidence-client-cli-v0.1.0`, with five assets: aarch64/x86_64 macOS, aarch64/x86_64 GNU Linux, and x86_64 MSVC Windows; WSL2 executes the x86_64 GNU asset. Keep macOS 15 and glibc 2.35 floors. Extend existing distribution capability handling only for this approved tool's Windows archive and GitHub assets; all package-manager channels remain false and other packages gain no Windows targets. Bootstrap while notes remain authoritative: the protected bootstrap command validates old-note/frozen-plan evidence for the client, invokes the existing per-package release-plz publication machinery for this package alone, and builds/verifies its assets. It does not invoke the not-yet-installed R2 client to authorize itself. This is the one-time bootstrap path already required by the client plan; retire it at cutover. Generate `.github/ci/evidence-client-pin.json` from actual immutable asset hashes/source commit/schema support. Pin recovery to the same release; explicit disaster recovery builds that recorded source commit with `--locked`, never branch HEAD. Evidence: the client spec's distribution ruling and existing plan's bootstrap rule; WSL CI has no compiler.

23. **Single authority transition.** Use protected `rb/control/cutover.json` with create/CAS states `notes`, `paused`, `r2`; producers fetch it before publication, and readers schedule conservatively in `paused`. Stage this control-aware boundary on hooks, rigs, and protected jobs first. Pause old publishers, disable their obsolete scheduled job, drain their run inventory and record final ref tips; retain pending bundles. Import/reconcile and certify retention/capacity before the one-way `r2` transition. R2 is not reuse authority during staging/import. An interrupted pause resumes its journal; after activation there is no automatic notes fallback. Leave all note refs intact. Rollback is an explicit export of post-cutover R2 history before an explicit restoration change. Evidence: Cutover from Git notes; no extra API service is needed for the control object.

24. **Operator and retirement boundary.** Build `evidence-client operator` commands for bucket setup, lifecycle inspection, metrics, cutover, and exact-resource retirement using protected Cloudflare management credentials separate from object credentials. Provision private Standard bucket `rusty-biscuit-evidence`; lifecycle expiry targets only `rb/superseded/` at 14 days. Alert at 70% of aggregate Free allowances; unavailable metrics fail monitoring explicitly, never `ci-gate`. Keep data for operator action rather than evicting retained evidence at a budget threshold. Delete only the two named old Workers, their verified D1 IDs, rate-limit bindings, old buckets, and exclusive tokens after machine-verified cutover. The spec's additional mid-execution go-ahead is replaced by the current planning instruction to execute every phase without human gates; operational runs require their standing resource-deletion authorization at entry, and no deletion is performed by this planning session. Evidence: Budget, Retiring the evidence store, `wrangler.jsonc`'s development D1 ID `960d8e9e-7a45-4823-bff5-5436c46889a8`, and its unprovisioned all-zero restore-test ID. Discover actual resources by exact name and verify ownership; never delete an all-zero placeholder or an unrelated account resource.

25. **Exit and adapter contracts.** Decision JSON version 1 includes repository/plan/head/tree/policy, consulted versions, per-cell state/IDs/reasons, and projections. Preserve existing rejection codes; add separate storage/protocol codes. CLI 0 is a completed evaluation including misses, 2 invalid input, 6 incompatible version, 7 unavailable. Preserve scope miss 3 and producer adapters' existing refused/rejected/retained-local exits, documenting the command-specific mapping. Outages project no reusable cells and leave work scheduled; invalid input is an error before execution/publication. Existing local execution constraints still apply afterward. Keep human output in `biscuit-terminal` components. Evidence: `hosted_observations.py`'s exit contract, `local_evidence.py::main`, and `ci-push`'s advisory publication states.

26. **Distribution provenance changes with publication.** `distribution.py` currently imports `release_path.select_publication`, requires `ProposalProof` in `ReleaseFacts`, checks it in preflight and again before upload, and globally assumes four Unix targets. Replace the proof member with a tagged `publication_proof`: `r2-authorization` binds the immutable prepared manifest and reconciled actual GitHub tag/Release at its authorized head; `legacy-proposal` preserves read-only recovery of already-published historical releases; `client-bootstrap` is accepted only for `evidence-client-cli-v0.1.0` and binds the protected bootstrap run/attempt, exact source commit, old-verifier plan/selected IDs/final note refs, and artifact digests. Validate the bootstrap run's default-branch workflow, repository, successful required jobs, release App identity, and tag target from GitHub, never a Release-body assertion. Store that certificate as an immutable artifact before the bootstrap tag write and retain a hashed copy with its release provenance. Do not expose a general note-based release bypass. Export `release distribution-proof` from the pinned client for ordinary read-only R2 proof verification; distribution consumes its versioned result rather than implementing a second evidence verifier. Use the explicit locked bootstrap build for this read path only before the first pin exists. Keep the legacy selector as historical verification, removing only its publication trigger. Make target validation/build/package/smoke/install loops use the selected package's target list; default packages retain the four existing targets, the client alone adds MSVC ZIP. Add the client to `ROSTER` and exempt only its GitHub-assets-only route from the `bh` channel rollout prerequisite; it cannot write brew/binstall rollout success. All other packages retain `check_rollout`, current/tagged policy checks, immutable assets, and upload-time revalidation. Evidence: `distribution.py::{ReleaseFacts,preflight,gather_facts,GitHubForge.proposal,check_rollout,publish}`, `ROSTER`, `TARGETS`, and the approved dedicated-client asset ruling. Without this change a direct release would be refused despite valid four-OS evidence.

27. **Non-test gates need durable proof too.** `local_evidence.py::RECORDABLE_GATES` and `hosted_observations.py::build_observation` record only L1/L2/browser today; lint/check produce `status.json` and existing v1 completion artifacts in `_package-ci.yml`, not JUnit observations. Preserve original v3 payloads and add a separate `command_observation` version-1 member to the new cell-record envelope, grouped by original run/attempt/head/tree/environment. Its canonical ID covers repository/context, cell, gate-input identity, planned invocation/checked target kinds/dependent names/companion identities, result, original status and completion references/digests, and pre-execution retry link. Store these original artifacts as blobs and validate successful completion against the exact canonical plan's owning cell and all its command halves; failure metadata remains retained without complete proof. Never invent JUnit tests/counts for lint/check. Command observations use the same ancestry/retry resolver but remain a separate typed proof path. Normal execution reuse remains unchanged: lint still executes when scheduled; the existing L1-to-check substitution remains; dependent seam checks never become reusable through this addition. Release readiness may consume verified lint command proof at equivalent committed inputs, and a dependent-check command proof only from the actual admitted head with its exact dependent list. Missing command proof is selected through the canonical post-merge recovery/release plan before readiness, not a new scheduler or a manufactured pass. Add this explicit new-proof case outside unchanged Python parity, and import historical lint/check status only with its validated run/plan/completion context. Evidence: `_package-ci.yml`'s check/lint status and completion steps, `cell_contract.py`'s `status_artifact`, `completion.py`'s non-test certification, `affected_scope.py::check_evidence`, and this spec's requirement to prove every required gate, including Linux lint and compile seams.

### Wave 1 — Foundation and baseline

- [x] **Freeze behavior**
  - Own `evidence-client/tests/fixtures/`, a differential harness, and the implementation log. Copy the Worker's complete parity corpus with manifest, `.canonical` files, raw malformed-byte fixtures, and receipt report trees. Capture qualification fixtures from `test_local_evidence.py`, `test_evidence_reuse.py`, `test_hosted_observations.py`, `test_reuse_validation.py`, and `test_evidence_index.py` against pinned Git graphs/plans/report availability.
  - Record a caller ledger covering the concrete production files in Phase 5, including command/exit behavior, test ownership, and retained scope/reuse responsibilities. Freeze existing results before changing Python. Distinguish unchanged parity from new promotion and durable-availability scenarios.
- [x] **Establish workspace**
  - Own Cargo membership, the new manifests/Just recipes, `lib.rs` API/module skeleton, and `scripts/Cargo.toml` dependency feature placement. Add `evidence-client` only to `repo-deps`'s `local-tools`; preserve empty no-feature rollup and lightweight `build-tools` compilation.
  - Add dependency/topic documentation and CI ownership for the new packages. Declare ordinary tests as L1; external API tests are opt-in `real_`, not L2. Do not add a global workflow or standalone test scheduler.

Checkpoint: frozen expected outputs and original IDs exist, package ownership is explicit, public seams compile, and no producer uses the new store yet.

## Phase 2 — Implement contracts and qualification

### Wave 2 — Independent pure modules

- [x] **Port canonical contracts**
  - Own `biscuit-hash` SHA-256 support and `evidence-client/lib/src/{contracts,canonical}.rs`. Implement rules 4–7 and the input matrix below. Port the v2 adapter, original collection graph checks, expected/completion bindings, and report validation; preserve documented historical validator quirks from the frozen corpus.
  - Add new wrapper/control types and their schema descriptions. A wrapper may retain metadata with unavailable attachments, but it cannot produce a reusable pass from that metadata.
  - Include rule 27's typed command-proof document and run grouping in `cell_record` v1, with strict public validation and original status/completion byte bindings. Existing collection 3 and receipt 2 remain unchanged.
- [x] **Port input identities**
  - Own `git_inputs`, `keys`, and `gate-input-policy.json`; update the Python planner to consume the shared constants without implementing evidence hashing. Implement committed input and recipe equivalence, exact-tree fallbacks, source-repository branch digests, segment encoding, and missing-object results.
  - Compare gix tree-entry/ancestry results with frozen Git-command output, including mode changes, symlinks, missing paths, Unicode/quoted Git paths, and recipes reached through imports. Preserve current byte formatting rather than hashing a new normalized structure.

### Wave 3 — Qualification integration

- [x] **Resolve observations**
  - Own `qualification`, legacy evaluation, and the public evaluate projection. Port rules 9–12 with frozen parity: newer failures, same-head linked retries, unlinked conflicts, divergent ancestry, check/L1 restrictions, dependent seams, companion counts, feature/build/backend mismatches, unavailable proofs, narrowed filters, and legacy exact-tree behavior.
  - Keep missing-report failures visible independently of passing eligibility. Add tests proving a retry cannot cross original collection groups merely because the input key matches.
  - Integrate command-proof resolution as the separate, explicitly new readiness path in rule 27. Prove a successful job without its required companion/dependent half or completion proof cannot satisfy a gate, and prove command evidence cannot broaden normal lint/dependent-check execution reuse.
- [x] **Validate document inputs**
  - Own the field-to-validator map in `evidence-client/docs/input-validation.md` and shared robustness fixtures. Register every load-bearing field and its tests through the public APIs in the matrix below; complete duplicate/null/type/empty and document-loader coverage before callers use those formats.

Checkpoint: frozen bytes/IDs and unchanged qualification decisions agree; shared input identities are computed only in Rust. New envelope validation is strict without rewriting historical observations.

## Phase 3 — Build durable R2 storage and retention

### Wave 4 — Transport and local durability

- [x] **Implement object transport**
  - Own `storage`, conditional index/revision/blob operations, and the HTTP S3 fake. Implement create-only, opaque ETag update, bounded retries, pagination, request accounting, read limits, and precise errors. Prove real adapter requests send the intended conditions and never list during ordinary evaluation.
  - Implement append deduplication, differing-byte conflicts, lost-response reconciliation, deterministic revision reuse, oversize refusal, and post-index blob verification. An index race must reread/merge rather than overwrite the other append.
- [x] **Retain pending bundles**
  - Own `pending`, `recording`, local protected configuration, and replay. Preserve host report retention, stage immutable payload/context/proof bytes before sending, lock replay, and acknowledge only reconciled writes. Restore missing uploaded blobs from retained bytes.
  - Test process interruption at every durability/network acknowledgment boundary, insecure credential files, native path resolution, and concurrent retries. Keep test outcome separate from advisory publication outcome.

### Wave 5 — Point reads and maintenance

- [x] **Connect candidate reads**
  - Own point discovery and freshness in `EvidenceClient::evaluate`. Integrate prefix aggregation, bounded any-host narrowed probes, original-reference blob verification, legacy fallback, and consulted-version rechecks. Cache digest verification within one evaluation only.
  - Assert zero LIST/history requests for evaluate/release-ready, and prove a newly appearing failure at an initially absent PR key invalidates the decision before application.
- [x] **Certify safe retention**
  - Own `retention`, sweep manifests, PR-close cleanup requests, and compaction. Implement rules 19–20, paged complete reachability scans, immutable grace copies, preservation certificates, orphan-revision classification, and two-sweep deletion.
  - Script interleavings: append loses CAS to compaction; cleanup encounters an unindexed new revision; producer restores a deleted blob; producer crashes before restore; release pin appears during classification; input changes and later reverts; close races with late upload. Assert no lost indexed append, no erased unresolved failure/dependency, and no pass with missing bytes. Recalculate stale certificates; never sleep to simulate ordering.

Checkpoint: offline public API and HTTP-wire tests prove R2 semantics, recovery, point reads, and retention safety. Produce the machine-readable retention certification report required before production ingestion.

## Phase 4 — Add promotion, anchors, and release authorization

### Wave 6 — Independent domain services

- [x] **Implement promotion recovery**
  - Own `promotion`, GitHub merged-PR metadata validation, and durable boundaries. Follow rule 15 with pagination, direct pushes, missing candidates, squash/rebase provenance, identical-input promotion, and merge into existing main records. Record source index/revision versions and original producer contexts.
  - Inject a crash after each copied cell and before boundary creation; replay must converge without skipping earlier merged PRs. Failed lookups leave the boundary incomplete and cleanup ineligible.
- [x] **Preserve coverage anchors**
  - Own `anchors` and `reuse` certification logic. Port whole-run receipts/waits and coverage-contract validation. Use R2 certified anchor envelopes plus content-addressed plans; keep promotion progress independent from each environment's coverage.
  - Prove old-head refusal, equal-head idempotence, failing/partial/canceled refusal, missing ancestry fallback, policy-delta expansion, and reopening inherited cells on failure/conflict.
- [x] **Implement release readiness**
  - Own `release`'s pure readiness, exact pinning, final authorization, manifest/result recovery, and `just release-ready`. Consume a canonical all-environment release plan and the publication inventory, verify only main candidates, and render per-package/environment pass/fail/conflict/missing/gap/unavailable states.
  - Cover empty scope, zero-cell environments, lint's Linux-only scope, unchanged-consumer compile seams, no narrowed-to-full substitution, stale source ETags/main, pin failure, prepared-but-untagged stale versions, batch recovery, and missing Release after a successful tag. Test ordering with a fake Forge: no external write before pins and verified authorization.

### Wave 7 — Canonical planner and release execution

- [x] **Add release planning**
  - Own `affected_scope.py`'s release mode and its tests, plan-blob writing, and read-only version/tag candidate input. Resolve all-OS readiness using existing selection/cell policy, preserving event behavior in all existing modes. Validate package lists before any planner work.
  - Add a plan fixture showing selected packages, reported affected consumers, actual owning check cells, required capability gaps, and release-ineligible packages. Rust may evaluate that output but may not add cells.
- [x] **Adapt publication execution**
  - Own `release_path.py` and its focused tests. Replace proposal ancestry/event assumptions with verified head/authorization input while preserving App token use, patched pinned release-plz, candidate inventory, per-package configuration, existing-tag conflicts, and tag-without-Release recovery. Recheck previous-tag ancestry before each tag operation.
  - Retain deterministic update/calculation diagnostics. Remove automatic proposal creation commands only after workflow callers move in Phase 5. Do not change crates.io settings, channel approvals, rollout policy, or unrelated package allowlists.
  - Update distribution's provenance adapters, selection reader, upload recheck, and fixtures under rule 26. Preserve legacy proposal verification for historical distribution recovery and prove that a new direct release cannot use an unverified legacy/Release-body claim. These files belong to this task in Wave 7; Phase 6's asset task builds on this completed provenance seam.

Checkpoint: end-to-end fakes prove promotion to main, independent anchor certification, canonical four-environment readiness, immutable evidence authorization, and idempotent release execution. GitHub writes are stubbed in ordinary tests.

## Phase 5 — Migrate callers and protected workflows

### Wave 8 — Disjoint caller adapters

- [x] **Wire host adapters**
  - Own `scripts/ci-push/{evidence,review,host}.rs`, their production service boundaries/tests, `.githooks/`, `just/ci-local.just`, `scripts/cross-check.sh`, and `scripts/ci/seed.py`. Call the library in-process from `ci-push`; preserve worktree-aware Cargo freshness and existing scope publication. Other launchers use the exact CLI surface below.
  - Replace record/publish/retry-predecessor/verify calls, remove per-environment note fetches, select verified PR/branch destinations, and retain scope refs. Preserve pinned-clean-main seed checks, resumable seed locks, rig environment attribution, dirty/filtered-run refusal, local bans, interruption handling, and publication exit precedence.
- [x] **Wire planner inspection**
  - Own `scripts/ci/evidence_client.py`, planner evidence adapters, `inspection`, `scope`, and `scripts/ci-rollup.rs` locator rendering. The Python shim only launches the fresh/pinned binary, validates protocol/exit, and projects results. Replace `blocking_inherited_cells`'s `local_evidence` import and `main`'s hosted `gh_probe`; Rust owns report availability and qualification.
  - Keep `--apply-to` and constraint projection in Python. Migrate `just ci-evidence` to public Rust inspection with local retained/pending/unavailable-commit data. Preserve scope record/verify bytes and Git transport. Update accepted-evidence fixtures without bumping unrelated formats.

### Wave 9 — Hosted integration

- [x] **Wire protected ingestion**
  - Own `.github/workflows/evidence-ingest.yml`, protected recovery/PR-close maintenance workflow, hosted CLI emission/import, and `_package-ci.yml`/`_wsl-ci.yml` producer steps. Emit artifacts on success and complete failure without write secrets. Validate rules 13–14 at the protected import boundary; keep artifacts for recovery after failed ingestion.
  - Add workflow contracts proving default-branch tooling, no PR write credentials, no fork secrets/ingestion, and no candidate-controlled execution. Test wrong run attempt, repository, PR, head/tree, planned cell, zip member, archive digest, report digest, and proof binding.
  - Emit and ingest the existing non-test status/completion artifacts as rule 27 command observations. Keep the audit's status/completion requirements and test-count presentation unchanged; do not limit evidence emission to the old schedule-only test step.
- [x] **Connect postmerge execution**
  - Own `ci.yml`, the post-merge queue entry/reusable workflow, environment-table events, `_area-ci.yml` integration, and hosted certification/publication routing. Acquire the shared queue before admission and final planning; promote first, resolve environment anchors, then run the canonical missing-cell plan. Preserve area fan-out, WSL archive producer selection, normal PR Linux/macOS scope, and `ci:all-os`.
  - Move Windows/WSL2 to merge-triggered execution; nightly becomes recovery and includes publication reconciliation. Include Linux/macOS required misses after fork merges. Connect dispatch, post-merge completion, and nightly recovery to one release job using the common publication concurrency group. Remove `release-plz-pr` and old merged-release-PR publication jobs from `release-plz.yml`, retaining its read-only dry run.
  - Update `tools/test-toolkit/tests/ci_workflow_contracts.rs` and owner companion suites to assert the new exact job graph, secret exposure, area coverage, and unchanged policy-free `ci-gate`. Do not add monitoring/publication to merge gating. Verify no parent concurrency cancellation can kill active post-merge work.

The CLI command surface is `verify`, `inputs`, `record-cells`, `publish-receipt`, `retry-predecessor`, `hosted emit`, `hosted ingest`, `promote`, `anchors read`, `anchors certify`, `reuse check`, `reuse record`, `scope-record`, `scope-verify`, `inspect`, `retry-upload`, `retention certify`, `retention sweep`, `release ready`, `release authorize`, `release reconcile`, `release distribution-proof`, `import-notes`, `export-notes`, `compatibility`, and `operator`. CLI-only command grouping may delegate internally, but names, machine protocol, and exit mappings are fixed here. `just release-ready` invokes `release ready` without writes; workflows invoke the authorization/reconciliation path explicitly.

All caller changes in this phase are staged behind the cutover state. In `notes`, the frozen old production path remains authoritative; `paused` refuses reuse/publication and retains work; `r2` selects the new path. After Phase 7, remove the staging old-path selector from normal producers/readers, retaining the explicit migration tools only.

Checkpoint: fake-run workflow and adapter tests exercise host → PR artifact → protected ingestion → promotion → missing-cell execution → certification → release authorization. A store outage leaves required work scheduled and local constraints still refuse prohibited execution.

## Phase 6 — Provision, distribute, and prove portability

### Wave 10 — Independent operational preparation

- [ ] **Provision R2 resources**
  - Own `operator`, protected monitoring workflow, and `evidence-client/docs/operations.md`. Implement idempotent inspect/apply commands for the private Standard bucket, narrowly scoped grace lifecycle, separately revocable host tokens, protected writer/read-only secrets, and metrics credentials. Capture resource IDs and redacted results in a durable operational journal.
  - Run retention/capacity inventory over staged data, counting release pins, retained conflicts, revision/grace overhead, sweep pages, and report/proof GETs. Read account-wide usage; test 70% alerts and unavailable monitoring. No plan upgrade or automatic retention eviction is allowed.
- [ ] **Package client assets**
  - Own `docs/deployment.yaml`, evidence-client-specific distribution capability/Windows support in `scripts/ci/distribution.py`, `scripts/distribution/`, `.github/workflows/distribute-binaries.yml`, and build-image configuration, plus `.github/actions/setup-evidence-client/`, installers, and the pin generator. Build the five assets under rules 22 and 26, with exact version/source/schema compatibility and immutable archive/checksum/provenance. Keep every package-manager channel disabled. Extend selected-target validators and archive metadata for Windows without widening the default Unix target roster or another package's rollout permissions.
  - Test archive member allowlists/traversal, wrong target/hash/version, unavailable assets, quoted paths, partial installation recovery, and toolchain-free WSL2 execution through local asset-server fixtures. A missing asset is a visible setup failure, never permission to skip verification.

### Wave 11 — Portability and bootstrap

- [ ] **Prove native behavior**
  - Run focused library/CLI L1 suites on macOS, Linux, native Windows, and WSL2 through canonical Just/nextest and the `os` skill's declared `BUILD_*` hosts/archive path. Use `BatchMode=yes`; do not install host packages, override Windows target storage, or create another source worktree. Reuse qualifying passing evidence per environment.
  - Verify canonical identities, conditional wire behavior, pending file locks/atomic replacement, credential ACLs/modes, Unicode output, and committed-object reads. Label runtime evidence separately from cross-compilation. No real terminal/browser test is required; nothing gains focus.
- [ ] **Publish bootstrap pin**
  - Run the dedicated protected client-only bootstrap with old evidence active; publish `evidence-client-cli-v0.1.0` and all five versioned assets. Verify actual downloaded digests/provenance and `--version`/`compatibility` on all four execution environments before generating the exact pin and installing staged workflows.
  - Run one `real_` test via the area's `just test-real` against `rb/acceptance/<run-id>/` in the production bucket. Prove create-only rejection, exact quoted ETag replacement, and stale-ETag rejection using the actual client; remove only that run's disposable keys. API semantic mismatch fails the checkpoint and is fixed before cutover; it does not trigger an alternate unsafe write mode or a performance study.

Checkpoint: production bucket/lifecycle/credentials exist; retention/capacity is certified; all assets have real immutable hashes and runtime proof, including WSL2 without Cargo; the focused live conditional-write check passes. Automatic producers still use notes.

## Phase 7 — Reconcile and switch authority

### Wave 12 — Migration and decision comparison

- [x] **Implement resumable migration**
  - Own `migration`, `import-notes`, `export-notes`, the migration journal, and pre-cutover inventory. Enumerate old environment refs while preserving originals; import each cell's latest qualifying pass and unresolved failures/conflicts with retry dependencies. Adapt v2 once; preserve v3 IDs/bytes/context; import v1 exact-tree envelopes. Do not import open-PR prefixes.
  - Retrieve available original local/artifact report and proof bytes through their validated paths. Journal missing bytes as unavailable, never invent a usable pass. Reconcile every source record as imported/duplicate/rejected/unavailable/superseded-not-imported with IDs, context, and justification; reconcile local pending bundles separately. The journal records final refs and acknowledgement/revision IDs and resumes without duplicate effects.
- [x] **Compare verifier decisions**
  - Own differential reports. Run Python and Rust on identical pinned plans, Git objects, and original report availability. Compare accepted cells, selected IDs, rejection codes, conflicts, blockers, scope behavior, whole-run reuse, and anchor certification.
  - Keep intended durable-blob availability and verified squash/rebase promotion in separate expected-change fixtures. Do not excuse an unexplained qualification mismatch as transport improvement. Repair every unexplained mismatch and retain a machine-readable zero-mismatch report.

### Wave 13 — Coordinated activation

- [ ] **Switch all publishers**
  - Use the cutover state/journal to verify every host/rig/CI entry point is staged at the known pin or fresh library build, pause note publication, drain the exact publisher/run inventory, and capture final note refs. Rerun the final incremental import against those fixed tips and reconcile IDs/counts/pending bundles.
  - Automatically require the pin/portability report, zero-mismatch parity, completed import reconciliation, deployed retention certificate, and capacity inventory before CAS to `r2`. Partial imports remain non-authoritative. Activation is one transition for every environment, not progressive OS switching.
  - Replay retained bundles, certify anchors only from validated certification documents/evidence, and evaluate a pinned plan through R2. Prove that an R2-only failure remains visible and a failed upload is pending rather than reusable. Leave every historical note ref, including scope, intact; retire the one-time bootstrap publisher.
- [ ] **Exercise recovery paths**
  - Inject failures before/after the activation CAS and verify restart from the durable journal, without automatic notes fallback. Exercise export with an isolated Git fixture containing post-cutover failures; restoration is not performed against production.
  - Verify protected ingestion recovery after a missed `workflow_run`, failed promotion replay, independently missing anchors, PR-close compaction after promotion, and dispatch discovering rig evidence that arrived late. Publication readiness summaries are produced even when release is blocked by current gaps.

Checkpoint: R2 is the sole environment-evidence authority on every host/workflow; pending work is accounted for; no Git-note fallback can hide a new failure; scope-note and canonical planner functionality still work.

## Phase 8 — Consolidate callers and current documentation

### Wave 14 — Disjoint consolidation

- [ ] **Remove replaced Python**
  - Own deletion of `local_evidence.py`, `observation_notes.py`, `hosted_observations.py`, `reuse_validation.py`, and `evidence_index.py` after their responsibilities/tests have moved. Keep only planner/schema/projection code still needed and the thin launcher. Frozen reference outputs remain data, not an executable alternate production verifier.
  - Update `scripts/Cargo.toml` companion ownership, `affected_scope.py::SUITE_REGISTRY`, `just/ci-local.just` self-test lists, hook stand-ins/integration fixtures, schema mirrors, and `scripts/ci/test_evidence_index.py` to exercise Rust inspection wiring. Migrate tests before deleting their imports. Search hidden/ordinary production files for all retired modules and per-environment note refs; only explicit migration/export code and frozen historical fixtures may retain those paths.
- [ ] **Update current records**
  - Own `docs/cicd/{evidence,evidence-store,schema-versions}.md`, CI/pre-push/release/distribution topic pages, `.github/ci/README.md`, schema README, `docs/dependencies.md`, `AGENTS.md`/`CLAUDE.md` CI statements, and the `rust-devops`, `os`, and `biscuit-hash` skills affected by the change. Replace the evidence-store page's contents with R2 operations and update its inbound labels; preserve its existing URL.
  - Document concrete commands/examples, field and error contracts, key encoding, trust/credentials, bounded point reads, freshness boundary, pending replay, retained failures, migration/rollback, safe maintenance, direct publication/recovery, metric alerts, and the scope-note exception. Include Mermaid diagrams for write/CAS recovery, promotion versus anchors, and pin/authorize/publish. Keep READMEs as overviews and docs independent of dated spec references.
  - Leave historical specs as snapshots. Record how this implementation satisfies or supersedes their Worker/feed/nightly/proposal integration assumptions in the implementation log; do not maintain their old bodies as current documentation.

### Wave 15 — Integrated validation

- [ ] **Verify changed scope**
  - Run `just test evidence-client evidence-client-cli biscuit-hash repo-deps test-toolkit` for affected Rust packages, `just test-githooks`, and relevant planner/workflow/release/distribution companion recipes through their owning package. Run focused clippy with required features and `--all-targets -- -D warnings`, plus the lightweight repo-deps no-feature/build-tools compile checks. Do not invoke `cargo fmt` or workspace-wide test commands.
  - Reuse qualifying four-environment evidence and rerun only changed/unproved tests. Validate workflow structure and permission-scope policy read-only; do not trigger a speculative full CI grid. Complete the input matrix/code-smell audit below and test-input ownership audit using repository-literal fixture reads recognized by CI.
  - Reconcile the actual production state, known pin, migration/retention/capacity reports, current readiness summary, and old-resource reference inventory. Existing product capability gaps may block real releases; tests must show that block truthfully rather than provision unrelated capabilities or mark gaps as passes.

Checkpoint: replacement code, workflows, docs, and schemas pass their focused checks. Live callers no longer depend on the Worker or old Python; the remaining old service is unused and its exact owned resources are enumerated for the final phase.

## Phase 9 — Retire the old service

### Wave 16 — Resource retirement

- [ ] **Retire Cloudflare service**
  - Use `operator retire-worker-store` with the exact resource inventory recorded before code deletion. Assert `r2` cutover, reconciled migration/pending state, current retained evidence/pins, passing protected ingestion/recovery, and zero live references. Preserve production `rusty-biscuit-evidence` and historical note refs.
  - Delete `evidence-store-development` and `evidence-store-restore-test` Workers, their exact owned D1 databases, rate-limit bindings/resources, old R2 buckets, and service-exclusive credentials. Resource-not-found is an idempotent completed result; ownership mismatch or API failure is a visible nonzero failure with the journal retained. Never match by a loose prefix or revoke shared Cloudflare/operator credentials.
  - Verify account resources afterward and record redacted deletion confirmations, remaining production bucket, lifecycle policy, and Free-plan status. No account upgrade or unrelated resource deletion occurs.

### Wave 17 — Repository retirement and closure

- [ ] **Delete Worker package**
  - Remove `tools/evidence-store/`, `evidence-store-demo.yml`, the root forwarding recipe/bootstrap comment, its pnpm workspace/importer/now-unused lock entries, and `.gitattributes`' hosted-cell fixture rule. Frozen validation/canonical/proof/adapter fixtures already live in the client and retain their byte attributes there.
  - Regenerate the pnpm lock through non-interactive pnpm tooling, without hand-converting formats or disturbing unrelated workspace packages. Keep Rust operator retirement/recovery tools usable after the TypeScript package is gone.
  - Rerun the affected owner tests/reference audit after deletion, including inspection wiring, schema/canonical fixtures, workflow contracts, and pnpm frozen-lockfile validation. Remove obsolete Worker-only dependencies from dependency docs.
- [ ] **Close implementation log**
  - Record task completion, exact commands/results, runtime versus compile evidence per OS, pin hashes and release/assets, zero-mismatch parity, intended behavior additions, migration counts, retention/sweep proof, capacity/account usage, operational deletion results, and final readiness state. List technical departures and produced diagrams/docs for final review, with no intermediate approval gate.
  - Report “implementation complete, ready for review” only after all applicable checkpoints pass. Report missing operational authorization/credentials or failed infrastructure as incomplete acceptance with a nonzero result and resumable journal; never claim successful retirement from code deletion alone. Leave this feature in its active directory.

### Input Robustness Matrix

Default outcome: an invalid document/field shape produces a located public error containing its source object/file and JSON pointer or line/column; it launches no tests, applies no reusable cells, and performs no publication. Validate each submitted bundle and all its referenced local members before the first storage mutation. An invalid remote candidate produces an explicit invalid/unavailable cell result; it never becomes a successful empty collection. Inspection may display malformed local history as a diagnostic but cannot certify it. New documents reject unknown load-bearing fields and unsupported versions.

**Document loaders.** One strict lossless JSON loader serves collections/receipts, wrappers/indexes/pointers, request/decision documents, canonical plans, proofs, GitHub response/event payloads, pins, shared input policy, configuration, pending state, and migration/retention/release documents. Exercise that loader once through public `evaluate`, import, and recording results for duplicate keys at root/nested depth, trailing/concatenated documents, malformed UTF-8, BOM, raw control characters, bad escapes, nonfinite/overflow numbers, integer/float distinctions, Unicode/surrogate escapes, and depth/byte limits. Preserve the frozen collection canonical behavior for allowed surrogate escapes. JSON comments/trailing commas are rejected. HTTP status/content-type/version errors are distinct from absent objects.

Producer JSONL has a separate public recording loader: each nonblank line uses strict JSON and errors include its line; blank lines are ignored. A later malformed line invalidates the whole recording bundle. Inspection's diagnostic JSONL loader retains valid lines and reports invalid/torn lines explicitly; it never supplies execution proof. JUnit XML is a distinct recording loader: valid tool-produced XML, malformed/trailing XML, duplicate attributes, forbidden DTD/external entities, and counts/failure extraction are tested once. The S3 SDK owns XML response decoding; transport tests cover malformed XML/list pages and incomplete pagination as unavailable, never complete empty listings. Cargo/TOML and deployment YAML remain owned by the existing planner/release/distribution loaders; extend their existing public-result tests only for the new wiring, not a new client parser.

**Shared field validators.** For each validator, walk absent, explicit null, wrong whole type, and valid/invalid empty values once. Collection validators also walk a mixed-invalid element and all-invalid elements; never filter bad members away. Every field wired to that validator gets its load-bearing positive control and one invalid shape. The field-to-validator map in `evidence-client/docs/input-validation.md` must enumerate:

- Original evidence: schema/environment/head/tree; observation ID/base/scope identity; retry links; producer kind/host/workflow/run/attempt; cell package/gate/outcome/exit/completion/counts/duration/backends/filter/build/features/failure detail; report/proof references, bytes/digests and completion/expected-test bindings.
- Plans and requests: repository identity/base/head/tree, packages/input paths/cells/builds, gate/environment/filter/features/backends/companions, accepted gaps/constraints, dependent checks, coverage anchors/contracts, and release package selection.
- Storage and maintenance: scope/cell/input key, original groups/context/identities, command-observation version/ID/invocation/result/targets/dependents/companions/status/completion references/retry, attachments/reference kind/blob key/digest/length/availability, revision key/hash/length, ETags, certification head, previous promotion boundary/merged PR identities/source versions, sweep completion/time/page references/preservation sets, and release pins.
- Operational state: endpoint/bucket/repository mapping/credential-file reference, asset target/version/source/hash/schema capabilities, bundle members/context/acknowledgments, cutover state/ref tips/journal digests, certification outcomes/plans, and release authorization/tag/head/prior tag/results/inventory.

**Exceptions to the default.** Absence of optional original `retry_of`, features, build, proof, or test filter is accepted exactly where the frozen validator permits it; present null remains distinct and follows that validator's frozen outcome. Absent `failed_tests` means `[]`, as explicitly defined in `receiptCellProblems`; present null is rejected. Preserve any historical digest-field string coercion accepted by the frozen contract, but validate new wrapper digests as strict SHA-256 strings and require original byte verification before reuse. Empty feature strings, backends, and failed-test lists retain their documented valid meanings; complete failures still require actionable detail/truncation. Empty v3 observations and compacted record groups are a valid no-proof result; empty v2 cells are invalid. Empty requested cells or release scope is a successful no-op. Missing/empty package closure means exact-tree only; null/wrong-type closure is an invalid plan. Explicit unavailable attachments preserve audit history but prove no pass. Missing local inspection root is empty inspection; missing bucket object is a reuse miss; auth/transport/invalid JSON is unavailable/error. Absent continuation means complete only when the protocol says the listing is complete; null/malformed continuation on a truncated listing invalidates the sweep. Unknown optional fields in original generations follow the frozen contract; new envelopes do not inherit permissive defaults accidentally.

**Observable tests and audit.** Start each family from a frozen real-tool fixture whose unedited public result proves reuse/recording/promotion/release readiness, then edit one field per case. Assert the positive control, located rejection, no launched tests, no applied reuse, and zero publish calls. CLI spawning proves wiring only: one control plus one or two invalid cases per distinct loader. Before declaring completion, search changed code for `#[serde(default)]`, null-conflating `Option<T>`, `filter_map` over `as_str`, `unwrap_or_default()`, and `.ok()` on load-bearing parses; use explicit presence tracking and document every legitimate default. A review finding in one cell must report the tested state of all other shapes for that validator and loader, then close the whole row/column in the same repair.