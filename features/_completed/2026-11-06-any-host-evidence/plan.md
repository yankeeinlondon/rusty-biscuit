---
total_phases: 6
created: 2026-11-26
status: planned
phase: 7
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
- .github/ci/schemas/contract.json
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/cli/tests/l1/migration.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/cli/tests/l1/release.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/attachment.rs
- evidence-client/lib/src/contracts/attempt_proof.rs
- evidence-client/lib/src/contracts/cell_record.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/src/qualification/plan/reporting.rs
- evidence-client/lib/src/release/readiness.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/src/storage/append.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/append.rs
- evidence-client/lib/tests/l1/attempt_proofs.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/evaluate.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/plan_generations.rs
- evidence-client/lib/tests/l1/promotion.rs
- evidence-client/lib/tests/l1/qualification.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/lib/tests/l1/recording.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/transport.rs
- schemas/ci-evidence.yaml
- scripts/ci-plan-tests.rs
- scripts/ci-push/documents.rs
- scripts/ci-push/json.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/tests/documents.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/completion.py
- scripts/ci/fixtures/resolved-plan/plan-v9-reporting.json
- scripts/ci/publish_gaps.py
- scripts/ci/schema.py
- scripts/ci/test_completion.py
- scripts/ci/test_publish_gaps.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_schema.py
- tools/test-toolkit/src/archive_guard.rs
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_1:
- .github/ci/schemas/README.md
- docs/cicd/schema-versions.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/promotion.md
- evidence-client/docs/retention.md
- evidence-client/docs/scope.md
- evidence-client/docs/storage.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
source_files_during_phase_2:
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/src/qualification/advisory.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/lib/src/qualification/execution.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/src/qualification/plan/environment.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/release/readiness.rs
- evidence-client/lib/tests/l1/advisory.rs
- evidence-client/lib/tests/l1/execution.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/input_identity.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/qualification.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/lib/tests/l1/release.rs
- scripts/ci-push/host.rs
- scripts/ci/affected_scope.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_resolved_plan.py
docs_updated_during_phase_2:
- .github/ci/schemas/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/qualification.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2: []
source_files_during_phase_3:
- .github/workflows/_package-ci.yml
- .github/workflows/_wsl-ci.yml
- Cargo.lock
- evidence-client/cli/Cargo.toml
- evidence-client/cli/src/capture.rs
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/inbox.rs
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/producers.rs
- evidence-client/cli/tests/l1/capture.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/cli/tests/l1/hosted.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/producers.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/cell_record.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/inbox_transport.rs
- evidence-client/lib/src/inbox.rs
- evidence-client/lib/src/inbox/manifest.rs
- evidence-client/lib/src/inbox/payload.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/recording.rs
- evidence-client/lib/src/recording/capture.rs
- evidence-client/lib/src/recording/capture/checkout.rs
- evidence-client/lib/src/recording/capture/session.rs
- evidence-client/lib/src/recording/staged.rs
- evidence-client/lib/tests/l1/attempt_proofs.rs
- evidence-client/lib/tests/l1/capture.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/producers.rs
- just/ci-local.just
- justfile
- scripts/ci-push.rs
- scripts/ci-push/bucket.rs
- scripts/ci-push/capture.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/host.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/integration/parity.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/tests/bucket.rs
- scripts/ci-push/tests/capture.rs
- scripts/ci-push/tests/mod.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-push/tests/parity.rs
- scripts/ci-push/tests/run.rs
- scripts/ci/seed.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_seed.py
- scripts/cross-check.sh
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_3:
- docs/cicd/schema-versions.md
- docs/topics/ci-cd.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/dependencies.md
- evidence-client/docs/hosted.md
- evidence-client/docs/inbox.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/recording.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
- .claude/skills/os/build-hosts.md
- .claude/skills/rust-devops/ci-cd.md
packages:
- evidence-client
- evidence-client-cli
- repo-deps
- test-toolkit
source_files_during_phase_4:
- .github/workflows/_area-ci.yml
- .github/workflows/ci.yml
- evidence-client/cli/src/activation.rs
- evidence-client/cli/src/main.rs
- evidence-client/cli/tests/l1/activation.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/lib/src/activation.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/migration/authority.rs
- evidence-client/lib/src/migration/authority/github.rs
- evidence-client/lib/tests/l1/activation.rs
- evidence-client/lib/tests/l1/advisory.rs
- evidence-client/lib/tests/l1/main.rs
- scripts/Cargo.toml
- scripts/ci-push.rs
- scripts/ci-push/bucket.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/host.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/review.rs
- scripts/ci-push/tests/activation.rs
- scripts/ci-push/tests/bucket.rs
- scripts/ci-push/tests/capture.rs
- scripts/ci-push/tests/mod.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-push/tests/run.rs
- scripts/ci-rollup-advisory-tests.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/artifacts/produce.cjs
- scripts/ci/artifacts/produce.test.cjs
- scripts/ci/evidence_client.py
- scripts/ci/fixtures/ci-evidence-advisory/advisory-v9-reporting.json
- scripts/ci/local_evidence.py
- scripts/ci/release_path.py
- scripts/ci/seed.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_local_evidence.py
- scripts/ci/test_release_path.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_seed.py
- scripts/ci/workflow_reading.py
- scripts/cross-check.sh
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_4:
- .github/ci/README.md
- .github/ci/schemas/README.md
- docs/cicd/evidence.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/cutover.md
- evidence-client/docs/overview.md
- evidence-client/docs/recording.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_5:
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/lifecycle.rs
- evidence-client/lib/tests/l1/main.rs
docs_updated_during_phase_5: []
docs_created_during_phase_5: []
skills_files_updated_during_phase_5: []
source_files_during_phase_6:
- evidence-client/cli/src/activation.rs
- evidence-client/lib/src/activation.rs
- evidence-client/lib/src/qualification/lookup.rs
docs_updated_during_phase_6:
- CLAUDE.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/evidence.md
- docs/cicd/schema-versions.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/hosted.md
- evidence-client/docs/inbox.md
- evidence-client/docs/overview.md
- evidence-client/docs/qualification.md
- evidence-client/docs/recording.md
docs_created_during_phase_6: []
skills_files_updated_during_phase_6:
- .claude/skills/os/SKILL.md
- .claude/skills/os/build-hosts.md
- .claude/skills/os/ci-evidence.md
- .claude/skills/os/windows.md
- .claude/skills/os/wsl.md
- .claude/skills/rust-devops/ci-cd.md
source_code:
- .github/ci/schemas/contract.json
- .github/workflows/_area-ci.yml
- .github/workflows/_package-ci.yml
- .github/workflows/_wsl-ci.yml
- .github/workflows/ci.yml
- Cargo.lock
- evidence-client/cli/Cargo.toml
- evidence-client/cli/src/activation.rs
- evidence-client/cli/src/capture.rs
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/inbox.rs
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/producers.rs
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/activation.rs
- evidence-client/cli/tests/l1/capture.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/cli/tests/l1/hosted.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/cli/tests/l1/migration.rs
- evidence-client/cli/tests/l1/producers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/cli/tests/l1/release.rs
- evidence-client/lib/src/activation.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/attachment.rs
- evidence-client/lib/src/contracts/attempt_proof.rs
- evidence-client/lib/src/contracts/cell_record.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/inbox.rs
- evidence-client/lib/src/inbox/manifest.rs
- evidence-client/lib/src/inbox/payload.rs
- evidence-client/lib/src/inbox_transport.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/migration/authority.rs
- evidence-client/lib/src/migration/authority/github.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/qualification/advisory.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/lib/src/qualification/execution.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/src/qualification/plan/environment.rs
- evidence-client/lib/src/qualification/plan/reporting.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/recording.rs
- evidence-client/lib/src/recording/capture.rs
- evidence-client/lib/src/recording/capture/checkout.rs
- evidence-client/lib/src/recording/capture/session.rs
- evidence-client/lib/src/recording/staged.rs
- evidence-client/lib/src/release/readiness.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/src/storage/append.rs
- evidence-client/lib/tests/l1/activation.rs
- evidence-client/lib/tests/l1/advisory.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/append.rs
- evidence-client/lib/tests/l1/attempt_proofs.rs
- evidence-client/lib/tests/l1/capture.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/evaluate.rs
- evidence-client/lib/tests/l1/execution.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/input_identity.rs
- evidence-client/lib/tests/l1/lifecycle.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/plan_generations.rs
- evidence-client/lib/tests/l1/producers.rs
- evidence-client/lib/tests/l1/promotion.rs
- evidence-client/lib/tests/l1/qualification.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/lib/tests/l1/recording.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/transport.rs
- just/ci-local.just
- justfile
- schemas/ci-evidence.yaml
- scripts/Cargo.toml
- scripts/ci-plan-tests.rs
- scripts/ci-push.rs
- scripts/ci-push/bucket.rs
- scripts/ci-push/capture.rs
- scripts/ci-push/documents.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/host.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/integration/parity.rs
- scripts/ci-push/json.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/review.rs
- scripts/ci-push/tests/activation.rs
- scripts/ci-push/tests/bucket.rs
- scripts/ci-push/tests/capture.rs
- scripts/ci-push/tests/documents.rs
- scripts/ci-push/tests/mod.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-push/tests/parity.rs
- scripts/ci-push/tests/run.rs
- scripts/ci-rollup-advisory-tests.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/artifacts/produce.cjs
- scripts/ci/artifacts/produce.test.cjs
- scripts/ci/completion.py
- scripts/ci/evidence_client.py
- scripts/ci/fixtures/ci-evidence-advisory/advisory-v9-reporting.json
- scripts/ci/fixtures/resolved-plan/plan-v9-reporting.json
- scripts/ci/local_evidence.py
- scripts/ci/publish_gaps.py
- scripts/ci/release_path.py
- scripts/ci/schema.py
- scripts/ci/seed.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_completion.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_local_evidence.py
- scripts/ci/test_publish_gaps.py
- scripts/ci/test_release_path.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_schema.py
- scripts/ci/test_seed.py
- scripts/ci/workflow_reading.py
- scripts/cross-check.sh
- tools/test-toolkit/src/archive_guard.rs
- tools/test-toolkit/tests/ci_workflow_contracts.rs
documentation:
- .claude/skills/os/SKILL.md
- .claude/skills/os/build-hosts.md
- .claude/skills/os/ci-evidence.md
- .claude/skills/os/windows.md
- .claude/skills/os/wsl.md
- .claude/skills/rust-devops/ci-cd.md
- .github/ci/README.md
- .github/ci/schemas/README.md
- CLAUDE.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/evidence.md
- docs/cicd/schema-versions.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/cutover.md
- evidence-client/docs/dependencies.md
- evidence-client/docs/hosted.md
- evidence-client/docs/inbox.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/overview.md
- evidence-client/docs/promotion.md
- evidence-client/docs/qualification.md
- evidence-client/docs/recording.md
- evidence-client/docs/retention.md
- evidence-client/docs/scope.md
- evidence-client/docs/storage.md
implemented: true
completed_phase: 6
---

