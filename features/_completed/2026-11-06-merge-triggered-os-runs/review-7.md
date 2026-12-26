---
$schema: feature-review.yaml
ready: false
findings:
  - 'R7-F1 (high): Four previously clean matrices exceed the Level 1 duration limit'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: true
created: '2026-11-22T22:42:56-08:00'
spec: 2026-11-06-merge-triggered-os-runs/spec.md
implemented: true
description: A **feature** review of `2026-11-06-merge-triggered-os-runs/spec.md`
feature: 2026-11-06-merge-triggered-os-runs/review-7.md
previous: 2026-11-06-merge-triggered-os-runs/review-6.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/log.md
implemented_by: claude/opus
next: 2026-11-06-merge-triggered-os-runs/review-8.md
---

# Review 7

The feature is **not production ready** under the required Level 1 duration gate. The latest repair fixes both originally failing matrices and the additional L2 thread-policy matrix without dropping cases. Four unchanged sibling matrices that earlier reviews measured below the limit now exceed five seconds in complete suite runs. R7-F1 reports that class together. No new production behavior defect was found in the scheduling, planning, artifact, reporting, or certification paths examined.

Read the specification, implementation plan, both implementation records, all six earlier reviews, and the review-6 repair's Finding Ledger. No earlier review contains a Human rulings section. The accepted shared queue, R2-only independent certification, manual recovery, and downstream ownership of durable run records remain unchanged. No finding requires a human decision.

## Previous Finding Verification

The original repair is verified fixed: all four smoke cases, all 21 CI marker/core checks, and all 28 L2 policy checks remain. Eleven generated row tests replace three matrix tests, and three guards explain the increase from 136 to 147 discovered local-validation tests. Source comparison confirms the original fixtures, expected values, and assertions are preserved. All eleven new tests passed both inside the complete suite and individually. All three guards passed; removing a stamped test and adding an unstamped row each failed the corresponding guard, for six independent negative controls.

