---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F1 (high): Incomplete evaluations leave existing reports stale'
  - 'R1-F2 (high): Delivery state drops slow-test measurements and threshold history'
  - 'R1-F3 (high): Removed slow tests never become no longer applicable'
  - 'R1-F4 (high): Retained build records outside the current boundary are not reread'
  - 'R1-F5 (high): The recorded Windows L1 run has uncleared slow tests'
  - 'R1-F6 (medium): State reconstruction loses finding history and closure suppression'
human_review: true
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: false
reviewed_by: codex/gpt-6.1-sol
created: '2026-11-23T03:57:16-08:00'
spec: 2026-11-06-os-failure-reports/spec.md
implemented: false
description: 'A **feature** review of `2026-11-06-os-failure-reports/spec.md`'
feature: 2026-11-06-os-failure-reports/review-1.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-os-failure-reports/log.md
implemented_by: claude/opus
human_review_items:
  - 'R1-F6.1: when state is lost behind an open report with a published comment, delivery stops that environment with a recovery diagnostic (restore ci/report-state, or close and resume) instead of rebuilding history from the comment'
next: 2026-11-06-os-failure-reports/review-2.md
---

# Review 1: OS failure reports

The implementation is **not production ready**. Six findings need repair. None requires a new author decision, and none is blocked. This is the first implementation review; there are no earlier findings to carry forward.

The main evidence-reading, rendering, permission separation, and delivery paths are implemented. The defects concentrate in preserving and refreshing reports across incomplete reads, policy changes, removal, and state loss.

## Verification and scope

Reviewed the spec, plan, implementation log, changed evidence-client qualification and storage paths, report reconciliation/rendering/state/delivery, GitHub transport, CLI, ingestion and reporting workflows, tests, and operational documentation. Two parallel agents independently gathered the implementation decisions and deferrals before the spec comparison.

- Ran `just test` in `evidence-client`: **1,093 passed, one skipped, zero tests at or above five seconds**. Nextest run `6d1534bd-8c8e-44b0-9b29-c05f60359770`; the canonical recipe also recorded the speed result.
- Added temporary probes beside the existing L1 fixtures and exercised the public evaluation, state, proposal, and delivery APIs. Final probe run `8c67a736-6879-4201-9265-88cef8ba52e1`: six probes, each under 0.025 seconds. These probes assert the observed defects so their successful execution is **reproduction evidence, not passing acceptance coverage**. Restored the exact original test files afterward.
- Existing suite controls verify ordinary publication, unchanged refreshes, retry resolution, failed-test removal, retained cell keys, and reconstruction while the report branch survives. The tables below distinguish those controls from the defective cases.
- Did not run a live writer, change CI scope, dispatch a matrix, format source, or commit. Live setup and cross-OS certification remain in the deployment/CI process the spec already defines.

Six temporary diagnostic probes ran through public APIs in Nextest run `8c67a736-6879-4201-9265-88cef8ba52e1`, all below 0.03 seconds. They asserted the observed defects, rather than claiming that those behaviors met the spec; all probes were removed afterward.

The temporary probes used the existing `world`, `admit`, `alpha_plan`, `listed_pass`, `publish`, and `FakeReportForge` fixtures. Each reproduction below states the changes needed to recreate it without depending on temporary files.

## Findings

### R1-F1 (high): Incomplete evaluations leave existing reports stale

**Authority — spec:** “Show coverage interruptions in run summaries and in any existing report for that environment” and “Continue reporting independently verified findings and show which conclusions still lack evidence.” An interrupted ingestion is a normal input explicitly required by Phase 1.

**Defect class:** A global completeness flag suppresses publication of independently verified partial results, including the incomplete-status update to an existing report.

In evidence-client, [ReportProposal::build](../../evidence-client/lib/src/failure_reports/proposal.rs:265) sets every report's eligibility from `evaluation.complete`. [deliver](../../evidence-client/lib/src/failure_reports/delivery.rs:206) returns before loading an existing episode when that flag is false. This also couples Windows and WSL2 through one evaluation flag.

