---
$schema: feature-review.yaml
ready: false
findings:
  - 'R3-F1 (high): L1 validation stalls across Rust and maintenance-routing checks'
  - 'R4-F1 (high): Setup-script counts make passing hook submissions fail public validation'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: true
created: 2026-11-27T06:36:51-08:00
spec: 2026-11-17-too-much-work/spec.md
implemented: true
description: A **fix** review of `2026-11-17-too-much-work/spec.md`
fix: 2026-11-17-too-much-work/review-4.md
previous: 2026-11-17-too-much-work/review-3.md
next: 2026-11-17-too-much-work/review-5.md
log: /Volumes/coding/rusty-biscuit/fixes/2026-11-17-too-much-work/log.md
implemented_by: claude/opus
---

# Review 4

The fix is not production ready. The startup preflight and original maintenance-routing cases now pass their checks, but four workflow-planning tests remain over the Level 1 time budget. The new preflight also exposes a publication defect: receipt counts include its setup entry while public reports omit that entry, so passing hook evidence is rejected. Neither repair requires an author decision.

## Previous Finding Verification

I read all three earlier reviews, the implementation record, and the repair's Finding Ledger before reviewing new work. No earlier review contains a `## Human rulings` section or an outstanding blocked decision. Previously accepted schema amendments, the in-process recorder, the developer-host toolchain prerequisite, and environment scheduling are not reopened.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R3-F1: L1 validation stalls across Rust and maintenance-routing checks | R3-F1.1–.22 and R3-F1.S1–.S2: eight timed-out Rust cases, selected sibling binaries, nine maintenance-routing cases, four workflow-planning cases discovered during repair, Python preflight, and setup-report consumers | **partially fixed** | The original 353-test Rust recipe passes, none ≥5 s; all nine maintenance-routing cases pass in the full Python suite and individually timed class. The preflight is wired before both runners. Four workflow cases still take 6.907–7.568 s in the suite and 7.242–8.410 s alone. The purportedly clean setup-report handoff fails public API reproductions. | R3-F1.19–.22 remain under their original ID below. The newly verified publication defect in ledger child R3-F1.S2 is R4-F1, rather than another claim that the eight original tests regressed. |
| R2-F1: Legacy hook submissions cannot carry maintenance evidence | R2-F1.1–.6 and R2-F1.S1–.S3: both cell forms and generations, shared validation, durable ingestion, mirrors, and staged transport | **verified fixed** | The existing end-to-end legacy and active hook tests pass in the 353-test run. Inspected the manifest case-listing binding, saved listing maps, shared payload reader, and durable-ingestion assertions. | No original instance remains. Setup-bearing reports reveal a different sibling, R4-F1; the listing transport itself still works. |
| R2-F2: Hook captures discard planned reader filters | R2-F2.1–.8 and R2-F2.S1–.S6: mixed/ordinary/multiple selections, controls, hosted/WSL2/cross-check, finish, executor, features, reruns, and environment qualification | **verified fixed** | Existing narrowed active/legacy hook, per-cell session, and mismatched-selection tests pass. Inspected the hook's per-cell filter extraction, finish's per-cell lookup, both WSL2 execution exports, hosted forwarding, and cross-check forwarding. | No original instance remains. R4-F1 affects whole-tier and narrowed reports alike; their filters are preserved. |
| R2-F3: Current documentation still describes 14 sweep cases | R2-F3.1–.3: both test-input examples, CI overview/table, and repo skill | **verified fixed** | All five current sites describe the registered case set without copying its count. The registration lists 16 cases. Historical 14-case measurements remain labeled as historical implementation evidence. | Nothing. |
| R1-F1: CDPATH can defeat protection of active build directories | R1-F1.1–.7 | **verified fixed** | Rechecked the three deletion-authorizing captures in `sweep.sh` and both Linux-launcher captures: each clears `CDPATH`. The fixture runner retains relative root, relative target, bare-relative scan, dot, and absolute controls. | Nothing from the original instances. |
| R1-F2: Active evidence readers reject the new maintenance contract | R1-F2.1–.12 and R1-F2.S1–.S10 | **verified fixed** | Public plan-generation, hosted proof, active hook, receipt recording, and qualification cases pass in the evidence-client run. The shared reader accepts the native/profile-free maintenance form; mixed reports and listing bindings are retained. Inspected the previously verified Windows metadata mapping. | No original instance remains. The new setup-report sibling is R4-F1. Cross-OS evidence is left to CI as required. |
| R1-F3: Invalid maintenance ownership claims still produce runnable plans | R1-F3.1–.10 | **verified fixed** | Scope still calls the shared ownership audit before selection. Public planner tests cover valid/missing/wrong/duplicate claims, removed inputs, ordinary companion claims, and normal/full/release entry points. | Nothing from the original instances. |

