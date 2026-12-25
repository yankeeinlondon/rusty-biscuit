---
$schema: feature-review.yaml
ready: false
findings:
  - 'R6-F1 (high): Two local-validation matrices retain Level 1 duration failures'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: true
created: '2026-11-22T22:18:56-08:00'
spec: 2026-11-06-merge-triggered-os-runs/spec.md
implemented: true
description: A **feature** review of `2026-11-06-merge-triggered-os-runs/spec.md`
feature: 2026-11-06-merge-triggered-os-runs/review-6.md
previous: 2026-11-06-merge-triggered-os-runs/review-5.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/log.md
implemented_by: claude/opus
next: 2026-11-06-merge-triggered-os-runs/review-7.md
---

# Review 6

The feature is **not production ready** under the required test-duration gate. Both review-5 findings are verified fixed. One new finding covers two unchanged sibling tests in the local-validation suite; it does not reopen those repairs. No additional production behavior defect was found in the scheduling, certification, artifact selection, or reporting paths examined.

Reviewed the specification, implementation plan, all five earlier reviews, both implementation records, and the review-5 repair's Finding Ledger. No earlier review contains Human rulings. The specification's decisions about the shared queue, independent R2 certification, manual recovery, and downstream ownership of durable run records remain accepted. No finding requires a human decision.

## Previous Finding Verification

Required instances are the previous review's child rows and the repair ledger's additional siblings. Tests were measured with the canonical Python runner's `run_suite` and `TimedResult`, including setup and teardown, without changing their inputs or assertions. Full suites ran serially. Rust verification is recorded below.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R5-F1 — Evidence contract matrices exceed the Level 1 time limit | R5-F1.1–.10 and repair siblings R5-S1–S5 below | **verified fixed** | Original matrices split with their assertions and positive controls preserved; complete affected suites measured | Nothing in the required instances; R6-F1 identifies different tests |
| R5-F1.1 — Hosted artifact-damage matrix | Eight scenarios and discovery guard | **verified fixed** | Eight `test_artifact_damage__*` cases passed, maximum 0.735 s; guard passed; control still earns credit and all seven damage cases refuse it | Nothing |
| R5-F1.2 — Cell-field matrix | All 13 fields, their original shapes, positive control, guard | **verified fixed** | Thirteen discovered tests passed, maximum 0.696 s; `use_cell_control` keeps optional fields load-bearing; control and guard passed | Nothing |
| R5-F1.3 — Producer/proof matrix | All ten fields, original shapes, positive control, guard | **verified fixed** | Ten discovered tests passed, maximum 0.779 s; control and guard passed; remaining `walk` callers retain explicit positive controls | Nothing |
| R5-F1.4 — Hosted recovery exclusions | Existing recovery matrix | **verified fixed** | Complete 54-test hosted suite passed; maximum across the entire suite 2.603 s | Nothing |
| R5-F1.5 — Observation-field matrix | Original shape checks and control | **verified fixed** | Complete evidence-reuse suite passed; observation matrix 4.870 s | Nothing |
| R5-F1.6 — Report-reference matrix | Original shape checks and control | **verified fixed** | Complete evidence-reuse suite passed; all 205 tests below five seconds | Nothing |
| R5-F1.7 — Other hosted/evidence tests | Every other discovered test | **verified fixed** | 205 evidence-reuse and 54 hosted tests passed below five seconds | Nothing |
| R5-F1.8 — Planner suites and scanner consumers | All cases, including renamed rows and guards | **verified fixed** | 709 affected-scope and 141 resolved-plan tests passed below five seconds; shared `row_tests` preserves collision refusal and closure capture | Nothing |
| R5-F1.9 — Rust client and shared-fixture suites | Evidence-client and test-toolkit L1 suites | **verified fixed** | Canonical package runs, including replay, qualification, run-record, workflow, and all four kache binaries; results below | Nothing |
| R5-F1.10 — Repo-deps archive control and package tests | Complete Rust package suite | **verified fixed** | Canonical package run and duration results below | Nothing |
| R5-F2 — Rig publication failure waits through production backoff | R5-F2.1–.4 | **verified fixed** | Required repaired failure case 0.749 s; real `publish` retries still run with recording no-op sleep; production retry policy unchanged | Nothing |
| R5-F2.1 — Rig failure qualification | Local proof, remote absence, retry handling and command wiring | **verified fixed** | In-process public rig entry point asserts exit 4, local-only message, four backoffs, local qualified proof and independent remote-reader rejection; CLI success/no-push tests passed | Nothing |
| R5-F2.2 — Direct publication callers | Race, refusal, retry and merge controls | **verified fixed** | Explicit no-op sleep retained; complete evidence-reuse suite passed below five seconds | Nothing |
| R5-F2.3 — Hosted publication failures | Refused push and unreachable remote | **verified fixed** | Explicit no-op sleep and bounded attempts retained; complete hosted suite passed below five seconds | Nothing |
| R5-F2.4 — Other rig/publication callers | Success, no-push, validation refusal, already-local cases | **verified fixed** | Complete evidence-reuse/hosted/cross-check suites passed; inspected paths cannot reach an unbounded production wait | Nothing |
| R5-S1 — Workflow-scope fixture and recheck matrix | Changed-file identity, original 19 tests, all authority rows | **verified fixed** | Fixture now changes Rust source only; 35 workflow-scope tests passed, maximum 3.502 s; notes/R2/paused recheck cases remain discovered | Nothing; the separate `CiLocalTests` case is R6-F1.1 |
| R5-S2 — Archive-guard exclusion matrix | Four rows and guard | **verified fixed** | Four discovered exclusion cases passed, maximum 1.266 s; discovery guard passed | Nothing |
| R5-S3 — Cross-check publication backoff | Real script/publisher, retained local proof, remote absence | **verified fixed** | Failure case 1.932 s; fixture wrapper loads the real module and changes only sleep; `main` still raises its actual publication exit | Nothing |
| R5-S4 — Cross-check capture and exit matrices | Seven capture rows, four publisher exits, both guards | **verified fixed** | All rows and guards passed; respective maxima 0.951 / 1.468 s | Nothing |
| R5-S5 — Per-test timing visibility | Callback timing, threshold, canonical runner wiring | **verified fixed** | Both runner tests passed in affected-scope; five-second threshold matches nextest; suite registry still invokes `suite_runner.py` | Nothing |