Reproduction: publish the ordinary `broken_test` report, then build a proposal containing `new_failure` with `proposal_with(..., complete = false)` and call `deliver`. Result: `SummaryOnly`, zero writes, and the original comment unchanged. The existing rehearsal deliberately expects this behavior for an unfinished ingestion, so it locks in the spec violation.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Proposal eligibility | Valid report plus incomplete evaluation | All reports become ineligible | Preserve independent verified results and explicit incompleteness |
| R1-F1.2 | Existing-episode delivery | Published report, then partial proposal with new finding | Zero writes; old comment remains | Refresh the owned comment with partial results and interruption |
| R1-F1.3 | New-episode delivery | Ineligible proposal with verified failure | Summary only, as existing test asserts | A verified actionable failure must not be hidden merely by unrelated missing coverage |
| R1-F1.4 | Complete evaluation, ordinary refresh | Existing published report plus complete updated proposal | Comment refreshed; clean suite control | Refresh |
| R1-F1.5 | Incomplete coverage with no actionable failure | New environment, no active finding | No draft; clean suite control | Summary only |

Both environments use the same eligibility assignment and early return; there is no environment-specific exception. Freshness and completeness must remain separate: do not solve this by permitting stale or unverified decisions. Recommend allowing a freshly revalidated partial report to refresh an existing comment, retaining unresolved history, and allowing independently established actionable failures to open a draft while clearly reporting missing coverage. Keep attribution failures and unsafe input changes fenced off. Update the rehearsal to assert visible incomplete updates rather than zero writes.

### R1-F2 (high): Delivery state drops slow-test measurements and threshold history

**Authority — spec:** Every slow finding includes “measured seconds, threshold seconds, outcome, and threshold configuration revision”; “When the threshold changes, report the new threshold and the reason for any reclassification.” Retained history must survive loss of old report bytes.

**Defect class:** The persisted finding projection omits data that later classification and rendering require.

In evidence-client, [FindingRecord::from_finding](../../evidence-client/lib/src/failure_reports/state.rs:298) has no measurement field, and [to_retained](../../evidence-client/lib/src/failure_reports/state.rs:333) explicitly reconstructs `duration: None`. [The slow classifier](../../evidence-client/lib/src/failure_reports/reconcile.rs:1034) compares the previous duration's threshold to explain reclassification, so the actual workflow loses information that the direct in-memory test supplies.

Reproduction: evaluate a seven-second passing test at a five-second threshold; put its finding through `FindingRecord`, `DeliveryState::to_bytes`, `DeliveryState::parse`, and `retained`; then change the config to ten seconds and reevaluate the same evidence. The restored duration is `None`; the result says only “a current measurement of 7 s is below the 10 s threshold,” omitting that the policy changed. Without report bytes, the stored finding cannot show its original measurement at all.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F2.1 | Finding → proposal/state history | Slow finding with measurement | Measurement omitted | Persist the bounded structured measurement |
| R1-F2.2 | State → retained finding | Serialized/deserialized slow history | `duration: None` | Original seconds, outcome and threshold identity retained |
| R1-F2.3 | Slow reclassification | Five-second policy becomes ten seconds after state round trip | Resolved without policy-change explanation | Explain reclassification and cite both policy states |
| R1-F2.4 | Failed-and-slow projection | Failure finding carrying a slow measurement | Same unconditional omission; code invariant | Preserve its measurement too |
| R1-F2.5 | Ordinary failure without timing | Finding whose duration already is absent | No timing invented; clean invariant | Remain absent |
| R1-F2.6 | Direct threshold-change test | In-memory retained finding with duration manually supplied | Explanation present; clean suite control | Same behavior after persistence |

The same `FindingRecord` representation is used by proposal history, pending delivery history, and completed state; all require the repair. Recommend adding the structured measurement to that shared representation and covering threshold changes through the real state round trip. Preserve bounded metadata, not diagnostic logs. This is an implementation repair within the spec, not a request to approve a new persisted contract.

### R1-F3 (high): Removed slow tests never become no longer applicable

**Authority — spec, Slow-test policy:** “A removed test is no longer applicable once the canonical coverage and test listing establish its removal.”