The parent outcome below concerns the originally failing matrix bodies, which are repaired completely. The clean-site inventory is also checked row by row: three previously clean controls now have new timing failures, explicitly marked unresolved and carried into R7-F1 with their original site references. These are newly failing siblings, not partial repairs of the two original matrices or regressions caused by their split.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R6-F1 — Two local-validation matrices retain Level 1 duration failures | Original failing instances R6-F1.1 and .2, additional repair .6; all 30 sweep sites checked below | **verified fixed** | All original smoke cases and marker/core checks survive in discovered tests, with passing discovery guards and timings below five seconds | No defect in the repaired matrices; previously clean siblings are R7-F1 |
| R6-F1.1 — Smoke/no-hook matrix | Four original argument/checkout/reason combinations, both assertions, guard | **verified fixed** | 4 discovered rows; suite 0.843–1.071 s; alone 0.821–0.895 s | Nothing |
| R6-F1.2 — CI marker/core matrix | Three markers × seven core counts, guard | **verified fixed** | 3 discovered rows; suite 0.723–0.902 s; alone 0.610–0.762 s | Nothing |
| R6-F1.3 — `test_ci_local.CiLocalTests.test_explicit_thread_override_is_preserved_for_every_package` | Every original fixture row and assertion | **verified fixed** | Complete suite: 1.593 s | Nothing |
| R6-F1.4 — `test_ci_local.CiLocalTests.test_an_unhostable_l2_cell_fails_only_where_the_plan_executes_it` | Every original fixture row and assertion | **unresolved** | Complete suite: 5.241 s | New timing sibling R7-F1.1; this site was clean in review 6 |
| R6-F1.5 — `test_ci_local.ThreadPolicyTests.test_local_policy_leaves_two_cores_with_one_thread_floor` | Every original fixture row and assertion | **verified fixed** | Complete suite: 1.002 s | Nothing |
| R6-F1.6 — L2 policy matrix | Four hosts × seven core counts, guard | **verified fixed** | 4 discovered rows; suite 1.055–3.132 s; alone 0.691–1.042 s | Nothing |
| R6-F1.7 — `test_cross_check.CrossCheckShipTests.test_each_unix_host_is_shipped_the_producer_consumer_sequence` | Every original fixture row and assertion | **verified fixed** | Complete suite: 2.859 s | Nothing |
| R6-F1.8 — `test_cross_check.CrossCheckShipTests.test_no_unix_consumer_can_reach_a_compiler_for_the_package` | Every original fixture row and assertion | **verified fixed** | Complete suite: 2.746 s | Nothing |
| R6-F1.9 — `test_cross_check.CrossCheckShipTests.test_the_run_script_is_not_handed_to_a_login_shell` | Every original fixture row and assertion | **verified fixed** | Complete suite: 2.827 s | Nothing |
| R6-F1.10 — `test_cross_check.CrossCheckShipTests.test_without_a_mode_every_leg_runs_and_captures_the_archive` | Every original fixture row and assertion | **verified fixed** | Complete suite: 3.857 s | Nothing |
| R6-F1.11 — `test_cross_check.CrossCheckShipTests.test_an_explicit_archive_mode_is_the_default_sequence` | Every original fixture row and assertion | **verified fixed** | Complete suite: 4.178 s | Nothing |
| R6-F1.12 — `test_cross_check.CrossCheckShipTests.test_a_linux_leg_runs_its_cells_companion_suites_into_the_staged_reports` | Every original fixture row and assertion | **verified fixed** | Complete suite: 1.844 s | Nothing |
| R6-F1.13 — `test_cross_check.CrossCheckShipTests.test_legs_whose_cell_owes_no_companion_run_none` | Every original fixture row and assertion | **unresolved** | Complete suite: 5.030 s | New timing sibling R7-F1.2; this site was clean in review 6 |
| R6-F1.14 — `test_cross_check.CrossCheckShipTests.test_every_capture_declares_the_workspace_install_directories` | Every original fixture row and assertion | **verified fixed** | Complete suite: 1.818 s | Nothing |
| R6-F1.15 — `test_cross_check.CrossCheckSourceIdentityTests.test_no_host_is_ever_asked_to_apply_a_patch` | Every original fixture row and assertion | **verified fixed** | Complete suite: 4.466 s | Nothing |
| R6-F1.16 — `test_cross_check.CrossCheckLayoutTests.test_a_unix_host_defaults_to_its_home_coding_dir` | Every original fixture row and assertion | **verified fixed** | Complete suite: 2.818 s | Nothing |
| R6-F1.17 — `test_cross_check.RigPublicationRunTests.test_under_r2_a_leg_names_its_branch_and_the_client_decides_the_scope` | Every original fixture row and assertion | **verified fixed** | Complete suite: 3.725 s | Nothing |
| R6-F1.18 — `test_cross_check.RigPublicationRunTests.test_paused_keeps_the_leg_as_a_pending_bundle_and_names_no_predecessor` | Every original fixture row and assertion | **verified fixed** | Complete suite: 1.385 s | Nothing |
| R6-F1.19 — `test_cross_check.RigPublicationRunTests.test_an_incomplete_remote_capture_passes_no_fact_it_did_not_record` | Every original fixture row and assertion | **unresolved** | Complete suite: 5.532 s | New timing sibling R7-F1.3; this site was clean in review 6 |
| R6-F1.20 — `test_cross_check.RigPublicationRunTests.test_every_captured_leg_is_offered_to_the_client_on_every_os` | Every original fixture row and assertion | **verified fixed** | Complete suite: 3.931 s | Nothing |
| R6-F1.21 — `test_cross_check.RigPublicationRunTests.test_a_failed_manifest_step_declines_but_the_tests_ran` | Every original fixture row and assertion | **verified fixed** | Complete suite: 2.717 s | Nothing |
| R6-F1.22 — `test_cross_check.RigPublicationRunTests.test_a_native_mode_run_publishes_nothing_and_fetches_nothing` | Every original fixture row and assertion | **verified fixed** | Complete suite: 2.073 s | Nothing |
| R6-F1.23 — `test_cross_check.RigPublicationRunTests.test_every_rig_lists_its_expected_tests_before_running_them` | Every original fixture row and assertion | **verified fixed** | Complete suite: 1.929 s | Nothing |
| R6-F1.24 — `test_evidence_reuse.ObservationReportTests.test_a_rig_pass_is_rechecked_against_the_documents_its_proof_cites` | Every original fixture row and assertion | **verified fixed** | Complete suite: 0.744 s | Nothing |
| R6-F1.25 — `test_evidence_reuse.PublicationTests.test_a_delayed_pass_published_after_a_newer_failure_is_not_its_retry` | Every original fixture row and assertion | **verified fixed** | Complete suite: 3.228 s | Nothing |
| R6-F1.26 — `test_evidence_reuse.PublicationTests.test_a_retry_naming_its_predecessor_supersedes_it` | Every original fixture row and assertion | **verified fixed** | Complete suite: 2.305 s | Nothing |
| R6-F1.27 — `test_hosted_observations.ObservationFieldMatrixTests.test_digests_that_are_well_formed_but_wrong_publish_and_then_earn_no_credit` | Every original fixture row and assertion | **verified fixed** | Complete suite: 2.317 s | Nothing |
| R6-F1.28 — `test_ci_local.ThreadPolicyTests.test_false_ci_markers_keep_local_policy` | Every original fixture row and assertion | **verified fixed** | Complete suite: 0.100 s | Nothing |
| R6-F1.29 — `test_ci_local.ThreadPolicyTests.test_platform_fallback_retains_policy_when_sniff_fails` | Every original fixture row and assertion | **verified fixed** | Complete suite: 0.423 s | Nothing |
| R6-F1.30 — `test_ci_local.L1ThreadForwardingTests.test_canonical_l1_forwards_default_and_preserves_explicit_override` | Every original fixture row and assertion | **verified fixed** | Complete suite: 1.446 s | Nothing |