# Implement any-host evidence

## Summary and Definition of Done

A complete run can satisfy a matching CI cell from a developer machine, remote runner, or hosted job. The Rust
evidence client qualifies the inputs, actual environment, execution mode, and required coverage. Git and R2
candidates are resolved together, including failures. The canonical plan preserves required guard work and
gives ordinary pull requests an advisory view of deferred Windows and WSL2 cells.

- Version-3 observations and their identities survive byte for byte. New proof follows the original attempt
  from staging through inbox or hosted ingestion, storage, promotion, compaction, and release pinning.
  Equivalent inputs can earn reuse across commits. Stale, incomplete, incompatible, or conflicting proof
  cannot earn a pass. Relevant failures survive unavailable proof.
- Native Windows test execution can qualify. WSL2 still requires verified execution of a relocated archive.
  Lint, direct checks, and companion suites qualify only with evidence of the activities the plan requires.
  Dependent compilation and archive-path scans continue to execute. Each originally selected Schematic archive
  producer runs its fresh-output guard once.
- The report names its evaluated head, scope, evidence versions, and availability. It distinguishes passes,
  failures, conflicts, unproved cells, unavailable cells, and accepted gaps. Ordinary PRs retain the
  Linux/macOS merge gate. The existing `ci:all-os` override continues to make all four environments blocking.
