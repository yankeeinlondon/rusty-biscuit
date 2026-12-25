---
$schema: feature-review.yaml
ready: false
findings:
  - 'R3-F1 (high): New fixture dependency breaks scoped plans for biscuit-hash source changes'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: false
created: '2026-11-22T12:44:00-08:00'
spec: 2026-11-06-merge-triggered-os-runs/spec.md
implemented: true
description: A **feature** review of `2026-11-06-merge-triggered-os-runs/spec.md`
feature: 2026-11-06-merge-triggered-os-runs/review-3.md
previous: 2026-11-06-merge-triggered-os-runs/review-2.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/log.md
implemented_by: claude/opus
next: 2026-11-06-merge-triggered-os-runs/review-4.md
---

# Review 3

The feature is **not production ready**. The previous test-performance finding is verified fixed, including every instance in the repair ledger. The repair introduces a different defect: a normal source change in `biscuit-hash` now prevents the canonical planner from producing a valid scoped plan. This is a new regression, not a partial repair of the timing finding or a missed artifact-handling sibling.

This review covers the current working tree against the revised specification and its recorded decisions. Neither earlier review contains a `## Human rulings` section. Accepted decisions about the shared queue, independent certification, retry fencing, and follow-on ownership of durable run records remain unchanged. No finding requires a human decision.

## Previous Finding Verification

Required instances are the child rows of each repair's `### Finding Ledger` in [log.md](log.md). Timings below are seconds measured in this review's full `just test test-toolkit` run. All four binaries sharing the fixture ran, so the repair is checked under package contention rather than only in isolation.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R2-F1 — Cache setup contract exceeds the loaded-host L1 time limit | R2-F1.1–R2-F1.14 below | **verified fixed** | 586 package tests passed, four skipped, none at or above five seconds; setup test also measured alone | Nothing in the execution-cost finding; the dependency regression is R3-F1 |
| R2-F1.1 — Fresh qualifying-host setup | Setup order, configuration, activation, final health and timing | **verified fixed** | `ensure_sets_up_a_fresh_qualifying_host_in_spec_order`: **3.181 package / 1.931 alone**; original assertions retained | Nothing |
| R2-F1.2 — Another wrapper executable | Existing rejection fixture and timing | **verified fixed** | `status_fails_when_the_kache_wrapper_is_another_executable`: 0.775 | Nothing |
| R2-F1.3 — Different pinned store | Existing rejection fixture and timing | **verified fixed** | `status_fails_when_the_pin_names_another_store_than_kache_resolves`: 0.796 | Nothing |
| R2-F1.4 — Missing wrapper path | Existing rejection fixture and timing | **verified fixed** | `status_fails_when_the_kache_wrapper_path_does_not_exist`: 0.800 | Nothing |
| R2-F1.5 — Checkout clone failure | Existing rejection fixture and timing | **verified fixed** | `status_fails_when_the_store_cannot_clone_into_the_checkout`: 0.762 | Nothing |
| R2-F1.6 — Unpinned store | Existing rejection fixture and timing | **verified fixed** | `status_fails_when_the_store_is_not_pinned`: 0.740 | Nothing |
| R2-F1.7 — Worktree-base clone failure | Existing rejection fixture and timing | **verified fixed** | `status_fails_when_the_store_cannot_clone_into_the_worktree_base`: 0.838 | Nothing |
| R2-F1.8 — Empty wrapper override | Existing activation fixture and timing | **verified fixed** | `status_honors_an_empty_rustc_wrapper_env_over_a_kache_config`: 0.754 | Nothing |
| R2-F1.9 — Environment wrapper | Existing activation fixture and timing | **verified fixed** | `status_reports_a_kache_rustc_wrapper_env_without_config_as_active`: 0.765 | Nothing |
| R2-F1.10 — Parent configuration | Existing activation fixture and timing | **verified fixed** | `status_reports_a_kache_wrapper_in_a_parent_directory_config_as_active`: 0.765 | Nothing |
| R2-F1.11 — Shadowed configuration | Existing rejection fixture and timing | **verified fixed** | `status_reports_a_kache_wrapper_hidden_by_a_legacy_config_as_inactive`: 0.966 | Nothing |
| R2-F1.12 — Legacy configuration | Existing activation fixture and timing | **verified fixed** | `status_reports_a_kache_wrapper_in_a_legacy_config_as_active`: 1.098 | Nothing |
| R2-F1.13 — Three wrapper spellings | All three existing cases and timing | **verified fixed** | `status_reports_a_kache_config_wrapper_as_active_by_name_or_path`: 2.032 | Nothing |
| R2-F1.14 — Shared-fixture siblings | Remaining init/status tests and entire ensure/host binaries | **verified fixed** | All 99 tests in the four binaries passed below five seconds; slowest was `ensure_is_idempotent_on_a_second_run`, 3.928 | Nothing |
| R1-F1 — Rerun evidence is rejected when artifact names repeat | R1-F1.1–.14: native and WSL observations; reports; test completions; command statuses, completions and proofs; certification bindings; plan/admission; qualification; migration; late imports; PR reruns; inbox identity | **verified fixed** | Reran evidence-client's full 826-test suite. Hosted repeated-name selection/refusal tests, command controls, failed-then-passing certification/planning replay, migration digest cases, late-attempt selection, PR-plan claims, inbox refusal, qualification and retention controls all pass. Source checks preserve verified-attempt/digest selection and the shared same-run ordering rule | Nothing |
| R1-F2 — Single-artifact downloads disappear from run reports | R1-F2.1–.9: summary; current slice; build status; retained downloads; area audit; named downloads; protected Rust readers; distribution exception; local CI diff | **verified fixed** | Artifact-directory suite: 24 passed, including raw versus normalized reader reproductions and zero/one/many downloads. Workflow contracts pass; current summary/audit/record call sites use the shared action. Named downloads and ZIP-member readers preserve their separate contracts; distribution's complete-target invariant and local pattern-download path remain intact | Nothing |