**Defect class:** Removal classification applies to only one of two finding kinds for the same test identity.

In evidence-client, [Builder::retained](../../evidence-client/lib/src/failure_reports/reconcile.rs:1291) invokes the verified-listing removal check only for `FindingKind::TestFailure`; slow findings fall through to awaiting verification.

Reproduction: copy the existing failed-test removal fixture, retain `tests::broken`, and publish a verified whole-tier pass whose listing contains only `tests::other`. Change only the retained kind/status from test failure/failing to slow test/slow. The former becomes `NoLongerApplicable`; the latter becomes `Unverified` indefinitely.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F3.1 | Retained failed-test removal | Removed exact test, whole-tier listing | No longer applicable; clean control | No longer applicable |
| R1-F3.2 | Retained slow-test removal | Same fixture, slow kind | Unverified | No longer applicable |
| R1-F3.3 | Cell-level finding | Whole-cell pass | Uses separate cell-resolution rule; clean invariant | Resolve cell, without inventing a test identity |
| R1-F3.4 | Build finding | Canonical consumers removed | Separate build-removal rule; clean suite/code control | Apply build identity rules |
| R1-F3.5 | Scoped test pass | Unrelated test omitted by filter | Unverified; clean existing narrowed-pass control | Omission alone must not prove removal |

Windows and WSL2 reach the identical kind match and shared listing checker. Recommend applying that checker to both test finding kinds, with the same whole-tier/listing proof requirements. Add the slow-kind twin of the existing removal test; do not relax scoped-plan rules.

### R1-F4 (high): Retained build records outside the current boundary are not reread

**Authority — spec:** “The reporter lists references for the commits within the evaluated coverage boundaries and keeps reading older records cited by unresolved findings.” Also: “Each retained finding records the bucket key of the record or run record it came from, so a later evaluation can reread that evidence by point lookup even after the cell's inputs (and so its key) have changed.”

**Defect class:** Retained-reference handling supports cell indexes but omits the run-record references used by build findings.

In evidence-client, [proposal history construction](../../evidence-client/lib/src/failure_reports/proposal.rs:249) filters sources to main cell indexes. [Reconciliation](../../evidence-client/lib/src/failure_reports/reconcile.rs:283) rereads only those indexes; [build reconciliation](../../evidence-client/lib/src/failure_reports/reconcile.rs:1143) receives only attempts found in current-boundary discovery. A build's run-record key survives in its citation but no reader follows it.

Reproduction: admit a Linux compile failure consuming WSL2 at commit 1; evaluate and retain its real finding. Admit a tip plan at commit 3 with boundary commit 2 and no replacement build result. Reevaluate with the retained finding. The original record is fetched once in the initial evaluation and **not fetched again**. The build becomes unverified without consulting its durable source. No expiry or outage is involved.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F4.1 | Retained test/cell main-index sources | Prior cell inputs differ | Point-read through `observe_cells`; clean retained-key tests | Reread original source without granting current coverage |
| R1-F4.2 | Build citation → proposal sources | Valid run-record key | Excluded by main-index filter | Preserve a supported run-record reference |
| R1-F4.3 | Build citation → current evaluation | Original attempt predates current boundary | Original record not reread | Point-read and validate it |
| R1-F4.4 | Current-boundary build discovery | Same build failure inside boundary | Discovered and reported; clean compile-failure fixture | Report verified failure |
| R1-F4.5 | Old cell record → current pass credit | Older key retained for history | Shared verifier checks original context; clean qualification control | Retention alone grants no coverage credit |

Native Windows builds and Linux-produced WSL2 builds share this reference path. Recommend carrying typed cell-index and run-attempt references, rereading retained run records through the evidence client, deduplicating against discovered attempts, and preserving applicability/order checks. A retained source must not automatically count as a current pass or current failure.

### R1-F5 (high): The recorded Windows L1 run has uncleared slow tests

**Authority — review readiness rule:** Any recorded L1 test at or above five seconds is a failing speed gate; a loaded-host result between five and ten seconds needs an individual measurement at five seconds or less with the load recorded. Cross-OS proof itself is not the issue here: the implementation already recorded this run.