- Hermetic tests cover the complete lifecycle, including mixed generations and source changes during
  evaluation. Portability verification exercises the shared recorder and verifier on all four environments
  using qualifying results where available. The final implementation log records the validation results and
  the exact production rollout state.

## Phase 1 — Establish compatible contracts

### Necessary Rules

1. **Use the November 19 rulings.** The spec frontmatter's `new-proof-format-home`, `resolved-plan-version`,
   `merge-evidence-policy-release-pr`, and `ci-all-os-blocking` supersede its earlier open-question wording.
   Release acceptance and live cutover belong to the R2 prerequisite. No change here adds a release approval,
   alters event cadence, or changes `ci-gate`'s dependencies or fold.
2. **Build on the prerequisite interfaces and rehearse deployment offline.** The planning checkout returns
   `notes` from `python3 scripts/ci/evidence_client.py authority` and contains neither a pin nor the Git inbox
   module. The R2 prerequisite plan owns the current-main authority signal, `inbox submit/inspect/ingest`,
   live actor authorization, fork exclusion, acknowledgment leases, public-payload projection, trusted
   artifact ingestion, verified scope and merged-PR promotion, and the initial release/pin. Integrate at those
   interfaces using their test seams and frozen protocol examples. Source-level compatibility and local
   validation proceed through all phases. Operating the already-authorized production release and activation
   is a post-review deployment sequence, detailed in Phase 6. No host credential or approval is required to
   complete the implementation phases.
3. **Version the wrapper and keep identity.** Add required `attempt_proofs` to `cell_record` v2. Its keys are
   original lowercase SHA-256 test or command observation IDs. Each value is an `attempt_proof` v1 with
   required `binding`, `checkout`, `execution`, and `coverage` objects. The binding carries original context
   (original collection ID for tests, original run context for commands), cell coordinates, head, and tree.
   Container scope is absent from the binding so verified promotion can move proof without rewriting it.
   Existing attachment descriptors bind bytes; supplemental bytes use that attachment machinery or the
   corresponding verified inbox/hosted members with their digest and size. Test collections,
   `command_observation` v1, pointers and indexes keep their existing formats.
   `contracts/cell_record.rs::Document` has a closed field set, so a version bump is necessary. v1 records
   have no supplemental proof. An empty v2 map and an omitted map entry represent attempts with no
   supplemental proof, including failures and imported originals. Equal same-ID proof deduplicates, unequal
   same-ID proof is an integrity failure. `CellRecord::{merge,retain,proof_blobs}`, `storage/append.rs`,
   `promotion.rs`, `retention/classify.rs` and release snapshot/pin readers preserve the highest generation,
   referenced blobs and retry dependencies. Keep the 256 KiB record limit and existing conditional-write
   behavior on overflow. A v1-only writer refuses v2, including after a lost CAS, and cannot replace it.
4. **Keep one canonical planner.** In `scripts/ci/affected_scope.py::calculate_scope`, select the logical
   requirements and then project execution. Reuse the same per-group selection, companion and test-input
   helpers for scheduled and deferred cells. On PRs project pre-reuse requirements across all four
   environments for the same admitted comparison, including explicit zero requirements. On other events
   project the event's required scope, preserving inherited and reopened membership and release selection.
   `cells`, `environments`, builds, rows, gaps published as checks, and preflight remain the event's dispatch
   view. Add required, sorted v8 arrays `reporting_environments` (environment table v3 entries),
   `reporting_requirements` (full normalized pre-overlay cell rows with coverage requirements) and
   `fresh_output_guards` (one `{producer, native}` row per selected archive owner for `schematic-gen`, with
   sorted native prerequisites). Carry reporting-only package metadata needed for input closure in the
   canonical plan's package records without adding their gates or areas to dispatch. Consumers read this data
   and never rerun selection. Carry normalized requirements for profile, features, filter, backends,
   companions, tool policy, invocation, mode and build contract independently of build IDs and execution-only
   fields. Coverage contracts retain semantic inputs after pruning. `apply_accepted_cells` projects only
   verified scheduled keys and prunes builds/rows without changing those arrays. Today the planner attaches
   execution details only to executing cells and derives archive builds at the end; the new boundary keeps
   qualification data available after reuse.
5. **Support both plan generations explicitly.** Advance Python `schema.py::RESOLVED_PLAN_SCHEMA_VERSION`,
   Rust `qualification/plan.rs::Plan`, `scope.rs`, `scripts/ci-rollup.rs`,
   `tools/test-toolkit/src/archive_guard.rs`, and the consumers `scripts/ci-plan.rs`,
   `scripts/ci-push/documents.rs`, `completion.py`, `publish_gaps.py`, and workflow projections together.
   Update schema field tables, regenerate `.github/ci/schemas/contract.json` with `python3
   scripts/ci/schema.py`, add v8 fixtures and retain historical v7 bytes. v7 has unknown reporting and
   fresh-output selections. A current execution path getting a v7 scope receipt treats it as a scope-schema
   miss and resolves a fresh canonical plan from the admitted inputs. Historical or staged v7 readers keep the
   legacy archive-guard scope and the old Schematic producer predicate on the original execution plan. When a
   current dispatch must honor a v7 plan without an unpruned selection, conservatively select the Schematic
   guard once on each archive producer applicable to its scheduled build environments. Keep versionless
   pared-down qualification samples confined to fixture builders and tag them with their historical generation
   before calling the production reader. No v7 lookup can prune guard demand or fabricate a “No cells
   required” report. An explicit empty v8 guard list schedules nothing. Unknown generations and invalid v8
   fail safe. The schema log documents exact-tree scope misses and the strict readers that need the
   coordinated transition.