No earlier finding was still open entering review 6. The newly failing observation-field matrix was already a clean control in review 5, R5-F1.5; its new duration failure is R7-F1.4. Earlier functional closures remain supported by their unchanged code and controls: attempt/digest selection and failed-then-passing replay (R1-F1), named artifact directories (R1-F2), shared fixtures (R2-F1), dependent reconciliation and inherited projections (R3-F1), planner timing (R4-F1), full artifact pagination (R4-F2), and retry sleep seams (R5-F2). This review does not claim a fresh Rust package run for those unchanged implementations.

## Unblocked Findings

### R7-F1 (high): Four previously clean matrices exceed the Level 1 duration limit

**Authority — defect and this review's mandatory test gate:** the review requires reporting any ordinary Level 1 test over five seconds on a host whose load is not well above its core count. Unedited, already-shipped test fixtures produce the four measurements below. These suites are declared Level 1 companions of `repo-deps` in [scripts/Cargo.toml](../../scripts/Cargo.toml:189), selected by [the suite registry](../../scripts/ci/affected_scope.py:240), and run by `suite_runner.py`. Assertion success does not satisfy the duration gate.

**Class:** repeated scenario or field matrices accumulate their full execution cost inside one discovered Level 1 test instead of exposing independent rows to the test runner.

Every reproduction runs the existing public suite through `suite_runner.run_suite` and its `TimedResult`, including setup and teardown. Suites ran serially, without another reviewer test run competing with them. `sniff cpu --json` confirms ten logical cores. One-minute load before/after the affected suites was 4.465/6.501 for local validation, 6.501/5.102 for cross-check, and 5.102/6.226 for evidence reuse. These readings do not qualify for the loaded-host allowance. Individual repeats were below five seconds at load 4.07–4.66; they explain variability but do not erase the quiet-suite failures.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R7-F1.1 | [Local backend-policy matrix](../../scripts/ci/test_ci_local.py:531), earlier clean R6-F1.4 | Executing, omitted, and reused L2 cells with no available backend; three recipe runs | **5.241 s** in suite; 2.494 s alone; assertions pass | Retain every case, below five seconds per discovered test |
| R7-F1.2 | [Companion exclusions](../../scripts/ci/test_cross_check.py:935), earlier clean R6-F1.13 | WSL2, macOS, and Windows exclusions; filtered Linux; Linux without attached suites; five ship runs | **5.030 s** in suite; 4.392 s alone; assertions pass | Retain every case, below five seconds per discovered test |
| R7-F1.3 | [Incomplete capture](../../scripts/ci/test_cross_check.py:1603), earlier clean R6-F1.19 | Both captures absent; before unavailable; after unavailable; three rig legs | **5.532 s** in suite; 4.380 s alone; assertions pass | Retain every case, below five seconds per discovered test |
| R7-F1.4 | [Observation fields](../../scripts/ci/test_evidence_reuse.py:2421), earlier clean R5-F1.5 | All nine observation fields; existing absence, null, whole-type, element and empty cases; positive hook control | **5.847 s** in suite; 4.662 s alone; assertions pass | Retain every case, below five seconds per discovered test |

