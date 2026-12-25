---
kind: plan
total_phases: 5
created: 2026-11-19
status: planned
phase: 6
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
- evidence-client/lib/src/run_records.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/document.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/cli/src/actions.rs
- evidence-client/lib/tests/l1/run_records.rs
- evidence-client/lib/tests/l1/common/stub_forge.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/qualification.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/tests/fixtures/run-records/binding-v1.json
- evidence-client/tests/fixtures/run-records/attempt-jobs-page.json
- scripts/Cargo.toml
- scripts/ci-rollup.rs
- scripts/ci-rollup-tests.rs
- scripts/ci/affected_scope.py
- scripts/ci/schema.py
- scripts/ci/seed.py
- scripts/ci/local_evidence.py
- scripts/ci/post_merge_report.py
- scripts/ci/test_post_merge_report.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_schema.py
- scripts/ci/test_seed.py
- scripts/ci/test_local_evidence.py
- scripts/ci/fixtures/run-records/admission-v1.json
- scripts/ci/fixtures/seed/schedule-windows-wsl2-projection.json
- .github/ci/schemas/contract.json
- justfile
docs_updated_during_phase_1:
- evidence-client/docs/cli.md
- evidence-client/docs/qualification.md
- docs/cicd/schema-versions.md
- docs/cicd/release-planning.md
- docs/topics/ci-cd.md
- .github/ci/schemas/README.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
- .claude/skills/rust-devops/ci-cd.md
packages:
- evidence-client
- evidence-client-cli
- repo-deps
- test-toolkit
source_files_during_phase_2:
- .github/workflows/ci.yml
- .github/workflows/_area-ci.yml
- .github/workflows/_package-ci.yml
- .github/workflows/_wsl-ci.yml
- .github/workflows/ci-infra-retry.yml
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/run_records.rs
- evidence-client/lib/tests/l1/hosted.rs
- scripts/Cargo.toml
- scripts/ci/affected_scope.py
- scripts/ci/artifact_binding.py
- scripts/ci/artifacts/produce.cjs
- scripts/ci/artifacts/produce.test.cjs
- scripts/ci/artifacts/publish.cjs
- scripts/ci/artifacts/publish.test.cjs
- scripts/ci/post_merge_report.py
- scripts/ci/runner_loss.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_artifact_binding.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_post_merge_report.py
- scripts/ci/test_runner_loss.py
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_2:
- docs/topics/ci-cd.md
- .github/ci/README.md
- evidence-client/docs/hosted.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_3:
- .github/workflows/ci.yml
- .github/workflows/evidence-ingest.yml
- .github/ci/schemas/contract.json
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/certify.rs
- evidence-client/lib/src/anchors/evaluate.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/cli/src/maintenance.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/certify_attempt.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/replay.rs
- scripts/ci/affected_scope.py
- scripts/ci/artifact_binding.py
- scripts/ci/post_merge_report.py
- scripts/ci/reuse_validation.py
- scripts/ci/schema.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_post_merge_report.py
- scripts/ci/test_reuse_validation.py
- scripts/ci/test_schema.py
- scripts/ci/fixtures/run-records/plan-push-full.json
- scripts/ci/fixtures/run-records/plan-push-inherited.json
- scripts/ci/fixtures/run-records/plan-push-mixed.json
- scripts/ci/fixtures/run-records/post-merge-record-v1.json
- scripts/ci/fixtures/run-records/slice-mixed-alpha/ci-results-alpha.json
- scripts/ci/fixtures/run-records/slice-mixed-alpha/coverage-proof.json
- scripts/ci/fixtures/run-records/replay/accepted-cells.json
- scripts/ci/fixtures/run-records/replay/resolved-plan.json
- scripts/ci/fixtures/run-records/replay/post-merge-record-delayed-admission.json
- scripts/ci/fixtures/run-records/replay/post-merge-record-lost-runner-retry.json
- scripts/ci/fixtures/run-records/replay/post-merge-record-partial-rerun.json
- scripts/ci/fixtures/run-records/replay/delayed-admission/
- scripts/ci/fixtures/run-records/replay/lost-runner-retry/
- scripts/ci/fixtures/run-records/replay/partial-rerun/
- scripts/ci/fixtures/run-records/replay/pre-post-race/
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_3:
- evidence-client/docs/cli.md
- docs/topics/ci-cd.md
- .github/ci/README.md
docs_created_during_phase_3:
- scripts/ci/fixtures/run-records/replay/README.md
skills_files_updated_during_phase_3:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_4:
- .github/workflows/evidence-store-demo.yml
docs_updated_during_phase_4:
- CLAUDE.md
- .github/ci/README.md
- .github/ci/schemas/README.md
- docs/topics/ci-cd.md
- docs/cicd/evidence.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/schema-versions.md
- evidence-client/docs/anchors.md
- evidence-client/docs/cli.md
- evidence-client/README.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
- .claude/skills/rust-devops/ci-cd.md
- .claude/skills/os/SKILL.md
- .claude/skills/os/ci-evidence.md
- .claude/skills/os/ci-runners.md
- .claude/skills/os/wsl.md
source_files_during_phase_5:
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/tests/l1/generations.rs
docs_updated_during_phase_5:
- .github/ci/schemas/README.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5: []
source_code:
- evidence-client/lib/src/run_records.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/document.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/cli/src/actions.rs
- evidence-client/lib/tests/l1/run_records.rs
- evidence-client/lib/tests/l1/common/stub_forge.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/qualification.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/tests/fixtures/run-records/binding-v1.json
- evidence-client/tests/fixtures/run-records/attempt-jobs-page.json
- scripts/Cargo.toml
- scripts/ci-rollup.rs
- scripts/ci-rollup-tests.rs
- scripts/ci/affected_scope.py
- scripts/ci/schema.py
- scripts/ci/seed.py
- scripts/ci/local_evidence.py
- scripts/ci/post_merge_report.py
- scripts/ci/test_post_merge_report.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_schema.py
- scripts/ci/test_seed.py
- scripts/ci/test_local_evidence.py
- scripts/ci/fixtures/run-records/admission-v1.json
- scripts/ci/fixtures/seed/schedule-windows-wsl2-projection.json
- .github/ci/schemas/contract.json
- justfile
- .github/workflows/ci.yml
- .github/workflows/_area-ci.yml
- .github/workflows/_package-ci.yml
- .github/workflows/_wsl-ci.yml
- .github/workflows/ci-infra-retry.yml
- scripts/ci/artifact_binding.py
- scripts/ci/artifacts/produce.cjs
- scripts/ci/artifacts/produce.test.cjs
- scripts/ci/artifacts/publish.cjs
- scripts/ci/artifacts/publish.test.cjs
- scripts/ci/runner_loss.py
- scripts/ci/test_artifact_binding.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_runner_loss.py
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- .github/workflows/evidence-ingest.yml
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/certify.rs
- evidence-client/lib/src/anchors/evaluate.rs
- evidence-client/cli/src/maintenance.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/certify_attempt.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/replay.rs
- scripts/ci/reuse_validation.py
- scripts/ci/test_reuse_validation.py
- scripts/ci/fixtures/run-records/plan-push-full.json
- scripts/ci/fixtures/run-records/plan-push-inherited.json
- scripts/ci/fixtures/run-records/plan-push-mixed.json
- scripts/ci/fixtures/run-records/post-merge-record-v1.json
- scripts/ci/fixtures/run-records/slice-mixed-alpha/ci-results-alpha.json
- scripts/ci/fixtures/run-records/slice-mixed-alpha/coverage-proof.json
- scripts/ci/fixtures/run-records/replay/accepted-cells.json
- scripts/ci/fixtures/run-records/replay/resolved-plan.json
- scripts/ci/fixtures/run-records/replay/post-merge-record-delayed-admission.json
- scripts/ci/fixtures/run-records/replay/post-merge-record-lost-runner-retry.json
- scripts/ci/fixtures/run-records/replay/post-merge-record-partial-rerun.json
- scripts/ci/fixtures/run-records/replay/delayed-admission/
- scripts/ci/fixtures/run-records/replay/lost-runner-retry/
- scripts/ci/fixtures/run-records/replay/partial-rerun/
- scripts/ci/fixtures/run-records/replay/pre-post-race/
- .github/workflows/evidence-store-demo.yml
documentation:
- evidence-client/docs/cli.md
- evidence-client/docs/qualification.md
- docs/cicd/schema-versions.md
- docs/cicd/release-planning.md
- docs/topics/ci-cd.md
- .github/ci/schemas/README.md
- .claude/skills/rust-devops/ci-cd.md
- .github/ci/README.md
- evidence-client/docs/hosted.md
- scripts/ci/fixtures/run-records/replay/README.md
- CLAUDE.md
- docs/cicd/evidence.md
- docs/cicd/evidence-ingestion.md
- evidence-client/docs/anchors.md
- evidence-client/README.md
- .claude/skills/os/SKILL.md
- .claude/skills/os/ci-evidence.md
- .claude/skills/os/ci-runners.md
- .claude/skills/os/wsl.md
implemented: true
completed_phase: 5
---

