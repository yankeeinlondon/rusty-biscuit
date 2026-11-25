---
kind: plan
total_phases: 4
created: 2026-11-19
status: planned
phase: 5
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/maintenance.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/evaluate.rs
- evidence-client/lib/src/anchors/history.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/operator/inventory.rs
- evidence-client/lib/src/run_records/contracts.rs
- evidence-client/lib/src/run_records/fixtures.rs
- evidence-client/lib/src/run_records/mod.rs
- evidence-client/lib/src/run_records/source.rs
- evidence-client/lib/src/run_records/storage.rs
- evidence-client/lib/tests/l1/anchor_history.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/operator.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/run_record_contracts.rs
- evidence-client/lib/tests/l1/run_record_storage.rs
- evidence-client/cli/tests/l1/hosted.rs
- scripts/ci-build-archive.rs
- scripts/ci-build-archive-tests.rs
- scripts/ci/artifacts/publish.cjs
- scripts/ci/artifacts/publish.test.cjs
- scripts/ci/artifacts/produce.test.cjs
- scripts/ci/post_merge_report.py
- scripts/ci/test_post_merge_report.py
- scripts/ci/fixtures/run-records/post-merge-record-v2.json
- scripts/ci/fixtures/run-records/replay/ (regenerated example records, bindings, and build-classification.json members)
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- .github/workflows/evidence-ingest.yml
docs_updated_during_phase_1:
- docs/cicd/schema-versions.md
- docs/cicd/evidence-ingestion.md
- .github/ci/schemas/README.md
- evidence-client/docs/anchors.md
- evidence-client/docs/cli.md
- evidence-client/docs/hosted.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/operations.md
- evidence-client/docs/retention.md
- evidence-client/docs/storage.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
- .claude/skills/rust-devops/ci-cd.md
packages:
- evidence-client
- evidence-client-cli
- repo-deps
- test-toolkit
source_files_during_phase_2:
- evidence-client/lib/Cargo.toml
- Cargo.lock
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/client.rs
- evidence-client/lib/src/failure_reports/mod.rs
- evidence-client/lib/src/failure_reports/model.rs
- evidence-client/lib/src/failure_reports/junit.rs
- evidence-client/lib/src/failure_reports/threshold.rs
- evidence-client/lib/src/failure_reports/render.rs
- evidence-client/lib/src/failure_reports/discovery.rs
- evidence-client/lib/src/failure_reports/reconcile.rs
- evidence-client/lib/src/git_inputs/mod.rs
- evidence-client/lib/src/git_inputs/gix_backend.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/lineage.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/qualified_observations.rs
- evidence-client/lib/tests/l1/failure_report_inputs.rs
- evidence-client/lib/tests/l1/failure_report_render.rs
- evidence-client/lib/tests/l1/failure_reports.rs
- evidence-client/lib/tests/fixtures/failure_reports/preview/windows-latest/spec.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/windows-latest/comment.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/windows-latest/summary.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/wsl2-ubuntu/spec.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/wsl2-ubuntu/comment.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/wsl2-ubuntu/summary.md
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/failure_reports.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/failure_reports.rs
- scripts/slow-tests.rs
- scripts/slow-tests-tests.rs
docs_updated_during_phase_2:
- evidence-client/docs/qualification.md
- evidence-client/docs/cli.md
- evidence-client/docs/overview.md
- evidence-client/docs/dependencies.md
- docs/dependencies.md
docs_created_during_phase_2:
- evidence-client/docs/failure-reports.md
skills_files_updated_during_phase_2: []
source_files_during_phase_3:
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/src/github/report_forge.rs
- evidence-client/lib/src/failure_reports/mod.rs
- evidence-client/lib/src/failure_reports/state.rs
- evidence-client/lib/src/failure_reports/proposal.rs
- evidence-client/lib/src/failure_reports/forge.rs
- evidence-client/lib/src/failure_reports/delivery.rs
- evidence-client/lib/src/failure_reports/fake_forge.rs
- evidence-client/lib/src/failure_reports/render.rs
- evidence-client/lib/src/failure_reports/reconcile.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/common/s3_fake.rs
- evidence-client/lib/tests/l1/failure_reports.rs
- evidence-client/lib/tests/l1/failure_report_state.rs
- evidence-client/lib/tests/l1/failure_report_delivery.rs
- evidence-client/lib/tests/l1/failure_report_rehearsal.rs
- evidence-client/lib/tests/l1/report_forge_transport.rs
- evidence-client/cli/src/forge.rs
- evidence-client/cli/src/failure_reports.rs
- evidence-client/cli/src/main.rs
- evidence-client/cli/tests/l1/failure_reports.rs
- .github/workflows/os-failure-reports.yml
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_3:
- docs/cicd/schema-versions.md
- evidence-client/docs/cli.md
- evidence-client/docs/failure-reports.md
- evidence-client/docs/overview.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
source_files_during_phase_4:
- evidence-client/lib/src/storage.rs
- evidence-client/lib/src/storage/meter.rs
- evidence-client/lib/tests/l1/transport.rs
- evidence-client/cli/src/failure_reports.rs
docs_updated_during_phase_4:
- docs/topics/ci-cd.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/schema-versions.md
- evidence-client/README.md
- evidence-client/docs/overview.md
- evidence-client/docs/cli.md
- evidence-client/docs/storage.md
- evidence-client/docs/qualification.md
- evidence-client/docs/operations.md
- evidence-client/docs/failure-reports.md
docs_created_during_phase_4:
- docs/cicd/os-failure-reports.md
skills_files_updated_during_phase_4:
- .claude/skills/rust-devops/SKILL.md
- .claude/skills/rust-devops/ci-cd.md
source_code:
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/maintenance.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/evaluate.rs
- evidence-client/lib/src/anchors/history.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/operator/inventory.rs
- evidence-client/lib/src/run_records/contracts.rs
- evidence-client/lib/src/run_records/fixtures.rs
- evidence-client/lib/src/run_records/mod.rs
- evidence-client/lib/src/run_records/source.rs
- evidence-client/lib/src/run_records/storage.rs
- evidence-client/lib/tests/l1/anchor_history.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/operator.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/run_record_contracts.rs
- evidence-client/lib/tests/l1/run_record_storage.rs
- evidence-client/cli/tests/l1/hosted.rs
- scripts/ci-build-archive.rs
- scripts/ci-build-archive-tests.rs
- scripts/ci/artifacts/publish.cjs
- scripts/ci/artifacts/publish.test.cjs
- scripts/ci/artifacts/produce.test.cjs
- scripts/ci/post_merge_report.py
- scripts/ci/test_post_merge_report.py
- scripts/ci/fixtures/run-records/post-merge-record-v2.json
- scripts/ci/fixtures/run-records/replay/ (regenerated example records, bindings, and build-classification.json members)
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- .github/workflows/evidence-ingest.yml
- evidence-client/lib/Cargo.toml
- Cargo.lock
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/client.rs
- evidence-client/lib/src/failure_reports/mod.rs
- evidence-client/lib/src/failure_reports/model.rs
- evidence-client/lib/src/failure_reports/junit.rs
- evidence-client/lib/src/failure_reports/threshold.rs
- evidence-client/lib/src/failure_reports/render.rs
- evidence-client/lib/src/failure_reports/discovery.rs
- evidence-client/lib/src/failure_reports/reconcile.rs
- evidence-client/lib/src/git_inputs/mod.rs
- evidence-client/lib/src/git_inputs/gix_backend.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/lineage.rs
- evidence-client/lib/tests/l1/qualified_observations.rs
- evidence-client/lib/tests/l1/failure_report_inputs.rs
- evidence-client/lib/tests/l1/failure_report_render.rs
- evidence-client/lib/tests/l1/failure_reports.rs
- evidence-client/lib/tests/fixtures/failure_reports/preview/windows-latest/spec.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/windows-latest/comment.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/windows-latest/summary.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/wsl2-ubuntu/spec.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/wsl2-ubuntu/comment.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/wsl2-ubuntu/summary.md
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/failure_reports.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/failure_reports.rs
- scripts/slow-tests.rs
- scripts/slow-tests-tests.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/src/github/report_forge.rs
- evidence-client/lib/src/failure_reports/state.rs
- evidence-client/lib/src/failure_reports/proposal.rs
- evidence-client/lib/src/failure_reports/forge.rs
- evidence-client/lib/src/failure_reports/delivery.rs
- evidence-client/lib/src/failure_reports/fake_forge.rs
- evidence-client/lib/tests/l1/common/s3_fake.rs
- evidence-client/lib/tests/l1/failure_report_state.rs
- evidence-client/lib/tests/l1/failure_report_delivery.rs
- evidence-client/lib/tests/l1/failure_report_rehearsal.rs
- evidence-client/lib/tests/l1/report_forge_transport.rs
- evidence-client/cli/src/forge.rs
- .github/workflows/os-failure-reports.yml
- evidence-client/lib/src/storage.rs
- evidence-client/lib/src/storage/meter.rs
- evidence-client/lib/tests/l1/transport.rs
documentation:
- docs/cicd/schema-versions.md
- docs/cicd/evidence-ingestion.md
- .github/ci/schemas/README.md
- evidence-client/docs/anchors.md
- evidence-client/docs/cli.md
- evidence-client/docs/hosted.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/operations.md
- evidence-client/docs/retention.md
- evidence-client/docs/storage.md
- evidence-client/docs/qualification.md
- evidence-client/docs/overview.md
- evidence-client/docs/dependencies.md
- docs/dependencies.md
- evidence-client/docs/failure-reports.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- docs/cicd/os-failure-reports.md
implemented: true
completed_phase: 4
---