The fixture now shares immutable fake executables, logs configuration writes in the same Python interpreter, and models the fake daemon without another Python process. Inspection found no removed assertion, tier change, timeout increase, or disabled case. Its Unix-only compilation and auto-discovered test targets remain intact. The new hash dependency obeys the repository's hashing rule; its effect on CI planning is nevertheless load-bearing and fails as described below.

## Unblocked Findings

### R3-F1 (high): New fixture dependency breaks scoped plans for biscuit-hash source changes

**Authority — defect.** Adding `biscuit-hash` to the test-toolkit package's [Unix dev-dependencies](../../tools/test-toolkit/Cargo.toml:82) makes an ordinary `biscuit-hash/lib/src/lib.rs` edit fail in the shipped CI planner. [Dependent attribution](../../scripts/ci/affected_scope.py:4981) records `test-toolkit` as an unchanged consumer to compile, then [archive-guard selection](../../scripts/ci/affected_scope.py:5112) adds a separate package record for that same consumer. [Plan validation](../../scripts/ci/schema.py:1967) correctly refuses these incompatible roles. The spec requires the canonical planner to produce the work for an admitted request; this realistic input instead stops planning before any producer can run.

**Class:** package selection performed after dependent attribution leaves conflicting package identities in the canonical plan.

**Shipped-command reproduction**, from the repository root:

```bash
python3 scripts/ci/affected_scope.py --resolved-plan --event pull_request biscuit-hash/lib/src/lib.rs
```

It exits **1**, emits no plan, and reports:

```text
RuntimeError: the calculated plan is invalid: unknown-package: 'test-toolkit' is compiled as a dependent of 'biscuit-hash' and must not also hold a package record
```

The canonical `test_resolved_plan.py` suite independently reproduces the same exception in three tests: `CellContractTests.test_a_check_row_carries_its_dependent_seam_and_no_recipe`, `RowAdapterOracleTests.test_a_wsl2_row_never_appears_in_the_native_test_set`, and `RowAdapterOracleTests.test_the_four_row_sets_partition_the_executing_cells_for_each_corpus_shape`. These tests use the real workspace metadata and an existing source-change fixture. They are not malformed-input tests.