**Defect class:** Verification accepted a Nextest-successful run without clearing its slow-test failures.

The implementation log's Phase 1 gates record `just cross-check repo-deps --os windows`: 1,144 Nextest passes and **21 tests at or above five seconds**, including five archive tests at 5.9–8.1 seconds. One is the changed [failed-and-refused build test](../../scripts/ci-build-archive-tests.rs:1983). Saying that macOS is fast does not clear the Windows measurements. There is no recorded load plus individual clearance.

Recovered the complete original inventory from `/tmp/xcheck-win.log`, Nextest run `35f0a83b-8586-4a5b-9e60-75e4fc8da19a` (Windows archive run, CI profile). The table preserves its identities and measurements here so repair does not depend on that temporary log. Every row has the same expected outcome: clear the speed gate through repair or the review's qualifying individual remeasurement, followed by package verification. No host-load evidence was recorded with this run.

| Instance | Binary and exact test | Recorded seconds | Status |
| --- | --- | --- | --- |
| R1-F5.1 | `repo-deps::ci-push parity::a_blocked_strict_failure_publishes_its_note_but_ci_reruns_the_cell` | 6.366 | Uncleared |
| R1-F5.2 | `repo-deps::ci-push parity::a_branch_creating_push_records_the_remote_main_tip_and_says_so` | 5.676 | Uncleared |
| R1-F5.3 | `repo-deps::ci-push parity::a_broken_python3_hands_the_fallback_to_every_helper_and_the_gates` | 5.759 | Uncleared |
| R1-F5.4 | `repo-deps::ci-push parity::a_complete_warn_failure_publishes_its_note` | 5.732 | Uncleared |
| R1-F5.5 | `repo-deps::ci-push parity::a_docs_only_follow_up_skips_the_cells_prior_evidence_covers` | 5.705 | Uncleared |
| R1-F5.6 | `repo-deps::ci-push parity::a_failed_validation_note_publication_keeps_the_durable_reports` | 5.154 | Uncleared |
| R1-F5.7 | `repo-deps::ci-push parity::a_published_receipt_names_retained_readable_reports` | 5.655 | Uncleared |
| R1-F5.8 | `repo-deps::ci-push parity::a_record_in_the_default_store_binds_a_fresh_session` | 5.010 | Uncleared |
| R1-F5.9 | `repo-deps::ci-push parity::a_recipe_gate_failure_records_a_complete_failure` | 6.268 | Uncleared |
| R1-F5.10 | `repo-deps::ci-push parity::a_rerun_cells_newest_pass_supersedes_its_prior_failure` | 5.430 | Uncleared |
| R1-F5.11 | `repo-deps::ci-push parity::a_stacked_pull_request_records_its_target_tip_as_the_receipt_base` | 7.282 | Uncleared |
| R1-F5.12 | `repo-deps::ci-push parity::an_advanced_non_main_target_publishes_exact_receipts` | 7.797 | Uncleared |
| R1-F5.13 | `repo-deps::ci-push parity::an_advanced_non_main_target_reuses_prior_cells_and_publishes_exact_receipts` | 7.536 | Uncleared |
| R1-F5.14 | `repo-deps::ci-push parity::seeded_evidence_is_what_a_hook_push_records` | 7.312 | Uncleared |
| R1-F5.15 | `repo-deps::bin/ci-build archive::tests::the_canonical_l1_recipe_runs_the_fixture_archive_without_rebuilding_it` | 5.993 | Uncleared |
| R1-F5.16 | `repo-deps::bin/ci-build archive::tests::failed_and_refused_keys_report_themselves_and_let_an_unrelated_key_finish` | 7.731 | Uncleared |
| R1-F5.17 | `repo-deps::bin/ci-build archive::tests::the_canonical_headless_web_recipe_runs_the_fixture_archive_without_rebuilding_it` | 6.726 | Uncleared |
| R1-F5.18 | `repo-deps::bin/ci-build archive::tests::the_canonical_l2_recipe_runs_the_fixture_archive_without_rebuilding_it` | 6.556 | Uncleared |
| R1-F5.19 | `repo-deps::bin/ci-build archive::tests::produce_accepts_the_planned_head_and_refuses_the_merge_revision` | 8.112 | Uncleared |
| R1-F5.20 | `repo-deps::bin/feature-attribution tests::a_forwarded_feature_what_if_matches_a_build_with_the_alignment_declared` | 5.244 | Uncleared |
| R1-F5.21 | `repo-deps::bin/feature-attribution tests::a_wrapped_fixture_build_compiles_exactly_the_predicted_configurations` | 7.518 | Uncleared |
| R1-F5.22 | This review's complete evidence-client L1 area | All below 5 | Clean: 1,093 tests |
| R1-F5.23 | Recorded macOS archive-focused run | All below 5 | Clean: 86 tests |