**Smallest recommended repair:** split these four existing matrices using the existing `row_tests` helper and discovery guards. Give the backend-policy states individual tests; give every companion-exclusion case its own test, including both Linux controls; split incomplete capture by marker pair; split observation validation by field while retaining the special `observation_id`/`retry_of` handling and positive control. Keep every shape, rejection, fixture, and assertion. Measure the complete affected suites and the changed rows individually. No production change, new timing framework, increased timeout, retry, or tier change is needed. The cost is a few test rows using machinery already present.

Reproduce the complete affected suites from the repository root:

```bash
python3 scripts/ci/suite_runner.py test_ci_local.py
python3 scripts/ci/suite_runner.py test_cross_check.py
python3 scripts/ci/suite_runner.py test_evidence_reuse.py
```

**Bounded class sweep.** Checked every R6-F1.1–.30 inventory site, the original observation and report matrices, all generated row groups and their guards, and every other discovered test in the four execution-heavy suites. The two planner suites also exercise the shared row helper and its existing guards. The table below enumerates the clean sibling sites; each runs all of its original fixture rows. The four failing sites are listed above rather than repeated here. The clean controls also have child IDs for the repair ledger.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R7-F1.5 | `test_ci_local.CiLocalTests.test_explicit_thread_override_is_preserved_for_every_package` (R6-F1.3) | All existing fixture rows | Clean: 1.593 s | Assertions preserved; below five seconds |
| R7-F1.6 | `test_ci_local.ThreadPolicyTests.test_local_policy_leaves_two_cores_with_one_thread_floor` (R6-F1.5) | All existing fixture rows | Clean: 1.002 s | Assertions preserved; below five seconds |
| R7-F1.7 | `test_cross_check.CrossCheckShipTests.test_each_unix_host_is_shipped_the_producer_consumer_sequence` (R6-F1.7) | All existing fixture rows | Clean: 2.859 s | Assertions preserved; below five seconds |
| R7-F1.8 | `test_cross_check.CrossCheckShipTests.test_no_unix_consumer_can_reach_a_compiler_for_the_package` (R6-F1.8) | All existing fixture rows | Clean: 2.746 s | Assertions preserved; below five seconds |
| R7-F1.9 | `test_cross_check.CrossCheckShipTests.test_the_run_script_is_not_handed_to_a_login_shell` (R6-F1.9) | All existing fixture rows | Clean: 2.827 s | Assertions preserved; below five seconds |
| R7-F1.10 | `test_cross_check.CrossCheckShipTests.test_without_a_mode_every_leg_runs_and_captures_the_archive` (R6-F1.10) | All existing fixture rows | Clean: 3.857 s | Assertions preserved; below five seconds |
| R7-F1.11 | `test_cross_check.CrossCheckShipTests.test_an_explicit_archive_mode_is_the_default_sequence` (R6-F1.11) | All existing fixture rows | Clean: 4.178 s | Assertions preserved; below five seconds |
| R7-F1.12 | `test_cross_check.CrossCheckShipTests.test_a_linux_leg_runs_its_cells_companion_suites_into_the_staged_reports` (R6-F1.12) | All existing fixture rows | Clean: 1.844 s | Assertions preserved; below five seconds |
| R7-F1.13 | `test_cross_check.CrossCheckShipTests.test_every_capture_declares_the_workspace_install_directories` (R6-F1.14) | All existing fixture rows | Clean: 1.818 s | Assertions preserved; below five seconds |
| R7-F1.14 | `test_cross_check.CrossCheckSourceIdentityTests.test_no_host_is_ever_asked_to_apply_a_patch` (R6-F1.15) | All existing fixture rows | Clean: 4.466 s | Assertions preserved; below five seconds |
| R7-F1.15 | `test_cross_check.CrossCheckLayoutTests.test_a_unix_host_defaults_to_its_home_coding_dir` (R6-F1.16) | All existing fixture rows | Clean: 2.818 s | Assertions preserved; below five seconds |
| R7-F1.16 | `test_cross_check.RigPublicationRunTests.test_under_r2_a_leg_names_its_branch_and_the_client_decides_the_scope` (R6-F1.17) | All existing fixture rows | Clean: 3.725 s | Assertions preserved; below five seconds |
| R7-F1.17 | `test_cross_check.RigPublicationRunTests.test_paused_keeps_the_leg_as_a_pending_bundle_and_names_no_predecessor` (R6-F1.18) | All existing fixture rows | Clean: 1.385 s | Assertions preserved; below five seconds |
| R7-F1.18 | `test_cross_check.RigPublicationRunTests.test_every_captured_leg_is_offered_to_the_client_on_every_os` (R6-F1.20) | All existing fixture rows | Clean: 3.931 s | Assertions preserved; below five seconds |
| R7-F1.19 | `test_cross_check.RigPublicationRunTests.test_a_failed_manifest_step_declines_but_the_tests_ran` (R6-F1.21) | All existing fixture rows | Clean: 2.717 s | Assertions preserved; below five seconds |
| R7-F1.20 | `test_cross_check.RigPublicationRunTests.test_a_native_mode_run_publishes_nothing_and_fetches_nothing` (R6-F1.22) | All existing fixture rows | Clean: 2.073 s | Assertions preserved; below five seconds |
| R7-F1.21 | `test_cross_check.RigPublicationRunTests.test_every_rig_lists_its_expected_tests_before_running_them` (R6-F1.23) | All existing fixture rows | Clean: 1.929 s | Assertions preserved; below five seconds |
| R7-F1.22 | `test_evidence_reuse.ObservationReportTests.test_a_rig_pass_is_rechecked_against_the_documents_its_proof_cites` (R6-F1.24) | All existing fixture rows | Clean: 0.744 s | Assertions preserved; below five seconds |
| R7-F1.23 | `test_evidence_reuse.PublicationTests.test_a_delayed_pass_published_after_a_newer_failure_is_not_its_retry` (R6-F1.25) | All existing fixture rows | Clean: 3.228 s | Assertions preserved; below five seconds |
| R7-F1.24 | `test_evidence_reuse.PublicationTests.test_a_retry_naming_its_predecessor_supersedes_it` (R6-F1.26) | All existing fixture rows | Clean: 2.305 s | Assertions preserved; below five seconds |
| R7-F1.25 | `test_hosted_observations.ObservationFieldMatrixTests.test_digests_that_are_well_formed_but_wrong_publish_and_then_earn_no_credit` (R6-F1.27) | All existing fixture rows | Clean: 2.317 s | Assertions preserved; below five seconds |
| R7-F1.26 | `test_ci_local.ThreadPolicyTests.test_false_ci_markers_keep_local_policy` (R6-F1.28) | All existing fixture rows | Clean: 0.100 s | Assertions preserved; below five seconds |
| R7-F1.27 | `test_ci_local.ThreadPolicyTests.test_platform_fallback_retains_policy_when_sniff_fails` (R6-F1.29) | All existing fixture rows | Clean: 0.423 s | Assertions preserved; below five seconds |
| R7-F1.28 | `test_ci_local.L1ThreadForwardingTests.test_canonical_l1_forwards_default_and_preserves_explicit_override` (R6-F1.30) | All existing fixture rows | Clean: 1.446 s | Assertions preserved; below five seconds |
| R7-F1.29 | Four smoke rows and guard | All original cases | Clean: maximum 1.071 s | Assertions preserved; below five seconds |
| R7-F1.30 | Three CI marker rows and guard | All original cases | Clean: maximum 0.902 s | Assertions preserved; below five seconds |
| R7-F1.31 | Four L2 policy rows and guard | All original cases | Clean: maximum 3.132 s | Assertions preserved; below five seconds |
| R7-F1.32 | `test_evidence_reuse.ObservationMatrixTests.test_report_reference_fields` | All report-field shapes and positive control | Clean: 3.025 s | Assertions preserved; below five seconds |