### Original slow-test instances

The evidence-client command was `just test capture inbox hosted execution qualification recording lifecycle attempt_proof plan_generations maintenance`, from that package area. Run `31b564c0-057b-4270-8ce3-548466e0624b` passed 353 tests in 14.349 s, with no test ≥5 s. Setup passed in 0.145 s.

| Ledger child | Required instance | Review 4 result |
| --- | --- | --- |
| R3-F1.1 | `attempt_proofs::a_proof_reference_needs_exactly_one_member_attachment` | Pass, 0.018 s |
| R3-F1.2 | `attempt_proofs::an_attachment_manifest_refuses_attempt_proof_members` | Pass, 0.018 s |
| R3-F1.3 | `attempt_proofs::a_failed_or_shared_checkout_is_retained_but_cannot_prove_a_pass` | Pass, 0.017 s |
| R3-F1.4 | `attempt_proofs::a_version_1_record_refuses_any_proof_map` | Pass, 0.018 s |
| R3-F1.5 | `github::tests::inbox_activity_token_uses_the_workflow_identity_or_host_precedence` | Pass, 0.017 s |
| R3-F1.6 | `github::tests::inbox_activity_typed_fields_reject_wrong_shapes` | Pass, 0.016 s |
| R3-F1.7 | `github::tests::inbox_activity_continuation_cannot_change_the_bound_request` | Pass, 0.020 s |
| R3-F1.8 | `github::tests::inbox_activity_uses_ref_filtered_cursor_reads_and_exact_permission` | Pass, 0.027 s |
| R3-F1.9 | Remaining selected capture/inbox/hosted/qualification cases and CLI targets | All selected cases pass, none ≥5 s |
| R3-F1.10 | Ordinary Rust gates beside maintenance | Pass, 0.788 s in timed class |
| R3-F1.11 | macOS shared reader with outstanding Ubuntu maintenance | Pass, 0.851 s |
| R3-F1.12 | Failed maintenance case fails gate/run | Pass, 1.127 s |
| R3-F1.13 | Missing case result despite zero runner exit | Pass, 0.777 s |
| R3-F1.14 | Refused shared completion fails gate | Pass, 1.283 s |
| R3-F1.15 | Shared Ubuntu cell stages once with combined completion | Pass, 1.045 s |
| R3-F1.16 | macOS sweep-only execution | Pass, 0.777 s |
| R3-F1.17 | Sweep-only excludes CI infrastructure suites | Pass, 0.769 s |
| R3-F1.18 | Ubuntu syntax attachment runs without Clippy | Pass, 0.882 s |
| R3-F1.S1 | Python runner invokes preflight and refuses before suite/count publication | Direct wiring inspected; refusal/passing/absent/non-macOS cases pass in the 22-test `test_companion_suites` run, none ≥5 s |
| R3-F1.S2 | Every setup-report consumer agrees | **Not fixed:** counting and public projection disagree; see R4-F1 |

The four remaining ledger children are measured below. The repair's explanation that the earlier Python 5.559-second measurement included class setup is consistent with the current separate per-test measurements; it is not grounds to invent a defect in the nine fast maintenance-routing tests.

## Unblocked Findings

### R3-F1 (high): L1 validation stalls across Rust and maintenance-routing checks

**Authority: spec, Phase 3, “Run relevant canonical package checks,” and the review's explicit rule that an L1 test over five seconds fails.** Four tests already recorded as unresolved in the repair ledger still exceed the budget in an ordinary developer run using the debug planner. This is a partial repair of the existing finding, not a fresh timeout regression in the eight original Rust tests.

**Defect class:** workflow contract tests repeat expensive planning over a full checkout within one timed test, exceeding the L1 budget.

