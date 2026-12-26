---
$schema: feature-review.yaml
ready: true
findings: []
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: false
reviewed_by: codex/gpt-6.1-sol
created: '2026-11-23T09:29:58-08:00'
spec: 2026-11-06-os-failure-reports/spec.md
implemented: false
description: 'A **feature** review of `2026-11-06-os-failure-reports/spec.md`'
feature: 2026-11-06-os-failure-reports/review-3.md
previous: 2026-11-06-os-failure-reports/review-2.md
---

# Review 3: OS failure reports

The feature is **production ready under this review's readiness rules**. All three findings left open by review 2 are verified fixed. The five findings already closed in that review remain fixed. No new finding, partial repair, blocked item, or human decision remains.

This assessment covers implementation and fixture acceptance. The specification explicitly permits these to finish before the author merges the workflow, performs the live pinned-main preview, and enables publication. Those deployment prerequisites remain in force; this review does not claim live GitHub or R2 publication evidence.

## Previous Finding Verification

Read both earlier reviews and both repair ledgers in `log.md` before checking the implementation. Neither earlier review contains a Human rulings section. Existing decisions, including stopping visibly rather than overwriting unrecoverable history, remain accepted.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1: Incomplete evaluations leave existing reports stale | R1-F1.1–.6: proposal eligibility, existing and new reports, complete update, nonactionable/stale-input controls, rehearsal | **verified fixed** | Inspected proposal construction and delivery eligibility. The global completeness veto remains removed. Current L1 run passes per-environment eligibility, partial comment refresh, independently verified draft creation, no-finding and changed-input controls, and the two-environment rehearsal. | None. |
| R1-F2: Delivery state drops slow-test measurements and threshold history | R1-F2.1–.6: proposal/state persistence, restoration, policy reclassification, failed-and-slow, untimed and in-memory controls | **verified fixed** | Inspected `FindingRecord` conversion and reran state/proposal round trips, reader/writer validation and both threshold-change paths. Stored duration and threshold identity survive reconstruction. | None. The separate resolution consumer defect is verified below as R2-F1. |
| R1-F3: Removed slow tests never become no longer applicable | R1-F3.1–.5, including listed-slow and narrowed-slow controls | **verified fixed** | The retained test arm still handles both finding kinds through the verified whole-tier listing rule. Current L1 run passes failed/slow removal, listed-without-timing, narrowed omission, cell resolution and canonical build-removal cases. | None. |
| R1-F4: Retained build records outside the current boundary are not reread | R1-F4.1–.6: cell sources, typed run sources, outside/inside-boundary reads, no coverage credit, truncated consumer/resolution lists | **verified fixed** | Inspected typed sources through proposal and state, reread validation and build resolution. Current L1 run passes retained-record reread, diagnostic recovery, deduplication, unavailable-record isolation, later-build resolution, typed-source validation, truncation counts and refusal to infer removal from truncated consumers. | None. |
| R1-F5: The recorded Windows L1 run still has twelve uncleared slow tests | All original R1-F5.1–.21; controls .22–.24; repair's whole-package sibling sweep | **verified fixed** | Matched all 21 exact identities against both final Windows package logs, not just the ledger. Every result is below five seconds; see the instance table below. Inspected the Windows concurrency overrides and offline launcher fixture. Current evidence-client run has no slow result; tier checks report zero stranded tests. | None. This completes the previous partial repair; it is not a newly found sibling. |
| R1-F6: State reconstruction loses finding history and closure suppression | R1-F6.1–.7: open history, deleted-branch closure, episode identity, ambiguity, ordinary suppression, merged recovery, body-edit handoff | **verified fixed** | Inspected reconstruction from PR history independently of branch refs and verification of the signed first spec commit. Current L1 run passes lost-history stop/restore, deleted-state/branch closed and merged episodes, ambiguous/foreign associations, interrupted initial delivery, suppression/resume and pre-loss body-edit handoff. | None. |
| R2-F1: Missing reports let unordered passes resolve retained test findings | R2-F1.1–.11 from review 2, plus repair ledger .12–.14: missing cell observation, downstream decisions and descendant ordering | **verified fixed** | Inspected both test-resolution guards, cell guard and shared citation fallback. Ran all per-environment missing/present-report and retry controls, descendant/same-commit cases, state/render projections and existing build/removal controls. The instance table below accounts for every ledger row. | None. The repair also fixed the missing-cell-observation sibling before this review; it is not a new finding here. |
| R2-F2: The new fixture cache bypasses biscuit-hash | R2-F2.1: repository-template fingerprint; repair's hashing-site sweep | **verified fixed** | `repository_template` now uses `biscuit_hash::XxHasher`, with length-prefixed binary/interpreter/source inputs and the existing directory layout. Checked the remaining reporting, run-record and fixture fingerprint sites; no second explicit standard-library cache fingerprint was found. Recorded package runs exercise the fixture. | None. |