The remaining generated matrices are clean too: all eight hosted artifact-damage scenarios; all 13 evidence cell fields; all ten producer/proof fields; all four archive-guard exclusions; all seven capture legs; all four publisher exits; and their discovery guards. Every other discovered test in these complete suites was below five seconds, as were all tests in both planner suites. No test was removed, moved to another tier, ignored, or excluded for this review.

## Blocked Findings

None.

## Recurrence

R7-F1 repeats the execution-cost class of review-6.md's R6-F1, review-5.md's R5-F1, review-4.md's R4-F1, and review-2.md's R2-F1. R7-F1.1–.3 are unchanged sites that review 6 explicitly inventoried as clean at R6-F1.4, .13, and .19. R7-F1.4 is the unchanged observation-field matrix that review 5 inventoried as clean at R5-F1.5 and review 6 measured at 4.870 seconds. None was changed by the latest repair. The earlier sweep found these sites but did not remove their cumulative execution cost because its measurements passed.

This review checks them together with all other named sibling sites, rather than treating one new timing failure as proof the sweep is complete. The original smoke and CI-marker repairs, and the extra L2-policy split, remain verified fixed. This is a finite inventory of existing test matrices; no new parsing or protection machinery created another input boundary.

## Input Robustness Matrix

The latest repair introduces no production configuration loader or validator. The full feature's JSON boundaries were still reviewed: admission, artifact binding, area proof/results, producer and build status, run/job facts, resolved plans, records, and artifact listings. Their default is a located refusal for invalid required input, with no passing proof credited. Unavailable dependent artifacts block the coverage that needs them. Explicitly nullable binding/job facts, missing/null legacy build digests, and supported missing-plan records retain their documented meanings; none supplies a qualifying pass by default.