# Merge-triggered OS runs implementation plan

## Summary and Definition of Done

Complete the post-merge lane inside Continuous integration. Each main push and scoped manual re-check admits main's tip and plans all four environments from the evidence available at that point. The planner carries unfinished coverage forward, preserves qualified failures, and dispatches missing work at cell granularity. Protected ingestion certifies each environment from its own results and prerequisites. CI produces attempt-bound records for downstream reporting.

- Ordinary PRs and `ci:all-os` retain their existing scope. The required `ci-gate` remains a fold of blocking jobs. `mode: full` still runs the entire workspace on all environments without reuse. The CI nightly trigger and whole-PR wait are gone.
- A skipped request, stale retry, failed build, missing report, qualified failure, and approved capability gap remain distinguishable. An independently proven environment advances even when another environment fails. A canceled attempt never advances an anchor.
- Offline tests exercise dispatch, evidence, race, artifact and certification behavior. The implementation log identifies which behaviors have fixture proof and which require ordinary post-merge observation. The five phases run in order without operator intervention. Production observations follow the implementation review and merge.

## Phase 1 — Define the producer and planner contracts

### Necessary Rules

1. **Route by event and mode.** In `.github/workflows/ci.yml`, main pushes and `workflow_dispatch` on `refs/heads/main` with `mode: recheck` share `ci-post-merge` with cancellation disabled. Declare an enumerated input with `recheck` as default and `full` as the second value. A re-check targeting another ref fails admission with a diagnostic directing the caller to main. Full dispatch retains its event revision, full scope, branch concurrency and `measure-compiler-work` input. PR concurrency stays per ref. Keep actual event names in GitHub facts, carry `mode` as `push` or `recheck` in scoped artifacts, and use planner event `push` for both scoped modes. The event table already puts all four environments on `push`. Historical `schedule` stays readable in the Python and Rust contract vocabularies while its entries leave the live table. The table digest already invalidates affected old anchors safely.

