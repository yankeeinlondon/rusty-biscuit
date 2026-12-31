---
$schema: feature-review.yaml
ready: false
findings:
  - 'R3-F1 (high): L1 validation stalls across Rust and maintenance-routing checks'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: false
created: 2026-11-27T05:30:43-08:00
spec: 2026-11-17-too-much-work/spec.md
implemented: false
description: A **fix** review of `2026-11-17-too-much-work/spec.md`
fix: 2026-11-17-too-much-work/review-3.md
previous: 2026-11-17-too-much-work/review-2.md
next: 2026-11-17-too-much-work/review-4.md
log: /Volumes/coding/rusty-biscuit/fixes/2026-11-17-too-much-work/log.md
implemented_by: claude/opus
---

# Review 3

The three previous findings are verified fixed. No new production behavior defect was established. Readiness remains false because an initial canonical Level 1 run timed out eight tests at approximately 30 seconds each. Subsequent individual measurements and a repeat suite passed quickly; they narrow the problem to execution conditions rather than proving the original timeout run harmless. The review instructions explicitly count a test reaching ten seconds as failing even when it is fast alone.

## Previous Finding Verification

I read both earlier reviews and the repair's Finding Ledger before checking the implementation. Neither earlier review contains a pending human ruling or an open blocked finding. Review 2 verified every enumerated Review 1 instance; its newly found legacy-transport and narrowed-selection siblings are checked below under their own original IDs.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R2-F1: Legacy hook submissions cannot carry maintenance evidence | R2-F1.1–R2-F1.6, plus ledger children R2-F1.S1–R2-F1.S3: companion-only/mixed legacy hooks, active controls, hosted controls, qualification, shared inbox validation, durable ingestion, mirrors, and staged transport | **verified fixed** | The public record → projection → capture → inbox → read-back → ingest → qualification tests pass for both generations and both cell forms. A version-1 manifest explicitly binds the case listing; version 2 retains its attempt-proof binding. Wrong-environment qualification is refused. Instance evidence below. | Nothing from this finding. |
| R2-F2: Hook captures discard planned reader filters | R2-F2.1–R2-F2.8, plus ledger children R2-F2.S1–R2-F2.S6: narrowed mixed/ordinary/multiple cells, whole-tier controls, hosted/WSL2/cross-check, verifier, executor, failed-cell reruns, other callers, features, and cross-host behavior | **verified fixed** | The hook forwards each executing cell's own planned filter. Capture sessions round-trip differing selections and finish writes each selection into its proof. Public capture and qualification tests pass, including active and legacy narrowed mixed hooks. Mismatched selections remain refused. Instance evidence below. | Nothing from this finding. |
| R2-F3: Current documentation still describes 14 sweep cases | R2-F3.1–R2-F3.3: both examples in test-input documentation, both CI overview/table descriptions, and the repo skill | **verified fixed** | All five sites now describe the registered case set without copying its count. The registration and actual runner both enumerate 16 cases; every case passed under `/bin/bash`. | Nothing. Historical 14-case measurements correctly remain historical. |

### Required-instance checks