The complete schema, reporter, binding, artifact-directory, hosted, evidence-reuse, and planner suites exercised their existing positive controls and invalid-shape tests. They include absent, null, wrong-type and empty fields; bad individual and all-bad collection elements; duplicate keys; trailing JSON; version refusal; and incomplete listings. The observation-field test's assertions all pass; R7-F1.4 concerns their combined execution time, so its repair must preserve every shape and outcome.

Searched the Rust readers for `serde(default)`, `unwrap_or_default`, silent element filtering, and `.ok()` fallbacks. The repository-name string fallback is followed by mandatory validation; artifact suffix parsing establishes no missing field; the historical audit counter's filtering cannot manufacture a passing audit; required producer/build/admission fields are validated before qualification. No new permissive loader was introduced by this repair. This review found no additional realistic invalid-input defect requiring another finding.

## Requirement Verification and Limits

A cell is one package activity on one OS. An anchor is the latest commit whose required coverage that OS proved.

| Spec requirement | Strongest applicable verification examined | Assessment |
|---|---|---|
| Main pushes and rechecks share a noncanceling queue; admission pins current main; full dispatch remains separate; no CI schedule | Level 1 executed workflow-shell contracts and workflow inspection | Preserved; live queue observation follows merge |
| A pending PR never delays planning; pass/failure/conflict decisions apply per cell; full dispatch executes without reuse | Level 1 complete local-validation and evidence/planner suites; scope shell and overlay inspection | Behavior preserved; local suite duration failure is R7-F1.1 |
| Carry replaced work from each OS's anchor; reopen blocked inheritance; expose full fallback | Level 1 complete resolved-plan/affected-scope suites; anchor/probe and dependent reconciliation inspection | No functional gap found |
| Certify each OS independently from durable proof, builds and results; reject canceled/incomplete attempts; allow accounted zero work | Level 1 existing Rust public certification/replay controls and their review-6 package results; `validate_attempt`, `certify_attempt`, `certify_environment` and ingestion wiring inspection | Whole-run gate is not coverage proof; one OS's error does not stop evaluation of the others |
| Attempt-bound artifacts, retained outputs, failure/build attribution, measured start times | Level 1 complete reporter/binding/artifact suites; protected reader and producer binding inspection | No functional gap found; earlier identity/layout/capacity repairs retained |
| Stale runner retries dispatch nothing; original admitted head is rechecked before POST and after queue entry | Level 1 complete retry/reporter suites and workflow inspection | Preserved |
| Seed Windows/WSL2 explicitly without the retired nightly | Level 1 complete seed suite and recipe/source inspection | Preserved |
| Observe real queue replacement and independent anchor advancement | Spec's ordinary post-merge observation procedure | Deployment observation, not another branch-readiness gate |

