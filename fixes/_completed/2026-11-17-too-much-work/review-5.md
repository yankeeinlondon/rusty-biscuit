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
created: 2026-11-27T07:56:56-08:00
spec: 2026-11-17-too-much-work/spec.md
implemented: false
description: A **fix** review of `2026-11-17-too-much-work/spec.md`
fix: 2026-11-17-too-much-work/review-5.md
previous: 2026-11-17-too-much-work/review-4.md
---

# Review 5

The fix is production ready under this review's criteria. Both findings carried by review 4 are verified fixed. The earlier ownership, evidence transport, selection-filter, and documentation repairs remain intact. No new finding or decision requiring the author was established.

## Previous Finding Verification

I read review 4 and the repair's Finding Ledger before reviewing new work, and compared the findings with reviews 1–3. None contains a Human rulings section or an outstanding blocked decision. The spec's choice of companion-only execution, accepted format amendments, in-process recording, and developer-host toolchain prerequisite remain accepted.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R3-F1: L1 validation stalls across Rust and maintenance-routing checks | R3-F1.1–.22, R3-F1.S1–.S3, and the workflow-class controls | **verified fixed** | Original Rust cases pass in the 359-test evidence-client run; all nine maintenance-routing cases and the repaired workflow cases pass in the 159-test Python suite below five seconds. Three different workflow siblings reached 5.020–6.383 seconds under load and clear the prescribed isolated remeasurement, detailed below. Warm-up calls precede tests in the four newly identified fixture consumers. | Nothing. This closes the partial repair recorded in review 4. The three measured siblings are cleared observations, not new open findings. |
| R4-F1: Setup-script counts make passing hook submissions fail public validation | R4-F1.1–.12 and R4-F1.S1–.S3 | **verified fixed** | Public projection recounts published reports. Both generations' ordinary Cargo, mixed whole-tier, and mixed narrowed submissions pass the public record → project → adapt → capture → inbox → qualify → ingest path. Companion-only controls pass. Counts, failure names, and malformed-report checks are detailed below. | Nothing. |
| R2-F1: Legacy hook submissions cannot carry maintenance evidence | R2-F1.1–.6 and R2-F1.S1–.S3 | **verified fixed** | Active and legacy companion-only/mixed end-to-end tests pass; legacy manifests bind the retained case listing without inventing an attempt proof. Shared payload validation and durable-ingestion checks remain in that path. Hosted controls pass. | Nothing. |
| R2-F2: Hook captures discard planned reader filters | R2-F2.1–.8 and R2-F2.S1–.S6 | **verified fixed** | Narrowed hook and per-cell capture tests pass, including differing filters and mismatched-selection refusal. Inspected the hook's per-cell map, finish lookup, local recipe, both WSL2 exports, hosted forwarding, cross-check forwarding, and whole-tier failed-cell rerun selection. | Nothing. |
| R2-F3: Current documentation still describes 14 sweep cases | R2-F3.1–.3: five current documentation/skill sites | **verified fixed** | Both test-input examples, the CI overview/table, and the repo skill refer to the registered case set without duplicating its count. The registration lists 16 cases; all 16 execute successfully. | Nothing. Historical measurements remain historical. |
| R1-F1: CDPATH can defeat protection of active build directories | R1-F1.1–.7 | **verified fixed** | Rechecked all three deletion-authorizing captures and both Linux-launcher captures: each clears CDPATH. The real-script fixtures cover relative roots/targets, bare-relative/dot/absolute scans, and unrelated-artifact controls. | Nothing. |
| R1-F2: Active evidence readers reject the new maintenance contract | R1-F2.1–.12 and R1-F2.S1–.S10 | **verified fixed** | Planner-to-reader, hosted toolchain-free proof, active hook, CLI, and qualification tests pass. An actual version-13 sweep-only plan is accepted by the shipped evidence-client CLI. Shared mode validation preserves Cargo requirements; mixed report citations and case bindings remain intact. Windows metadata mapping is unchanged from the verified repair; cross-OS execution is left to CI. | Nothing. |
| R1-F3: Invalid maintenance ownership claims still produce runnable plans | R1-F3.1–.10 | **verified fixed** | The scope boundary still calls the shared ownership audit before selecting work. Public tests cover missing/wrong/duplicate claims, valid controls, ordinary companions, removed inputs, and normal/full/release modes; the CLI test refuses an unclaimed registration before writing a plan. | Nothing. |

### Slow-test repair and its sibling sweep

The workflow fixture retains the real planner and the actual workflow shell steps. It caches immutable, evidence-free push baselines by event/mode/authority and gives callers independent copies. Failures are retained and re-raised. Push/recheck comparisons still compare two separately produced results; they do not compare a result with itself. Cached receipt plans are keyed by their immutable base/head pair. No assertion, event, authority, integrity recheck, or test tier was removed.