### Windows speed evidence by original instance

Independently read `/tmp/r2f5/win-run7.log` and `/tmp/r2f5/win-run8.log`. Their Nextest run IDs are `9385a3b9-f78e-4391-b793-dbfcdd1e487b` and `9f01bdbd-3d37-42d9-a1de-21d4b061a155`. Each ran 1,145 tests with 1,145 passes and one skip, and each recorded no result at or above five seconds. The table preserves the actual measurements so the conclusion does not depend on temporary logs. Neither run uses the loaded-host allowance.

| Child ID | Binary and exact test | First run seconds | Second run seconds | Outcome |
| --- | --- | --- | --- | --- |
| R1-F5.1 | `repo-deps::ci-push parity::a_blocked_strict_failure_publishes_its_note_but_ci_reruns_the_cell` | 4.442 | 4.427 | Verified fixed |
| R1-F5.2 | `repo-deps::ci-push parity::a_branch_creating_push_records_the_remote_main_tip_and_says_so` | 4.203 | 4.327 | Verified fixed |
| R1-F5.3 | `repo-deps::ci-push parity::a_broken_python3_hands_the_fallback_to_every_helper_and_the_gates` | 3.530 | 3.591 | Verified fixed |
| R1-F5.4 | `repo-deps::ci-push parity::a_complete_warn_failure_publishes_its_note` | 3.736 | 3.822 | Verified fixed |
| R1-F5.5 | `repo-deps::ci-push parity::a_docs_only_follow_up_skips_the_cells_prior_evidence_covers` | 3.944 | 3.860 | Verified fixed |
| R1-F5.6 | `repo-deps::ci-push parity::a_failed_validation_note_publication_keeps_the_durable_reports` | 3.530 | 3.299 | Verified fixed |
| R1-F5.7 | `repo-deps::ci-push parity::a_published_receipt_names_retained_readable_reports` | 3.728 | 3.452 | Verified fixed |
| R1-F5.8 | `repo-deps::ci-push parity::a_record_in_the_default_store_binds_a_fresh_session` | 2.762 | 2.899 | Verified fixed |
| R1-F5.9 | `repo-deps::ci-push parity::a_recipe_gate_failure_records_a_complete_failure` | 3.807 | 3.633 | Verified fixed |
| R1-F5.10 | `repo-deps::ci-push parity::a_rerun_cells_newest_pass_supersedes_its_prior_failure` | 2.807 | 3.031 | Verified fixed |
| R1-F5.11 | `repo-deps::ci-push parity::a_stacked_pull_request_records_its_target_tip_as_the_receipt_base` | 4.010 | 3.905 | Verified fixed |
| R1-F5.12 | `repo-deps::ci-push parity::an_advanced_non_main_target_publishes_exact_receipts` | 4.204 | 3.882 | Verified fixed |
| R1-F5.13 | `repo-deps::ci-push parity::an_advanced_non_main_target_reuses_prior_cells_and_publishes_exact_receipts` | 4.271 | 3.911 | Verified fixed |
| R1-F5.14 | `repo-deps::ci-push parity::seeded_evidence_is_what_a_hook_push_records` | 4.125 | 4.260 | Verified fixed |
| R1-F5.15 | `repo-deps::bin/ci-build archive::tests::the_canonical_l1_recipe_runs_the_fixture_archive_without_rebuilding_it` | 2.289 | 2.202 | Verified fixed |
| R1-F5.16 | `repo-deps::bin/ci-build archive::tests::failed_and_refused_keys_report_themselves_and_let_an_unrelated_key_finish` | 3.589 | 3.762 | Verified fixed |
| R1-F5.17 | `repo-deps::bin/ci-build archive::tests::the_canonical_headless_web_recipe_runs_the_fixture_archive_without_rebuilding_it` | 2.659 | 2.478 | Verified fixed |
| R1-F5.18 | `repo-deps::bin/ci-build archive::tests::the_canonical_l2_recipe_runs_the_fixture_archive_without_rebuilding_it` | 2.396 | 2.296 | Verified fixed |
| R1-F5.19 | `repo-deps::bin/ci-build archive::tests::produce_accepts_the_planned_head_and_refuses_the_merge_revision` | 3.703 | 3.704 | Verified fixed |
| R1-F5.20 | `repo-deps::bin/feature-attribution tests::a_forwarded_feature_what_if_matches_a_build_with_the_alignment_declared` | 2.513 | 2.412 | Verified fixed |
| R1-F5.21 | `repo-deps::bin/feature-attribution tests::a_wrapped_fixture_build_compiles_exactly_the_predicted_configurations` | 4.282 | 3.904 | Verified fixed |