6. **Derive mode and compatibility from the plan.** Use `environments.json` v3's `archive_only`, `native_key`,
   build host/target/profile/flags/config/linker, nextest policy and runtime rows. Native-capable test cells
   admit compatible native execution or verified archive execution where the named producer/consumer contract
   permits it. Archive-only test cells require a verified archive and a relocated workspace. Command gates and
   L1 substitution require native compilation on the planned environment. Match actual OS, WSL2 status, CPU
   architecture, target triple, profile, features and effective build settings. Use the Rust toolchain
   resolved from the committed pin, exact configured tool versions, existing version selectors for unpinned
   tools, and the required backend/browser family actually exercised. A selector such as `nextest: latest`
   requires a recorded valid resolved version satisfying the existing archive compatibility contract, with no
   network lookup for the newest version. Browser proof uses the repository's headless browser recipe and its
   detected browser runtime. Use Sniff for host facts and the existing `ci-build` archive
   manifest/verification from `scripts/ci-build-archive.rs` for producer and consumer compatibility. Native
   WSL2, cross-compilation alone, and an incompatible architecture cannot prove a test cell. No schema bump
   for the environment table.
7. **Capture execution at the runner.** Put the shared Rust capture/validation model under
   `evidence-client/lib/src/recording/`, with paired `evidence-client capture begin` and `capture finish` CLI
   entry points for shell and hosted runners and the same library entry points for the hook. A capture binds
   the plan/head, an immutable selection and any explicit retry predecessors before launch. Each finish
   records pre/post checkout results, actual commands/tools/settings, archive verdict where applicable, member
   digests and per-activity outcomes. Stage before invoking Git submission. Start standalone reusable runs in
   a private detached checkout of the selected commit and use the existing disposable hook, rig, and hosted
   checkouts where isolated; a clean user checkout still goes through a private snapshot. Keep source, target,
   staging, generated files and artifact downloads separated. Run the Rust capture entry point on native hosts
   and through the prerequisite’s verified Linux client binary on the WSL2 guest without installing Cargo.
   Check Git HEAD/tree, index and tracked files plus untracked and ignored paths before and after running.
   Reject contamination in the snapshot, including undeclared generated or ignored inputs. Keep expected
   generated output in declared dedicated output paths or outside source, never in a broad ignore exemption. A
   shared checkout or path escaping the snapshot cannot be treated as isolation just because the two status
   checks agree. Run dirty, unsupported, manually filtered, or isolation-unavailable invocations as smoke with
   a reason and retain diagnostics. Plain `just test` recipes keep their behavior. The hook's `PushServices`
   already materializes an outgoing revision when required, but `ci-push/mod.rs::run_gates` can use the clean
   developer checkout; that path must use the same isolation rule under the new protocol.
8. **Treat provenance as metadata.** Keep existing cross-check defaults, including Windows and WSL2 archive
   mode. Add `--mode native|archive` to `scripts/cross-check.sh`, parsed before forwarded nextest arguments
   and applied to every selected leg. An explicit archive mode is supported wherever the existing archive leg
   is supported. Native mode runs the repository's native nextest recipe on the selected host, including
   Windows, and remains smoke on WSL2. Reject unknown mode names and a mode unsupported by the selected
   transport before launching any leg. Without an explicit mode, preserve the existing build-flag fallback to
   native smoke. Explicit archive plus a Cargo feature override exits with a usage error before launch.
   Explicit native with feature overrides executes as smoke unless they are the exact plan-selected feature
   arguments. Keep package/OS/forwarded-argument behavior, SSH `BatchMode=yes`, locks, cancellation and
   per-leg retention. Replace producer-based eligibility in
   `evidence-client/cli/src/producers.rs::{rig,stage_rig}` and the shell recorder with captured facts. An
   exact planner-narrowed filter can prove only its exact tree/filter across all four environments, regardless
   of original producer. Every other filtered attempt is smoke. The spec's narrowed exception relaxes
   environment equality only after verifying the producing mode and environment under its own contract; it
   never credits a full tier.
9. **Use typed command decisions.** Extend `qualification/commands.rs::resolve_command_proofs` with an
   explicit scheduling versus release policy, sharing command artifact validation and integrating its
   pass/fail candidates before the common lineage resolution. Scheduling matches original/requested input
   identities, including exact-tree fallback, and requires captured invocation, tool/build contract, targets,
   companion activity and complete status. Release retains exact-head command semantics and its exact
   dependent list. In `qualification::{lookup,resolve,mod}` and
   `affected_scope.py::{cell_evidence,check_evidence}`, accept direct lint/check results from the verifier;
   credit L1 only from a passing per-cell full-tier own-environment native build where the existing check
   policy permits substitution. A surviving direct check failure or conflict blocks substitution. Move the v8
   substitution decision entirely to Rust; keep the old notes projection for v7. Do not emit synthetic test
   counts for commands. Preserve execution for any check with dependents and any lint cell carrying
   `archive-path-guard`, including `companions_only` cells. Ordinary companions may qualify after
   `companion_suites.py` proves every planned activity. Available legacy fields and original attachments can
   establish coverage solely when they establish the same contract without inference from producer name.
   Relevant legacy failure metadata still participates with missing reports or no new proof. These rules
   follow the existing split between `qualification/mod.rs::decision`, the release command resolver, and
   `affected_scope.py::package_cells`.