# Implement Windows and WSL2 failure reports

## Summary and Definition of Done

Reconcile Windows and WSL2 evidence when protected ingestion completes. Read the admitted main head, canonical coverage, and verified evidence through `evidence-client`. Keep compilation failures discoverable after GitHub artifacts expire. Open one draft fix PR per environment for actionable findings, retain the history as findings resolve or recur, and refresh one workflow-owned comment. A developer can take over the branch and continue receiving updates.

Implementation is done when the public reader, publisher, and workflow wiring pass a credential-free rehearsal from an admitted attempt through replay, publication, and resolution. The rehearsal proves that canceled and partial work, accepted gaps, missing bytes, and unattributed attempts cannot establish a pass. It proves that duplicate notifications, lost responses, concurrent writers, closure, and developer edits cannot produce a second open report or overwrite developer work. The feature adds no test execution, CI gate, or release authorization. The final deliverables include two rendered example reports, the operations runbook, and the implementation log. Live deployment verification runs after implementation review under the existing App, R2, default-branch and enable-variable preconditions.

## Phase 1 — Store verifiable run records

### Necessary Rules

At each phase start, name any unavailable prerequisite in the implementation log and use the corresponding hermetic contract for the checkpoint. Phase 1 uses the scoped producer/attempt fixtures and in-memory R2. Phase 2 uses the Phase 1 fixture store and canonical Git objects. Phase 3 uses the public reader result, a fake installed App and a fake GitHub repository. Phase 4 uses the completed fixture rehearsal. The R2 reader credential family, R2 authority, production binary pin, App ID/private key/bot login, protected state ref, workflow on main, and enable variable are live deployment capabilities checked in the runbook.