Reproduction: `python3 scripts/ci/suite_runner.py test_ci_local`. All 157 assertions pass in 179.922 s, but four tests are reported SLOW, so this is **failed validation under the required time gate**, even though unittest exits 0. I then ran each named test alone through `unittest.TestLoader` and the runner's public `TimedResult`; timings include per-test setup/teardown and exclude class setup. Each still exceeds five seconds.

| Child ID | Site in `scripts/ci/test_ci_local.py`, `WorkflowScopeStepTests` | Shape tested | Suite result | Alone | Expected result |
| --- | --- | --- | --- | --- | --- |
| R3-F1.19 | `test_a_scoped_request_overlays_its_blocking_evidence_even_when_empty` | Push and manual recheck with no blocking evidence | Assertions pass; **7.427 s** | **8.410 s** | Preserve both assertions within the L1 budget |
| R3-F1.20 | `test_a_recheck_is_planned_exactly_as_a_scoped_push_under_notes` | Compare push/recheck under Git-note authority | Assertions pass; **7.568 s** | **7.474 s** | Same |
| R3-F1.21 | `test_a_scoped_push_plans_every_push_environment_without_a_diff` | Push under notes and paused authority | Assertions pass; **7.175 s** | **7.540 s** | Same |
| R3-F1.22 | `test_a_recheck_is_planned_exactly_as_a_scoped_push_while_paused` | Compare push/recheck under paused authority | Assertions pass; **6.907 s** | **7.242 s** | Same |

Host: Apple M1 Max, 10 cores, confirmed with `sniff cpu --json`. During the suite, load samples were 6.71 / 7.22 / 7.82 and 5.14 / 6.52 / 7.49. At the starts of individual measurements they were 12.80 / 9.93 / 8.70, 11.47 / 9.78 / 8.66, and 11.42 / 9.85 / 8.71; those tests were the only validation I ran then. None qualifies for clearance because none measures ≤5 s alone. These are per-test durations, not whole-process startup measurements.

**Class sweep:** all 23 tests in `WorkflowScopeStepTests` executed in the full suite. The four failing instances above are the only slow members. The remaining sites are clean controls, each with passing assertions and duration below five seconds:

| Site (each name is a method of `WorkflowScopeStepTests`) | Decision exercised | Observed / expected |
| --- | --- | --- |
| `test_a_manual_run_reaches_the_planner_with_full_scope` | Full manual dispatch | Pass below 5 s |
| `test_a_pull_request_diffs_its_base_and_head` | PR comparison | Pass below 5 s |
| `test_the_context_and_the_selection_share_one_request` | Context/selection request agreement | Pass below 5 s |
| `test_the_all_os_label_plans_every_environment` | Explicit all-OS scheduling | Pass below 5 s |
| `test_a_pull_request_declares_every_deletion_to_the_planner` | Deleted input handoff | Pass below 5 s |
| `test_a_renames_source_is_neither_changed_nor_deleted` | Rename-source identity | Pass below 5 s |
| `test_a_calculated_selection_sets_up_the_toolchain_once_before_it` | Toolchain provisioning order | Pass below 5 s |
| `test_accepted_evidence_is_reused_and_reported` | Accepted evidence reuse | Pass below 5 s |
| `test_all_rejected_evidence_still_publishes_its_rejections` | Rejection reporting | Pass below 5 s |
| `test_passing_cells_are_reused_and_failing_cells_are_retained` | Pass/failure classification | Pass below 5 s |
| `test_dispatch_ignores_published_validation_outcomes` | Full dispatch isolation | Pass below 5 s |
| `test_evidence_is_applied_to_the_selection_after_one_selection_run` | Single selection before overlay | Pass below 5 s |
| `test_the_projection_on_an_evidence_hit_is_derived_from_the_written_plan` | Canonical-plan projection | Pass below 5 s |
| `test_an_unreported_authority_is_paused_and_reuses_nothing` | Authority fallback | Pass below 5 s |
| `test_a_scoped_requests_qualifying_failure_reaches_the_overlay_as_blocking` | Blocking evidence handoff | Pass below 5 s |
| `test_a_pull_request_passes_no_blocking_evidence` | PR evidence restriction | Pass below 5 s |
| `test_a_crashing_verifier_retains_the_plan_and_reuses_nothing` | Verifier failure | Pass below 5 s |
| `test_a_verifier_printing_garbage_is_a_failure_not_evidence` | Invalid verifier output | Pass below 5 s |
| `test_a_crashing_overlay_retains_the_plan_and_reuses_nothing` | Overlay failure | Pass below 5 s |