No earlier finding was open after review 5. Additional regression checks retain the earlier closures: R1-F1's attempt/digest selection and failed-then-passing replay; R1-F2's named artifact directories; R2-F1's shared fixture; R3-F1's owner/dependent reconciliation and inherited-cell projections; R4-F1's planner timing; and R4-F2's full-inventory pagination. None is partially fixed or regressed.

## Unblocked Findings

### R6-F1 (high): Two local-validation matrices retain Level 1 duration failures

**Authority — defect and the mandatory review test gate:** this review must report “any slow test ... in the implementer's recorded runs or your own.” A quiet-host Level 1 test above five seconds fails. The repair record reports a **5.23 s** smoke-selection matrix at load **5.5** on ten logical cores. This review measured a second, **5.689 s** thread-policy matrix in the complete local-validation suite. Both are ordinary `repo-deps` Level 1 companion tests: the suite registry in `scripts/ci/affected_scope.py` schedules `test_ci_local.py`. Their assertion success does not satisfy the duration gate.

**Class:** a single discovered test repeats subprocess-backed scenarios, putting their combined cost inside one Level 1 test budget. These are unchanged siblings of the earlier matrix-duration findings, not failures of the repaired evidence matrices or retry seams.

The [smoke-selection test](../../scripts/ci/test_ci_local.py:410) calls `run_recipe` four times: explicit smoke mode, all-package selection, lint-only selection, and a dirty checkout. Each creates a fixture and invokes the real recipe. The [thread-policy test](../../scripts/ci/test_ci_local.py:919) calls `run_policy` 21 times: three CI markers across seven core counts. Each recreates its fixture and invokes `just` and its Python executable stubs.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R6-F1.1 | `CiLocalTests.test_a_run_that_cannot_earn_reuse_says_why_and_never_starts_the_hook` | All four original smoke/no-hook scenarios | Implementer: **5.23 s** in suite, 2.7–2.9 s alone; this review: 3.506 s in suite, 3.685 s alone | Repair required: retain every scenario below five seconds in its discovered test |
| R6-F1.2 | `ThreadPolicyTests.test_each_ci_marker_keeps_all_cores_on_small_runners` | All three markers × seven core counts | This review: **5.689 s** in suite, 2.173 s alone | Repair required: retain every marker/core assertion below five seconds in its discovered test |

The first result was incorrectly described as cleared by the loaded-host allowance. That allowance requires load well above the core count. The recorded one-minute load of 5.5 is below ten cores; a fast isolated repeat does not clear a quiet-run failure. For this review's local suite, one-minute load was sampled at 5.44 during `SelectedInterpreterTests`, immediately before `ThreadPolicyTests`, and 4.88 after the suite. The host's earlier heavy load had subsided by these tests. Later isolated measurements explain the variability but do not erase either quiet-suite failure.