10. **Use one ordered freshness transaction.** In `qualification/lookup.rs::evaluate`, read the complete
    eligible inbox ref/commit snapshot before indexes, combine verified candidates with stored candidates and
    establish original context before deduplication; recheck the whole inbox snapshot before the last
    index/version/absence check. Run at most `FRESHNESS_ROUNDS` (three). Reuse and reporting consume that same
    checked outcome; no source-specific resolver can grant a pass independently. Preserve DAG and explicit
    retry linkage in `qualification/{resolve,lineage}.rs`, including the existing test retry validation within
    the original collection context and predecessors chosen before execution. Only attempts that independently
    qualify for their claimed effect can supersede. Preserve verified failures through missing supplemental
    proof and through partial source outages. On a configured source outage, affected cells cannot reuse;
    independently stable findings remain advisory and availability is reported separately. Exhausted churn
    marks affected findings unavailable. Deliberate no-bucket readers have inbox-only coverage and can reuse
    verified inbox proof under the prerequisite's limited-read policy. Anchors and releases still require
    durable evidence. `VerificationResult` already carries consulted R2 versions; add consulted inbox
    ref/commit pairs, head, scope, source availability, and typed per-cell outcomes so reports do not parse
    rejection prose.
11. **Report from the same evaluation.** Keep the scope job's existing verifier read as the only scheduling
    evaluation; in v8 it also evaluates `reporting_requirements` under the same scope and freshness window.
    Send a versioned, strict `ci-evidence-advisory` artifact to `ci-reporting` and render it with `ci-rollup
    summarize`. Construct it from validated decision data with safe display of versions/ref spellings and no
    tokens, credentials or local paths. Keep advisory output failures outside the blocking path. Display the
    evaluated plan head. Compare GitHub’s current PR source SHA with the source SHA captured at admission, and
    label both separately from the evaluated checkout SHA on merge-ref runs. A moved head is labeled stale and
    an unreadable live head is labeled unverified. No credential lookup or evidence failure in the advisory
    job changes dispatch, outcomes, constraints, coverage anchors or release authorization. Notes use existing
    scheduled reuse, with advisory evidence marked unavailable under the new contract. Paused marks evidence
    unavailable and retains attempts. `.github/workflows/ci.yml::ci-reporting` already reads a plan and area
    results after `ci-gate`.
12. **Preserve fresh-output independently of archive dispatch.** Compute `fresh_output_guards` from pre-reuse
    scheduled archive demand via `derive_build_records`' producer/capability selection, excluding
    reporting-only environments. `build_owner_matrix` unions guard rows and surviving archive records for each
    producer. A guard-only owner receives its planned runner and native prerequisites, still runs the existing
    offline-preparation fetch, `just -f schematic/justfile test-fresh-output`, and mandatory report upload.
    Skip archive-only setup/publication for that owner. Guard plus build uses the same owner and one guard
    invocation before archives. Keep failures blocking via the existing build-owner job and do not count the
    guard as test credit. The current `ci.yml` step looks at pruned `.builds[]` and the archive listing omits
    these slow tests, so test reuse cannot establish this work.
13. **Keep the seed contract.** `seed.py::pin_revision` binds the pass to clean `origin/main`; retain
    resumable pinned state and L1-only execution. In active R2 mode its supported executions use native
    Windows and relocated WSL2 archive legs. After each leg refresh proof from the same evaluator, reporting
    inbox-only when no reader credential is configured. Display every unsupported unproved required gate,
    return nonzero when work remains, and keep governed gaps distinct from proof.
    `seed.py::{Pass.refresh,Pass.unproved,verifier_for}` already have these boundaries. An unsubmitted or
    unverified attempt is retained and does not complete a seed cell.
14. **No spike.** The spec and existing environment/build/nextest contracts establish the portability
    distinction and existing storage bounds. No benchmark, infrastructure experiment or wider measurement is
    required. Cross-platform smoke and compatibility checks are acceptance tests, performed once at final
    integration.
15. **Activate through the verified pin and authority.** Stage dual readers first, then land producers and
    consumers dormant. Select the new production path only when the prerequisite's canonical-main authority is
    `r2` and the trusted main pin's compatibility document advertises `resolved-plan: 8` under `existing` and
    `cell_record: 2` plus `attempt_proof: 1` under `introduced`. Require the two v2 transport generations in
    compatibility as `inbox_submission: 2` and `hosted_observation_envelope: 2` under `introduced`. Add to
    `contracts.rs` as advertised capabilities for the actual dual readers and keep single-version documents on
    the existing `Document` trait path. Use the existing pin asset and executable verification in
    `setup-evidence-client/install.py`, with these checks applied to installed client callers as well as the
    in-process hook. Keep planning and recording on the previous generation during the initial compatible
    release, including release-readiness planning. A mixed deployment may read both generations. Once the
    canonical pin enables v8, missing or mismatched runtime capability disables evidence credit and new
    writes, with conservative execution and a clear reason. A producer cannot activate new writes merely by
    compiling the candidate branch. Test both paths through the same capability function using fake pins and
    authority. The setup action already verifies the compatibility document against the pin; a second
    production feature switch is unnecessary.

### Wave 1 — Independent contract readers

- [x] **Version attempt proof**
  - Own `evidence-client/lib/src/contracts`, `schemas/ci-evidence.yaml` and
    document/append/retention/promotion fixture coverage. Implement Rule 3 and expose typed proof construction
    and lookup from `CellRecord`. Thread stored proof through append, retained snapshots, promotion,
    compaction and release proof-blob enumeration.
  - Validate original context and membership before using supplemental proof. Test v1 read/write byte
    compatibility, v2 round-trip, equal and conflicting duplicate proof, same-ID context disagreement,
    promotion and retention, v1-to-v2 CAS races, record overflow retaining the existing record, and refusal by
    a v1-only writer.