This sweeps the recorded slow cases across all three affected binaries: `ci-push`, `ci-build`, and `feature-attribution`. Measure each alone and in the package and fix the relevant resource contention or fixture cost. Do not rename, ignore, retry, or raise timeouts to clear them. The implementation log now correctly distinguishes Nextest passes from an uncleared speed gate.

### R1-F6 (medium): State reconstruction loses finding history and closure suppression

**Authority — spec:** “If state is unavailable, recover from the signed report branch, associated pull request history, and R2 where those sources establish the existing episode”; “A closed, unmerged pull request suppresses automatic replacement”; “Retain resolved entries rather than replace the report with only the newest run's failures.”

**Defect class:** Recovery reconstructs episode identity from surviving branches while discarding other durable report state and treating an empty branch listing as proof that no episode existed.

In evidence-client, [Publisher::reconstruct](../../evidence-client/lib/src/failure_reports/delivery.rs:969) starts with empty state, returns immediately if report branches are absent, and reconstructs no finding history. Two public delivery reproductions show the consequences:

1. Publish `broken_test`; remove the state branch; deliver a later scoped proposal containing `new_test`. The same PR is recovered, but history contains only `new_test`; the old finding disappears from the refreshed comment and state.
2. Publish, close the report, run once to persist suppression, delete its report branch, then lose the state branch. A normal automatic delivery creates a second PR (`Delivered`, two PRs total), without an explicit resume.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F6.1 | Open episode recovery | Surviving signed branch, lost state, later scoped findings | Episode recovered; prior finding lost | Recover history or stop visibly before erasing it |
| R1-F6.2 | Closed episode recovery | Closed PR, deleted report branch, lost state | Replacement draft created automatically | Recover suppression; require explicit resume |
| R1-F6.3 | Episode identity recovery | Lost state, surviving branch and owned PR | Same PR reused; clean existing control | No duplicate |
| R1-F6.4 | Ambiguous surviving branch | Lost state, foreign/ambiguous PR association | Stops with no new episode; clean existing control | Stop visibly |
| R1-F6.5 | Ordinary closure with state intact | Closed PR, saved state | Suppressed; clean existing control | Suppressed |

Both environment branches use the same recovery implementation. The combined state-loss cases are unusual, hence medium priority, but explicitly part of the required recovery contract. Recommend discovering owned PR history independently of surviving refs and recovering bounded finding history from validated sources. Where recovery cannot establish the old history or suppression safely, stop with a recovery diagnostic instead of silently discarding it or creating a replacement. No new author ruling is needed.

## Input robustness review

The implementation changes JSON document readers, the Nextest TOML threshold reader, and the JUnit XML reader. The default outcome is a located error or explicit unverified result; invalid evidence must not become a passing empty result. Timing is the deliberate exception: missing, empty, negative, nonfinite, or nonnumeric case time means unknown duration while the test outcome remains usable. Empty legitimate collections and explicitly nullable state fields retain their defined meanings.

Reviewed the shared strict JSON loader and field validators, state/proposal round-trip and malformed-document tests, run-record contracts, threshold shape cases, and JUnit shape cases. The full local suite exercised them. Searched the new readers for `serde(default)`, `Option`-style absence conflation, `filter_map`, `unwrap_or_default`, and swallowed parse errors. The deliberate timing `.ok()` is consistent with the spec; the proposal's filtering of run-record references is covered by R1-F4. No additional malformed-input finding is asserted from synthetic producer payloads.