**Smallest recommended repair:** give the four smoke scenarios individual discovered tests, and split the thread-policy matrix by marker or by marker/core row. Use the existing `row_tests` helper and guards, retain every assertion and the current fixtures, then measure the complete local-validation suite and the changed tests alone. No production change, new timing framework, retry, timeout increase, tier change, or reduced coverage is needed.

The sweep includes all discovered tests in the four modified execution-heavy suites, both planner suites that share the row helper, their positive controls and guards, and the Rust package controls. To make the sibling inventory explicit, the following sites repeat the same execution helpers inside a loop; all their original fixture rows ran. The two failures above are excluded from this clean-site table. Each clean row's expected result is preserved assertions with a duration below five seconds.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R6-F1.3 | `test_ci_local.CiLocalTests.test_explicit_thread_override_is_preserved_for_every_package` | Every existing fixture row | Clean: 1.750 s | Preserve assertions; below five seconds |
| R6-F1.4 | `test_ci_local.CiLocalTests.test_an_unhostable_l2_cell_fails_only_where_the_plan_executes_it` | Every existing fixture row | Clean: 2.278 s | Preserve assertions; below five seconds |
| R6-F1.5 | `test_ci_local.ThreadPolicyTests.test_local_policy_leaves_two_cores_with_one_thread_floor` | Every existing fixture row | Clean: 0.886 s | Preserve assertions; below five seconds |
| R6-F1.6 | `test_ci_local.ThreadPolicyTests.test_l2_policy_takes_half_the_cores_rounded_down_on_every_host` | Every existing fixture row | Clean: 3.945 s | Preserve assertions; below five seconds |
| R6-F1.7 | `test_cross_check.CrossCheckShipTests.test_each_unix_host_is_shipped_the_producer_consumer_sequence` | Every existing fixture row | Clean: 2.806 s | Preserve assertions; below five seconds |
| R6-F1.8 | `test_cross_check.CrossCheckShipTests.test_no_unix_consumer_can_reach_a_compiler_for_the_package` | Every existing fixture row | Clean: 2.866 s | Preserve assertions; below five seconds |
| R6-F1.9 | `test_cross_check.CrossCheckShipTests.test_the_run_script_is_not_handed_to_a_login_shell` | Every existing fixture row | Clean: 2.856 s | Preserve assertions; below five seconds |
| R6-F1.10 | `test_cross_check.CrossCheckShipTests.test_without_a_mode_every_leg_runs_and_captures_the_archive` | Every existing fixture row | Clean: 4.216 s | Preserve assertions; below five seconds |
| R6-F1.11 | `test_cross_check.CrossCheckShipTests.test_an_explicit_archive_mode_is_the_default_sequence` | Every existing fixture row | Clean: 3.630 s | Preserve assertions; below five seconds |
| R6-F1.12 | `test_cross_check.CrossCheckShipTests.test_a_linux_leg_runs_its_cells_companion_suites_into_the_staged_reports` | Every existing fixture row | Clean: 1.847 s | Preserve assertions; below five seconds |
| R6-F1.13 | `test_cross_check.CrossCheckShipTests.test_legs_whose_cell_owes_no_companion_run_none` | Every existing fixture row | Clean: 4.535 s | Preserve assertions; below five seconds |
| R6-F1.14 | `test_cross_check.CrossCheckShipTests.test_every_capture_declares_the_workspace_install_directories` | Every existing fixture row | Clean: 1.800 s | Preserve assertions; below five seconds |
| R6-F1.15 | `test_cross_check.CrossCheckSourceIdentityTests.test_no_host_is_ever_asked_to_apply_a_patch` | Every existing fixture row | Clean: 4.161 s | Preserve assertions; below five seconds |
| R6-F1.16 | `test_cross_check.CrossCheckLayoutTests.test_a_unix_host_defaults_to_its_home_coding_dir` | Every existing fixture row | Clean: 2.783 s | Preserve assertions; below five seconds |
| R6-F1.17 | `test_cross_check.RigPublicationRunTests.test_under_r2_a_leg_names_its_branch_and_the_client_decides_the_scope` | Every existing fixture row | Clean: 3.054 s | Preserve assertions; below five seconds |
| R6-F1.18 | `test_cross_check.RigPublicationRunTests.test_paused_keeps_the_leg_as_a_pending_bundle_and_names_no_predecessor` | Every existing fixture row | Clean: 1.595 s | Preserve assertions; below five seconds |
| R6-F1.19 | `test_cross_check.RigPublicationRunTests.test_an_incomplete_remote_capture_passes_no_fact_it_did_not_record` | Every existing fixture row | Clean: 4.368 s | Preserve assertions; below five seconds |
| R6-F1.20 | `test_cross_check.RigPublicationRunTests.test_every_captured_leg_is_offered_to_the_client_on_every_os` | Every existing fixture row | Clean: 2.990 s | Preserve assertions; below five seconds |
| R6-F1.21 | `test_cross_check.RigPublicationRunTests.test_a_failed_manifest_step_declines_but_the_tests_ran` | Every existing fixture row | Clean: 2.693 s | Preserve assertions; below five seconds |
| R6-F1.22 | `test_cross_check.RigPublicationRunTests.test_a_native_mode_run_publishes_nothing_and_fetches_nothing` | Every existing fixture row | Clean: 1.914 s | Preserve assertions; below five seconds |
| R6-F1.23 | `test_cross_check.RigPublicationRunTests.test_every_rig_lists_its_expected_tests_before_running_them` | Every existing fixture row | Clean: 1.855 s | Preserve assertions; below five seconds |
| R6-F1.24 | `test_evidence_reuse.ObservationReportTests.test_a_rig_pass_is_rechecked_against_the_documents_its_proof_cites` | Every existing fixture row | Clean: 0.609 s | Preserve assertions; below five seconds |
| R6-F1.25 | `test_evidence_reuse.PublicationTests.test_a_delayed_pass_published_after_a_newer_failure_is_not_its_retry` | Every existing fixture row | Clean: 2.040 s | Preserve assertions; below five seconds |
| R6-F1.26 | `test_evidence_reuse.PublicationTests.test_a_retry_naming_its_predecessor_supersedes_it` | Every existing fixture row | Clean: 2.014 s | Preserve assertions; below five seconds |
| R6-F1.27 | `test_hosted_observations.ObservationFieldMatrixTests.test_digests_that_are_well_formed_but_wrong_publish_and_then_earn_no_credit` | Every existing fixture row | Clean: 1.963 s | Preserve assertions; below five seconds |
| R6-F1.28 | `test_ci_local.ThreadPolicyTests.test_false_ci_markers_keep_local_policy` | Every existing fixture row | Clean: 0.088 s | Preserve assertions; below five seconds |
| R6-F1.29 | `test_ci_local.ThreadPolicyTests.test_platform_fallback_retains_policy_when_sniff_fails` | Every existing fixture row | Clean: 0.434 s | Preserve assertions; below five seconds |
| R6-F1.30 | `test_ci_local.L1ThreadForwardingTests.test_canonical_l1_forwards_default_and_preserves_explicit_override` | Every existing fixture row | Clean: 1.244 s | Preserve assertions; below five seconds |