- [x] **Version plan readers**
  - Own plan validation and compatibility mirrors from Rules 4–5, including Rust qualification and scope
    readers, the Python schema validator, rollup/preview/toolkit readers, hook plan parsing, fixtures and the
    frozen contract. Keep `environment-table` v3, receipt v2 and observation collection v3. Add a Rust typed
    accessor for pre-reuse requirements separate from dispatch cells, and make v7's unknown state explicit.
  - Pin the v8 field contracts in `.github/ci/schemas/README.md` and `docs/cicd/schema-versions.md`. Use a
    sanitized fixture with a deferred-only package, narrowed L1, a gap, companion, and a selected fresh-output
    guard. Leave v7 output selected during the compatibility release. Implement the loader cases below through
    public APIs.

**Checkpoint.** Both reader generations are exercised against frozen data. Existing write defaults and
compatibility with the older pin are proven. A v7 receipt cannot be mistaken for a v8 guarantee about guard
selection.

### Input Robustness Matrix

Apply this matrix to the expanded cell-record, attempt-proof, v8 plan, and advisory-artifact readers. Default
for an invalid shape is a located validation error with no launched activity, accepted credit, or publication.
Store and reporting callers convert that error to unavailable evidence and keep otherwise-required work. For
each shared scalar, object, enum or collection validator, test absent, explicit null, incorrect whole type and
empty content where applicable. For arrays and keyed collections test one wrong-typed member and every member
wrong-typed. For each other field wired to that validator, use a control and one invalid edit. Tests make one
edit to a valid output fixture per case.

| Validator or loader | Controls and exceptions |
| --- | --- |
| Cell record generation and proof map | v1 with the map absent is valid and carries no supplemental proof. v2 requires the map. An empty map and absent per-ID entries explicitly carry no supplemental proof. Apply the same map validator at the hosted/inbox v2 boundaries with one valid control and one invalid shape per adapter. Reject null in both generations, proof on a v1 wrapper, malformed IDs, unknown fields, orphan IDs, and duplicate/conflicting binding. Cover valid v2 entries for both original test collections and command runs. |
| Attempt proof fields and activity members | Check binding coordinates and original context, checkout pre/post and isolation, execution mode/platform/tools/build/archive, and coverage selection, backends, companions and references. A failed pre/post result is retained metadata and cannot prove a pass. Archive metadata is required in archive mode and absent in native mode. An empty backend or companion list asserts none. Empty required command argv, target or test identifiers, digest strings, or platform/contract identity is invalid. Command coverage carries no synthetic test listing. |
| Plan requirements and contracts | Both versions have a valid baseline. The three new arrays are absent in v7 and required in v8. An empty v8 guard or requirements array is explicit. A requirements row cannot name an environment or package outside the reporting view, duplicate a cell, or carry unsupported coverage. Test duplicate reporting environments and guard producers, unknown producer, and dispatch coverage inconsistent with requirements. v7 unknown results follow Rule 5. |
| Advisory envelope | Require evaluated head, scope, source availability, consulted versions and typed per-cell outcomes. Empty consulted lists and outcome lists are valid. An unavailable source carries a reason. A recorded missing R2 index uses explicit null for its ETag. An omitted ETag is invalid. Reject missing and unexpected cells, duplicate ref/key or cell, and an artifact bound to another plan head. |
| Strict JSON document loading | Walk each distinct Rust canonical and Python strict load path once for duplicate keys at root and nested levels, trailing content, nonfinite numbers, JSON comments, and non-integer version forms. JSON whitespace is valid. Reuse the existing fixture coverage where the loader is shared. Verify mixed known/unknown versions through public `CellRecord::load`, `Plan::from_bytes`, Python validation/plan loading and rollup report loading, using the actual input path or object key in the error. |

Use the public in-process result for the matrix and one CLI control plus one invalid fixture per changed CLI
loader to prove wiring and diagnostics. Search the changed readers for `#[serde(default)]`, `Option<T>`,
`filter_map`, `unwrap_or_default()`, and `.ok()` on load-bearing reads. A finding against a matrix case
records the results for the other shapes using that validator and for the same shape across affected loaders.

## Phase 2 — Qualify evidence and resolve scope

### Wave 2 — Independent implementation paths

- [x] **Resolve candidate evidence**
  - Own `evidence-client/lib/src/qualification`, its CLI verifier output in `cli/src/readers.rs`, and the
    corresponding release/anchor call-site adaptations. Apply Rules 6, 8–11. Keep `input_descriptors` shared
    by writers and readers. Compare committed closure and recipe inputs at original and requested heads with
    `git_inputs::gate_input_identity`. Use the existing canonical encoding and `biscuit-hash` SHA-256 for new
    content digests. Preserve exact-tree fallback for an unknown closure and exact tree plus filter for
    narrowed requirements. Reject missing Git objects with a reason. Test a docs-only commit and a merge with
    preserved inputs against a changed manifest, lockfile, recipe, and dependency.
  - Add explicit reasons for mismatch in OS, WSL classification, architecture, tools/build settings, features,
    filters, companions, backends, target kinds, archive validation, checkout isolation and proof bytes. Run
    test and command candidates through the same ordering rule, with exact-head release policy and
    durable-only anchors kept explicit. Use the existing evaluator fake object store, Git object fixtures,
    forge seam and inbox fake from the prerequisite.
  - Test an inbox failure added during evaluation, an inbox ref removed after ingestion, and a duplicated
    attempt present in both sources. Include changed ETag, appeared index after absence, ref move, retry bound
    exhaustion, an unavailable source alongside a stable known failure, a legacy failure with missing proof,
    native versus archive L1 substitution, invalid or cyclic retries and unordered same-commit/divergent
    attempts.
- [x] **Project canonical scope**
  - Own `affected_scope.py`, `cell_contract.py` and the Python planner/fixture tests. Separate selection from
    evidence/constraint projection. Project deferred requirements and pre-reuse guard demand under Rules 4, 5,
    9 and 12. Carry the binding information needed to validate execution coverage after a build is pruned.
    Keep historic, staged and active emission paths explicit so generation defaults agree with Rule 15.
  - Prove direct planning and carried-plan overlays yield the same result, including empty plans, all-reused
    execution, late failures reopening inherited cells, a deferred-only package, an ordinary PR and an all-OS
    PR. Assert the requirement and guard arrays stay byte-identical across evidence and constraint overlays.
    Exercise the scope receipt miss and assert no advisory-only package or environment creates work.