| Instances | Implementation and independent verification |
| --- | --- |
| R2-F1.1, R2-F1.2 | `inbox::maintenance::a_legacy_hook_recorded_companion_only_cell_is_admitted_and_qualifies_on_its_environment` and `a_legacy_hook_recorded_mixed_cell_cites_both_reports_and_qualifies_on_its_environment` pass. Their shared helper checks the actual version-1 manifest, retained case listing, both report kinds where applicable, inbox read-back, durable ingestion, Ubuntu acceptance, and macOS refusal. |
| R2-F1.3 | The corresponding active hook tests pass and assert that `case_listing` is absent from version 2; the attempt proof supplies its binding. |
| R2-F1.4, R2-F1.5 | Hosted and maintenance qualification tests pass. Hosted observations retain their original proof/listing route. Legacy qualification still checks the maintenance input identity and environment without inventing an attempt proof. |
| R2-F1.6 | `InboxCell::read` uses the shared strict optional-member validator. Manifest invariants require an exact attachment, version 1, and a listing different from the selected Cargo listing. The shared payload reader further requires a hook observation citing its own maintenance results. Public malformed-member and invalid-binding tests pass. |
| R2-F1.S1 | `persist_inbox` stores both manifest-bound selected listings and case listings before checking retained attachments. The end-to-end tests qualify again from durable storage after ingestion. |
| R2-F1.S2 | The public inbox-manifest reader is Rust; the Python and TypeScript observation-contract mirrors do not independently read this manifest. No second `case_listing` validator requires an update. |
| R2-F1.S3 | `PublicListings` carries separate selected and case maps. `project_hook`, `save_listings`, `load_listings`, and `prepare_with_listings` preserve them. The end-to-end tests compare the loaded maps with the originals; the hook tests exercise the real caller. |
| R2-F2.1, R2-F2.2 | Both active and legacy narrowed mixed hook tests pass. `a_captured_narrowed_reader_proves_its_planned_filter_and_qualifies` verifies the ordinary reader path. |
| R2-F2.3, R2-F2.4 | `one_capture_of_differently_selected_cells_proves_each_cells_own_filter` and `begin_binds_each_cells_own_filter_and_names_only_a_mismatched_cell` pass. Whole-tier companions and commands retain their own unfiltered selection beside narrowed work. |
| R2-F2.5, R2-F2.6, R2-F2.7 | Package and WSL2 captures forward `TEST_FILTER`; their runs/listings receive `BISCUIT_TEST_NARROW`. Cross-check forwards its selected filter, and the filtered rig-publication test passes. These single-selection callers retain the existing top-level session spelling. |
| R2-F2.8 | Finish reads `document.filter(&cell)` for each proof. `a_cell_captured_with_another_selection_than_planned_is_smoke_and_refused` passes; qualification still rejects `execution-filter` mismatches. |
| R2-F2.S1, R2-F2.S2 | The local recipe forwards the plan's narrowing to both listing and execution. Hook `selection()` now mirrors the executor: reused failed whole-tier L1/L2 cells rerun; narrowed reused failures do not. The hook selection and proof tests pass in the 239-test hook run. |
| R2-F2.S3 | Both WSL2 guest steps now export `BISCUIT_TEST_NARROW`, matching capture's filter. This fixes the actual executor handoff, not merely the proof description. |
| R2-F2.S4, R2-F2.S5 | CLI and rig consumers use per-cell session selection. The hook leaves feature overrides unset, so proofs retain their individual planned features. Session reader and CLI/rig tests pass. |
| R2-F2.S6 | The hook's host-environment selection and the verifier's document-only cross-host exception remain intact. Missing hook proof leaves the hosted cell executing; it does not credit maintenance work on another environment. This previously accepted limitation is not reopened. |
| R2-F3.1, R2-F3.2, R2-F3.3 | Inspected `docs/cicd/test-inputs.md`, `docs/topics/ci-cd.md`, and `.claude/skills/rust-devops/ci-cd.md`; the stale current case counts are gone. |

## Unblocked Findings

### R3-F1 (high): L1 validation stalls across Rust and maintenance-routing checks

**Authority: spec, Phase 3, “Run relevant canonical package checks,” together with this review's required test gate:** “A test at 10 s or longer fails, whatever it takes alone.” Every slow test in the reviewer's own runs must be reported. The ordinary evidence-client recipe below produced eight actual 30-second timeouts, including tests of the proof contracts changed by this fix. The resulting run is failed validation, even though a subsequent run passes. This finding does not assert that production qualification logic returned a wrong answer.

**Defect class:** Level 1 checks exceed their execution budget under a shared startup or host execution stall, despite completing their assertions quickly on subsequent measurements.

Reproduction from `evidence-client/`:

```sh
just test capture inbox hosted execution qualification recording lifecycle attempt_proof plan_generations maintenance
```

Nextest run `fc8a9408-4de3-45e1-9eae-01705b1a38c8` selected 353 tests across four binaries. Its first eight tests timed out; 345 selected tests never ran. The summary reports 30.015–30.016 seconds per timed-out test. I stopped the stalled invocation rather than claiming it passed. Planner and repo-deps validation and a Python run were also in progress initially; I stopped those before isolated measurements. The interrupted runs are not passing evidence and their setup interruptions are not additional test failures.