2. **Admit before reading evidence, and plan once.** Keep the job ID `validation`, rename its display name to `Admit CI request`, and expose `head`, `mode`, `authority` and `admission_attempt`. Its first scoped work resolves main through the existing GitHub ref API and uploads admission before checkout and authority resolution. Remove its `reuse` step and outputs, the receipt upload in `scope`, `PROVEN_BY_PULL_REQUEST`, the `--proven-event` call, the reused-PR summaries and the `REUSED` bypass in `permission-scope`. The permission report keeps using the original event delta and base checker, including on pushes. Retain historical qualification and receipt tooling used by frozen tests. Downstream checkout and build references continue to originate at `validation.outputs.head` and then `scope.outputs.head`. Use scoped mode as the routing predicate.

3. **Carry forward even before R2 activation.** For a scoped run use zero base, and resolve from the R2 anchors for `--event push`. Attempt bounded recovery of completed CI artifacts before promotion on both scoped modes, using the existing `hosted ingest --recent 20` path. Keep promotion's full candidate inventory separate from the single execution plan. Read anchors after promotion. Represent a failed anchor command or unavailable authority with a validated full-recovery row for each environment scheduled on push. Keep valid rows from a successful anchor read alongside its individual fallback rows. Construct full-recovery rows from `schema.ANCHOR_INPUT_ENTRY_FIELDS` with `mode: full`, `source.kind: none`, null anchor/source identifiers and covered cells, and existing `api-failure` or policy reasons. Use the same anchored planner path for these rows so `required_cells` records coverage even during a fallback. `coverage_anchor_groups` already validates and groups these rows. `notes` uses the existing per-cell note verifier after full selection. `paused` lends neither anchors nor observations. A push diff and a whole-run PR receipt cannot safely cover work from a replaced request. Keep the scope receipt path for ordinary PRs only. Remove `certify-nightly` and the two schedule-only note recovery steps in `ci.yml`. Notes publication still serves push and scoped re-check. Git-note certification ends when the schedule is removed.

4. **Read R2's inbox through its verifier.** The checkout has R2 qualification and hosted recovery, but no implementation of `planning-reads-inbox` yet. Use the existing `evidence-client verify --output json` main-scope path for both the inherited-cell probe and the selection overlay. The R2 feature extends that path to read open submissions before the bucket under its approved trust and lineage rules. Certification uses the durable-only evaluation path. Tests here inject qualifying inbox decisions and an in-memory store, including a pending submission that cannot certify. The implementation can be rehearsed before the production pin, inbox and R2 activation are live. R2 owns submission processing, the production pin and activation.

5. **Project a typed disposition from the resolver.** Use `qualification/resolve.rs` where surviving pass/fail outcomes and source identifiers are available. Extend the decision's existing optional per-cell output with `blocking_evidence` containing `kind` (`failure` or `conflict`), `reason`, and `references` (unique `{identifier, source}` objects ordered by the existing resolver's survivor order, with full identifiers and existing source references). Emit it after matching cell input identity and whole versus narrowed selection. Keep the old `blocked` and `accepted` projections for live and frozen callers. A dependent-compiling check keeps executing unless the verifier has qualifying failure of that very check contract. A failed L1 must not suppress the check as a separate cell. The frozen notes verifier already groups qualified survivors in `local_evidence.py::blocking_evidence`; expose the same typed data from that branch of the existing resolver through an opt-in decision output, retaining its default legacy CLI output. No reason-text parsing or new evidence-qualification algorithm belongs in the planner.