1. **Integrate with the scoped CI contract.** Use the prerequisite's logical `ci-admission` v1 and `ci-post-merge-record` v1, with physical names suffixed by attempt and members `admission.json` and `post-merge-record.json`. Use the exact-attempt job/artifact selection and retained-job bindings established by that prerequisite. Extend only its post-merge record to v2 here. At planning time `ci.yml` still contains the schedule and has neither artifact producer, and `scripts/ci/post_merge_report.py` is absent. Rules 8, 9, 11, and 13 of the plan for `2026-11-06-merge-triggered-os-runs` explicitly own those prerequisites, including resolved plan v8, separately bound coverage proofs, and the future producer filename. The reporter never waits for an obsolete standalone workflow, Worker endpoint, or source probe. Implementation may land and exercise fixture contracts before deployment, but its live integration is based on the prerequisite's producer changes.
2. **Keep report reads and decisions in the existing client.** Add `run_records` and `failure_reports` modules to `evidence-client/lib`, and `failure_reports.rs` to its CLI, wired through `main.rs::Command`. Expose `EvidenceClient::evaluate_failure_report` taking `&FailureReportRequest` and returning `Result<FailureReportEvaluation, EvidenceError>` through the client’s injected services, and `evidence-client failure-report preview [--repo PATH] [--head SHA] [--environment ENV] --out DIR` for read-only use. Omitted head means a fresh pin of main and omitted environment means both. `client.rs::Services`, `GitObjects`/`GixObjects`, and the existing S3 fake supply the seams. Reuse `storage/plans.rs::{put_plan,get_plan}`, the hosted forge transport, and `biscuit-hash` for SHA-256; make `preview --repo` optional and use `sniff` discovery from the current directory when it is omitted and `biscuit-terminal` for terminal prose. Use bounded, read-only Git object access for evaluated revisions and checkout-independent blob reads. Read GitHub facts and Git objects through existing forge/checkout boundaries without executing source artifacts or checked-out candidate code.
3. **Store immutable, reconstructible attempts.** Keys are `rb/runs/{run_id}/{attempt}/{admission.json,post-merge-record.json,manifest.json}` and `rb/runs/by-head/{admitted_sha}/{run_id}/{attempt}/{started.json,ref.json}`, built through `Keys` with the configured repository segment. Use positive decimal IDs and full Git object IDs. The v1 manifest binds run facts, validated document byte digests, the stored plan digest or located absence reason, and per-member validation results. The v1 start marker contains repository ID, admitted head, run/attempt and admission-byte digest. The final reference contains those bindings plus manifest-byte digest. Write the start marker after validating admission and before the record writes. Store validated member bytes, the available validated plan even for failed runs, then the manifest, then the final reference. Compare bytes on existing create-only keys. Publish a final reference only for a finished immutable record set. An incomplete source set preserves any valid members and the start marker, with its missing/invalid reasons in the per-attempt source receipt. The reporter can read known member keys from an unfinished index entry for partial verification. A replay fills missing immutable members and writes the final reference after the complete set validates. A cancellation before admission produces a source receipt and no admitted-commit index entry. A complete pre-planning failure has a located no-plan reason in the manifest. A missing plan from a job that produced one remains an incomplete source set. The start marker detects interruptions after admission is stored. An attempt interrupted before any durable index write is visible through its receipt when available and is recoverable by exact source replay. The spec's `run-record-home` and `run-record-discovery` rulings and `ObjectStore::{put_create,head,list_page}` support this layout. Never prune these keys or the content-addressed plans and historical certifications they require.
4. **Attribute the notification independently of evidence availability.** Add a receipt job to `evidence-ingest.yml` that runs with `always()` for same-repository candidates, outside `evidence-operator`. Publish artifact `ci-ingestion-source-<ingestion_attempt>` containing `source.json` v1. Bind repository ID/name, ingestion run/attempt, CI workflow path, source run/attempt, actual event, verified scoped mode or explicit unknown, triggering SHA/branch, admission status/admitted SHA, and ingest and certification job outcomes. Use the CI event payload and exact-attempt Actions facts, with protected-ingest results when available. Reporter cross-checks both workflow run identities, the receipt's unique artifact and repository, actual source attempt, trusted workflow paths and allowed main modes (push and recheck). Native full dispatch, scheduled history, PRs and forks are out of scope. An unknown mode that cannot be proved from admission or the exact job marker is unattributed. Missing, ambiguous or invalid attribution writes a run summary only and preserves delivered findings and state. A verified failed/canceled ingestion can report known coverage interruptions and independently verified findings. GitHub's workflow completion event identifies the ingestion run, and `hosted.rs::{RunFacts,list_artifacts,archive_members}` already validates the corresponding source facts and bounded artifact contents. [GitHub workflow completion](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#workflow_run) · [Actions run and attempt API](https://docs.github.com/en/rest/actions/workflow-runs)
5. **Represent build stages explicitly.** Extend each v2 build row with exact source attempt/job identity, classified outcome (`built`, `compatible-reuse`, `compile-failed`, `infrastructure`, `unavailable`), completed stages, a verified archive identity for success or reuse, and a nullable structured diagnostic with failure class, optional compiler code, and bounded sanitized text. Keep raw job text out of the record. Preserve the v1 identity fields and affected cell keys. Use `compile` as the build failure's stage for examples, primary targets and sidecars of a planned archive, citing the failed substep in the diagnostic. `scripts/ci-build-archive.rs::run_produce` currently labels every `produce_one` error `compile`, and that function also performs setup, archive, manifest, and filesystem operations. Change the archive producer to emit precise status from typed result paths. For nextest archive use its documented build exit and Cargo JSON compiler diagnostics. For the example/sidecar Cargo commands use the same structured `compiler-message` error check. Stream bounded diagnostic output, preserving job log output. A build-stage exit without a structured compiler/linker error is an unverified build interruption. Use existing allowed status stages for other failures and make the v2 classifier conservative for untyped historical data. Keep the v1 status document compatible and publish a versioned sibling `build-classification.json` inside the bound build-status artifact through `scripts/ci/artifacts/publish.cjs::publishRecord`, so `build_status.py::parse`, `runner_loss.py::synthesize_build_status`, and archive consumers keep their behavioral contract. A v1 post-merge row with an ambiguous `compile` label proves an interrupted build only. Protected ingestion validates each claimed v2 build/consumer against the plan, exact job, status/fragment, and archive binding. An uploaded verified archive or checked compatible reuse with the same producer/target/profile and completed compile stage can resolve a compile finding. A passing test cell or archive upload alone supplies zero build proof. Use the plan-bound archive manifest/realized digest and CI archive verification or a verified compatible consumer verdict as the structured proof. Attribute only canonical plan build rows. `affected_scope.py::CHECK_ENVIRONMENT` restricts stand-alone cargo check to Linux, and `derive_build_records` assigns native Windows its own archive and WSL2 a shared Linux producer. The reporter introduces no new compile route. [Nextest exit codes](https://nexte.st/rustdoc/nextest_metadata/enum.NextestExitCode.html)
6. **Look up the admitted tip and preserve the historical coverage source.** Require a validated plan for the pinned evaluated head and consider every applicable attempt's plan at that head. The required obligations are the union of canonical per-environment `required_cells` and planned execution obligations from those attempts, preserving whole-tier and narrowed coverage distinctions. Missing or inconsistent anchor/plan data makes the affected obligation unverified. Use each plan's recorded inherited source identity and `inherited_probe`; extend `anchors.rs::advance_anchor` to preserve a v1 historical certification under `rb/runs/anchor-certifications/{environment}/{certification_sha256}/{plan_sha256}.json`. Store exact certification bytes and the exact stored plan digest from the verified anchor before a valid transition replaces it. Also persist the newly validated certification before attempting pointer publication. Store only those immutable claims because `AnchorEnvelope::evidence` can select different equivalent observation IDs during a retry. Reporting verifies the covered contracts and reevaluates their durable evidence. Treat an unavailable history write as a visible reporting interruption without changing the pointer CAS or certification eligibility. Match both source digests and the canonical certification contracts on read. A currently matching validated pointer can also prove a legacy source. A moved historical pointer without a durable certification leaves inherited coverage unverified. `anchors.rs::resolve_anchor` currently reads a mutable environment pointer and the prerequisite records the source digests. Comparing those identities prevents later pointer movement from donating unrelated proof.
7. **Enumerate within the recorded bounds.** Read the exact tip's by-head prefix first. For each incremental plan, walk the Git ancestry of the tip minus the recorded boundary's ancestry and include the boundary itself. List that commit set's prefixes, taking the union across applicable plans. For full recovery with no boundary, page the sparse `by-head/` index and accept only entries on verified main ancestry to the pin. This still uses the admitted-commit index. It avoids probing every historical commit when no anchor exists (this checkout already has 16,690 reachable commits). Reread older keys cited by unresolved findings, even past the boundary or input key, and keep resolved history from state. Use `retention/scan.rs`'s complete-listing checks for pagination, duplicate cursors and prefix containment. Retry or expose any access/list failure and mismatched or unfinished reference as incomplete. Empty verified enumeration is distinct from unavailable enumeration. Recheck every result that was used, including empty prefixes and start-only entries. Bound evaluation to two complete rounds, with up to eight independent reads in flight and a five-minute deadline per round. Use existing bounded R2 and GitHub request retries within that deadline. Finish with the verified subset and explicit unverified obligations on stable partial data. Changed or unrecheckable publication inputs exhaust the current delivery attempt before the next write and retain any already-saved pending intent. The spec requires reevaluation after changes, and `qualification/lookup.rs::Reader::unchanged` provides the absence-aware point-read pattern.
8. **Extend one verifier and preserve its policy.** In `qualification/resolve.rs::{resolve,supersedes}` expose the qualified observations before order reduction and their surviving frontier as typed data, including exact coverage/filter, origin, attempt, observation ID and applicable retry lineage. Keep the existing accepted/blocked projections and serialized verify output unchanged. Read through `qualification/lookup.rs` main scope only with inbox disabled, including qualified exact-tree, nonreusable executed proof from validated run coverage, and inherited proof. Extend internal reads to accept retained, validated `main/` indices bound to their original canonical identity and to return report/listing availability with verified bytes and read versions. Reuse the index/revision, header and digest checks in `lookup.rs::Reader` and `release/readiness.rs::Reader::snapshots`; avoid a second resolver. For historical findings validate source claims at their own tested revision and evaluate resolution against applicable current coverage. Explicit retries in bound lineage and strict Git ancestry order comparable observations, never timestamps. Maintain per-test frontiers across qualifying observations that actually cover that test; cell outcomes that fail to identify a test remain cell-level findings. Unordered contradictory test results are a test conflict. Unordered cell-only failure and pass evidence remains a visible cell conflict. Missing listing, wrong scope, expiry or changed inputs without fresh comparable evidence keep findings awaiting verification. Durable failed metadata stays visible after diagnostic retention; historical keys grant zero new coverage credit. The existing `Resolution` exposes only a chosen accepted pass, reasons and candidate IDs. An unmapped full or narrowed test failure remains a cell finding with a source run. Unattributable build/command outcomes remain coverage interruptions.
9. **Use pinned threshold and test coverage.** Extract `scripts/slow-tests.rs::{default_slow_period,parse_duration}` into `evidence-client/lib/src/failure_reports/threshold.rs` and have the existing script call it through its existing dependency. Its command-line overrides and local log behavior stay intact. Share the threshold only. Use a strict `quick-xml` Nextest report reader modeled on `scripts/ci-rollup.rs::parse_junit` because the local slow log maps an absent or unparsable time to zero. Accept the existing duration units and both TOML forms, and use the strict Nextest reader only for the reporter. Require a valid complete report with exact suite binary/test identities and use the digest-bound expected listing and completion contract to establish coverage. Ignore Nextest setup-script suites. Duration is unknown for missing, nonfinite or negative values and skipped cases. Read `.config/nextest.toml` as a Git blob at the evaluated commit, record its object ID, and compare unrounded seconds with `>=` the default threshold (5 seconds in the checkout). A missing or malformed threshold makes the slow side unverified with its location. Later below-threshold timing of the same test and coverage resolves slowness. Unordered straddling measurements remain open. Threshold changes reclassify measurements with an explicit reason; a retained measurement alone supplies no later clearing observation. Failed and slow may coexist on one identity without duplicating the diagnostic. A whole-tier expected listing with verified canonical current coverage can prove a test was removed. A build is no longer applicable only when complete canonical coverage positively removes all its consumer obligations or records full current routes for each former consumer that exclude the previous build identity. A pruned build list or variant-only scoped selection does not prove removal. `affected_scope.py::apply_reuse` prunes builds after the overlay.
10. **Reserve a stable episode before exposing it.** Use `ci/os-failures/{windows|wsl2}/{YYYY-MM-DD}[-N]`, with the same date/suffix for `fixes/{date}-{os}-failures[-N]/spec.md`. Use UTC on the first publication attempt and the first free suffix starting at 2, checking pinned main, the reserved ref, state and historical PRs. Reserve with a signed CAS on `ci/report-state` before report-branch or PR creation. Use `windows-latest.json` and `wsl2-ubuntu.json` at the branch root. State v1 contains the episode/base/ref/path, PR and comment IDs, sticky handoff and suppression, finding history, evaluated head, plan and policy digests, boundary, consulted object/listing versions, and pending delivery stage plus expected content digests. Stable finding keys use cell + kind + exact test identity for tests, or actual producer + package + target + profile + stage for builds; retain all impacted cell keys. Episode identity and GitHub association use verified initial App commit, same-repository head/base refs, and PR author, with a versioned marker for recovery. Title and body edits never affect identity. Preserve the first-observed minimal attempt set under verifier ordering and mark known gaps. Keep resolution references and recurrence evidence in bounded structured state without copying logs.
11. **Make the branch spec the initial snapshot and the comment the live report.** Write the generated branch spec once, before draft creation, using GitHub `createCommitOnBranch` with the reserved expected parent and one changed path. Bootstrap the state ref at a verified main commit with no reserved state paths, then make its first signed state update before writing report refs. Require GitHub-verified signature, App author, matching parent/content/path and expected ref on write and recovery. Use the same signed mutation for state CAS, changing only that environment document. Use the installed feature App solely for these writes and draft creation; use the workflow token with `pull-requests: write` solely for the one marked issue comment. Use `github-actions[bot]` identity verified by user ID/login and marker. Never patch a PR body or refresh the report branch after draft creation. This implements the spec's closing recommendation and the `post-handoff-update-surface` ruling, and removes the uncloseable race between a PR becoming ready and a branch mutation. Protect `ci/report-state` with an exact-ref access ruleset restricting creation/update/deletion to the installed App, and a separate exact-ref signed-commit/no-force-push ruleset with no App bypass. The tap's `scripts/distribution/tap.py::create_commit` demonstrates the expected OID and separate signature/author checks. [GitHub signed branch commit](https://docs.github.com/en/graphql/reference/commits#createcommitonbranch) · [Ruleset restrictions](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets)
12. **Specify one safe replay and write protocol.** The reporter workflow `.github/workflows/os-failure-reports.yml` listens to `Evidence ingestion` completion regardless of conclusion. Its dispatch inputs are `mode` (`preview` default, `reconcile`, `resume`), `environment` (`all` default, `windows-latest`, `wsl2-ubuntu`), `head` (optional preview-only main ancestor including main itself), and `closed_pr` (positive decimal ID required only for resume). Resume requires a single environment. Expose `failure-report evaluate --event-file FILE --repo PATH --out DIR` as the trusted workflow's evaluation entry point. It validates the event envelope and produces versioned `proposal.json` for eligible delivery plus the summary and reports. `preview` is the public read-only CLI and accepts no publication inputs. `reconcile`/automatic evaluate current main, both environments by default. Use one workflow concurrency group for all reporting invocations, `queue: max`, to serialize both environments and retain pending resume requests. It is the single lane for each environment and protects the shared state branch. Manual recovery for missing run refs is a new `evidence-ingest.yml` dispatch with `source_run_id` and `source_attempt`, trusted main only, using the same protected import and receipt path without scheduling CI. Its completion wakes the same reporter. Replays and automatic processing always re-enumerate; they keep summaries for failed/unattributed or suppressed work, including manual recovery after a rejected queue request. [GitHub concurrency](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency)
13. **Use strict input boundaries and skip the spike.** The spec assigns runtime evidence for the read path to the one post-review pinned preview. There is no performance spike, no additional OS timing run, and no repeat of the prerequisite's latency measurement. The current checkout reports `notes` and lacks `.github/ci/evidence-client-pin.json`. Use fixtures for all implementation checkpoints, and ship the deployment runbook and preview command. A live invocation checks the authority through `scripts/ci/evidence_client.py authority`, stops before report reads and writes under `notes` or `paused`, and exposes missing credentials/binary capabilities by their names. Production enablement remains a deployment operation after review, outside every implementation phase. Advertise the run-record, source-receipt, and report-proposal formats at version 1 and the post-merge record at version 2 through `main.rs::compatibility_document` under `introduced`. Run the new hosted and workflow entry points through the existing pinned-client installer. Gate the new invocations on the requisite compatibility members. Continue existing cell ingestion and certification without the reporter extension under an older trusted pin, with a named diagnostic. Use `evidence-client-bootstrap.yml`, `distribute-binaries.yml`, and the R2 deployment runbook for that asset/pin update.

### Wave 1

- [x] Specify record schemas
  - Own canonical run-document types in `evidence-client/lib/src/run_records/contracts.rs`, key construction in `keys.rs`, and version declarations in `docs/cicd/schema-versions.md`. Freeze fixture bytes for both post-merge versions against the prerequisite's admission, plan and slice bindings. Use `canonical::load_strict` and `contracts::Fields`. Declare the v2 producer shape from Rules 3–5 and keep v1 readers conservative.
  - Publish in-code fixture builders for the typed contracts so the producer and importer tasks use the same edge cases. Keep absence of a phase prerequisite visible in the implementation log, with synthetic fixture entry points available throughout.

### Wave 2

- [x] Classify build stages
  - Own `scripts/ci-build-archive.rs`, its focused archive tests, the producer/upload glue in `ci.yml` and `scripts/ci/artifacts/{produce,publish}.cjs`, and the prerequisite's `scripts/ci/post_merge_report.py`. Emit v2 stages and archive links from the real producer artifacts. Maintain one row for each planned build including skipped, canceled, unavailable or failed jobs, and preserve actual producer for Linux archives consumed by WSL2.
  - Prove compile, archive creation, preflight, upload, cancellation, successful build and compatible archive reuse with typed fixtures. Check source attempt/job selection for retained outputs, an admitted head newer than the trigger, and a malformed or mismatched build fragment. Ensure failed producer conclusions still reach existing gates.
- [x] Store admitted attempts
  - Own `run_records/storage.rs`, exact-attempt ingestion changes in `lib/src/hosted.rs` and `cli/src/hosted.rs`, plus protected `evidence-ingest.yml` replay/receipt wiring. Extend the existing exact-attempt ingestion command with `--source-receipt-out FILE` and run-record status in its structured result. The flag opts the protected workflow into run-record writes and is mutually exclusive with `--recent`; other hosted ingestion callers retain their existing write scope. Keep receipt upload independent of successful R2 writes and preserve existing collection/certification handling. Use a protected job for all R2 writes; the receipt job uses run/artifact reads only.
  - Test identical duplicate and conflicting immutable puts, replay after each interrupted step, a failed run with a plan but no cell evidence, no-plan and no-admission attempts, wrong repository or artifact attempt, and unknown versions. Verify `retention.rs` only scans its existing delete candidates and a representative sweep preserves new keys. Add the new prefixes, exact-size accounting and read/list operation counts to evidence storage operations documentation and the existing storage budget/inventory path.
- [x] Preserve anchor history
  - Own `anchors.rs` and the historical-certification helper. Verify source bindings against `AnchorEnvelope`, the stored plan, canonical contract and evaluated ancestry before use. Keep the live anchor pointer's schema and certification eligibility intact. Test moving pointers, a failed pointer CAS, an idempotent historical write, absent historical certification and attempted substitution. Only a pointer citation from the validated canonical plan makes the corresponding durable certification relevant.

**Checkpoint.** Exact-attempt fixtures prove that two source attempts sharing an admitted head remain distinguishable, that a Linux compile failure linked to WSL2 survives artifact expiry, and that a partial ingestion can be repaired by replay without an extra CI run. No writer credential is needed to exercise this contract.

## Phase 2 — Reconcile and render findings

### Wave 3

- [x] Project qualified observations
  - Own `qualification/{mod,resolve,lookup}.rs` and share verified attachment/retained-index reads with the reporting reader. Implement Rule 8 without widening pass qualification or changing the public verify output. Reuse `qualification/lineage.rs` and `supersedes` for applicability and ordering. Test v8 inherited proof, exact-tree versus narrowed proof, conflicting retries, metadata with expired attachments, index swaps and unavailable Git ancestry.
- [x] Validate report inputs
  - Own `failure_reports/{junit,threshold}.rs` and the `slow-tests.rs` threshold call site. Add the `quick-xml` 0.38 and `toml` 1.0 dependencies already used by repo-deps to evidence-client's library and record the changes in the dependency docs. Keep the existing slow log format and commands. Add cases for the exact threshold boundary, finite timing, completed failed test timing, skip and setup handling, changed config and strict XML errors. Exercise their public result in Wave 4.
- [x] Render report text
  - Own `failure_reports/render.rs`. Produce a `kind: fix` Markdown spec with an explicit human implementation notes section outside generated content, the dedicated comment body, a job summary and per-environment preview artifacts. Separate active, resolved, no-longer-applicable and unverified sections. Render a whole-environment green statement only for proven required coverage with zero active findings. Report complete scoped emptiness using the spec's scoped wording.
  - Strip ANSI/OSC and control characters, normalize line endings, cap each diagnostic at 20 lines and 4 KiB after sanitization without splitting UTF-8, and visibly mark truncation. Render evidence strings as inert text by escaping Markdown, HTML, tables, workflow expression and Darkmatter composition syntax and preventing mentions. Construct links from verified repository/run/job IDs and validated keys/digests. Allow only validated GitHub links and evidence key/digest citations. Redact supplied secret values, URL queries, authentication headers, and recognized credential formats before persisting any excerpt. Summarize a diagnostic with the structured failure class and source link when its free text cannot be safely published. Keep raw diagnostics in the existing evidence locations. Emit plain files and pass paths/typed metadata through workflow interfaces. Set preview artifact retention to 30 days. Keep the complete bounded report in the artifact and cap the GitHub comment at 60 KiB, keeping counts, coverage status and the artifact link when the complete view overflows.

### Wave 4

- [x] Reconcile pinned evidence
  - Own `failure_reports/{mod,discovery,reconcile}.rs` and CLI `failure-report preview`. Implement the Rules 6–10 discovery, read set, state transitions and output. Preserve data from every independently validated plan and attempt and report failed producers separately from infrastructure or coverage gaps. Ingest failures before planning are attributed run events with no plan proof.
  - Fold attempts into first-observed minimal sets, current evidence, and retained resolution/recurrence records. Per-kind state distinguishes unresolved test/build failures, conflicts and slow cases from unverified, resolved and removed. Include durable evidence locations, verifier decisions and thresholds. Verify that an older notification discovers a later admitted attempt, overlapping plans cannot hide an omitted failing cell, a scoped pass cannot close unrelated work, and an accepted gap never makes the environment green.
  - Implement public fixture tests under `evidence-client/lib/tests/l1` and CLI wiring tests under `evidence-client/cli/tests/l1`, registered in their consolidated entry points. Read fixtures through the repo's recognized test-input forms.

### Input robustness

For each loader below, an invalid shape yields a located error or unverified item at the public read boundary. Invalid input runs nothing, publishes no conclusion derived from it, and cannot erase an existing finding. The verified subset of an otherwise incomplete evaluation remains usable. Start each table-driven group from one unchanged real-tool fixture and mutate one field or document shape per case. Exercise each shared validator once, then use a control and one invalid case per consuming field to check wiring.

- **Strict JSON objects.** Cover admission, receipt, manifest/index entries, both run-record generations, v8 coverage and publication/delivery state with shared validators for version/enums, positive IDs, text/commit/digest values, nested objects, and typed unique lists. Required scalars get omitted, null, wrong whole type and empty-string cases where applicable. Lists get omitted, null, wrong whole type, mixed and all-invalid elements, empty, duplicate identity and cross-reference cases. Explicit planned/cell/build lists may be empty only where they describe zero members and match the verified plan. A zero-cell plan alone gives zero pass credit. For v2 nullable fields use explicit null for declared unknown plan, diagnostics, duration/evidence, or unavailable provenance and require their matching reason/disposition. Absent field remains error. Missing state at a verified missing file/ref invokes recovery. An existing null, empty or malformed state document is corrupt state and cannot authorize a fresh episode without reconstruction. An initial state permits empty history, with an explicit null pending delivery. Validate pending stage, typed IDs and digests, state Git paths/refs, and the versions of all transported proposals. Test duplicate JSON keys and trailing garbage once through the strict loader; test unknown schema versions at the dispatch boundary.
- **Nextest TOML.** Accept a duration string and the table with an explicit string `period`. A missing, empty or mistyped default profile, timeout or period is a located unavailable threshold. Test duplicate declarations, trailing invalid TOML and the legal inline-table form at the pinned-head public preview boundary. A threshold error leaves qualified failures reportable.
- **JUnit XML.** Require a single complete Nextest root, unique binary/test identities and consistent nesting. Test duplicate attributes/identities, a truncated report, trailing content or a second root, skipped and empty cases, escaped names and CDATA diagnostics. The one field exception is time: missing, empty, negative, nonnumeric and nonfinite durations mean unknown timing while valid test outcome evidence remains available. Zero is valid. An absent or malformed identity/coverage link cannot confirm a named test.
- Check all new load-bearing parse paths for `#[serde(default)]`, conflating `Option<T>`, `filter_map` on typed fields, `unwrap_or_default()` and swallowed `.ok()` results. Use one CLI control and one malformed fixture per loader to verify wiring, located errors, and zero downstream execution/publication.

**Checkpoint.** The Rust public reader reproduces each evidence-to-report acceptance case from frozen evidence. Save one Windows and one WSL2 independent preview artifact for final review. Prove distinct outcomes for a complete empty scope and a completely proven environment.

## Phase 3 — Deliver and protect ownership

### Wave 5

- [x] Implement episode delivery
  - Own `failure_reports/delivery.rs` and its fake forge tests. Read actual PR state by repository, reserved head, base and signed genesis. Read every exact candidate and page before interpreting absence. Use `reserved → spec-verified → draft-verified → comment-verified → complete` for pending intent. Persist each verified boundary with state CAS. Store the intended finding history and digests with pending intent so a restarted reconciler can locate prior results and can replace stale pending content with a freshly verified decision. Recheck main, authority, enablement, all consulted versions and discovery and the live PR before publication. State CAS races restart from the latest state and observe the same acceptance guard. A CAS conflict or uncertain write counts toward that cap. A new actionable episode requires a verified absent/suppressed-and-resumed predecessor or a confirmed merge. Apply the two-round cap to moving inputs and write-safe conflict recovery.
  - After a lost create response, search the exact reserved ref, PR head/base and comment marker under the expected identities before retrying. A verified ref at the exact expected base with no spec and no associated PR permits the pending first commit. An unexpected commit or ambiguous PR/comment identity produces a summary and keeps pending state. Read signed state-branch history and verify corresponding report genesis and PR association to reconstruct a missing document. Use referenced R2 evidence and retained history to recover findings; ambiguous or incomplete branch/PR discovery cannot authorize a new episode. An unsigned or wrong-author result never authorizes the next mutation.
  - Observe ready state, edits or human commits as sticky handoff and keep all subsequent updates in the comment. A refresh for an already-open episode publishes status, including resolution or incomplete coverage, even with zero active findings. Incomplete coverage alone produces a summary and never opens a new PR. Publish the first comment through the same path. Never close, reopen, merge, mark ready, push a fix, or move its spec. A closed-unmerged PR suppresses replacements until an explicit matching resume, which releases suppression for one new actionable episode. Persist the consumed resume against the previous episode before creating a replacement. With no actionable work, save the resume and wait for evidence to establish actionable work. A merge ends the episode. Continue showing suppressed findings in summaries. A repeat completed delivery with the same head, evidence and report produces zero state, branch or comment writes. Ignore transient artifact URLs when testing semantic equality; keep the currently posted artifact link and show its labeled 30-day expiration plus the preview command. Derive the exact expiration from the upload time and the configured retention. Create a fresh preview artifact for every evaluation even when no comment needs a write.
- [x] Bind forge mutations
  - Own `evidence-client/cli/src/{forge,failure_reports,main}.rs` mutation transport changes. Extend existing GitHub REST/GraphQL transport in Rust and authorized workflow-only command `failure-report publish --proposal FILE`. Validate URL/path segments and payloads in-process. Create refs only at the reserved main base, perform signed CAS with App identity for state and generated spec, verify draft creation using the App token, and read/create/edit only the matching issue comment with the workflow token. Use the REST issue-comment endpoint with the dedicated workflow token, consistent with the existing forge reader. Authenticated queries and readback prove write results. GitHub does not provide a transactional PR/branch/comment write. Revalidate before each outward mutation and converge using pending intent and live ref/PR/comment identities. [GitHub comments API](https://docs.github.com/en/rest/issues/comments) · [GitHub PR API](https://docs.github.com/en/rest/pulls/pulls)

### Wave 6

- [x] Wire trusted workflow
  - Add `.github/workflows/os-failure-reports.yml` and localized assertions in `tools/test-toolkit/tests/ci_workflow_contracts.rs`. Use a trusted default-branch checkout with no persisted credentials, a pinned evidence client and full Git object history. Refuse foreign refs/forks and keep the dispatch input/data in validated CLI arguments and files. Use one evaluation job with `actions: read`, `contents: read`, and `pull-requests: read`. It produces reviewable proposal/preview artifacts and a run summary. Keep failed sources visible even when no publication job runs.
  - Use a distinct publication job after trusted evaluation, with the read-only R2 variables and narrowly scoped GitHub workflow permissions (`actions: read`, `contents: read`, `pull-requests: write`). First run `failure-report check-publication --proposal FILE` with read credentials to validate proposal/read-set bindings, reload live state and current main, and enforce the trusted job's enable variable and authorized event/mode. The mutation command repeats those checks using trusted runtime inputs before each write. Mint the repository-scoped App token with `actions/create-github-app-token` only after that check, grant it Contents/PR write, and pass it only to the mutation step. Recheck before the first write and use the bounded refresh protocol when inputs move. Report disabled publication as read-only evaluation, and reject a disabled resume. A preview never reaches this job. Restrict invocation to this workflow's exact proposal artifact and schema/digest, never an artifact from the source CI run. Use separate per-environment outcomes in the summary even after a failure for one. Keep producer statuses, `ci-gate` dependencies, environment selection and release workflows outside the feature's authority.
### Wave 7

- [x] Rehearse recovery races
  - Extend the in-process fake forge and temporary Git fixture for duplicate wakeups, two competing publishers, stale proposals, missing/deleted state, unexpected ref content, rejected signatures/permissions, human edits and draft transition, and lost responses at every outward mutation. Assert one draft per environment, one comment, expected-head CAS and verified App signature and workflow comment authorship, unchanged PR body and human notes/code. Cover manual recovery of an unfinished ingestion reference and explicit resume after closure, then merge and regression. Render adversarial diagnostic data through the full workflow proposal path and verify that output stays inert.
  - Verify notification on ingestion success, failure and cancellation; missing or spoofed receipt; replay of older CI attempt admitted at current main; ignored full dispatch; disabled publication; stale refresh; and pinned preview with zero writes. Exercise the unchanged semantic report with an expired old preview link and verify that local regeneration remains available.

**Checkpoint.** Run a credential-free end-to-end rehearsal for both environments using the public CLI and fake R2 and GitHub services. The same fixture proves that coverage interruptions remain visible, changed findings refresh comment content without an additional branch commit, and existing developer changes survive.

## Phase 4 — Verify and document operation

### Wave 8

- [x] Document report operation
  - Update `docs/topics/ci-cd.md`, `docs/cicd/evidence-ingestion.md`, `docs/cicd/schema-versions.md`, and add `docs/cicd/os-failure-reports.md`. Update the evidence-client overview, CLI, storage, qualification and operations docs, `docs/dependencies.md` and `evidence-client/docs/dependencies.md`, `evidence-client/README.md`, and the ingestion/CI guidance in `.claude/skills/rust-devops/SKILL.md`. Keep canonical behavior in the docs and use an ingestion-to-delivery Mermaid diagram. Document inherited boundaries, partial proof, retention/cost, supported versions, and the branch/comment ownership model. Document `gh workflow run os-failure-reports.yml --ref main -f mode=preview -f head=SHA`, `gh workflow run os-failure-reports.yml --ref main -f mode=reconcile`, `gh workflow run evidence-ingest.yml --ref main -f source_run_id=ID -f source_attempt=N`, and `gh workflow run os-failure-reports.yml --ref main -f mode=resume -f environment=ENV -f closed_pr=NUMBER`. Include local preview and how to apply generated content while preserving human notes. Evidence-client has no caller skill directory, so document the CLI in its docs.
  - Document the after-review rollout in order: verify scoped CI producers and R2 authority, install the feature App and state-branch ruleset, ship the trusted binary/pin and workflow on main, dispatch one pinned preview against live R2, then enable publication with `OS_FAILURE_REPORTS_ENABLED=true`. The preview verifies actual receipt/plan/record reads, byte and operation counts, and readable output without Git/PR writes. An unavailable live prerequisite produces a named deployment diagnostic. The implementation team finishes the credential-free checkpoint and moves on to final review without any of these operations.
### Wave 9

- [x] Check scoped contracts
  - Run `just test evidence-client evidence-client-cli repo-deps test-toolkit`, `just -d evidence-client lint`, `just -d tools/test-toolkit lint`, `cargo clippy --locked -p repo-deps --all-targets -- -D warnings`, `python3 scripts/ci/suite_runner.py test_post_merge_report.py`, and `git diff --check`. Run the new and existing scoped CI workflow/schema tests through test-toolkit's L1 suite, run `node --test scripts/ci/artifacts/produce.test.cjs scripts/ci/artifacts/publish.test.cjs`, and use `python3 scripts/ci/suite_runner.py test_build_status.py` for status compatibility. Prove a report-only diff through the planner fixture yields no cells except a declared test input, and run a code-fix control showing ordinary policy applies. Preserve existing release verifier outputs, CI authority branches and blocking job outcomes. Use qualifying evidence for required OS coverage and run only missing affected cells through the repo's authorized paths. Do not dispatch a full matrix for this rehearsal or run a live writer.
  - Check version constants, documented payloads, pinned-binary command compatibility, default-branch fencing and the absence of reporter-side R2 writes, secrets or gate edges. Record exact checks and environments in the implementation log, along with producer corrections, preview paths, and deployment receipts still outstanding.

**Checkpoint.** Deliver the implementation and rehearsal results for post-implementation review. Include the sample rendered reports, runbook, scope and permission checks, and the live pinned-preview command. Leave the feature in its active directory.