The host is a 10-core Apple M1 Max, observed with `sniff hardware --json`. A load sample after stopping the stalled work was 9.33 / 9.09 / 9.13; that is not a measurement of load at each timeout. Simple file-reading processes also stalled. The OS skill documents a macOS first-execution/code-signing backlog with this symptom, but no sample of a blocked process was captured here, so that cause remains a hypothesis. Do not translate it into a claimed diagnosis or modify these tests' assertions on that basis.

Every timed-out test was subsequently measured alone and in the same 353-test recipe. The entire repeat run passed in 13.511 seconds, with no test at or above five seconds. The table preserves both facts rather than replacing the failed run with its successful repeat.

| Child ID | Site / test | Initial run | Alone | Repeat suite | Expected result |
| --- | --- | --- | --- | --- | --- |
| R3-F1.1 | evidence-client L1: `attempt_proofs::a_proof_reference_needs_exactly_one_member_attachment` | TIMEOUT, 30.015 s | 0.024 s | 0.014 s | Completes within the L1 budget |
| R3-F1.2 | evidence-client L1: `attempt_proofs::an_attachment_manifest_refuses_attempt_proof_members` | TIMEOUT, 30.016 s | 0.012 s | 0.013 s | Same |
| R3-F1.3 | evidence-client L1: `attempt_proofs::a_failed_or_shared_checkout_is_retained_but_cannot_prove_a_pass` | TIMEOUT, 30.016 s | 0.013 s | 0.017 s | Same |
| R3-F1.4 | evidence-client L1: `attempt_proofs::a_version_1_record_refuses_any_proof_map` | TIMEOUT, 30.016 s | 0.014 s | 0.020 s | Same |
| R3-F1.5 | evidence-client library: `github::tests::inbox_activity_token_uses_the_workflow_identity_or_host_precedence` | TIMEOUT, 30.016 s | 0.011 s | 0.016 s | Same |
| R3-F1.6 | evidence-client library: `github::tests::inbox_activity_typed_fields_reject_wrong_shapes` | TIMEOUT, 30.016 s | 0.011 s | 0.014 s | Same |
| R3-F1.7 | evidence-client library: `github::tests::inbox_activity_continuation_cannot_change_the_bound_request` | TIMEOUT, 30.015 s | 0.011 s | 0.014 s | Same |
| R3-F1.8 | evidence-client library: `github::tests::inbox_activity_uses_ref_filtered_cursor_reads_and_exact_permission` | TIMEOUT, 30.016 s | 0.019 s | 0.031 s | Same |
| R3-F1.9 | Other selected capture/inbox/hosted/qualification tests and both CLI targets | Not reached in failed run | — | All selected tests pass; none ≥5 s | Clean repeat controls, not proof of the original startup cause |

The same symptom recurred while checking the Python maintenance-routing fixtures: the ordinary-package case reported `ERROR`, then the following shared-cell case stalled and I interrupted that suite. The interruption prevented unittest from printing the preceding exception, so its exact cause is not claimed. On a separate timed run, the ordinary-package case passed its assertions but took **5.559 seconds**, which is still over the quiet-host L1 budget. I then swept every test in that fixture class, with per-test timing through unittest's public result hooks. All nine passed quickly in that later class run. The class setup prepares the same three real-planner plans for the cases; neither the original error nor the 5.559-second measurement is credited as a passing validation result.