R1-F5.22 is clean: this review's complete evidence-client L1 run has no test at or above five seconds. R1-F5.23 remains clean in the repair's final macOS repo-deps package evidence, run `0bab2782-cfed-4b84-92ff-58f7ad975096`; no new result contradicts that evidence. R1-F5.24 is clean: the stale filter names remain removed, and both current tier-coverage checks report zero stranded tests. Scanned both complete Windows logs for additional slow siblings; none remains in those runs.

The repair addresses measured contention without reducing assertions, changing tiers, adding retries, or raising timeouts: process-heavy Windows tests share four slots, expensive fixture compiles reserve more of those slots, and lower scheduling priority keeps cheap tests from competing with their startup work. Launcher fixtures now supply offline authority instead of waiting on live GitHub. The longer total package run is an appropriate trade-off for keeping individual tests within budget.

### Retained-evidence resolution sweep

The repaired class is loss of adverse evidence followed by an unjustified resolution from unordered positive evidence. Checked both test kinds and the cell/build/removal decisions that consume related evidence, then followed status into state, comment rendering and the environment verdict.

| Child ID | Site and shape checked | Verified result |
| --- | --- | --- |
| R2-F1.1 | Named failure, missing old report, unordered same-commit pass; Windows and WSL2 | Unverified with original citations; not resolved. |
| R2-F1.2 | Seven-second slow observation, missing old report, unordered fast pass; both environments | Unverified with the seven-second measurement retained. |
| R2-F1.3 | Named failure, both reports present, unordered pass; both environments | Conflicting. |
| R2-F1.4 | Slow observation, both reports present, unordered fast measurement; both environments | Slow, with the ordering limitation explained. |
| R2-F1.5 | Named failure, explicit retry, old report present and missing; both environments | Resolved by the qualifying retry in both attachment states. |
| R2-F1.6 | Slow finding, explicit retry, old report present and missing; both environments | Resolved with the retry observation ID. |
| R2-F1.7 | Cell failure, missing failed report, unordered whole-tier pass; both environments | Conflicting; the known cell outcome survives diagnostic loss. |
| R2-F1.8 | Build failure and later build proof | Clean: diagnostics are in the digest-bound run record; retained resolution requires ordering against cited attempts. Outside-boundary, unavailable-record and later-build tests pass. |
| R2-F1.9 | Test-removal decision with failed frontier or missing whole-tier listing proof | Clean: removal requires passing whole-tier frontier members and verified listings omitting the identity. Failed/slow removal and scoped-omission controls pass. |
| R2-F1.10 | State serialization of held failure/slow findings; both environments | Unverified status, citations and measurement survive the public state round trip. |
| R2-F1.11 | Comment rendering of those held findings; both environments | Listed under Unverified; Resolved contains no such entry. |
| R2-F1.12 | Retained cell failure whose observation left the collection | Same-commit unordered pass leaves it unverified; strict descendant pass resolves it. |
| R2-F1.13 | Narrowed coverage, retained carryover, open-finding count, verdict and awaiting reason | Clean: resolution uses the same guarded test paths; unrelated filtered tests remain unverified; held findings remain open and prevent green. |
| R2-F1.14 | Retained named/slow observation absent from the current collection | Strict descendant pass resolves; same-commit unordered pass does not. |

The fallback uses only what a retained citation establishes: its observation identity and commit. When the full observation remains available, the shared verifier decides ordering. When it is gone, an explicit same-commit retry or strict descendant establishes supersession; insufficient evidence stays unverified. This is a bounded conservative repair, with no new evidence format or publication authority.

## Verification and requirement coverage

Reviewed the full specification, implementation record, both review/repair cycles, current reporting and retained-evidence decisions, publication/recovery paths, workflow and CLI wiring, reader contracts, documentation, and the changed test-performance configuration. Preserved existing working-tree changes. No implementation code or tests were changed by this review.

- `just test` in evidence-client: **1,132 passed, two skipped, no test at or above five seconds**, Nextest run `18fe1abe-3801-43d6-914b-e9d103c50437`; test execution 16.050 seconds. The skipped tests are not counted as passing evidence.
- `just _test test-toolkit os_failure_reports`: **four passed**, each 0.022–0.023 seconds, run `6b5af554-14f2-4cbe-a118-e707ca8985a2`. The command took about three minutes including package-cache waits and discovery; the four selected tests executed in 0.029 seconds. No slow test was recorded.
- `just check-tier-coverage evidence-client` and `just check-tier-coverage scripts`: **zero stranded tests**. Checked consolidated L1 declarations and applicable feature/target selection against the executed cases.
- Reused the two final recorded Windows package runs to verify the original speed inventory; did not repeat already qualifying passing Windows evidence.