The original Rust and maintenance-routing siblings were also checked, as listed above. The full Python suite reports no other slow test. Source inspection confirms that each failing method runs the scope step twice; the fixture materializes the workspace and the real planner performs checkout validation. I did not independently profile index hashing, so the ledger's more specific attribution remains its recorded investigation, not my new measurement.

**Recommended repair:** reduce redundant fixture/planning work while preserving the comparisons. For independent authority/event rows, split the rows into separately timed tests; for push/recheck comparisons, share immutable baseline results where the test contract permits. Keep the checkout-integrity recheck and all cases. A broad hashing optimization, larger timeout, tier rename, retries, or dropped assertion is disproportionate. Demonstrate each repaired test ≤5 s alone and in its suite. The release planner's faster result does not repair the current normal developer route.

### R4-F1 (high): Setup-script counts make passing hook submissions fail public validation

**Authority: spec, “Reuse qualifying proof within each environment,” and “Producers list expected behavior cases, collect machine-readable results, and publish the existing completion record”; also a defect on a realistic input.** The new nextest preflight emits a successful setup suite in every macOS run. The hook counts it as a test, then removes it from the public report without changing the count. A normal passing mixed reader/maintenance run is consequently refused by the inbox, so its passing proof cannot be reused.

**Defect class:** projecting away non-test report entries leaves observation totals describing the original report rather than the published report.