**Checkpoint.** A static plan and a mutating fake inbox/R2 pair yield one typed decision per requirement.
Verified passes remove only eligible dispatch rows, while dependent compilation, selected scans, and Schematic
guard demand survive.

## Phase 3 — Record reusable attempts

- [x] **Implement shared capture**
  - Implement Rule 7 using the existing recording, staged report, checkout and completion paths. Make `capture
    begin` print the selected cells, mode and reason for a known smoke path before launch. Make `capture
    finish` validate the exact bound selection and pre/post state, retain failing and incomplete attempts, and
    associate the proof with original IDs after canonical recording. Use a private staging directory and never
    re-read mutable report paths after digest validation. Bind companions to the existing registry/runner and
    use the test toolkit's no-focus contracts for terminal and browser execution.
  - Pass proof through the bounded inbox and hosted protocols. Advance `inbox_submission` and the hosted
    observation envelope to v2, both with a required `attempt_proofs` map of original IDs to typed proof. Keep
    v1 parsing and default writers until activation. Existing content-addressed payload or artifact members
    hold supplemental bytes. The existing hosted `ENVELOPE_VERSION = 1` reader enforces a closed field set,
    and the prerequisite does the same for inbox manifests. Validate by ingestion and read-only open-inbox
    paths before reuse. A failed or uncertain transport result keeps the pending artifact; retry reuses the
    same immutable submission. A successful Git push reports “submitted.” Only verified protected readback
    reports “stored.”
  - Exercise snapshot isolation with a deterministic source edit and restoration in the developer checkout
    while the run reads its snapshot. Exercise changed snapshot contents, accidental ignored inputs, declared
    build outputs, failed/cancelled capture, missing completion, tampered members and lost push
    acknowledgment. Check no arbitrary source files, home paths, environment variables, or credentials are
    added to the public inbox.

### Wave 3 — Independent producer adapters

- [x] **Wire local producers**
  - In `just/ci-local.just`, `scripts/ci/local_evidence.py`,
    `scripts/ci-push/{mod,evidence,bucket,worktree}.rs` and the pre-push dispatcher, run reusable selections
    through capture and the prerequisite's staging/submit path. Keep the hook's constraint review and exact
    outgoing revision binding. The hook supplies a private worktree and shares the library API, without
    nesting another checkout. Standalone ci-local uses a private checkout; ordinary explicit selectors use the
    same canonical planner and smoke-only overrides remain labeled. Record native tests, lint and direct
    check, and supported companions with the exact planned invocation and artifacts.
  - Prove that a dirty working-tree smoke run, a refused constraint, and an interrupted run cannot create
    passing proof. Under notes preserve existing receipts and explicit scope-note behavior. Under paused apply
    the prerequisite retention/publication contract. An evidence submission result never rewrites the test
    exit status.
- [x] **Wire remote producers**
  - Own `scripts/cross-check.sh`, its Just usage text, `cli/src/producers.rs` remote adapters and `seed.py`.
    Apply Rules 8 and 13. Capture facts at the remote execution site, before teardown and before returning
    reports. Retain the existing archive verification and remap steps. For a native Windows run use the
    Windows native shell/toolchain, not a WSL process, and record its Sniff classification and targets.
  - Add tests for default selection, explicit native Windows, explicit archive WSL2, WSL2 native smoke,
    rejected unsupported modes, narrowly matched filters, incomplete remote reports and a resumed seed with no
    configured bucket.
- [x] **Wire hosted producers**
  - Own `_package-ci.yml`, `_wsl-ci.yml`, `scripts/ci/{completion,hosted_observations,companion_suites}.py`,
    the Rust `hosted` modules' emission and collection wiring, and the producer portions of
    `evidence-ingest.yml`. Apply the same capture in native checkout and relocated WSL2 guest. Capture
    check/lint status and companion completions through their existing status/completion writers. Produce
    proof under failure paths as well as success. Protected ingestion reads the verified run/attempt and exact
    artifact members. Keep producer jobs free of bucket writers and reject fork artifacts under the
    prerequisite policy.
  - Prove that the same complete work from a hosted, rig, and local source receives the same qualification,
    and that forged, incomplete or relocated-without-verification artifacts receive none.

**Checkpoint.** Each entry point stages the same proof contract before publication. The same resolver verifies
its attempts in both storage paths. Legacy paths still operate under their original generation.

## Phase 4 — Preserve dispatch and render advisory coverage

### Wave 4 — Independent workflow surfaces

- [x] **Preserve guard jobs**
  - Implement `build_owner_matrix` and `.github/workflows/ci.yml` build-owner changes under Rule 12. Keep
    guard-only runner setup and report upload, and gate archive transport, archive helper setup and archive
    production on actual build rows. Include guard-only producers in existing runner readiness and job
    accounting. Update `produce-owner.sh` and `artifacts/produce.cjs` only at their dispatch boundary so they
    receive actual build records.
  - Assert selected guard-only, selected guard plus build, empty selection, v7 conservative fallback,
    unrelated package and guard failure cases. Prove the archive-path companion remains executable on ordinary
    lint and guard-only lint, and dependent compilation still runs. Keep the subsequent archive-path full-tree
    policy change outside this implementation.