6. **Overlay decisions on the selected plan.** Add `--blocking-evidence FILE` to `affected_scope.py --apply-to`, and apply only on scoped calls from `ci.yml`. Use a sorted unique array keyed by package, environment and gate. Set a conclusive failure cell to `state: known-failure`, `execution: omit`, with `blocking_evidence`. Carry conflict on the executing cell using the same field. Use the existing accepted pass projection and preserve approved gaps. The inherited blocker probe still reopens failures and conflicts, and reopens inheritance on verifier unavailability. An empty accepted array with blocking entries must still run the overlay. Recompute `prune_build_records`, `attach_rows` and `outcome_fields`; preserve audit routing for areas with only non-executing failures. The rollup's `PlanCell` and expected-cell construction, the test and command result assembly paths, and `verdict` project a known failure as existing result state `FAIL` with a reference and meaningful reason. It owes no producer completion and cannot be excused by a skip baseline. A conflict with a fresh passing result still needs the durable verifier to accept the resolution. The manual re-check keeps same-input failure visible under the scoped rule. A full dispatch supplies the explicit execution path.

7. **Version the changed plan.** Use resolved-plan version 8 because the cell state vocabulary changes. Move `scripts/ci/schema.py`, its generated `.github/ci/schemas/contract.json`, the constants and guards in `scripts/ci-rollup.rs`, `tools/test-toolkit/src/archive_guard.rs`, `evidence-client/lib/src/contracts.rs`, and the live pre-push fixtures and stub listed in `docs/cicd/schema-versions.md`. The evidence client's `qualification/plan.rs` accepts historical v7 for hosted recovery and stored anchor verification using its old vocabulary and accepts v8 with the new disposition rules. Leave frozen historical fixture bytes and receipt versions intact. Existing result state and evidence fields can express the observed failure without a new result state. Bind slices using an external artifact manifest, leaving the generic result document at v5.

8. **Define admission v1.** The file is `admission.json` in logical artifact `ci-admission`, physically `ci-admission-<attempt>`. Required fields are `kind: ci_admission`, `schema_version: 1`, `repository`, `repository_id`, `workflow_path`, `run_id`, `attempt`, `event`, `mode`, `triggering_head`, `admitted_head`, and `admitted_at` (UTC RFC 3339). GitHub's trigger SHA supplies `triggering_head` and may differ from the admission. Check same repository and head repository, workflow path, main branch, event/mode pairing, specific run attempt, and full commit IDs. Use the evidence client's `hosted.rs::main_history`, `tested_head` and `github_tree` checks to require trigger ≤ admitted ≤ verified main, and exact plan head with verified Git tree. GitHub's artifact metadata identifies the triggering run; the admitted head comes from the validated document and plan.

9. **Bind attempt artifacts and retained outputs.** For scoped runs, use physical names `ci-resolved-plan-<scope_attempt>`, `ci-scope-<scope_attempt>`, `ci-results-<slug>-<audit_attempt>` and `ci-post-merge-record-<attempt>`. Keep logical JSON member names, and pass selected plan/scope names as reusable workflow inputs through `_area-ci.yml`, `_package-ci.yml`, `_wsl-ci.yml` and the build, preflight and reporting callers in `ci.yml`. Historical PR/full artifact names and default inputs remain the same. Each area slice carries a sibling `binding.json` with version 1, run ID, source attempt, admitted head, area and exact plan SHA-256 and a SHA-256 for each linked JSON member. Reuse an earlier admission, plan, result or producer artifact only when the exact-attempt job facts show that job was retained and the artifact validates against the same admitted head and plan, or the producer's existing completion/content bindings prove the same cell and inputs. Current authoritative artifacts win. Missing or malformed current work cannot fall back to a stale result from a job that ran again. Resolve scoped plan names inside `hosted.rs::collect_run/plan_of` as well as certification, otherwise successfully executed cells would never reach R2. Preserve package-level evidence identity and existing logical producer names. Use the current-attempt artifact service first and the run-wide artifact ID lookup for validated retained jobs, as `_area-ci.yml` already does for retained results. For scoped status and build artifacts carrying no attempt, add a sibling `binding.json` with the run ID, attempt, admitted head, exact plan digest, logical artifact name and producer job ID. Use the documented attempt jobs endpoint to establish current versus retained source jobs and validate bindings before accepting bytes. Ambiguous names or multiple matching source artifacts are unavailable. Preserve version and member names of the existing status documents. The protected reader uses the same exact-attempt selection for observations, completion, build statuses and slices.