Generated row groups are also clean: eight hosted damage scenarios; thirteen cell fields; ten producer/proof fields; four archive-guard exclusions; seven capture legs; four publisher exits; all affected-scope rows and their discovery guards. No renamed test was dropped from discovery or moved to another tier. Other tests in these complete suites were below five seconds; the full suite summary follows.

## Blocked Findings

None.

## Recurrence

R6-F1 repeats the subprocess-matrix execution-cost class of **review-5.md, R5-F1**, **review-4.md, R4-F1**, and **review-2.md, R2-F1**. R6-F1.1 and R6-F1.2 are unchanged siblings in `test_ci_local.py`; they are neither regressions introduced by the repairs nor partial repairs of review 5's three named evidence matrices. The latest repair's sweep reached the first case but misclassified its recorded load; the second remained inside a 21-row loop. That sweep should have applied the duration rule to both and checked the other `run_policy` callers, now inventoried above. This is a finite set of existing tests, not a request to add protection for increasingly contrived inputs.

## Input Robustness Matrix

The latest repair adds no configuration loader or production parser. It relocates test matrices and adds timing/row-discovery helpers. The feature's existing JSON boundaries retain a default located refusal for malformed required fields or documents, with no passing proof published. Missing required artifact data is unavailable, not successful evidence. Explicitly nullable binding facts and missing/null build digests retain their documented meanings; a successful consumer still needs its build's digest. A missing dependent slice/status is reported unavailable and blocks its consumers.

Checked the admission, binding, slice/build, record and artifact-listing readers and their existing shape tests. Python schema/binding/report suites cover required-field absence, null, wrong types, invalid collection elements, empty values, duplicates, trailing content and version refusal. The Rust public reader/certification controls cover the corresponding strict boundaries. No new required-field `serde(default)`, silent element filtering, or permissive parse fallback was introduced. The string fallback in `run_records::repository_name` is followed by required-value validation; artifact suffix parsing does not supply a missing document field. The evidence field-shape assertions remain in the split tests. R6-F1 requires splitting execution cost, not removing matrix cases.