| Ledger children | Verification |
| --- | --- |
| R3-F1.1–.9 | The original eight Rust cases and selected sibling paths pass in the evidence-client run, with no test at or above five seconds. |
| R3-F1.10–.18 | All nine MaintenanceRoutingTests execute in the full Python suite, including ordinary Cargo work, other-environment obligations, missing/failed results, combined completion, and syntax-only execution. None reaches five seconds. |
| R3-F1.19 | Separate push and recheck tests retain the empty-blocking-evidence assertions; both pass below five seconds. |
| R3-F1.20 | The notes-authority push/recheck comparison retains request, planner-call, and cell equality assertions; passes below five seconds. |
| R3-F1.21 | Separate notes/paused push tests retain every scheduled-environment assertion; both pass below five seconds. |
| R3-F1.22 | The paused-authority push/recheck comparison passes below five seconds. |
| R3-F1.S1 | Python preflight runs before suite loading/count publication; passing, refusing, absent, and non-macOS controls pass in test_companion_suites. Nextest runs its registered setup before the Rust tests. |
| R3-F1.S2 | Setup reports no longer break public counts; every R4-F1 instance is checked below. |
| R3-F1.S3 | ArchiveGuardLocalExecutionTests, SelectedInterpreterTests, EmptyMatrixGuardTests, and test_post_merge_report.ReplayFixtureTests call real_planner.warm from class setup. The first three execute in this review's Python suite; the fourth's setup wiring was inspected. The helper suppresses only SkipTest and retains required-tool failures. |

The full Python run reports three different workflow-class siblings as SLOW. These must be disclosed even though unittest exits zero. The host is a 10-core Apple M1 Max (`sniff cpu --json`); immediately after the suite, uptime reports load averages **14.30 / 10.46 / 9.45**. Each is below the loaded-host ten-second ceiling and was then measured alone, in its own Python process, with the runner's TimedResult. That measurement includes test setup/teardown and excludes class setup, consistently with the suite measurement.

| WorkflowScopeStepTests method | Full suite | Alone | Load at isolated run start | Disposition |
| --- | --- | --- | --- | --- |
| test_passing_cells_are_reused_and_failing_cells_are_retained | 6.383 s | 3.825 s | 13.17 / 10.45 / 9.47 | Cleared by loaded-host rule |
| test_evidence_is_applied_to_the_selection_after_one_selection_run | 5.508 s | 3.478 s | 11.65 / 10.27 / 9.42 | Cleared by loaded-host rule |
| test_dispatch_ignores_published_validation_outcomes | 5.020 s | 3.192 s | 10.57 / 10.12 / 9.39 | Cleared by loaded-host rule |

The full run is therefore an assertion pass with three timing observations subsequently cleared, not a claim that it had zero SLOW results. No test reached ten seconds. Shared class setup still costs time; moving a reusable fixture build or baseline there preserves the review's per-test measurement contract and reduces duplicate total work.

### Public-report repair and its sibling sweep

In evidence-client, [project_hook](../../evidence-client/lib/src/recording/public_staging.rs) now measures the reports it publishes. [PublicCounts](../../evidence-client/lib/src/recording/staged.rs) is shared with the inbox's strict count comparison. Private receipts continue to describe their original reports. This repairs the producer without weakening the evidence accepted by the verifier.

| Ledger child | Site and shape checked | Result |
| --- | --- | --- |
| R4-F1.1 | Original setup-bearing report → public projection | Private Cargo total 83 becomes public total 82; mixed total 85 becomes 84. |
| R4-F1.2 | Ordinary active hook with setup suite | Inbox admits it; qualifies and survives ingestion. |
| R4-F1.3 | Ordinary legacy hook with setup suite | Same; helper asserts no attempt proofs. |
| R4-F1.4 | Active mixed whole-tier hook with setup | Both reports cited; 84 public tests/cases; qualifies and ingests. |
| R4-F1.5 | Active mixed narrowed hook with setup | Same counts and qualification; exact planned filter retained. |
| R4-F1.6 | Legacy mixed whole-tier hook with setup | Same under legacy binding. |
| R4-F1.7 | Legacy mixed narrowed hook with setup | Same, retaining the filter. |
| R4-F1.8 | Companion-only active/legacy controls | Copied reports/counts remain consistent; both end-to-end controls pass. |
| R4-F1.9 | Adapter, capture, inbox preparation/read-back, durable ingestion | Forward the corrected counts; shared payload validation still checks equality against the actual reports. |
| R4-F1.10 | Python private-receipt counter | Original-report counting remains intentional; test_local_evidence passes. Public hook projection is Rust's responsibility. |
| R4-F1.11 | Hosted emitter | Retains and measures the same original bytes; hosted observation and Rust hosted tests pass. |
| R4-F1.12 | Completion, slow-test log, failure-report reader | Each explicitly excludes setup entries when identifying selected tests. Completion tests pass. |
| R4-F1.S1 | Public projection's cargo_reports reader | Wrong container, mixed wrong element, and empty list refuse with a location; additional null, numeric field, all-invalid elements, and empty-string element diagnostics also pass. |
| R4-F1.S2 | Rig/cross-check receipt producer | Projects first and constructs its receipt from the projected report; no original/public-count mismatch. |
| R4-F1.S3 | Failure-name projection | Setup-only failure is refused for public publication; a setup failure beside a real test failure retains only the public failure and correct 82/81/1 counts. Existing regression test passes. |