As a counterfactual control, removing only the new `test-toolkit → biscuit-hash` dependency from an in-memory copy of that metadata makes the same public `calculate_scope` call return a valid seven-cell push plan. No repository file was changed for that control.

**Instance sweep.** The public planner was called with the real workspace metadata, changing only the selection input or supported planning mode. The incremental-anchor case uses a bootstrap plan's complete required-cell contracts as the prior coverage, supplies the same source diff through `coverage_anchor_groups`, and stubs the evidence probe to report no blocking evidence. An exploratory anchor with no covered cells also failed, but it is not the basis of this finding. The table follows selection into validation and dispatch projection; it includes the clean selection paths.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R3-F1.1 | Late archive-guard owner selection → existing dependent list | Only `biscuit-hash/lib/src/lib.rs` changed | `test-toolkit` is both a dependent and separately selected; final validation rejects | Consistent owner/dependent accounting that preserves required coverage |
| R3-F1.2 | Ordinary PR and push dispatch selection, generation 10 | Same single source change, each event | Both fail with the quoted exception | Valid scoped plan and dispatch rows |
| R3-F1.3 | Reporting requirements and dispatch selection, generation 11 | Same change on PR and push | Both fail with the same exception | Valid reporting and dispatch plan |
| R3-F1.4 | Incremental anchor selection and inherited-coverage projection | Same diff from a fully covered prior anchor, generations 10 and 11 | Both fail with the same `test-toolkit` exception | Valid carry-forward plan |
| R3-F1.5 | Early source-owner selection | Same hash change plus `tools/test-toolkit/tests/common/kache.rs` | Clean: owner has its own gates and is excluded from the hash dependent list | Valid plan, no conflicting identity |
| R3-F1.6 | Early registered-suite-owner selection | Same hash change plus `tools/test-audit/package.json` | Clean: owner selected before attribution and excluded from the dependent list | Valid plan, no conflicting identity |
| R3-F1.7 | Narrowed test-input owner selection and guard combination | Same hash change plus `scripts/kache-host.sh` | Clean: input-reader exclusion removes owner from the dependent list | Valid plan retaining the input-triggered work |
| R3-F1.8 | Full dispatch and full recovery | Full workspace dispatch; bootstrap fallback through the anchor path | Clean: both produce valid plans; full recovery has 445 cells | Valid full plan |
| R3-F1.9 | Final schema validation → CLI publication / row consumers | Single hash source change | Clean safety behavior: rejects before publishing a plan; downstream consumers receive nothing | Keep validation; repair selection so ordinary inputs reach it with a consistent plan |

An existing direct dependency control, `biscuit-test-harness/src/lib.rs`, still produces a valid plan. The archive-guard selection/configuration tests also pass (36 tests); their existing direct-dependency control therefore does not exercise the new failing dependency edge.

**Recommended repair:** reconcile archive-guard owner selection with dependent attribution in the canonical selection step, preserving both the guard and the required consumer compilation. Check package records, reverse-dependency reporting, dependent lists/check arguments, and dispatch/reporting projections together. Do not simply remove the guard, discard compile coverage, or bypass validation. Add the existing hash source-change fixture as a regression case, and rerun the resolved-plan suite and relevant guard/anchor tests. This is an internal selection correction within the approved design; it needs no human ruling or new scheduling policy.

## Blocked Findings

None.

## Recurrence

None. R3-F1 is a dependency/selection regression introduced by the performance repair. It does not repeat review 1's artifact-identity or download-layout classes, or review 2's execution-cost class. R2-F1 is fully repaired even though its dependency addition exposed this separate defect.

## Input Robustness Matrix

The latest repair adds no configuration loader: its daemon document is fixture-owned compact JSON, not caller configuration. The feature's admission, artifact-binding, result-slice, build-status and record readers remain relevant. Their existing public-result tests were rerun in the Rust and Python suites.

The default is a located refusal for invalid required fields or documents, without publishing proof. Missing dependent slices/build statuses instead produce unavailable results and prevent dependent certification. Binding `area` and `producer_job_id` deliberately allow explicit null while requiring the keys to exist. A record may explicitly describe a missing plan. These exceptions remain distinct from a passing result.