## Requirement Verification and Limits

| Requirement | Verification level and evidence examined | Assessment |
|---|---|---|
| Main push/recheck share a noncanceling queue; admit current main; full dispatch stays separate; no schedule | Level 1 workflow contracts, executed shell contracts, workflow inspection | Appropriate before deployment |
| PR CI never delays scope; qualifying pass/failure/conflict affects individual cells | Level 1 complete planner suites, qualification and replay controls; scope shell inspection | Contract preserved |
| Carry coverage from each environment's anchor, reopen superseded inheritance, expose full fallback | Level 1 resolved-plan/reconciliation suites and public anchor tests | Earlier selection repair preserved |
| Independent environment certification, shared-build failures, durable proof, canceled and zero-work attempts | Level 1 public certification tests and replays; `validate_attempt`/`certify_environment` inspection | Global gate result remains outside coverage proof; one environment's error does not stop another |
| Attempt-bound artifacts, retained results, failure/build attribution, request timing | Level 1 public client/report/binding/download tests and workflow contracts | Earlier identity, directory and capacity repairs preserved |
| Seed Windows/WSL2 without the retired schedule | Level 1 seed suite and planner controls | Preserved |
| Live queue replacement and mixed-OS anchor advancement | Spec's ordinary post-merge observation procedure | Deployment observation; no additional branch blocker |

No requirement needs a real terminal or OS keyboard injection. Cross-OS execution proof remains CI's responsibility. R2 activation and downstream durable-record ingestion retain their decided ownership; this review does not require a live full-scope run.

## Verification Results

Python suites ran serially through the canonical runner's public `run_suite`, using its `TimedResult`. Raw logs and per-test timings are under `/tmp/merge-review6-*`. The following results include all discovered tests and setup/teardown time:

| Suite | Assertion passes | Maximum test duration | Timing result |
|---|---|---|---|
| `test_evidence_reuse` | 205 | 4.870 s | Below five seconds |
| `test_hosted_observations` | 54 | 2.603 s | Below five seconds |
| `test_ci_local` | 136 | 5.689 s | Fails: R6-F1.2 |
| `test_cross_check` | 93 | 4.535 s | Below five seconds |
| `test_affected_scope` | 709 | 3.486 s | Below five seconds |
| `test_resolved_plan` | 141 | 2.122 s | Below five seconds |
| `test_local_evidence` | 37 | 1.310 s | Below five seconds |
| `test_post_merge_report` | 70 | 0.225 s | Below five seconds |
| `test_runner_loss` | 94 | 0.014 s | Below five seconds |
| `test_seed` | 39 | 0.689 s | Below five seconds |
| `test_artifact_dirs` | 27 | 0.023 s | Below five seconds |
| `test_artifact_binding` | 18 | 0.003 s | Below five seconds |
| `test_schema` | 224 | 0.005 s | Below five seconds |

The runner's own two timing tests live in `test_affected_scope.py` and passed there. Both isolated local tests passed their assertions; their timings appear in R6-F1.

- Evidence client library and CLI: `just test` in `evidence-client/`; **829 passed, 1 skipped**, none at or above five seconds; maximum 3.264 s.
- Test toolkit, including workflow and all kache contracts: `just test test-toolkit`; **586 passed, 4 skipped**, none at or above five seconds; maximum 4.821 s.
- Repo-deps Rust package, including the archive control: `just test repo-deps`; **1151 passed, 1 skipped**, none at or above five seconds; maximum 4.512 s.

`actionlint` on `ci.yml`, the three reusable area/package/WSL workflows, ingestion and retry exits 1 with only the same two previously recorded `SC2153` informational diagnostics for `COMPLETION` supplied through step environments in `_package-ci.yml`. No new diagnostic was found.

## Implementation Record Corrections

Corrected [log.md](log.md)'s review-5 repair statement that its 5.23 s local-validation result qualified for the loaded-host allowance. The dated note preserves its actual suite and isolated measurements, explains why the recorded load fails that condition, and records the independent `sniff cpu --json` core-count check. This factual correction is not a separate finding or human-review item; the remaining slow test itself is R6-F1.1. No verified false statement in `implementation-log.md` required a correction.

Only this review, the implementation-log correction in `log.md`, review 5's `next` metadata, and the specification's `review_iterations` were edited. Review 5's `implemented` and `implemented_by` claims are unchanged. The spec is not marked completed. No production code, tests, specification body, branch, worktree, commit, dispatch, or lifecycle directory was changed.
