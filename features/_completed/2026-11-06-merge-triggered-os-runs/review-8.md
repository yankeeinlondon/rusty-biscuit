---
$schema: feature-review.yaml
ready: true
findings: []
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: false
created: '2026-11-22T23:26:48-08:00'
spec: 2026-11-06-merge-triggered-os-runs/spec.md
implemented: false
description: A **feature** review of `2026-11-06-merge-triggered-os-runs/spec.md`
feature: 2026-11-06-merge-triggered-os-runs/review-8.md
previous: 2026-11-06-merge-triggered-os-runs/review-7.md
---

# Review 8

The feature is **production ready** for the scope defined by the revised specification. R7-F1 is verified fixed across all 37 child rows in the repair ledger. All four required matrices retain their cases and assertions, and their individual discovered tests finish below five seconds. The repair also splits ten nearby matrices without changing production behavior. No new finding or human decision is required.

Reviewed the revised specification, implementation plan, both implementation records, previous reviews, and the review-7 repair's Finding Ledger. No earlier review contains a Human rulings section. The author's decisions about the shared queue, independent R2 certification, scoped recovery, and downstream ownership of durable run records remain accepted.

## Previous Finding Verification

The required inventory is the review-7 repair's Finding Ledger in [log.md](log.md). The table checks its four required repairs, ten additional splits, and every clean control. Timings are fresh measurements from complete suites through `suite_runner.run_suite` and `TimedResult`, including each test's setup and teardown. Test names in the table belong to the `repo-deps` Python companion suites: [local validation](../../scripts/ci/test_ci_local.py), [cross-check](../../scripts/ci/test_cross_check.py), [evidence reuse](../../scripts/ci/test_evidence_reuse.py), and [hosted observations](../../scripts/ci/test_hosted_observations.py).

The repair exposes 49 scenario/field rows and 14 guards, plus one shared positive control, replacing 14 matrix tests. That accounts exactly for the suite-count changes: 147 → 152, 93 → 119, and 205 → 224. Inspection against the original bodies confirms that argument combinations, fixture mutations, expected outcomes, and assertions survive. Consolidating identical assertion bodies into shared checks does not remove their execution for any original row. The observation-ID checks still avoid resealing the deliberately invalid identifier; the retry field retains its special validation and absent-field positive control.