Reviewed shape tests include required admission/binding fields absent, null, wrong-type and empty; mixed/all-invalid member maps; duplicate keys and trailing content; job-field nullability; and strict version handling. The Rust readers use explicit presence/validation rather than defaulting load-bearing fields. The `unwrap_or_default` string helper in `run_records.rs` is followed by its required-value validator; the optional numeric parse recognizes artifact-name suffixes and does not default a document field. The latest changes introduce no new permissive deserialization fallback. R3-F1 is reached by a valid configuration and source change, so input rejection is not its repair.

## Requirement Verification and Limits

| Requirement | Verification level and evidence | Assessment |
|---|---|---|
| Main pushes/rechecks share a noncanceling queue; full dispatch is separate; no schedule | Level 1 workflow contracts and source checks | Appropriate before deployment |
| Admission pins current main; stale retry dispatches nothing; PR retry route preserved | Level 1 executed workflow-shell contracts, 94 retry tests and admission readers | Appropriate |
| Evidence does not wait for PR CI; pass/failure/conflict decisions remain per cell | Level 1 qualification/replay suite and scoped-planner source checks | Appropriate decision coverage; R3-F1 prevents some valid plans |
| Carry unfinished coverage from separate environment anchors and reopen blocked inheritance | Level 1: 49 focused planner tests, plus the real-workspace sweep above | Synthetic histories pass; real hash dependency case fails |
| Independent certification, shared archive failures, pending inbox proof, canceled attempts and zero-work coverage | Level 1 public client APIs and replay suite; evaluator reads cancellation rather than treating the global gate as proof | Appropriate |
| Rerun identity, retained outputs and failure attribution | Level 1 hosted/run-record/replay tests; 70 report and 24 download-boundary tests | Earlier findings remain fixed |
| Explicit Windows/WSL2 seed selection independent of retired schedule | Level 1 seed-selection checks and 39 seed tests | Appropriate |
| Live queue replacement, actual producer identity/start times and mixed-OS anchor advancement | Spec's post-merge observation procedure | Still deployment observation, not a branch-readiness finding |

No terminal rendering or keyboard interaction is promised by this feature, so Level 2/3 terminal tests are not required. Cross-OS proof remains CI's responsibility. R2 activation, durable run-record copies and missing-artifact ingestion retain their already decided ownership; no new blocker is assigned to them.

## Verification Results

- `just test test-toolkit`: **586 passed, four skipped, none at or above five seconds**; 288 workflow contracts included. The setup case was 3.181 seconds in-package and 1.931 alone. All 99 shared-fixture tests ran below five seconds.
- `just test` in `evidence-client/`: **826 passed, one skipped, none at or above five seconds**.
- Canonical Python suite runner: artifact directories **24 passed**; post-merge reports **70 passed**; runner-loss/retry **94 passed**; bindings **18 passed**; seeding **39 passed**.
- Canonical Python resolved-plan suite: **127 passed, three errors out of 130**. All three errors reproduce R3-F1. This run failed.
- Focused planner suites for inherited evidence/blockers, coverage anchors, reporting anchors, seed environments, fallback anchors, inherited probes and queue carry-forward: **49 passed**. Archive-guard selection, owner and configuration suites: **36 passed**. These were selected directly with Python unittest; the full affected-scope suite was not rerun.
- `actionlint` on six relevant workflows exits 1 with only the two previously recorded `SC2153` informational diagnostics for `COMPLETION` supplied through the step environment in `_package-ci.yml`; no new workflow diagnostic.

Run output is retained under `/tmp/merge-review-3-*`. Exact results and the blocking diagnostic are recorded here so the review does not depend on temporary logs. No CI workflow was dispatched, no commit was created, and no code was repaired during review.

## Implementation Record Corrections

Corrected [log.md](log.md)'s statement that this cycle changed no input read by the Python suites. The real-workspace planner suites read the changed dependency manifest through Cargo metadata. A dated note records the 130-test run, its three errors, and the shipped-command reproduction. The earlier recorded passing results remain historical results; they were not rewritten as current evidence.