| User-facing requirement | Strongest relevant verification | Assessment |
| --- | --- | --- |
| Exact failed-test identity, compile failure without an invented test, Linux producer blocking WSL2 | L1 public evaluation with stored attempts, canonical plans and structured results | Pass. Compilation and infrastructure remain distinct. |
| Retry ordering, unordered conflicts, late attempts, missed notifications | L1 shared ordering, discovery and public reconciliation fixtures | Pass, including the repaired report-loss combinations. |
| Partial reads and incomplete ingestion leave prior findings visible while publishing independent verified findings | L1 proposal/delivery controls and two-environment rehearsal | Pass. Unattributed source events remain fenced off. |
| Slow passed/failed tests, exact threshold, missing/invalid timing, changed threshold, removed tests | L1 threshold/JUnit APIs, public evaluation and persisted-state round trips | Pass. Unknown timing does not become zero; slow and failure findings can coexist. |
| Canonical obligations, inherited certification, accepted gaps and truthful green status | L1 public evaluation and qualification fixtures | Pass. Empty scope, accepted gaps and missing evidence do not establish green. |
| Inert evidence text, bounded diagnostics, safe links and credential redaction | L1 renderer, malformed-input and proposal safety tests | Pass at the fixture level required by the spec. |
| One report per environment, interrupted writes, concurrency, human ownership and unchanged refresh | L1 fake forge, transport, temporary repository and rehearsal | Pass. Existing PR body and human branch work remain protected. |
| Lost state, closed-report suppression, explicit resume, merge then recurrence | L1 recovery/lifecycle tests through public delivery | Pass. Unrecoverable open history stops visibly. |
| Trusted default-branch code, source receipt attribution, read-only R2, delayed App token and advisory workflow | L1 CLI/transport tests, four workflow contracts and source inspection | Pass. Reporter adds no merge-gate job or test dispatch. |
| Preview, replay, regenerated spec and deployment procedure | L1 CLI wiring plus current operation pages | Implemented. Live activation remains the explicitly permitted deployment step. |

These are evidence decisions and service operations. The specification requests frozen fixtures and a fake GitHub service for local acceptance; no terminal-emulator rendering or keyboard-input promise requires L2 or L3 evidence here. Cross-OS certification remains CI work, separately from the already recorded Windows timing evidence reviewed above.

## Input robustness review

The readers cover strict JSON documents, Nextest TOML configuration and Nextest JUnit XML. Invalid load-bearing input produces a located error or explicitly unverified evidence, without granting passing credit. Deliberate exceptions remain defined: explicitly nullable state members mean no value; missing or unusable case duration means unknown timing while preserving the outcome; legitimate empty collections remain empty.

Inspected the shared JSON validators and current state/proposal conversion, the threshold reader and JUnit parser. The current L1 run exercises absent/null/wrong-type/empty field controls, invalid collection elements, measurement validation and typed retained-source cases. Document-loader coverage checks duplicate JSON keys and trailing bytes, TOML duplicate declarations and malformed content, and truncated, duplicated, wrongly nested or trailing XML. Threshold controls cover both supported timeout forms; JUnit controls cover setup-script exclusion, escaped names, retry history, skipped tests and invalid timing.

Searched the reporting readers for `serde(default)`, silent `filter_map` conversions, `unwrap_or_default()` and swallowed `.ok()` parsing. The duration conversion intentionally maps unusable timing to unknown. Source projection recognizes validated reference kinds rather than silently accepting malformed state fields. The latest repair changes classification after loading; it introduces no new file loader or configuration validator requiring another shape matrix.

## Unblocked Findings

None.

## Blocked Findings

None. No author decision is needed to complete a repair.

## Recurrence

No open finding repeats an earlier defect class. R1-F5 is now fully repaired after its previous partial outcome. R2-F1's additional cell-resolution sibling was found and repaired during implementation; all its ledger instances were checked here rather than reopening the earlier verified serialization finding.

## Implementation record accuracy

Checked the repair's completion claims against source, current public-result tests and the two final Windows logs. They agree: all three parent findings are fixed, the final Windows runs contain no slow test, and held findings remain unverified after state and rendering projections. The implementation record already labels its older zero-write and state-recovery statements as superseded behavior. No additional statement in the implementation log or repair record was verified false, so no record correction was needed. The specification's decisions were left intact; only the requested review-count and completion metadata were updated.