| Child ID | Site in `scripts/ci/test_ci_local.py`, `MaintenanceRoutingTests` | Shape tested | Earlier result | Later class-run result | Expected result |
| --- | --- | --- | --- | --- | --- |
| R3-F1.10 | `test_an_ordinary_package_plan_still_runs_its_cargo_gates_beside_the_attachment` | Mixed Rust source and maintenance | ERROR during stall; later 5.559 s alone with assertions passing | Pass, 0.741 s | Pass within the L1 budget |
| R3-F1.11 | `test_on_macos_the_shared_cells_attachment_is_outstanding_and_its_reader_still_runs` | Shared reader/maintenance plan on macOS | Interrupted during stall; separate measurement 4.492 s | Pass, 0.793 s | Same; interrupted invocation establishes no test outcome |
| R3-F1.12 | `test_a_failing_case_fails_the_gate_and_the_run` | Failing maintenance case | Assertions passed before the stall | Pass, 1.021 s | Clean control |
| R3-F1.13 | `test_a_missing_case_result_fails_the_gate_even_when_the_runner_exits_zero` | Missing case result | Assertions passed before the stall | Pass, 0.730 s | Clean control |
| R3-F1.14 | `test_a_refused_shared_verdict_fails_the_gate` | Refused combined completion | Assertions passed before the stall | Pass, 1.176 s | Clean control |
| R3-F1.15 | `test_a_shared_ubuntu_cell_stages_once_and_gets_one_combined_verdict` | Shared narrowed reader and maintenance | Assertions passed before the stall | Pass, 0.951 s | Clean control |
| R3-F1.16 | `test_a_sweep_only_plan_on_macos_runs_its_cases_through_the_runner_and_nothing_else` | macOS maintenance-only cell | Assertions passed before the stall | Pass, 0.715 s | Clean control |
| R3-F1.17 | `test_a_sweep_only_plan_runs_no_ci_infrastructure_suite` | Maintenance-only exclusion of unrelated suites | Assertions passed before the stall | Pass, 0.717 s | Clean control |
| R3-F1.18 | `test_on_ubuntu_the_lint_attachment_runs_without_clippy` | Ubuntu syntax and behavior checks | Not reached in interrupted suite | Pass, 0.835 s | Clean control |

The sweep includes both affected Rust test binaries, all eight timed-out tests, their isolated measurements, the selected sibling tests through the complete repeat recipe, and every Python maintenance-routing fixture. Source inspection shows pure in-process fixtures in the first seven Rust cases; the eighth uses a local HTTP fake. The Python fixtures use controlled executables and a stand-in sweep script. There is no evidence that these tests need live GitHub access, a longer production deadline, or reduced assertions. The load sample after the nine-case sweep was 4.29 / 7.12 / 8.27 on the 10-core host; the exact load at the earlier 5.559-second measurement was not captured.

**Recommended repair:** diagnose and remove the shared execution stall at its actual boundary. Capture a blocked process if it recurs; if it is the already documented macOS first-execution backlog, use the existing bounded preflight/setup approach to warm the affected binaries before timed tests start. If competing validation is responsible, fix that orchestration rather than adding test logic. Keep the eight tests and ordinary deadlines, and demonstrate the initial validation path as well as the warm repeat. No new product abstraction, synthetic payload matrix, timeout increase, retry policy, or human decision is needed. The harm is a failed developer validation run; the repair should remain proportionate to that harm.

## Blocked Findings

None. R3-F1 requires investigation and a bounded validation repair, not an author ruling or another spec.

## Recurrence

No finding repeats an earlier reported defect class. R2-F1 and R2-F2 were transport/selection siblings of R1-F2 and are now verified fixed. The implementation log's unidentified earlier exit-100 run does not establish its cause, so I do not label this timeout finding a recurrence of that run.

## Verification and requirement coverage

The behavior in this spec requires **Level 1** verification: planning, isolated shell/filesystem execution, report validation, and evidence qualification. It promises no terminal rendering or keyboard behavior that needs Level 2 or Level 3. New evidence-client tests are declared in the consolidated `l1` target and selected by its live recipe; the observed nextest runs confirm they execute.