All 22 current generated-test groups were checked, including the eight groups predating this repair. Every guard passes, rejects deletion of a generated method, and rejects an added unstamped row: 44 independent negative controls. Those mutations were confined to reviewer-process memory.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R7-F1 — Four previously clean matrices exceed the Level 1 duration limit | R7-F1.1–.37 below, including every ledger control | **verified fixed** | Complete affected suites pass; every discovered test is below five seconds; original cases and guards verified | Nothing |
| R7-F1.1 — Backend-policy matrix: execute/omit/reuse, each below 5 s | All ledger cases and assertions | **verified fixed** | 3 discovered test(s), maximum 0.714 s; original cases/assertions retained; discovery guard and both negative controls pass | Nothing |
| R7-F1.2 — Companion exclusions: WSL2, macOS, Windows, filtered Linux, Linux without suites | All ledger cases and assertions | **verified fixed** | 5 discovered test(s), maximum 1.063 s; original cases/assertions retained; discovery guard and both negative controls pass | Nothing |
| R7-F1.3 — Incomplete capture: three marker pairs | All ledger cases and assertions | **verified fixed** | 3 discovered test(s), maximum 1.576 s; original cases/assertions retained; discovery guard and both negative controls pass | Nothing |
| R7-F1.4 — Observation fields: nine fields, special id/retry handling, positive control | All ledger cases and assertions | **verified fixed** | 9 discovered test(s), maximum 1.123 s; original cases/assertions retained; discovery guard and both negative controls pass; hook positive control passes; ID edits avoid resealing; retry shapes retain their separate loop | Nothing |
| R7-F1.5 — `test_explicit_thread_override_is_preserved_for_every_package` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 1.470 s; original cases/assertions retained | Nothing |
| R7-F1.6 — `test_local_policy_leaves_two_cores_with_one_thread_floor` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 0.637 s; original cases/assertions retained | Nothing |
| R7-F1.7 — `test_each_unix_host_is_shipped_the_producer_consumer_sequence` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 2.728 s; original cases/assertions retained | Nothing |
| R7-F1.8 — `test_no_unix_consumer_can_reach_a_compiler_for_the_package` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 3.137 s; original cases/assertions retained | Nothing |
| R7-F1.9 — `test_the_run_script_is_not_handed_to_a_login_shell` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 3.084 s; original cases/assertions retained | Nothing |
| R7-F1.10 — `test_without_a_mode_every_leg_runs_and_captures_the_archive` | All ledger cases and assertions | **verified fixed** | 4 discovered test(s), maximum 0.920 s; original cases/assertions retained; discovery guard and both negative controls pass | Nothing |
| R7-F1.11 — `test_an_explicit_archive_mode_is_the_default_sequence` | All ledger cases and assertions | **verified fixed** | 2 discovered test(s), maximum 2.106 s; original cases/assertions retained; discovery guard and both negative controls pass | Nothing |
| R7-F1.12 — `test_a_linux_leg_runs_its_cells_companion_suites_into_the_staged_reports` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 1.820 s; original cases/assertions retained | Nothing |
| R7-F1.13 — `test_every_capture_declares_the_workspace_install_directories` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 2.467 s; original cases/assertions retained | Nothing |
| R7-F1.14 — `test_no_host_is_ever_asked_to_apply_a_patch` | All ledger cases and assertions | **verified fixed** | 4 discovered test(s), maximum 1.033 s; original cases/assertions retained; discovery guard and both negative controls pass | Nothing |
| R7-F1.15 — `test_a_unix_host_defaults_to_its_home_coding_dir` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 2.770 s; original cases/assertions retained | Nothing |
| R7-F1.16 — `test_under_r2_a_leg_names_its_branch_and_the_client_decides_the_scope` | All ledger cases and assertions | **verified fixed** | 2 discovered test(s), maximum 1.582 s; original cases/assertions retained; discovery guard and both negative controls pass | Nothing |
| R7-F1.17 — `test_paused_keeps_the_leg_as_a_pending_bundle_and_names_no_predecessor` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 1.345 s; original cases/assertions retained | Nothing |
| R7-F1.18 — `test_every_captured_leg_is_offered_to_the_client_on_every_os` | All ledger cases and assertions | **verified fixed** | 2 discovered test(s), maximum 1.492 s; original cases/assertions retained; discovery guard and both negative controls pass | Nothing |
| R7-F1.19 — `test_a_failed_manifest_step_declines_but_the_tests_ran` | All ledger cases and assertions | **verified fixed** | 2 discovered test(s), maximum 2.073 s; original cases/assertions retained; discovery guard and both negative controls pass | Nothing |
| R7-F1.20 — `test_a_native_mode_run_publishes_nothing_and_fetches_nothing` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 1.972 s; original cases/assertions retained | Nothing |
| R7-F1.21 — `test_every_rig_lists_its_expected_tests_before_running_them` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 2.143 s; original cases/assertions retained | Nothing |
| R7-F1.22 — `test_a_rig_pass_is_rechecked_against_the_documents_its_proof_cites` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 0.733 s; original cases/assertions retained | Nothing |
| R7-F1.23 — `test_a_delayed_pass_published_after_a_newer_failure_is_not_its_retry` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 2.330 s; original cases/assertions retained | Nothing |
| R7-F1.24 — `test_a_retry_naming_its_predecessor_supersedes_it` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 2.241 s; original cases/assertions retained | Nothing |
| R7-F1.25 — `test_hosted_observations` digest matrix | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 2.475 s; original cases/assertions retained | Nothing |
| R7-F1.26 — `test_false_ci_markers_keep_local_policy` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 0.081 s; original cases/assertions retained | Nothing |
| R7-F1.27 — `test_platform_fallback_retains_policy_when_sniff_fails` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 0.319 s; original cases/assertions retained | Nothing |
| R7-F1.28 — `test_canonical_l1_forwards_default_and_preserves_explicit_override` | All ledger cases and assertions | **verified fixed** | 1 discovered test(s), maximum 1.136 s; original cases/assertions retained | Nothing |
| R7-F1.29 — Four smoke rows and guard | All ledger cases and assertions | **verified fixed** | 4 discovered test(s), maximum 0.820 s; original cases/assertions retained; discovery guard and both negative controls pass | Nothing |
| R7-F1.30 — Three CI-marker rows and guard | All ledger cases and assertions | **verified fixed** | 3 discovered test(s), maximum 0.714 s; original cases/assertions retained; discovery guard and both negative controls pass | Nothing |
| R7-F1.31 — Four L2-policy rows and guard | All ledger cases and assertions | **verified fixed** | 4 discovered test(s), maximum 0.722 s; original cases/assertions retained; discovery guard and both negative controls pass | Nothing |
| R7-F1.32 — `test_report_reference_fields` | All ledger cases and assertions | **verified fixed** | 4 discovered test(s), maximum 0.877 s; original cases/assertions retained; discovery guard and both negative controls pass | Nothing |
| R7-F1.33 — `test_collection_envelope` (found by this sweep) | All ledger cases and assertions | **verified fixed** | 5 discovered test(s), maximum 0.879 s; original cases/assertions retained; discovery guard and both negative controls pass | Nothing |
| R7-F1.34 — `test_the_remote_reports_are_discarded_after_each_leg` (found by this sweep) | All ledger cases and assertions | **verified fixed** | 2 discovered test(s), maximum 1.717 s; original cases/assertions retained; discovery guard and both negative controls pass | Nothing |
| R7-F1.35 — `test_a_scoped_request_never_consults_a_matching_receipt` (found by this sweep) | All ledger cases and assertions | **verified fixed** | 2 discovered test(s), maximum 1.531 s; original cases/assertions retained; discovery guard and both negative controls pass | Nothing |
| R7-F1.36 — Generated matrices the review called clean (hosted damage, cell, producer/proof, archive-guard, capture legs, publisher exits) | All ledger cases and assertions | **verified fixed** | Complete local, cross-check, reuse, and hosted suites; generated rows and guards pass below five seconds; 22 guards reject 44 mutations | Nothing |
| R7-F1.37 — evidence-client qualification corpus naming the renamed tests | All ledger cases and assertions | **verified fixed** | Rust qualification replay reads recorded calls and snapshot files through Corpus; it does not import or discover Python test methods | Nothing |