No requirement in this feature needs terminal rendering, OS keyboard injection, or a Level 2/3 UI test. The L2-policy tests verify scheduling in-process with executable stubs; they do not open a terminal. Cross-OS execution evidence remains CI's responsibility. R2 activation, inbox implementation, durable run-record ingestion, and release authorization retain their already-decided ownership. No live CI dispatch or external write was needed.

## Verification Results

There were **1858 assertion passes** in 13 complete Python suites, with four duration failures. These runs therefore do **not** constitute a passing Level 1 gate. Raw suite logs, per-test durations, suite-boundary loads, and individual measurements are in `/tmp/merge-review7/`.

| Suite | Assertion passes | Maximum test duration | Duration result |
|---|---|---|---|
| `test_ci_local` | 147 | 5.241 s | Fails duration gate: 1 slow |
| `test_cross_check` | 93 | 5.532 s | Fails duration gate: 2 slow |
| `test_evidence_reuse` | 205 | 5.847 s | Fails duration gate: 1 slow |
| `test_hosted_observations` | 54 | 3.187 s | Below five seconds |
| `test_affected_scope` | 709 | 3.446 s | Below five seconds |
| `test_resolved_plan` | 141 | 1.688 s | Below five seconds |
| `test_local_evidence` | 37 | 0.655 s | Below five seconds |
| `test_post_merge_report` | 70 | 0.233 s | Below five seconds |
| `test_runner_loss` | 94 | 0.013 s | Below five seconds |
| `test_seed` | 39 | 0.421 s | Below five seconds |
| `test_artifact_dirs` | 27 | 0.022 s | Below five seconds |
| `test_artifact_binding` | 18 | 0.003 s | Below five seconds |
| `test_schema` | 224 | 0.004 s | Below five seconds |

All eleven newly split tests also passed individually at 0.610–1.042 seconds. The four failing matrix tests passed their assertions individually at the timings in the finding table. The three discovery guards passed and rejected both missing-test and unstamped-row mutations; these mutations existed only in the reviewer process and changed no repository file.

`actionlint` on `ci.yml`, `_area-ci.yml`, `_package-ci.yml`, `_wsl-ci.yml`, `evidence-ingest.yml`, and `ci-infra-retry.yml` exits 1 with exactly the two previously recorded `SC2153` informational diagnostics for `COMPLETION`, which is supplied through step environments in `_package-ci.yml`. There is no new workflow diagnostic.

No Rust, workflow, schema, shared row helper, or production code changed in the latest repair. For those unchanged paths, reviewed the source and retained the prior review's explicitly recorded canonical Rust results: evidence-client 829 passed/1 skipped; test-toolkit 586 passed/4 skipped; repo-deps 1,151 passed/1 skipped, each with no test at or above five seconds. Those are prior-run results, not fresh runs from this review. The Python suites changed by or relevant to this repair were measured afresh above.

## Implementation Record Corrections

No statement in either implementation record was verified false. Earlier per-run measurements remain historical results; a slower fresh run does not disprove them. The latest repair's claim that the original matrices were split and all cases retained was verified directly. Its own passing duration measurements do not clear this review's separate quiet-suite failures, which are findings rather than record corrections.

Only this review, review 6's `next` metadata, and the spec's `review_iterations` were edited. Review 6's `implemented` and `implemented_by` values are unchanged. The spec is not marked completed. No implementation, test, specification body, branch, worktree, commit, workflow dispatch, or lifecycle directory was changed.