| Requirement | Verification | Assessment |
| --- | --- | --- |
| Focused maintenance selection, ordinary Rust/CI counterexamples, mixed union, ownership validation, coverage components, plan generations and CLI wiring | ci-planner `just test maintenance policy plan_generations wiring coverage_components`: 229 passed, none ≥5 s | Pass |
| Legacy and active hook publication; narrowed and whole-tier evidence; malformed contracts; hosted qualification and rig controls | Evidence-client repeat of the command above: 353 passed, none ≥5 s; all eight initial failures also measured individually | Behavior passes; initial timeout run remains R3-F1 |
| Actual hook cell/filter extraction, recorded proofs, executor orchestration, and receipt parity | `BISCUIT_TEST_NARROW='test(capture) \| test(evidence) \| test(orchestration) \| test(parity)' just _test repo-deps`: 239 passed, none ≥5 s | Pass |
| Python plan schema, companion execution, and completion contracts | `suite_runner.py` for `test_schema`, `test_companion_suites`, and `test_completion`: 256 + 20 + 90 passed; no slow-test report | Pass |
| Python maintenance routing, including mixed selection and failure propagation | All nine `MaintenanceRoutingTests` pass on the measured class rerun; slowest 1.176 s, excluding shared class setup | Functional assertions pass; earlier ERROR/stall and 5.559-second individual run are included in R3-F1 |
| Sweep caps, free-space boundaries and failed queries, cache combinations, overrides, preserved artifacts and active-directory protection | Actual `/bin/bash scripts/sweep-tests.sh <case>` for every registered ID: 16 passed | Pass; no host-wide sweep or live cache touched |
| Before/after cost and the justified justfile expansion | Saved inventory, baseline/replay plans, and the implementation record's expected/observed test-identity tables inspected | Present; narrowed Cargo readers still legitimately require compilation |
| Current registration, execution, schema and evidence documentation | Current topic pages and repo skill inspected, including all five R2-F3 sites | Pass |

The root `just test repo-deps` invocation initially selected the full package despite extra positional words; I stopped it during setup while diagnosing the shared stall, then used the supported `BISCUIT_TEST_NARROW` route shown above. An attempted `-E` argument through `_test` failed in shell argument expansion before any test; that command error is not evidence of a product defect. No interrupted or malformed invocation is counted as a pass.

The attempted full Python `test_ci_local` run was interrupted as described in R3-F1; `test_hosted_observations` was not reached in that sequential batch. A targeted test-toolkit WSL2 workflow-contract run stalled before nextest announced any executing test and was stopped, so it supplies no new test result. The WSL2 handoff assessment above rests on inspecting both exports and the existing declared contract test, together with the implementer's recorded prior run; it is not a claim that this interrupted run passed.

### Input robustness matrix

The repair changes the JSON inbox manifest's optional case-listing reference and the capture session's selection representation. The default remains a located refusal for invalid shapes, without publication. Exceptions are explicit: absent `case_listing` means no manifest binding; absent filter means the whole tier; a common filter retains the historical top-level representation, while differing filters use per-cell members.

`case_listing` uses the existing `MemberRef` and strict optional-field validators. Public tests cover absence and a valid attachment, null, wrong container/scalar, missing digest, wrong size type, unknown member, non-attachment, forbidden version-2 use, selected-listing collision, wrong producer, wrong report kind, and missing required binding. Shared validators already cover digest and positive-size bounds. No element-level coercion applies to this object reference.

Session tests cover valid common and differing selections, absent/null/wrong-type required fields, empty required values, null/empty filters, conflicting top-level and per-cell forms, unsupported versions, duplicate JSON keys and trailing content. Shared string validation supplies the field-type rule. The tests call public document/capture/inbox results; end-to-end CLI and hook tests establish wiring without spawning a process for every malformed field.

The smell search covered `serde(default)`, `unwrap_or_default`, `filter_map`, and `.ok()` in the changed manifest, payload, session, and public staging readers. Session `filter_map` only constructs the optional-selection map after validation. The receipt projection's Cargo-report fallback is preceded by the receipt contract's validation. No additional realistic permissive-coercion defect was established. These are JSON readers using the existing strict loader; no YAML, JSON5, or JSONL loader was introduced by this repair.

## Implementation record corrections

The prior repair ledger's concrete claims about legacy listing transport, durable ingestion, per-cell filter preservation, and current documentation are verified by implementation and passing reproductions. The initial failed validation in this review is not evidence that the implementer's separately recorded earlier passing runs were falsely reported. Historical failures and historical 14-case timings must remain distinguishable from current results.

I corrected two obsolete present-tense statements in `implementation-log.md` and added a dated note: applicable missing ownership claims now refuse planning, and hosted Bash-only cells now emit the toolchain-free proof their active verifier requires. The former descriptions belonged to earlier implementation phases and are no longer true of the reviewed tree. These record corrections are not additional findings.

No human review item or pending human ruling is requested. This review changes no production code, tests, formatting, branch, commit, or lifecycle directory.