10. **Retry through admission.** Keep `ci-infra-retry.yml`, `runner_loss.py::should_rerun` and the attempt-1/all-failed-producers-lost rule. PR and positively identified full-dispatch retries keep the failed-jobs endpoint. Identify full dispatch from the admission job's explicit `mode-full` step in the exact-attempt GitHub job facts. A dispatch with missing mode evidence declines automatic retry instead of being mistaken for full. For a scoped retry, read and validate the versioned admission against GitHub run and job facts, then compare main immediately before POST. Use the admitted SHA, never the triggering SHA as a substitute. Without a trusted admitted SHA, decline and leave recovery to the next push or re-check. For current scoped runs use `POST /repos/{owner}/{repo}/actions/jobs/{job_id}/rerun` on the original admission job ID so GitHub reruns the admission job and its dependents. On attempt >1, admission resolves the original admission from attempt 1 and rechecks main after the run starts. On mismatch or unavailable identity, write a stale/unavailable diagnostic, emit no tested head and dispatch no coverage jobs. This is required because the failed-jobs endpoint retains successful job outputs and would bypass the fence. Fresh selection on a valid automatic retry reuses available qualified passes. Retained outputs from user-initiated partial reruns remain reportable under Rule 9, with their actual source attempts. Their execution stays pinned to the retained plan and protected advancement still validates the admitted main ancestry.

    GitHub documents stable run SHA/ref, retained outputs and dependent job reruns. Its public concurrency documentation describes how equal workflow keys replace pending work, and does not explicitly guarantee how selective reruns enter the queue. Keep the same workflow expression. Fence execution through the pre-POST comparison and the admission check. A push between POST and admission can leave the retry stale. It emits no coverage, and coverage from displaced work carries forward at the next push or manual re-check, per `stale-retry-recovery`. Do not synthesize a new dispatch. [GitHub rerun behavior](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/re-run-workflows-and-jobs) · [Workflow concurrency](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency) · [Rerun a job REST endpoint](https://docs.github.com/en/rest/actions/workflow-runs#re-run-a-job-from-a-workflow-run)

11. **Certify from observed cells, with durability checked separately.** Add protected exact-attempt evaluation under `evidence-client/lib/src/anchors/`, wired through `maintenance.rs::anchors_certify`. Use `evidence-client anchors certify --run-id ID --attempt N --repo . --out certifications` on the active path, resolving admission and plan from GitHub. Keep an explicit legacy `--plan … --gate-result …` CLI fixture path for existing parity tests, with mutually exclusive inputs. The active CLI writes a structured per-environment outcome and emits a distinct validated-scoped-request output for the release caller. Remove `--gate-result` from the workflow. Keep the historical certification encoder and its frozen parity path. Use workflow completion and cancellation only for global validity, never the gate for coverage. An area result slice can prove a cell even when the area job fails elsewhere. Its absence blocks the cells it would prove. Add a sibling `coverage-proof.json` with `kind: ci_slice_proof`, `schema_version: 1`, a `cells` list of key, result disposition and findings codes, and a `global_findings` list, emitted by `ci-rollup` beside the result before the workflow enforces the area verdict using the same completion, governed-gap and exact-skip checks as `verdict`, keyed by the three-part cell key. Non-cell failures with ambiguous scope invalidate that slice's coverage. This uses the judgments in `ci-rollup.rs::verdict`, `completion_findings`, `policy_gap_findings` and `skip_findings` without asking the protected reader to infer proof from green text or a job label. A planned executing cell also needs a successful source producer and all plan-linked builds, with validated status and archive digest where a build is required. A Linux shared archive blocks only its consumers. Reusable coverage additionally needs a durable qualified pass under `anchors.rs::cite_evidence`; a clean slice does not supply an absent durable observation. Nonreusable executed cells use the validated completion and producer evidence. A narrowed result never creates a whole-cell contract. An accepted gap may allow the environment to advance under the currently valid coverage policy and contributes no covered cell. Every current whole-cell requirement must be accounted for by a matching inherited contract, proven whole execution/reuse, or a valid gap. For an inherited cell require its certified source and verify no current durable qualified failure or conflict supersedes it. Persist the would-be inherited candidate projection built by `inherited_blockers` (minimal `packages`, `cells` and `builds`) as `inherited_probe` on each v8 coverage anchor. Filter it to the final inherited keys and their package/build references after reopening, then bind it through the final plan digest. The protected reader checks exact key equality with `inherited_cells` and uses the same main-mode verifier for those keys with inbox disabled. This preserves the feature and build identities that a bare package/gate pair cannot qualify. At planning time record the exact certification and stored plan digests from `AnchorResolution::Anchored.envelope` in each v8 incremental source, preserving the historical source kind. At certification, validate against the current environment pointer through `anchors.rs::resolve_anchor`, matching both digests, source run ID, anchor SHA and all inherited contract entries. A missing or moved source blocks that environment for this attempt. The current pointer is mutable and the existing plan store does not preserve a history of certified envelopes. A later scoped run reads the newer source. A fully covered plan with no executions can certify. Require exactly one coverage anchor row per scheduled environment; require every whole-cell obligation recorded by the anchored planner to have exactly one coverage classification, and validate any additional selected check or narrowed cell separately. A proven narrowed result may satisfy that execution obligation while its whole-tier requirement still needs separate whole-tier proof. A missing or incomplete anchor row supplies zero authority to claim coverage. Use existing certification v1 and its cell counts. Its `audits` counts describe required slice audits for that environment and those whose required rows are valid for that environment. Project `anchors_used` back to the v1 field set by excluding `inherited_probe` and the new source digests from the encoder. The existing certification plan identity still binds the entire v8 plan. Use the same projection in `advance_anchor` reproducibility checks. Keep immutable plans and `advance_anchor` conditional writes. Attempt each environment independently and report every outcome, even after another environment is refused or its write fails.

12. **Gate protected certification and release on trusted mode.** In `evidence-ingest.yml`, keep `authority → ingest → certify → release`. Ingestion continues on ordinary completed runs. Scoped push or re-check certification runs only on the R2 path for the same-repository main workflow and validates the attempt itself. Allow evaluation after a failed or partial ingest so another environment's durable proof can still succeed. Admit release for a validated scoped request even when certification refuses coverage, using the existing reusable release job and its own all-environment authorization. For dispatch, require verified `mode: recheck` in the admitted artifact and exact-attempt facts; a `workflow_run` payload does not carry the dispatch inputs. Unadmitted, invalid and canceled attempts cannot authorize this call. Preserve historical hosted ingestion for archived schedule runs and full dispatch. Raw GitHub objects and artifacts are data throughout protected jobs.

13. **Publish observations with v1 run records.** Use `scripts/ci/post_merge_report.py` for CI production. Logical artifact `ci-post-merge-record` contains `post-merge-record.json`, with `kind: ci_post_merge_record`, `schema_version: 1`, admission identity and source attempt, GitHub attempt facts, optional exact-byte plan SHA-256 and scope attempt, `environments`, `cells`, `builds` and `latency`. For each environment record its anchor/source, selection or fallback reason and observed coverage disposition. For each cell record its key, disposition, source attempt, evidence references and available job URL. Build rows include package, build key, actual producer, target, profile, stage, result, available job URL and affected cell keys. This matches the downstream build identities in `2026-11-06-os-failure-reports` while its version 2 extension and durable R2 format remain downstream work. Use observed coverage labels `proven`, `failed`, `conflict`, `unproved`, `unavailable` and `accepted-gap` per cell, with inherited/reused/executed provenance. Record failure class `test-failure`, `build-failure`, `shared-producer-failure`, `not-executed`, or `incomplete-publication` as applicable. Reuse existing job and stage attribution in `runner_loss.py`; require a real test identity to name a test. Output null for unknown measurement or unavailable identity. Use GitHub's run creation time as the observed push request timestamp, admission time from the record and the earliest started native Windows producer or WSL2 execution job from exact-attempt jobs. Exclude the Linux archive producer from this timestamp. Record push-to-start elapsed seconds on pushes and no latency target. Dispatch reports admission and first start with a null push interval. A before-start canceled request without positive replacement facts is canceled with unknown cause. No new empirical spike is necessary.

14. **Keep storage ownership intact.** Final CI reporting is outside `ci-gate` and runs with `always()` after failed or successful work. It writes observed facts, including partial results and a missing-plan reason, without predicting durable writes. No admitted run means no admission-backed report. Provide fixtures for admitted, partial, canceled, superseded with proven replacement, and no-artifacts attempts. The downstream failure-reports feature copies validated documents and the separate minimal missing-artifact record into `rb/runs/{run_id}/{attempt}/`, makes identical replays idempotent, rejects different bytes, preserves retention and records actual certification/publication. It owns the durable schema and writer. This plan supplies the immutable CI artifacts and the observed facts that contract needs.

15. **Seed an explicit environment subset.** Add repeatable `--environment NAME` to the canonical selector, valid for explicit `--all --resolved-plan` selection and mutually exclusive with anchors, release scope, receipts and event overrides. `seed.py::resolve_plan` supplies `windows-latest` and `wsl2-ubuntu` and selects both before `Pass.__post_init__` applies `--os` or package filters. Derive the cell-less Linux producer through `producing_environments`. Keep seed Level 1 limits, profile and pinned main checks, and use the authority-aware submitter owned by R2. The selector's shape matches the former schedule's Windows/WSL2 plan without coupling the command to a workflow trigger.

### Input Robustness Matrix

Every invalid load-bearing field or invalid document produces a source and field location, launches no work on the strength of that input, and publishes no proof from it. Planning treats unavailable evidence as missing and runs the existing required work. Protected readers refuse globally invalid admission or plan data and attribute bad slices, builds or gate evidence to the environments depending on them.

- Start from one tool-produced positive fixture per loader. Exercise the full scalar and collection shape series once per shared validator, including absent, null, wrong type, one bad element, all bad elements, and empty shape wherever meaningful. For each reuse of a validator, add a positive control and one bad field. Exercise wrong version before field diagnostics, duplicate keys and trailing or invalid JSON once per strict loader. Use the Rust canonical strict JSON loader for GitHub response bodies and CI artifacts, via the existing hosted API and archive adapters. Python planner and reporter inputs use `schema.loads_strict`. YAML dispatch routing is verified via workflow contracts and actionlint.
- Verify admission identifiers, mode/event, workflow/repository, head/timestamp and attempt; plan cell disposition keys, kind, references and row uniqueness; slice binding, exact coverage keys, result, producer and build links; and GitHub run/job identity, conclusion and timestamps through the public planner overlay, report builder and protected evaluation results. Validate references against the exact source attempt before accessing them.
- Empty decision lists, zero-work cell/build lists, and zero observed starts are valid. A missing disposition on an ordinary cell preserves its existing semantics. Conflict and known failure require nonempty references. A nullable reported fact must be explicit null when the source cannot supply it, including start times and build stage/result. Missing required proof does not become an empty passing proof. An absent environment-table `events` list and an explicit empty list keep the established schedule-everywhere semantics. The table's historical null form is readable for old documents under the current contract and stays out of new configuration.
- Exercise the CLI once for successful planner overlay and protected certification wiring, plus a located bad input on each loader with no launched work or write. Run the absent/null and silent-discard smell audit from the task brief. On a review failure, list the other cells in that validator row and column.

### Wave 1

- [x] **Record contracts**
  - Add the protected Rust readers, the Python admission reader and fixture cases, with the run and attempt validation from Rules 8–9. Use the existing hosted artifact fetch, archive limits, digest binding and canonical loader. Add a stub forge plus in-memory store for later waves. Record the contract in the Phase 1 implementation log and hand it to Phase 4 for the catalog update. The retry shell consumes the same documented admission fields through a narrow strict reader in `post_merge_report.py`; bind it to GitHub metadata before the POST.
- [x] **Resolve dispositions**
  - Implement the typed failure/conflict projections in the Rust decision and existing note resolver. Cover qualifying failures, mixed survivors, ordered retry, stale/narrowed evidence, and unavailable sources. Use the projections in focused tests before wiring the planner.
- [x] **Select seed scope**
  - Add the seed selector and synthetic selection/flag tests in `test_seed.py` and `test_affected_scope.py`. Compare package/environment/gate, features/profile and WSL2 owner with a frozen pre-change schedule fixture. Update seed help and the root recipe comment.

### Sequential integration

- [x] **Resolve plan states**
  - Apply Rules 6–7 in the planner, schema mirrors and rollup. Assert no producer row for a known failure, a retained audit row, other missing cells on the same OS still dispatched, and no orphan archive demand. Test failed-state rollup for both a test and a command cell and guard the v7 recovery path.
- [x] **Emit slice proof**
  - Extend the rollup with the versioned per-cell projection used by certification. Cover missing completion, unexpected evidence, genuine failure, expired gap, files that narrow L1, and exact-skip exceptions with test-toolkit fixtures. Keep the generic slice's existing version and renderer. Coordinate edits to `ci-rollup.rs` sequentially after **Resolve plan states**.

## Phase 2 — Route scoped execution and recovery

### Wave 2

- [x] **Wire scoped lane**
  - Own `ci.yml`. Implement Rules 1–4 and switch scope to the typed overlay from Phase 1. Remove the schedule from the table in the same change. Update scope and report comments and delete the note-only nightly jobs and outputs. Keep PR/fork and full dispatch behavior and verify permission reporting still runs against the original base on PRs and direct pushes.
- [x] **Bind reusable outputs**
  - Own the reusable workflows and artifact readers. Thread plan/scope names, upload attempt-bound result/proof slices and validate retained producers as in Rule 9. Expose the common binding and proof manifests from Rules 9 and 11 for the observed reporter and protected reader. Exercise current retention and exact-attempt lookup against the documented GitHub job endpoint. [List jobs for a workflow run attempt](https://docs.github.com/en/rest/actions/workflow-jobs#list-jobs-for-a-workflow-run-attempt) Coordinate `ci.yml` input changes with **Wire scoped lane** through that task, so one agent edits the top-level workflow during this wave.
- [x] **Fence runner retries**
  - Own `ci-infra-retry.yml`, `runner_loss.py` and `test_runner_loss.py` and use the Phase 1 admission reader. Exclude the advisory record job by ID/name from retry classification. Test current admitted head with a different trigger SHA, stale head before POST, no trusted admission, non-qualifying failure, and attempt 2. Give **Wire scoped lane** the attempt-2 admission guard and its no-head/no-dispatch fixtures.

### Workflow checkpoint

- [x] **Prove queue contracts**
  - Update `tools/test-toolkit/tests/ci_workflow_contracts.rs` for dispatch modes, same group, no scheduled CI, scoped promotion/anchors ordering, no wait or PR shortcut, and stale retry fencing. Replace tests asserting legacy nightly workflow wiring. Keep historical verifier fixtures. Use three synthetic pushes with one pending replacement and separate manual cancellation, and verify anchor-based scope includes both merges at the admitted tip.

## Phase 3 — Record and certify each environment

### Wave 3

- [x] **Produce run records**
  - Implement Rule 13 in `scripts/ci/post_merge_report.py` and fixtures. Wire the `post-merge-record` job in `ci.yml` with only contents/actions read, exact-attempt facts, and try-to-report behavior after earlier failures. Cover failures before scope, before build publication, and during tests. Demonstrate source-attempt retention with mixed old and new slices, a zero-work plan, and the observed first Windows/WSL2 start.
- [x] **Evaluate environment proof**
  - Implement Rules 8–11 in the Rust evidence client and CLI, reusing the validated hosted collection seam and durability checks. Exercise mixed Windows/WSL2 outcomes, two cells within one area, a failed Linux archive with another Linux cell passing, missing/mismatched slices and builds, exact narrowed proof, canceled attempts, unresolved conflicts, pending inbox, and fully covered zero-work plans. Prove that one write error leaves the other environments independently evaluated.
- [x] **Protect workflow callers**
  - Own `evidence-ingest.yml` and the ingestion-specific workflow contracts. Apply Rule 12 and prove default-branch, same-repository and mode routing, attempt validation, invocation after partial ingestion, and the independent release call. Keep writer scopes in `evidence-operator` and keep record jobs outside `ci-gate`. Use the CLI signature in Rule 11.

### Integration checkpoint

- [x] **Replay mixed attempts**
  - Run an offline fixture through admission, planning, artifact collection, ingestion and anchor writes. Cover a delayed admission whose trigger differs, a lost-runner retry with current head, a push in the pre-POST/admission race, and an explicit partial rerun retaining successful outputs. Assert both artifact schemas and prove a stale result cannot fill a missing current result. Compare actual immutable anchor writes by environment and produce example v1 records for downstream consumer tests.

## Phase 4 — Update operating documentation

### Wave 4

- [x] **Describe recovery**
  - Update `AGENTS.md`, `CLAUDE.md`, `.github/ci/README.md`, `docs/topics/ci-cd.md`, `docs/cicd/evidence.md` and the affected rust-devops and OS skill pages. Show how to request a scoped re-check on main, run `mode: full`, seed Level 1, and recover after a superseded or lost attempt. Remove estimates tied to the retired CI schedule from current guidance and keep historical measurements dated. Preserve unrelated maintenance/nightly jobs.
- [x] **Document proof contracts**
  - Update `docs/cicd/evidence-ingestion.md`, `docs/cicd/schema-versions.md`, `.github/ci/schemas/README.md`, and `evidence-client/docs/{anchors,cli}.md` (plus the evidence-client README overview where it describes certification). Record version readers, atomicity, historical compatibility, source-attempt provenance, all result classes, how to interpret gaps and zero work, and protected release independence. Include a Mermaid flow from queue to evidence snapshot, fan-out, and independent advancement. State the durable reporting interface and ownership without linking a current docs page to a feature snapshot.

## Phase 5 — Verify implementation and prepare review

### Wave 5

- [x] **Run focused suites**
  - Run the changed Python suites with `python3 scripts/ci/test_affected_scope.py`, `test_resolved_plan.py`, `test_schema.py`, `test_evidence_reuse.py`, `test_seed.py`, `test_runner_loss.py`, and the new reporter suite, each from the repo root via its `scripts/ci/` path. Run `cargo nextest run --locked -p test-toolkit --test ci_workflow_contracts` and `cargo nextest run --locked -p repo-deps --bin ci-rollup` from the root. Run `just test` and `just lint` in `evidence-client/`. Run `actionlint` on changed workflows, regenerate/check the contract and run `git diff --check`. Use synthetic Git histories, fixture evidence, and stubbed GitHub/R2 APIs. A full CI dispatch answers none of these branch-level contract questions.
- [x] **Audit scope drift**
  - Check plan/schema mirrors, strict loader coverage and every job that reads a scoped plan/slice. Check live `ci.yml` for retired scheduler and receipt callers, and verify `ci-gate` still reads only blocking jobs' results. Check the R2 inbox dependency and production pin against the current checkout and record their observed state alongside the fixture validation results. Record spec departures, including the scoped admission-job rerun, in the implementation log.
- [x] **Prepare review evidence**
  - Include an example plan and reports showing mixed Windows/WSL2 coverage and a retained output. Include test outputs and a post-merge observation recipe. Use the first ordinary scoped run with Windows/WSL2 work to inspect triggering and admitted heads, PR independence, and push/admission/job-start times. Use an ordinary mixed-outcome run to check independent anchors after activation, and the next genuine replaced request to compare GitHub facts with reported state. Record those as post-merge observations of default-branch behavior. Complete the implementation review with the branch-level fixture results.