- [x] **Render advisory coverage**
  - Own `ci-rollup summarize` and the reporting portion of `ci.yml`. Add `--evidence-advisory <path>` and
    consume the scope-emitted artifact and same plan. Use one row per planned reporting environment with
    required count and the six outcome counts, plus a separate availability row or column and consulted R2
    versions and inbox ref/commit pairs. Map a governed plan gap to accepted gap, both surviving results to
    conflict, a surviving failure to failed, and a verified passing attempt to passed. Unavailable required
    sources keep a cell without a stable failure/conflict unavailable. A readable result with no qualified
    attempt is unproved. Keep availability independent of the cell outcome. Show “No cells required” only for
    an evaluated v8 environment with zero requirements. A missing artifact shows unavailable and preserves the
    rest of the run report.
  - Exercise label/no label, known failures and conflicts under partial outages, gaps, empty requirement sets,
    escaped ref names, paused/notes and no-bucket coverage, and changed/unreadable live PR head. Confirm the
    advisory job is absent from the gate's `needs` and cannot publish gap checks, advance anchors or change
    constraints.

- [x] **Join scope wiring**
  - After both Wave 4 tasks, integrate `ci.yml` scope outputs, build-owner dispatch, advisory upload/download
    and the capability comparison in Rule 15. The scope job performs the single read, keeps existing
    conservative scheduling on a verifier failure, and publishes the separate advisory artifact on a
    best-effort step. Connect the same scoped v8 decisions to hook review, seed, promotion, anchor evaluation
    and release-readiness callers. Pass a smaller overlay of scheduled acceptances to dispatch and no
    advisory-only accepted keys.
  - Use the fake workflow/CLI fixtures to demonstrate whole-flow parity with the older pin and authority,
    staged readers with legacy writes, active mixed stored generations, missing incompatible client, and
    post-activation rollback with protected writes paused.

**Checkpoint.** The workflow fixtures show an all-reused plan with its required guards still running. Reports
explain deferred results without a change to dispatch or the merge verdict.

## Phase 5 — Verify integration and portability

- [x] **Exercise full lifecycle**
  - Run focused tests during each implementation wave. After merging the edits, run `just test evidence-client
    evidence-client-cli repo-deps test-toolkit` from the root, and the touched planner companion suites
    through `python3 scripts/ci/suite_runner.py <suite>` using the registered recipes in
    `affected_scope.py::SUITE_REGISTRY`. Run evidence-client lint with the area's `just lint` and check the
    workflow through the repository's workflow contract tests. Use nextest and avoid a duplicate
    workspace-wide or all-OS diagnostic run.
  - Verify trusted host/hosted staging → open inbox read → protected ingestion and exact acknowledgment →
    durable read → merged-PR promotion → anchor/release proof. Test an outdated client against newer storage,
    monotonic write behavior, capability gaps in release readiness and preserved exact-head dependent
    checking. Test rollback through the prerequisite protocol with fake credentials and a fake store,
    including reads of already-written v2 records.
- [x] **Prove four environments**
  - Consult the `os` skill and its build-host pages. Reuse passing scoped results with matching input tree,
    tools and coverage. Exercise one common evidence-client fixture suite through native macOS, native Linux,
    native Windows and relocated WSL2 archive. Use the existing hosted or documented `BUILD_LINUX`,
    `BUILD_WIN`, and `BUILD_WSL` paths for missing environments. Use a trusted fixture transport or hermetic
    capture instead of live bucket writes. Verify Sniff's environment and architecture result and the real
    selected execution mode. Run focused terminal or browser coverage only through its canonical no-focus
    recipe.
  - Record the exact revision, environment, mode, command and proof location for each result. Retry
    recoverable runner or transport failures through the existing route. A missing capability or result is
    incomplete validation, recorded with its concrete reason. Never count a compile-only probe as an OS test
    or a native WSL2 run as archive proof.

## Phase 6 — Document and rehearse rollout

### Wave 5 — Independent documentation tasks

- [x] **Document current behavior**
  - Update `docs/cicd/{evidence,evidence-ingestion,schema-versions}.md`, the affected CI topic pages,
    evidence-client CLI/recording/qualification/contracts docs and the overview README for changed public
    commands. Include examples for qualified native Windows, archive WSL2, inbox-only seeding, dirty smoke, a
    failed submission retry and advisory results during an outage. Keep production activation clearly
    described by authority and pin. Update the rust-devops and os skills and the root `CLAUDE.md` rules
    through the `AGENTS.md` symlink's target. Check comments around changed symbols and update any existing
    caller-skill passage affected by these commands from its canonical docs source, using `just
    publish-skills` for that area when a caller skill is updated.
- [x] **Rehearse deployment**
  - In the implementation log, record a fixture rehearsal of this production order. The prerequisite first
    deploys its protected Git inbox and R2 cutover, with `authority` reporting `r2` and a verified inbox
    round-trip on main. The compatible-reader merge enables reading v1/v2 and v7/v8 while still writing and
    scheduling under the older protocol. The existing Release PR process publishes that client from the
    compatible-reader revision using the prior contract. The following pin merge installs and verifies the
    capable assets on the supported targets and activates producer and planner changes from Rule 15. No phase
    depends on performing these production operations. Record observed deployment state separately from
    rehearsal and use the prerequisite cutover runbook for the existing release acceptance.
  - Demonstrate production fallback in the rehearsal. With missing read access, a host uses verified
    inbox-only coverage. An outage in a configured source leaves required work scheduled. On rollback, pause
    the new behavior using the prerequisite authority path while keeping v2-capable readers/writers available
    for existing records. Preserve submitted refs and protected records. A pin downgrade cannot authorize an
    older writer against v2 data.

- [x] **Audit completion**
  - After Wave 5, review the diff against the specification acceptance list and record each requirement's test
    or observation in the implementation log. Record departures from the snapshot and incomplete platform or
    production evidence with their concrete causes. Include a rendered advisory report for a mixed-outcome PR
    and the plan/diff illustrating guard-only dispatch. These are final review material and feed no
    implementation gate.
  - Run `git diff --check` and the affected documentation/schema checks. Confirm the six phase checkpoints,
    protocol generations, unchanged observation identities and merge gate, and that no deployment activity was
    implied by fixture success. Leave the feature active and ready for review.