No earlier finding remained open entering review 7. R6-F1's smoke, CI-marker, and L2-policy repairs remain fixed, as rows .29–.31 verify. Earlier functional fixes remain intact: repeated-artifact selection and failed-then-passing evidence (R1-F1), named artifact directories (R1-F2), shared test fixtures (R2-F1), package/dependent reconciliation and inherited projections (R3-F1), planner timing (R4-F1), full-inventory pagination (R4-F2), evidence matrices (R5-F1), and publication retry sleep seams (R5-F2). The new repair completes R7-F1; there is no partial repair or newly failing sibling to carry forward.

## Unblocked Findings

None.

## Blocked Findings

None.

## Recurrence

No finding in this review repeats an earlier defect class. The recurring matrix execution-cost class is now closed for every site in the previous review and repair ledger; `recurrence: false` describes this review's empty finding list.

## Input Robustness Matrix

The latest repair changes test layout, not a production loader or validator. Its moved field matrices retain their original shapes and public verification outcomes. The full feature's input boundaries were also checked in source and their existing tests: admission, artifact binding, run/job facts, resolved plans and blocking decisions, slice proof/results, build/producer status, artifact listings, and run records.

The default remains a located refusal for invalid required input, with no passing proof credited from it. Unavailable evidence schedules required work; missing or invalid dependent outputs block the coverage that needs them. The defined exceptions remain explicit: empty decision/cell/build lists and accounted zero-work plans are valid; supported nullable GitHub/reporting facts remain null; legacy absent/null build digests load but cannot prove a successful archive without its digest; missing-plan reports preserve a reason; historical environment-table event defaults remain readable. The positive hook control proves that the moved malformed-field cases are load-bearing.

The source audit covered `serde(default)`, `Option` presence handling, silent element filtering, `unwrap_or_default()`, and `.ok()` on relevant reads. The admission repository fallback is followed by required validation; artifact suffix parsing selects names rather than defaulting a required field; artifact filtering selects candidates and still requires bound proof; build identities and digests are checked before credit. The shared strict loaders and field validators retain their absent, null, wrong-type, bad-element, empty, duplicate-key, trailing-content, and version controls. No new permissive input path was found.

## Requirement Verification and Limits

A cell means one package activity on one OS. An anchor means the latest commit whose required coverage that OS proved.