The useful coverage gap is semantic rather than another malformed-input matrix: the state fixture round trip contains no slow measurement, and the removal fixture covers only failed tests. R1-F2 and R1-F3 require the missing public-result cases. JSON loader tests explicitly reject duplicate keys, trailing content, unknown versions and unknown fields; TOML tests cover duplicate tables/keys and invalid trailing syntax; JUnit tests cover malformed/truncated reports, identity duplication and unusable timing. This is local L1 evidence, not live GitHub or R2 evidence.

## Implementation decisions (informational)

Both decision-gathering agents found the same frontmatter inventory. No decision requires stopping for a human. The entries flagged for reviewer attention are assessed below; being in `decisions_for_review` is not itself a reason to interrupt the author. Recommendations to repair defects remain ordinary findings above.

1. **Compatible build reuse:** accept an earlier retained producer's built archive with matching plan binding; keep the existing producer/target/profile checks and schema validation. No new author choice is needed.
2. **Cargo diagnostics:** use plain JSON compiler messages and forward rendered diagnostics to stderr. This preserves structured failure classification and readable logs.
3. **Exact receipt arguments:** require both source run and attempt when writing a source receipt. This makes attribution explicit even when GitHub is unavailable.
4. **Invalid run records:** retain valid admission/start metadata and mark the remaining set incomplete; reserve refusal for admission/start failures. This keeps interrupted ingestion discoverable.
5. **Expired-artifact replay:** reuse validated bucket copies when source artifacts have expired. This is a useful bounded recovery extension.
6. **Attribution proof:** produce admission-based mode proof only; the alternative job-marker proof is not produced. Unprovable mode remains unattributed rather than guessed.
7. **Receipt scheduling:** omit PR receipts, emit receipts for relevant main runs/replays, and give a notice when the client pin is absent. Reporting does not consume PR runs.
8. **Anchor history result:** return outcome plus history-write result, preserve failed-history reasons, and write durable certification before pointer decisions. This makes partial writes visible.
9. **Qualification projection:** use frontier positions, embed verifier result/read set, qualify retained indexes at their original commits, and rely on content addressing for immutable blob identity. These are internal representation choices.
10. **JUnit choices:** use `quick-xml`, require suite children at the root, tolerate unknown nested elements, use the first terminal outcome, ignore retry-history elements, and accept a zero threshold. These match the stated producer/threshold contracts; no extra XML feature requirement is added.
11. **Threshold errors:** share located wording with the slow-test tool and reject infinite overflow. Error-only wording changes need no approval.
12. **Inert rendering:** use word joiners, bounded inline strings, dynamic diagnostic fences, redaction/withholding and unsupported-green downgrades. Keep the tested protections; the copy/paste trade-off is inexpensive to revisit.
13. **Generated frontmatter:** use a small `kind: fix` header without an embedded schema and write the branch spec once. Later results live in the owned comment, as decided.
14. **Discovery bounds:** sequential reads, two five-minute rounds and a 512-commit ancestry cap replace the plan's eight concurrent reads. This remains bounded; live read counts will expose whether concurrency is worth adding. No performance defect is claimed without measurements.
15. **Reconciliation defaults:** preserve findings without a tip plan; use ancestry/retry ordering; require canonical consumer removal for builds; recognize only exact test-name unions for narrowed resolution; mark inherited-history gaps; omit never-published superseded failures; mark malformed passing-report timings unverified. Keep these conservative defaults, while repairing the specific retention/removal omissions above.
16. **Local preview:** pin local `origin/main`, then local `main`, without fetching; report the chosen ref, return incomplete results explicitly with exit zero, and name missing credentials first. Local preview is read-only.
17. **Golden previews:** keep regenerable checkpoint artifacts under test fixtures with per-test literals. This is an internal test-layout choice.
18. **State checkpoints:** save each verified delivery stage separately, infer completion from delivered state without pending intent, and save consumed resume independently. Additional small state commits buy recoverability.
19. **Episode rendering:** reserve the date/suffix at publication and rewrite only the template's name/date header. Keep this deterministic behavior.
20. **Handoff:** track ownership per episode, detect body edits by digest, and ignore title-only edits. Identity remains stable and the body is not overwritten.
21. **State bootstrap and recovery:** create state lazily and trust bounded App-signed single-document history. Keep those limits, but repair deleted-branch suppression and history recovery under R1-F6.
22. **Eligibility/history bounds:** distinguish active findings from eligibility and bound retained metadata. The global incomplete-evaluation publication veto needs R1-F1; dropped measurement metadata needs R1-F2. Bounded history itself does not require author approval.
23. **Stale main:** refuse publication when main moved and let a later evaluation publish. Keep the safety check; no requirement for an alternative successful exit code is added.
24. **Transport uncertainty:** retry reads once, treat write 5xx as uncertain, look up the result before retrying, and bound commit enumeration. Keep the conservative write protocol; live activation remains deployment work.
25. **Proposal handoff:** use canonical proposal bytes plus a sibling digest; validate the exact receipt archive and strict document without adding another CLI hashing dependency. Keep credential-free proposal generation and explicit attribution failures.
26. **Disabled publication:** use exit three for disabled read-only evaluation, refuse disabled resume, and derive preview-link expiration from the uploaded artifact listing. These preserve the requested operational distinction.
27. **Workflow identity and queue:** supply the App login during evaluation, follow repository action-tag conventions, and serialize both environments through one queue because state is shared. No separate CI lane is added.
28. **Rehearsal level:** use public library APIs with fixture R2/Git and a fake forge; spawn the CLI for wiring and test attribution in the CLI crate. This is a reasonable L1 division, provided semantic fixtures cover the full contracts identified above.
29. **Comment concurrency:** rely on the single workflow lane; detect duplicate owned comments and stop visibly rather than adding automatic deletion. Keep this bounded protocol.
30. **Read accounting:** use the small shared meter to count reads/bytes and structurally refuse bucket writes in every reporter command. This satisfies the preview-cost requirement without broad instrumentation.
31. **State ruleset:** document signed commits, restricted updates and deletion/force-push protection with the report App as the authorized writer. This implements the already decided trust boundary.