The setup-only refusal falls back to private recording through the existing producer error path. It cannot manufacture a public passing observation. No new persisted format, scope decision, or author approval is needed.

## Spec coverage and verification level

All requirements here concern planning, script execution, and evidence files. Level 1 public APIs and isolated subprocesses cross the relevant boundaries. The spec contains no terminal rendering, emulator input, keyboard, mouse, or browser behavior requiring Level 2 or Level 3 evidence.

| Requirement | Strongest relevant evidence reviewed | Assessment |
| --- | --- | --- |
| Focused selection; Rust/CI counterexamples; mixed union; readers; deletions/renames; full/release selection | Public planner tests plus a direct sweep-only CLI plan: three checks-only PR cells, empty target kinds, zero builds | Met |
| Caps, free-space fallback, combined caches, overrides, isolation, unrelated artifacts, CDPATH safety | All 16 registered cases run the actual script under macOS /bin/bash with controlled external commands; each passes in 0.179–1.766 s | Met |
| Planned suites/filters survive local and hosted execution; failed or missing checks fail completion/gate | Full test_ci_local, test_companion_suites, test_completion, and test_hosted_observations runs; local, hosted, and WSL2 handoffs inspected | Met |
| Per-environment evidence binding, both generations, mixed reports, coverage changes | Public capture/qualification/inbox tests; planner coverage-component tests; shared input identities and reporting reader inspected | Met |
| Reproducible before/after example, justified remaining compilation, timing sample | Saved change inventory, baseline/replay documents and script, implementation record's expected/observed identities and one-host sample inspected | Met; no repeat historical hosted run required |
| Current registration/evidence documentation and Python-retirement inventory | docs/cicd/test-inputs.md, docs/topics/ci-cd.md, CI README/schema documentation, repo skill, evidence-client recording/inbox documentation, and recorded runner inventory inspected | Met |

Completed commands:

| Command / scope | Result |
| --- | --- |
| evidence-client: just test inbox maintenance capture hosted recording plan_generations execution qualification attempt_proof | 359 passed; none ≥5 s; nextest run d1667c7a-39aa-4e7d-b38a-51806c262693 |
| ci-planner: just test maintenance policy coverage_components | 212 passed; none ≥5 s; nextest run de1c2ffc-fb41-4529-bd6d-57faf532329f |
| python3 scripts/ci/suite_runner.py test_ci_local | 159 assertions pass in 162.354 s; three loaded-host timing observations cleared individually above |
| Same runner: test_companion_suites | 22 passed in 1.048 s; no SLOW |
| Same runner: test_completion | 90 passed in 13.048 s; no SLOW |
| Same runner: test_local_evidence | 21 passed in 7.162 s; no SLOW |
| Same runner: test_hosted_observations | 59 passed in 50.251 s; no SLOW |
| Temporary extension of the declared public projection test with the remaining malformed-field shapes | One test passed in 0.040 s; nextest run 9b4299ce-6894-4955-be9c-01d4ddcb7264; test source restored byte-for-byte afterward |
| just check-tier-coverage evidence-client | Passed; zero stranded tests |

The diagnostic Rust invocation spent 2m22s in build/listing/setup/test execution overall; its only test took 0.040 s. That startup cost is not a timed-test failure. Initial diagnostic command-line mistakes were corrected before drawing conclusions. No product source repair, cargo fmt, commit, push, or full-scope hosted workflow was performed.

## Input robustness matrix

The default for invalid required plan, listing, result, and receipt values remains a located error with no qualifying proof. Missing result files leave an incomplete cell. Explicit exceptions remain ordinary work when the maintenance attachment is absent, an empty case list for syntax-only lint, and historical coverage fallback where component data is absent.

The strict JSON loader rejects duplicate keys and trailing content. Existing public result/listing/plan tests cover malformed required fields, inconsistent counts, missing/extra cases, and invalid outcomes/durations. The latest repair adds no new format loader. Its load-bearing cargo_reports field has one reader: absence retains companion-only behavior; null and wrong field types refuse; mixed or wholly invalid elements refuse; an empty collection refuses; a valid list reaches public recounting. The existing declared projection tests plus the temporary extension exercise these outcomes through project_hook. Positive companion-only and mixed end-to-end tests prove both exceptions and wiring.

The smell search covered serde defaults, Option, filter_map, unwrap_or_default, and discarded parse errors in the maintenance contract/readers and public staging. Generation scans leave malformed members to the main field validator; attachment case-list fallback follows successful shape validation. The receipt adapter validates cargo_reports before its projection. No realistic silent-default defect was established.

## Unblocked Findings

None.

## Blocked Findings

None.

## Recurrence

No new recurring finding. R3-F1 and R4-F1 close here, including their ledger siblings. Previously accepted decisions are not reopened.

## Implementation record accuracy

No newly verified false behavioral statement in the implementation log or repair record required an in-place correction. Earlier failed runs and corrections remain labeled as historical evidence. This review's loaded-host timing observations differ from the implementer's recorded zero-SLOW run; they do not show that separate run was misreported.