| Specification requirement | Verification level and evidence | Assessment |
|---|---|---|
| Main pushes and rechecks share a queue that preserves active work; admission pins main; full dispatch remains separate; no CI schedule | Level 1 executed workflow-shell contracts, workflow contracts recorded in earlier reviews, and current `ci.yml` inspection | Preserved; actual queue replacement is observed after merge |
| Planning never waits for a pending PR; qualifying passes, failures, and conflicts affect only their cells; full dispatch bypasses reuse | Level 1 local-validation, evidence-reuse, affected-scope, and resolved-plan suites; scope/overlay inspection | Verified within the defined contract |
| Carry skipped work from each OS's verified anchor; reopen blocked inheritance; fall back visibly when anchors are unavailable | Level 1 planner regressions and current inherited-probe/dependent-reconciliation inspection | Coverage remains accounted for independently of the latest push delta |
| Certify each OS independently using durable proof and required builds; reject canceled/incomplete attempts; allow accounted zero work | Level 1 Rust public certification/replay tests recorded in the prior review; current `validate_attempt`, `certify_attempt`, `certify_environment`, and protected workflow inspection | One OS's refusal does not stop the others; the whole-run gate supplies no coverage proof |
| Bind artifacts to attempts and retained producers; distinguish test, build, shared-producer, unexecuted, and publication failures; record start times | Level 1 reporter, binding, artifact-directory, and hosted suites; Rust selection/binding reader inspection | Identity, layout, capacity, and attribution fixes retained |
| Retry runner loss once only while the original admitted head is current; handle the race after the retry request | Level 1 runner-loss, admission, and workflow-shell race tests; retry workflow inspection | Stale or unverifiable retries dispatch no work |
| Seed Windows/WSL2 explicitly without depending on a nightly event | Level 1 seed suite and selector/recipe inspection | Preserved |
| Observe real admission/queue latency and independent anchor advancement | The spec's ordinary post-merge observation procedure remains in the implementation record | Deployment observation; not an additional branch-readiness requirement |

No requirement here depends on terminal-emulator rendering or OS keyboard input, so Level 2/3 UI verification is not required. Backend-policy tests exercise scheduling through executable stubs and open no windows. Cross-OS results remain CI's responsibility. Production R2 activation and durable run-record ingestion retain their accepted ownership and prerequisites. This review dispatched no CI run and wrote no external state.

## Verification Results

All **1,908 tests in 13 complete Python suites passed**, with no test at or above five seconds. These suites ran serially. Sniff reports ten logical cores; suite-boundary one-minute loads were 2.85–8.39. No loaded-host exemption was needed. Raw logs, per-test durations, boundary loads, and guard results are retained locally in `/tmp/merge-review-8/`.

| Suite | Passed | Maximum test duration | Duration result |
|---|---|---|---|
| `test_ci_local` | 152 | 3.280 s | Below five seconds |
| `test_cross_check` | 119 | 3.613 s | Below five seconds |
| `test_evidence_reuse` | 224 | 2.330 s | Below five seconds |
| `test_hosted_observations` | 54 | 3.200 s | Below five seconds |
| `test_affected_scope` | 709 | 3.483 s | Below five seconds |
| `test_resolved_plan` | 141 | 1.680 s | Below five seconds |
| `test_local_evidence` | 37 | 0.662 s | Below five seconds |
| `test_post_merge_report` | 70 | 0.244 s | Below five seconds |
| `test_runner_loss` | 94 | 0.013 s | Below five seconds |
| `test_seed` | 39 | 0.458 s | Below five seconds |
| `test_artifact_dirs` | 27 | 0.025 s | Below five seconds |
| `test_artifact_binding` | 18 | 0.004 s | Below five seconds |
| `test_schema` | 224 | 0.005 s | Below five seconds |

The runner used the canonical suite loader and timing result (`suite_runner.run_suite` / `TimedResult`). The initial artifact-binding invocation used a pluralized module name and failed to import; the corrected `test_artifact_binding` suite then ran all 18 tests successfully. An initial reviewer-only guard harness called a fixture-dependent method without setup; it was corrected to select only guard methods by syntax before running the 22 guards and 44 negative controls. Neither harness error is a product failure or counted as a test pass.

Workflow lint on `ci.yml`, `_area-ci.yml`, `_package-ci.yml`, `_wsl-ci.yml`, `evidence-ingest.yml`, and `ci-infra-retry.yml` exits 1 with exactly the two previously recorded `SC2153` informational diagnostics for `COMPLETION`. Both steps explicitly supply that variable through `env:`; there is no new diagnostic or missing assignment.

No Rust, workflow, schema, shared row helper, or production source changed in the latest repair. Those unchanged paths were inspected; this review retains the prior review's recorded canonical results rather than claiming fresh Rust runs: evidence-client 829 passed/1 skipped, test-toolkit 586 passed/4 skipped, and repo-deps 1,151 passed/1 skipped, each with no test at or above five seconds. The repair also records a later clean repo-deps run. The changed Python suites and relevant planner/reporting readers were measured afresh above.

## Implementation Record Corrections

No statement in either implementation record was verified false. The repair's test-splitting and case-retention claims are supported by source comparison, discovered row counts, guard negative controls, and fresh complete-suite timings. Earlier per-run durations remain historical measurements. No correction to either record is needed.

Only this review, review 7's `next` metadata, and the spec's requested `review_iterations: 8` and `completed: true` metadata were changed. Review 7's `implemented` and `implemented_by` claims remain unchanged. The specification body and lifecycle location remain unchanged; no implementation, test, branch, worktree, or commit was changed.