In the evidence-client package, [`junit_counts`](../../evidence-client/lib/src/recording/staged.rs#L253) counts every `testsuite`, including setup suites. [`project_hook`](../../evidence-client/lib/src/recording/public_staging.rs#L136) writes projected JUnit bytes but retains the original receipt cells. The public JUnit projector deliberately skips `@setup-script:` suites. The receipt adapter retains those cell counts, and the inbox's [`observation` validation](../../evidence-client/lib/src/inbox/payload.rs#L383) correctly refuses their disagreement with the public reports. The new setup registration in `.config/nextest.toml` makes this an ordinary macOS hook input; older package-specific setup scripts can reach it as well.

**Reproduction:** I added one successful `@setup-script:exec-preflight` suite to the shipped 82-test JUnit fixture used by the existing hook end-to-end helper. The entry's shape matches actual `target/nextest/default/test-results.xml` and `target/nextest/local-evidence/test-results.xml`, both of which contain the new setup suite with `tests="1"`. The modified mixed tests ran the public record → project → adapt → capture → prepare path, with both generations and both filters. All four failed at inbox preparation with:

```text
the observation counts do not match the public reports
```

Two additional public recording/projection checks removed the maintenance attachment to exercise ordinary Cargo cells: both retained 83 tests beside a projected report of 82. The companion-only controls remained unchanged and passed. The diagnostic invocation selected eight tests: six failed as described, two passed, all below one second. The temporary test-source edit was restored exactly after the run. The unedited mixed fixtures had already passed in the 353-test control run.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R4-F1.1 | Rust staged counter → public hook projection | Successful setup plus original 82-test report | Raw count 83; public report 82; projected receipt still 83 | Public receipt counts its public test report |
| R4-F1.2 | Ordinary active hook cell | Version 13, Cargo only, same setup entry | Public recording/projection assertion fails: 83 versus 82 | Matching public counts |
| R4-F1.3 | Ordinary legacy hook cell | Version 12, Cargo only, same entry | Same 83-versus-82 failure | Matching public counts without inventing an active proof |
| R4-F1.4 | Active mixed whole-tier hook | Version 13, 82 Cargo tests + 2 cases + setup | Inbox refuses counts (85 retained versus 84 public tests/cases) | Submit and qualify 84 actual tests/cases |
| R4-F1.5 | Active mixed narrowed hook | Same, planned binary filter retained | Same inbox refusal | Same, retaining exact filter |
| R4-F1.6 | Legacy mixed whole-tier hook | Version 12, same reports | Same inbox refusal | Same under legacy binding |
| R4-F1.7 | Legacy mixed narrowed hook | Same, narrowed selection | Same inbox refusal | Same, retaining exact filter |
| R4-F1.8 | Companion-only active and legacy hooks | No Cargo report or nextest setup entry | Both end-to-end controls pass | Clean: counts are solely the two maintenance cases |
| R4-F1.9 | Receipt adapter → capture → inbox preparation/read-back/ingestion | Projected receipt with unchanged totals | Adapter/capture forward counts; preparation refuses. Both inbox entry points use `payload::validate`, so later reads do not provide an alternate acceptance rule | Repair the producer's public counts; keep shared strict validation |
| R4-F1.10 | Python staged-count mirror, `local_evidence.junit_counts` | Original fixture, then successful setup added with updated aggregate | 82 → 83, reproducing Rust's original-report counting | Keep both staged counters coherent if changing their semantics; a repair confined to public projection need not change historical receipts |
| R4-F1.11 | Hosted emitter/report citation | Same report class, ordinary and mixed cells | Clean by source invariant: hosted emission retains the original JUnit bytes and computes counts from those same bytes; it does not call hook public projection | Count/report agreement retained |
| R4-F1.12 | Completion's expected/observed comparison; slow-test and failure-report readers | Setup entry beside actual tests | Clean by explicit `@setup-script:` exclusion in each reader; public JUnit exclusion is also correct | Setup execution must not become a selected test or expose private setup output |

This sweep follows the count through recording, projection, adaptation, capture, transport validation, and the shared ingestion reader. It also checks ordinary versus maintenance-only/mixed cells, both generations, narrowed versus whole-tier selection, the Python counter, and the independent hosted route. No unsupported malformed input is needed.

**Recommended repair:** normalize the public receipt's counts from its projected reports, retaining maintenance counts exactly once for mixed cells. Keep private setup output out of public evidence and keep the inbox's count equality check. Alternatively, exclude setup suites consistently when constructing test counts in all applicable recorders, with parity tests for both mirrors. The smaller repair is at public hook projection: it avoids rewriting historical receipt semantics. Add the setup-bearing fixture to the public end-to-end tests rather than a new report format or permissive verifier exception. Review relevant counter/projection docs and comments alongside the behavior change.

## Blocked Findings

None. Both findings have bounded repairs within the specification. No pending human decision or prerequisite prevents either repair.

## Recurrence

R3-F1 carries the unresolved slow-validation class from Review 3. Its original eight Rust cases and nine maintenance-routing cases pass; ledger children .19–.22 were discovered during that repair and remain open. They are not newly discovered siblings in this review.

R4-F1 is the setup-report sibling that the Review 3 repair explicitly listed as clean under R3-F1.S2. The added preflight expands exposure to every macOS Cargo run; the hook's raw-count/public-report disagreement already affected reports with earlier package setup scripts. It also belongs to the producer/consumer evidence-contract class previously swept under Review 1's R1-F2 and Review 2's R2-F1. Those earlier concrete listing and report-citation repairs remain fixed. Their sweep did not exercise a real setup-bearing JUnit report through recording and public submission. This review enumerates all affected handoffs above; repair those without adding another evidence protocol.

## Verification and requirement coverage

This specification needs **Level 1** verification: plan selection, shell/filesystem behavior in isolated fixtures, orchestration, and evidence qualification. It promises no terminal rendering or keyboard behavior requiring Level 2 or Level 3. The Rust tests inspected are declared in the consolidated L1 targets, and Python suites are registered companion recipes claimed by `repo-deps`.

| Requirement | Review evidence and level | Assessment |
| --- | --- | --- |
| Maintenance-only selection, no owner archive/Clippy, broad Rust/CI counterexamples, mixed union, claims, full/release/anchor coverage | `ci-planner/`: `just test maintenance policy plan_generations wiring coverage_components`, 229 passed, none ≥5 s; selection source inspected | L1 contract coverage present |
| Script/environment/input-bound reuse, mixed reports, legacy/active transport, per-cell filters and refusal of mismatches | Canonical evidence-client recipe: 353 passed, none ≥5 s; explicit setup-bearing diagnostic: 6 failures and 2 clean controls | Original requirements work on original fixtures; realistic setup-bearing publication fails R4-F1 |
| Local and hosted failure/missing-report propagation, same planned suites, no unrelated Cargo work | Full `test_ci_local`: 157 assertions pass; includes real runner/completion and producer/gate fixtures. Nine maintenance-routing cases measured separately at 0.769–1.283 s | Behavior assertions pass; four workflow tests fail required time gate, R3-F1 |
| Startup health probe and completion accounting | Actual nextest setup passes; `suite_runner.py test_companion_suites`: 22 passed; `suite_runner.py test_completion`: 90 passed; neither reports slow tests | L1 wiring present; no guarantee that a host cannot stall later is claimed |
| Sweep caps, space-query failures, cache budgets, overrides, protected and unrelated artifacts | All 16 registered cases run individually through `/bin/bash scripts/sweep-tests.sh <case>`: 16 passed, slowest 1.602 s; fixture isolation and guard assertions inspected | L1; no live cache or host-wide sweep used |
| Before/after inventory, exact reader identities, builds, local/hosted agreement, one-host timing | Inspected saved inventory, baseline/replay JSON, replay script, and implementation's expected-versus-observed identity/timing tables | Present; unchanged justified whole-binary readers still require archives |
| Current registration and evidence documentation | `docs/cicd/test-inputs.md`, `docs/topics/ci-cd.md`, schema documentation, workflow README and repo skill inspected | Original case-count drift remains fixed |

Raw reviewer logs are `/tmp/too-much-work-review-4-ci-local.log`, `/tmp/too-much-work-review-4-timings.log`, `/tmp/too-much-work-review-4-timings.json`, `/tmp/too-much-work-review-4-setup-probe.log`, `/tmp/too-much-work-review-4-planner.log`, and `/tmp/too-much-work-review-4-final-checks.log`. They are supporting local artifacts, not required fixtures or cross-OS evidence.

The diagnostic required a fresh test binary. Its listing phase waited before the test run began; a one-second `sample` at 06:42:30 showed the process parked at `_dyld_start`, before `main`, with a 112 KiB footprint. The sample is `/tmp/too-much-work-review-4-startup-sample.txt`. Listing eventually completed; setup passed in 0.151 s and all eight tests then finished below one second. This is evidence of the documented startup wait in listing, not eight test timeouts, and the six failures above are explicit assertion/validation failures.

### Input robustness matrix

The latest repair adds a host execution probe and changes when a Python suite starts; it introduces no file-format/configuration reader. R4-F1 concerns projecting a normal test report, so it does not require the configuration shape matrix.

For the earlier changes, I inspected the public maintenance-result/plan tests, inbox optional case-listing tests, and session-selection tests. Their default is a located refusal for invalid input without reusable publication. Explicit exceptions remain: absent case-listing means no legacy binding, absent filter means whole tier, an ordinary cell has no maintenance attachment, and lint has no test cardinality. The shared strict JSON loaders refuse duplicates and trailing content. Public tests exercise absent/null/wrong-type/empty members and invalid collection elements through the result/plan/session boundaries, with positive controls. No YAML/JSON5/JSONL loader was added here.

The smell search covered `serde(default)`, `unwrap_or_default`, `filter_map`, and `.ok()` in maintenance registration and the changed manifest, payload, and capture-session readers. The session's `filter_map` operates after field validation; payload projection's `.ok()` turns an invalid projection into refusal. No additional realistic permissive-default defect was established. Missing maintenance reports still fail completion. This assessment does not turn an unrequired external file standard into a new requirement.

## Implementation record corrections

I corrected `log.md`'s R3-F1.S2 row, its “nothing new there” conclusion about setup consumers, and the corresponding completion inventory in place, with a dated Review 4 note. The prior claim was false: original-report counts and projected-report counts disagree, and public submission rejects them. Direct public API reproductions supply the correction's evidence. Recorded package-test passes remain historical test outcomes; they did not verify setup-bearing publication. No correction to the specification's decisions or historical measurements was made.

No human review item is requested. Temporary diagnostic test edits were restored; this review leaves only its review/record metadata and prose changes, with no production code change, formatting run, commit, branch change, or lifecycle move.