Additional implementation adjustments were appropriate: make the fake reject duplicate drafts like GitHub; keep fixture literals inside tests; include `expected-main` in ingestion replay; validate the on-disk files after external formatting; and exclude the unrelated Claudine fix.

Deferred work and its disposition:

- Live pinned-main preview, read-cost confirmation, actual App signing/draft creation, App settings, state ruleset, production client pin, merged workflow and enable switch remain deployment prerequisites. The spec and plan explicitly authorize completing fixture review first; do not request those decisions again.
- `actionlint` was unavailable; workflow contracts were used. No claim of an actionlint pass is made.
- Later cross-OS certification remains CI work. The already recorded Windows slow results still require R1-F5; deferring certification does not clear them.
- Concurrent discovery, job-marker production, a full spawned-CLI rehearsal, automatic duplicate-comment deletion and an extra source-archive digest check were omitted in favor of the bounded alternatives above. No additional scope is demanded here.
- Deleted-branch suppression recovery was documented as a limit; that conflicts with the recovery contract and is repaired under R1-F6, rather than accepted as a scope reduction.
- The log notes that the `manifest-failed` producer classification lacks a dedicated case. Adjacent stage/refusal tests and code were inspected; no separate blocking finding is asserted solely to manufacture an expensive full-build test.
- The Phase 1 inherited-certification integration deferral was completed in Phase 2.
- Individual clearance of the 21 slow Windows tests was not completed; it remains R1-F5.

## Implementation record corrections

Updated the implementation log in place, with a dated verification note, to distinguish the Windows run's Nextest passes from its uncleared speed gate and to clarify that `evaluation.complete = false` blocks even an existing-comment refresh. The latter was verified through public delivery with zero writes and an unchanged comment. These record corrections are not additional findings. The spec's decision text was left unchanged; only `review_iterations` was set to 1.
