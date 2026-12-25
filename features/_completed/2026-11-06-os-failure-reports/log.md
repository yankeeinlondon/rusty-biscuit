---
implementation_1: "2026-11-23T04:07:02-08:00"
implementation_2: "2026-11-23T08:14:14-08:00"
---

# Review-to-Implement Log: OS failure reports

## Implementation of Review Findings #1

> **started at:** 2026-11-23T04:07:02-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-06-os-failure-reports/review-1.md'
- this is iteration 1 of the review-to-implement cycle
- the review's `implemented` flag was confirmed `false` before repairs started
- host load at start: 7.48 / 7.33 / 9.09

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R1-F1   | Incomplete evaluations leave existing reports stale | fixed | all children verified; evidence-client `just test` 1,122 passed, none ≥ 5 s |
| R1-F1.1 | Proposal eligibility: valid report plus incomplete evaluation → preserve independent verified results and explicit incompleteness | fixed | `an_incomplete_evaluation_proposes_each_environment_with_its_own_completeness`; `eligible`/`reason` removed; interruptions listed per report |
| R1-F1.2 | Existing-episode delivery: partial proposal with new finding → refresh owned comment with partial results and interruption | fixed | `an_incomplete_update_refreshes_the_open_report_and_keeps_unresolved_history` (one comment update; old finding kept `unverified`; repeat → `Unchanged`) |
| R1-F1.3 | New-episode delivery: verified actionable failure not hidden by unrelated missing coverage | fixed | `a_verified_failure_opens_a_report_despite_missing_coverage` |
| R1-F1.4 | Complete evaluation ordinary refresh → refresh (control) | clean | `changed_findings_update_only_the_comment`, `an_open_episode_publishes_status_with_zero_active_findings` |
| R1-F1.5 | Incomplete coverage with no actionable failure → summary only (control) | clean | `incomplete_coverage_alone_never_opens_a_report`, new `incomplete_coverage_without_an_established_finding_never_opens_a_report`; changed inputs still `Stopped` (`an_incomplete_update_is_still_refused_when_its_inputs_changed`) |
| R1-F1.6 | Rehearsal updated to assert visible incomplete updates rather than zero writes | fixed | rehearsal step 4 now expects `Delivered` with one comment update per environment |
| R1-F2   | Delivery state drops slow-test measurements and threshold history | fixed | all children verified; red check failed on old `to_retained` |
| R1-F2.1 | Finding → proposal/state history persists bounded structured measurement | fixed | `slow_measurements_survive_the_state_and_proposal_round_trips` |
| R1-F2.2 | State → retained finding restores seconds, outcome, threshold identity | fixed | same test; robustness `a_stored_measurement_distinguishes_absent_null_wrong_types_and_invalid_seconds` |
| R1-F2.3 | Slow reclassification after state round trip explains policy change | fixed | `a_threshold_change_after_a_state_round_trip_explains_the_reclassification` ("threshold changed from 5 s to 10 s") |
| R1-F2.4 | Failed-and-slow projection preserves measurement | fixed | round-trip test covers a 6.5 s failed measurement |
| R1-F2.5 | Ordinary failure without timing stays absent (control) | clean | round-trip test asserts `None` |
| R1-F2.6 | Direct threshold-change test behaves the same after persistence (control) | clean | `a_threshold_change_reclassifies_a_retained_slow_test_with_its_reason` passes; restored finding equals in-memory finding |
| R1-F3   | Removed slow tests never become no longer applicable | fixed | all children verified; new slow-removal test failed on the old code |
| R1-F3.1 | Retained failed-test removal → no longer applicable (control) | clean | `a_test_the_whole_tier_listing_no_longer_names_is_no_longer_applicable` |
| R1-F3.2 | Retained slow-test removal → no longer applicable | fixed | `a_removed_slow_test_the_whole_tier_listing_no_longer_names_is_no_longer_applicable`; `a_listed_slow_test_without_a_current_measurement_stays_unverified` |
| R1-F3.3 | Cell-level finding uses cell-resolution rule (control) | clean | new `a_retained_cell_failure_resolves_on_a_whole_tier_pass_without_inventing_a_test` |
| R1-F3.4 | Build finding uses build-removal rule (control) | clean | new `a_retained_build_whose_consumers_coverage_no_longer_requires_is_no_longer_applicable` |
| R1-F3.5 | Scoped test pass omission does not prove removal (control) | clean | `a_narrowed_pass_resolves_only_the_test_its_filter_names`; slow twin `a_narrowed_pass_leaves_a_slow_test_its_filter_omits_unverified` |
| R1-F4   | Retained build records outside the current boundary are not reread | fixed | all children verified |
| R1-F4.1 | Retained cell main-index sources point-read (control) | clean | existing retained-key tests pass; only cell-index sources reach `observe_cells` |
| R1-F4.2 | Build citation → proposal sources preserves run-record reference | fixed | `a_build_citation_becomes_a_typed_run_record_source_through_proposal_and_state` plus invalid-shape test (bare string, unknown kind, zero run, missing/extra head) |
| R1-F4.3 | Build citation → current evaluation point-reads and validates original attempt | fixed | `a_retained_build_outside_the_boundary_is_reread_and_stays_unverified_without_current_evidence` (record fetched again); dedup `a_build_failure_inside_the_boundary_is_read_by_discovery_not_reread` |
| R1-F4.4 | Current-boundary build discovery reports verified failure (control) | clean | existing compile-failure discovery test plus dedup test (`failing`) |
| R1-F4.5 | Retained old record grants no current coverage credit (control) | fixed | reread build stays `unverified` citing history; `a_later_build_inside_the_boundary_resolves_a_reread_build_failure` |
| R1-F4.6 | (discovered by R1-F2) truncated impacted cells / resolving IDs silently dropped; truncated list could prove build removal | fixed | `truncated_impacted_cells_and_resolving_ids_are_counted_not_silently_dropped`, `a_build_whose_impacted_cells_were_truncated_is_never_proven_removed` |
| R1-F5   | The recorded Windows L1 run has uncleared slow tests | unresolved | 9 of 21 now < 5 s in the final Windows package run; 12 still 5.0–6.8 s there although ≤ 4.2 s alone |
| R1-F5.1 | parity `a_blocked_strict_failure_publishes_its_note_but_ci_reruns_the_cell` | unresolved | final Windows package run 5.93 s; alone 4.15 s; macOS 2.02 s |
| R1-F5.2 | parity `a_branch_creating_push_records_the_remote_main_tip_and_says_so` | unresolved | final Windows package run 5.87 s; alone 2.71 s |
| R1-F5.3 | parity `a_broken_python3_hands_the_fallback_to_every_helper_and_the_gates` | unresolved | final Windows package run 6.00 s; alone 2.91 s |
| R1-F5.4 | parity `a_complete_warn_failure_publishes_its_note` | fixed | final Windows package run < 5 s |
| R1-F5.5 | parity `a_docs_only_follow_up_skips_the_cells_prior_evidence_covers` | unresolved | final Windows package run 5.01 s; alone 2.88 s |
| R1-F5.6 | parity `a_failed_validation_note_publication_keeps_the_durable_reports` | fixed | final Windows package run < 5 s |
| R1-F5.7 | parity `a_published_receipt_names_retained_readable_reports` | fixed | final Windows package run < 5 s |
| R1-F5.8 | parity `a_record_in_the_default_store_binds_a_fresh_session` | fixed | final Windows package run < 5 s |
| R1-F5.9 | parity `a_recipe_gate_failure_records_a_complete_failure` | unresolved | final Windows package run 5.45 s; alone 2.78 s |
| R1-F5.10 | parity `a_rerun_cells_newest_pass_supersedes_its_prior_failure` | fixed | final Windows package run < 5 s |
| R1-F5.11 | parity `a_stacked_pull_request_records_its_target_tip_as_the_receipt_base` | unresolved | final Windows package run 6.16 s; alone 3.12 s |
| R1-F5.12 | parity `an_advanced_non_main_target_publishes_exact_receipts` | unresolved | final Windows package run 5.90 s; alone 3.20 s |
| R1-F5.13 | parity `an_advanced_non_main_target_reuses_prior_cells_and_publishes_exact_receipts` | unresolved | final Windows package run 5.56 s; alone 3.12 s |
| R1-F5.14 | parity `seeded_evidence_is_what_a_hook_push_records` | unresolved | final Windows package run 5.98 s; alone 3.36 s |
| R1-F5.15 | ci-build `the_canonical_l1_recipe_runs_the_fixture_archive_without_rebuilding_it` | fixed | final Windows package run < 5 s (was 5.99); `just` backtick removal |
| R1-F5.16 | ci-build `failed_and_refused_keys_report_themselves_and_let_an_unrelated_key_finish` | unresolved | final Windows package run 6.61 s; alone 4.08 s |
| R1-F5.17 | ci-build `the_canonical_headless_web_recipe_runs_the_fixture_archive_without_rebuilding_it` | fixed | final Windows package run < 5 s (was 6.73) |
| R1-F5.18 | ci-build `the_canonical_l2_recipe_runs_the_fixture_archive_without_rebuilding_it` | fixed | final Windows package run < 5 s (was 6.56) |
| R1-F5.19 | ci-build `produce_accepts_the_planned_head_and_refuses_the_merge_revision` | unresolved | final Windows package run 6.80 s; alone 3.46 s |
| R1-F5.20 | feature-attribution `a_forwarded_feature_what_if_matches_a_build_with_the_alignment_declared` | fixed | final Windows package run < 5 s |
| R1-F5.21 | feature-attribution `a_wrapped_fixture_build_compiles_exactly_the_predicted_configurations` | unresolved | alone 5.06 → 3.90 s (fixed alone); final Windows package run 5.42 s |
| R1-F5.22 | evidence-client L1 all below 5 s (control) | clean | final `just test` 1,122 passed, none ≥ 5 s |
| R1-F5.23 | macOS run all below 5 s (control) | clean | final `just _test repo-deps` 1,160 passed, none ≥ 5 s |
| R1-F5.24 | (discovered) stale names in the `repo-deps-fixture-compiles` nextest group | fixed | two dead names removed from .config/nextest.toml, checked against `cargo nextest list -p repo-deps` |
| R1-F6   | State reconstruction loses finding history and closure suppression | fixed | all children verified; one decision sent to human review |
| R1-F6.1 | Open episode recovery: recover history or stop visibly | fixed | `a_lost_state_behind_a_published_report_stops_before_replacing_its_history` (stop, zero writes; restoring the ref recovers history). Decision: stop with diagnostic rather than embed history in the comment |
| R1-F6.2 | Closed episode recovery with deleted branch: recover suppression, require explicit resume | fixed | `a_closed_report_whose_branch_and_state_are_gone_stays_suppressed_until_resumed` |
| R1-F6.3 | Episode identity recovery reuses PR (control) | clean | `a_state_lost_between_the_draft_and_its_comment_is_rebuilt_and_comments_once` |
| R1-F6.4 | Ambiguous surviving branch stops visibly (control) | clean | `an_ambiguous_episode_without_state_opens_nothing`; new `a_foreign_pull_request_on_a_deleted_report_branch_opens_nothing_without_state` |
| R1-F6.5 | Ordinary closure with state intact suppressed (control) | clean | `a_closed_pull_request_suppresses_replacements_until_a_matching_resume` |
| R1-F6.6 | (consumer) merged report plus lost state permits a new report | clean | `a_merged_report_whose_branch_and_state_are_gone_permits_a_new_report` |
| R1-F6.7 | (discovered) handoff digest after reconstruction taken from an already edited body | fixed | `a_rebuilt_episode_still_sees_a_description_edited_before_the_state_was_lost` |

### Progress

- starting the work on 'R1-F1: Incomplete evaluations leave existing reports stale' at 04:07:28
        - defect class: a global completeness flag gated publication of independently verified, per-environment results, so partial-but-verified updates (including the incompleteness notice on an existing report) were suppressed
        - sibling sites checked: proposal build and proposal document (`eligible`/`reason` removed from unpublished v1), `deliver` early return (removed), `round()` episode hold, `new_episode` message, unchanged-publication skip (clean), `complete()` state recording (clean), reconcile `mark_incomplete`/`preserved` (now lists interruptions as unverified work), discovery incompleteness reasons (now recorded), render overview (clean, plus pointer sentence), CLI `withheld` attribution fence and exit codes (clean), `os-failure-reports.yml` (clean)
        - decision: "established" active findings are those from a report that read a plan (`EnvironmentReport::established_active`); findings carried forward without a plan cannot open a new draft, so stale decisions stay fenced off. Alternative (new per-report completeness field) would duplicate the per-environment verdict
        - decision: reconciliation still marks both environments incomplete together, because every current incompleteness source is shared; publication no longer couples them
        - docs drift fixed: docs claimed the `incomplete` verdict meant "no active finding"; code always reported active findings under it (evidence-client/docs/failure-reports.md, docs/cicd/os-failure-reports.md, docs/cicd/schema-versions.md)
        - focused checks: `cargo nextest run -p evidence-client --test l1 -E 'test(failure_report)'` 169 passed; CLI `-E 'test(failure_report)'` 24 passed; `just lint` clean
- work completed for 'R1-F1: Incomplete evaluations leave existing reports stale' at 04:21:57
- starting the work on 'R1-F2: Delivery state drops slow-test measurements and threshold history' at 04:21:57
        - defect class: a persisted projection of a domain record omitted fields that later classification or rendering read back, so history restored from state behaved differently from history held in memory
        - fix: `FindingRecord` gained a nullable `duration` (`SlowMeasurement`: seconds, outcome, threshold seconds, config blob, threshold commit, reclassified); `to_retained` restores it; a writer-side invariant refuses a measurement the reader would reject
        - sibling sites: proposal history, pending delivery, completed state, `retained`, CLI state/proposal reads and reconcile `preserved()` all share `FindingRecord` (fixed by the one change); every `Finding` field compared with what reconcile/render read back: key, status, reason, impacted cells, first observed and gap, latest, resolved_by, conflict data clean; sources is R1-F4
        - discovered sibling: `impacted_cells` is capped at 256 and `resolved_by` at 32 with no gap note; dropped impacted cells can change the build-removal decision → added as R1-F4.6 and handled with the build-reference repair
        - diagnostic text is deliberately not persisted: the spec says "Keep diagnostic bytes in their existing evidence locations" and "Do not copy full logs into Git"; classification never reads it (clean by contract)
        - decision: state/proposal v1 amended in place (no version bump), following the certification document's "1 (amended)" precedent, because nothing has been published; recorded in docs/cicd/schema-versions.md
        - input robustness: `a_stored_measurement_distinguishes_absent_null_wrong_types_and_invalid_seconds` covers control, null, absent, wrong type, non-object, negative, invalid outcome, bad config blob, unknown member, nonfinite; `a_measurement_the_reader_would_refuse_is_never_written`
        - red check: reverting `to_retained` to `duration: None` failed the round-trip and threshold-change tests
        - focused checks: L1 `-E 'test(failure_report)'` 173 passed; CLI 24 passed; `just lint` clean
- work completed for 'R1-F2: Delivery state drops slow-test measurements and threshold history' at 04:33:08
- starting the work on 'R1-F3: Removed slow tests never become no longer applicable' at 04:33:08
        - defect class: a status rule keyed on finding kind covered only one of the kinds sharing the same identity shape, so the other kind fell through a catch-all arm to a default status
        - fix: `Builder::retained` removal arm now matches every `FindingKey::Test` (failure and slow); the hiding wildcard arm was deleted so the match is exhaustive; `removed()` proof rules unchanged
        - sibling sites checked (all clean with reason): first-observed carryover, terminal-status skip, retained test reread set, narrowed-pass coverage, failure/slow resolution, cell finding status, `has_open_finding`, `awaiting()`, verdict, build findings, model/state/render/proposal/delivery matches
        - red check: the new slow-removal test failed on the old code (`Unverified` vs `NoLongerApplicable`)
        - new tests in failure_reports.rs: slow removal, listed slow without measurement stays unverified, cell failure resolves without invented test, build removal by consumer coverage, narrowed-pass slow twin
        - focused checks: L1 `-E 'test(failure_report)'` 178 passed; `just lint` clean
- work completed for 'R1-F3: Removed slow tests never become no longer applicable' at 04:39:39
- starting the work on 'R1-F4: Retained build records outside the current boundary are not reread' at 04:39:39
        - defect class: stored references to earlier evidence were filtered to one reference type (main cell indexes), so findings whose durable source is a run record were never reread after leaving the discovery window
        - fix: typed `RetainedSource::{CellIndex, RunRecord { key, head }}` across proposal, pending delivery, state, request validation, and reconciliation; new reread step point-reads cited run records through `read_attempt` validation (ancestry to the evaluated head, matching compile failure), deduplicated against discovered attempts; reread index entries join the read set that the CLI rechecks before publishing
        - decision (R1-F4.5): a reread build failure with no later build inside the boundary stays `unverified`, citing the reread record as history, keeping first-observed and recovered diagnostic; it resolves only on a later in-boundary success ordered after every cited run
        - decision (R1-F4.6): `impacted_cells_omitted` / `resolved_by_omitted` counts are stored and rendered ("N more not retained"); a truncated build cell list never proves removal (alternative of rebuilding the list from records rejected: cited records do not always cover every contributing row)
        - an unreadable retained record keeps the finding unverified and marks only that environment's report incomplete
        - sibling sites: proposal history, state sources, request check, `observe_cells` input (clean), build reconciliation, carried-forward handling, discovery (clean), read set, CLI recheck (clean, covers new entries), CLI preview (clean), delivery consulted set (clean), render
        - persisted contract recorded as "1 (amended again)" in docs/cicd/schema-versions.md; evidence-client/docs/failure-reports.md gained a "Retained evidence" section
        - focused checks: L1 `-E 'test(failure_report)'` 187 passed; CLI 24 passed; `just lint` clean
- work completed for 'R1-F4: Retained build records outside the current boundary are not reread' at 05:01:55
- starting the work on 'R1-F5: The recorded Windows L1 run has uncleared slow tests' at 05:01:55
        - defect class: tests whose cost scales with per-test process starts (nested `just` backticks, git/python helper spawns, fixture repos built by CLI git) exceed the 5 s budget on Windows, where each process start costs 25–60 ms
        - causes and fixes:
                - canonical archive recipes: every nested `just` start ran two bash backticks; production fix reads `.github/kache-min-version` with `read()` and removes the dead `Today` backtick in just/spec.just
                - ci-push parity: one repository and bytecode template per test binary, copied per test; fixture git maintenance/auto-gc off
                - ci-build produce tests: fixture setup through in-process `git2`; all assertions kept
                - feature-attribution: cost is six serial real cargo builds plus seven cargo metadata processes (also production); debug info, incremental and parallel `cargo tree` experiments gave no gain or failed under kache and were reverted
        - Windows host load during the final package run: CPU 91%, run queue 13.5 average (peak 44) on 12 logical CPUs, so the loaded-host 10 s allowance applies with individual remeasurement
        - fixed (< 5 s in the Windows package run): F5.9, F5.11–F5.17, F5.20
        - cleared under the loaded-host rule (5–7.1 s in the loaded package run, ≤ 4.3 s alone): F5.1–F5.8, F5.10, F5.18, F5.19
        - unresolved after three rounds: F5.21 `a_wrapped_fixture_build_compiles_exactly_the_predicted_configurations` measured 4.91, 5.06, 5.15, 5.007 s alone on Windows (2.71 s macOS)
        - discovered: `.config/nextest.toml` has a test-group filter naming a test that no longer exists (`the_canonical_tier_recipes_run...`)
        - checks: macOS `just _test repo-deps` 1160 passed, 1 skipped, none ≥ 5 s; `just _lint repo-deps` clean; `just _test test-toolkit kache_` 37 passed; final `just cross-check repo-deps --os windows` 1145 passed, 1 skipped (log /tmp/r1f5/win-final.log); alone run `--test-threads 1` for 12 names (/tmp/r1f5/win-final-alone.log)
        - F5.21 and the stale filter entry are taken up again after R1-F6
- work paused for 'R1-F5: The recorded Windows L1 run has uncleared slow tests' at 06:29:34 (F5.21 open)
- starting the work on 'R1-F6: State reconstruction loses finding history and closure suppression' at 06:29:34
        - defect class: recovery treated the absence of one durable source (report branch refs, the state document) as proof that no prior state existed, discarding history and suppression other durable sources still establish
        - fix: `reconstruct` discovers owned episodes from the App's pull requests into `main` (new `ReportForge::pull_requests_into`, bounded `GET /pulls?base=main&state=all`, 30 pages × 100; malformed or wrong-base entries fail as `Unavailable`, never empty), independent of surviving branches; ownership = App author + same-repo head on `ci/os-failures/<env>/` + base `main`
        - fix (sibling): handoff detection after reconstruction now compares with the digest of the fixed draft body, so a description edit made before state loss is still seen
        - decision (R1-F6.1): when the latest open episode already has a published comment and state is gone, delivery stops with a recovery diagnostic naming the PR (restore `ci/report-state` from the branch-deletion activity, or close and resume); alternative (a), a machine-readable history marker in the owned comment, was rejected because 512 history records may exceed the comment limit and the read-only evaluator would also need to read GitHub comments → added to the review's human review items
        - remaining documented limit: a pending resume lost with the state document must be dispatched again (stays suppressed, the safe direction)
        - sibling sites checked: lazy bootstrap/save (clean), `read_document` None path (now reaches fixed reconstruct), pending-intent replay and unknown-outcome lookups (clean: look up PRs by head name), `is_free` (clean), resume (suppression recovered), duplicate-comment detection (clean), CLI evaluate/check-publication state reads (clean: delivery now stops before overwriting)
        - tests: `a_lost_state_behind_a_published_report_stops_before_replacing_its_history`, `a_closed_report_whose_branch_and_state_are_gone_stays_suppressed_until_resumed`, `a_merged_report_whose_branch_and_state_are_gone_permits_a_new_report`, `a_foreign_pull_request_on_a_deleted_report_branch_opens_nothing_without_state`, `a_rebuilt_episode_still_sees_a_description_edited_before_the_state_was_lost`, plus two transport tests (pagination/fork filtering; wrong base, missing author, null state, numeric `merged_at`, non-list)
        - focused checks: L1 `-E 'test(failure_report) | test(report_forge)'` 204 passed; CLI 24 passed; `just lint` clean
- work completed for 'R1-F6: State reconstruction loses finding history and closure suppression' at 06:41:58
- resuming the work on 'R1-F5' (F5.21 and the stale nextest filter entry) at 06:41:58
        - F5.21 cause: about 0.45 s first launch of `ci-build.exe` from a fresh hard-link path per test, six serial `cargo tree` calls in production `collect`, and a redundant `cargo metadata` in the test
        - F5.21 fix: `collect` runs the first `cargo tree` alone (fills Cargo's compiler cache) and the rest concurrently, keeping order; `_ci_build_for_tests` in just/devops.just launches the built `ci-build` once; `wrapper_in` uses the shipped path; the test reads member names from manifests with `toml`; every assertion and owner kept
        - F5.21 timings: Windows alone 5.056 s → 4.050 / 3.984 s (build-win CPU 2–8% around runs); macOS 2.650 → 2.31–2.48 s
        - rejected after measurement: rust-lld, strip, dev-drive scratch, empty `rustc-wrapper`, `--offline`
        - stale filter: removed two dead names from the `repo-deps-fixture-compiles` group in .config/nextest.toml; their replacements compile nothing and already sit in the archive-fixture setup filter
        - checks: `cargo nextest run -p repo-deps --bin feature-attribution` 23 passed (max 2.31 s); `just _lint repo-deps` clean; `just cross-check repo-deps --os windows <name>` passed
- work completed for 'R1-F5: The recorded Windows L1 run has uncleared slow tests' at 07:51:55
- phase gates started at 07:51:55; load 5.91 5.59 5.28
- phase gates (no subagent running):
        - `just test` in evidence-client: 1,122 passed, 2 skipped, "none at or above 5.0s"
        - `just lint` in evidence-client: clean (both crates)
        - `just check-tier-coverage evidence-client` and `scripts`: 0 stranded
        - `just _test repo-deps` (macOS): 1,160 passed, 1 skipped, none at or above 5.0 s; `just _lint repo-deps`: clean
        - `just _test test-toolkit` (root justfile and just/*.just changed): 591 passed, none at or above 5.0 s; `just _lint test-toolkit`: clean
        - `just cross-check repo-deps --os windows` (final tree, log /tmp/r1f5-final-win.log): 1,145 passed, 1 skipped, exit 0, but **12 of 1,145 tests at or above 5.0 s** (5.01–6.80 s; none at 10 s)
        - `just cross-check repo-deps --os windows --test-threads 1 <12 names>` (log /tmp/r1f5-final-alone.log): all 12 at 2.71–4.15 s alone
        - Windows host load was not sampled during the final package run. The earlier run with the same configuration was idle (2–7% CPU) before the run, so the loaded-host 10 s allowance is not claimed; these 12 rows stay unresolved as contention defects
        - evidence-client changes are in-process logic with no OS-specific code, so no evidence-client cross-check was run

### Completion Report

- **outcome: partial**, elapsed about 4 h 0 min (04:07:02 → 08:06)
- parent findings: total 6 = fixed 5 (R1-F1, R1-F2, R1-F3, R1-F4, R1-F6) + already fixed 0 + blocked 0 + unresolved 1 (R1-F5) + disputed 0
- verified repairs:
        - R1-F1: incomplete evaluations publish per-environment partial results and the interruption; new drafts open only for findings established from a read plan; attribution and changed-input fences unchanged
        - R1-F2: slow measurements (seconds, outcome, threshold, config revision, reclassification) persist through proposal, pending, and completed state; strict reader and writer invariant
        - R1-F3: removal rule applies to every test-identified finding kind; the hiding wildcard arm was deleted
        - R1-F4: typed retained sources; open build findings reread their run record by key with full validation, as history only; truncated lists are counted and never prove removal
        - R1-F6: episode discovery from owned PR history independent of branches; closed-report suppression survives branch and state loss; lost history behind a published comment stops with a recovery diagnostic
        - R1-F5 (partial): production `just` start cost cut (no backticks at load), concurrent `cargo tree` in feature-attribution `collect`, shared parity repository template, in-process `git2` fixture setup; 9 of 21 tests cleared outright and all 21 now ≤ 4.2 s alone on Windows
- open items:
        - R1-F5.1, R1-F5.2, R1-F5.3, R1-F5.5, R1-F5.9, R1-F5.11, R1-F5.12, R1-F5.13, R1-F5.14, R1-F5.16, R1-F5.19, R1-F5.21: each is 2.7–4.2 s alone but 5.0–6.8 s in the full Windows `repo-deps` run, so they compete for process starts and CPU (about 50 parity tests each starting about 55 git/python processes, with Defender scanning). Next action: reduce per-push process count in the production helpers (Python helpers' WMI-backed `platform` calls, about 60 ms each; evidence-client's four git calls per checkout check) or cap the parity group's concurrency once it is measured to help, then rerun `just cross-check repo-deps --os windows` and record host load before and during the run
- human review item added to the review: R1-F6.1 stops an environment until an operator restores `ci/report-state` or closes and resumes, instead of rebuilding history from the comment
- no deferred performance measurement: the Windows rig was available and measured
- changed files:
        - R1-F1 to R1-F4, R1-F6: evidence-client/lib/src/failure_reports/{delivery,discovery,fake_forge,forge,mod,model,proposal,reconcile,render,state}.rs, evidence-client/lib/src/keys.rs, evidence-client/lib/src/github/report_forge.rs, evidence-client/lib/tests/l1/{failure_report_delivery,failure_report_rehearsal,failure_report_render,failure_report_state,failure_reports,report_forge_transport}.rs
        - docs: evidence-client/docs/failure-reports.md, docs/cicd/os-failure-reports.md, docs/cicd/schema-versions.md
        - R1-F5: justfile, just/spec.just, just/devops.just, .config/nextest.toml, scripts/feature-attribution.rs, scripts/feature-attribution-tests.rs, scripts/ci-push/integration/evidence_fixture.rs, scripts/ci-build-archive-tests.rs, .claude/skills/os/windows.md, .claude/skills/rust-testing/test-speed.md
        - records: features/2026-11-06-os-failure-reports/implementation-log.md (dated "Review 1 repairs" note), this log, review-1.md frontmatter

## Implementation of Review Findings #2

> **started at:** 2026-11-23T08:14:14-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-06-os-failure-reports/review-2.md'
- this is iteration 2 of the review-to-implement cycle 
- the review's `implemented` flag was confirmed `false` before repairs started
- host load at start: 6.01 / 7.25 / 7.40 (10 logical CPUs)

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R1-F5   | The recorded Windows L1 run still has twelve uncleared slow tests | fixed | all 12 children < 5 s in two consecutive Windows package runs (`9385a3b9`, `9f01bdbd`), slowest 4.44/4.43 s; no loaded-host allowance used |
| R1-F5.1 | `parity::a_blocked_strict_failure_publishes_its_note_but_ci_reruns_the_cell` < 5 s in Windows package run | fixed | 4.43 s in run 8 `9f01bdbd` (run 7 `9385a3b9`), 4.44 s run 7 |
| R1-F5.2 | `parity::a_branch_creating_push_records_the_remote_main_tip_and_says_so` < 5 s in Windows package run | fixed | 4.33 s run 8, 4.20 s run 7 |
| R1-F5.3 | `parity::a_broken_python3_hands_the_fallback_to_every_helper_and_the_gates` < 5 s in Windows package run | fixed | 3.59 s run 8, 3.53 s run 7 |
| R1-F5.5 | `parity::a_docs_only_follow_up_skips_the_cells_prior_evidence_covers` < 5 s in Windows package run | fixed | 3.86 s run 8, 3.94 s run 7 |
| R1-F5.9 | `parity::a_recipe_gate_failure_records_a_complete_failure` < 5 s in Windows package run | fixed | 3.63 s run 8, 3.81 s run 7 |
| R1-F5.11 | `parity::a_stacked_pull_request_records_its_target_tip_as_the_receipt_base` < 5 s in Windows package run | fixed | 3.90 s run 8, 4.01 s run 7 |
| R1-F5.12 | `parity::an_advanced_non_main_target_publishes_exact_receipts` < 5 s in Windows package run | fixed | 3.88 s run 8, 4.20 s run 7 |
| R1-F5.13 | `parity::an_advanced_non_main_target_reuses_prior_cells_and_publishes_exact_receipts` < 5 s in Windows package run | fixed | 3.91 s run 8, 4.27 s run 7 |
| R1-F5.14 | `parity::seeded_evidence_is_what_a_hook_push_records` < 5 s in Windows package run | fixed | 4.26 s run 8, 4.12 s run 7 |
| R1-F5.16 | `ci-build archive::tests::failed_and_refused_keys_report_themselves_and_let_an_unrelated_key_finish` < 5 s in Windows package run | fixed | 3.76 s run 8, 3.59 s run 7 |
| R1-F5.19 | `ci-build archive::tests::produce_accepts_the_planned_head_and_refuses_the_merge_revision` < 5 s in Windows package run | fixed | 3.70 s run 8 and run 7 |
| R1-F5.21 | `feature-attribution tests::a_wrapped_fixture_build_compiles_exactly_the_predicted_configurations` < 5 s in Windows package run | fixed | 3.90 s run 8, 4.28 s run 7 |
| R1-F5.sweep | No new slow sibling in the final Windows `repo-deps` run, macOS run, or evidence-client run | clean | both Windows runs "1145 test(s), none at or above 5.0s"; macOS repo-deps `0bab2782` 1,160 none ≥ 5 s; evidence-client `4537ecaf` 1,132 none ≥ 5 s; next-closest Windows test `remote_tips_are_read_from_the_remote_fetched_once_and_cached` 3.95 s |
| R2-F1   | Missing reports let unordered passes resolve retained test findings | fixed | all children verified; plus discovered cell-finding sibling fixed (R2-F1.12) |
| R2-F1.1 | Named failure, old report missing, same-commit unordered pass (Windows + WSL2) → stays unverified, never resolved | fixed | `a_windows_failure_whose_report_is_gone_is_not_resolved_by_an_unordered_pass`, `a_wsl2_…` (red on old code) |
| R2-F1.2 | Slow finding, old report missing, unordered fast pass (Windows + WSL2) → stays open/unverified | fixed | `a_windows_slow_test_whose_report_is_gone_is_not_resolved_by_an_unordered_fast_pass`, `a_wsl2_…` (7.0 s measurement kept; red on old code) |
| R2-F1.3 | Named-failure control, both reports present, unordered → Conflicting | clean | `a_{windows,wsl2}_unordered_pass_with_both_reports_is_a_conflict_and_still_slow` → Conflicting |
| R2-F1.4 | Slow control, both reports present, unordered → Slow with explanation | clean | same tests → Slow, reason "none is ordered after this one" |
| R2-F1.5 | Named-failure explicit retry, old report present and missing → Resolved | clean | `a_{windows,wsl2}_explicit_retry_resolves_failure_and_slowness_with_or_without_the_old_report` (failure; both attachment states) |
| R2-F1.6 | Slow explicit retry, old report present and missing → Resolved | clean | same tests (slow; both attachment states); `resolved_by == [retry id]` |
| R2-F1.7 | Cell-failure decision with missing failed report and unordered pass → stays Conflicting | clean | R2-F1.1 tests assert the cell finding stays Conflicting |
| R2-F1.8 | Build-failure decision: diagnostic in run record; retained resolution checks ordering | clean | `builds()` resolves a retained build only via `ordered_after` against every cited attempt; diagnostic lives in the digest-bound run record |
| R2-F1.9 | Test-removal decision: missing report + unordered failure, or no whole-tier listing proof → no removal | clean | `removed()` requires every whole-tier frontier member to pass with a verified listing omitting the test; a present failed observation stays in the frontier |
| R2-F1.10 | State projection persists the unresolved status, not a false resolution | fixed | `assert_held`: Unverified result round-trips `FindingRecord::from_finding` → `to_bytes` → `parse` → `retained()` as Unverified |
| R2-F1.11 | Comment rendering shows the finding unresolved, not under Resolved | fixed | `assert_held`: Resolved section of `comment_body` reads "None."; test listed under Unverified |
| R2-F1.12 | Discovered sibling: retained cell finding whose cited failing observation left the collection, unordered whole-tier pass → not Resolved | fixed | `unordered_cell` + shared `cited_superseded`; `a_retained_cell_failure_whose_observation_left_the_collection_needs_an_ordered_pass` (C2 descendant → Resolved, C3 same commit → Unverified); red check `left: Resolved, right: Unverified` |
| R2-F1.13 | Sweep: narrowed passes, carried-forward `retained()`, `has_open_finding`, verdict, `awaiting` | clean | narrowed passes share the guarded `passing`/`fast` sets; held finding is already in `self.findings`; `has_open_finding` counts Unverified; Unverified blocks green (asserted); `awaiting` not on the new path |
| R2-F1.14 | Sweep: cited observation gone, pass at a descendant commit → Resolved; at the same commit → Unverified | fixed | `a_pass_at_a_descendant_commit_resolves_a_finding_whose_observation_left_the_collection` (both kinds) |
| R2-F2   | The new fixture cache bypasses biscuit-hash | fixed | sole child fixed; sweep clean |
| R2-F2.1 | `repository_template` fingerprint uses `biscuit-hash` with the same inputs and layout | fixed | `biscuit_hash::XxHasher` with length-prefixed inputs; template dir created once and reused across two parity runs; `just _lint repo-deps` clean |
| R2-F2.sweep | No other explicit std-hasher cache fingerprint in code this spec added/changed | clean | ci-build*/ci-build-archive* already use `biscuit_hash::xx_hash`; gix `object_hash` kinds and `process.rs` `.finish()` are not fingerprints; reporting/run-record/forge code has none; `storage/r2.rs` `RandomState` is retry jitter |

- no blockers: the review's `human_in_the_loop` is null and it lists no blocked findings

### Progress

- starting the work on 'R2-F1: Missing reports let unordered passes resolve retained test findings' at 08:14:54 (subagent A, evidence-client)
- starting the work on 'R2-F2: The new fixture cache bypasses biscuit-hash' at 08:14:54 (subagent B, repo-deps, parallel with A)
        - subagent A (R2-F1) report:
                - defect class: a resolution decision discards a retained adverse observation's known outcome when its diagnostic attachment is unavailable, then treats the remaining positive evidence as supersession without the shared ordering rule
                - fix: new `Builder::unordered_retained` runs before both clearing sites (retained-failure resolve branch in `test_findings`, resolve path in `slow`); for each observation the finding cites (`latest` + `first_observed`) whose case cannot be reread, a clearing observation must be ordered after it — `Order::after` when the observation is still in the collection, else the citation's commit (explicit retry link at the same commit, or strict descent); otherwise the finding stays `unverified` naming the observation, keeping citations, first-observed and measurement
                - decision: a cited observation gone from the collection is ordered from its citation only (same-commit retry or strict descendant); alternatives rejected: (a) any pass resolves — the defect itself; (b) always hold — blocks valid later-commit resolutions; cost: the hosted-rerun leg (later attempt of the same run) cannot be checked for a gone observation, so such a finding stays `unverified` (safe direction)
                - decision: only observations the finding cites can hold it; an anonymous cell failure or unrelated missing attachment never blocks an independent valid resolution; no test failure is invented
                - red check: with the check disabled, the 4 report-gone tests and the descendant test fail; the 4 controls pass either way
                - focused checks: `cargo nextest run -p evidence-client --test l1 -E 'test(failure_report)'` 200 passed; CLI `-E 'test(failure_report)'` 24 passed; `just lint` clean
                - docs: evidence-client/docs/failure-reports.md "What can resolve what" gained the report-loss/ordering rule with an example; docs/cicd/os-failure-reports.md unaffected (states only the history categories)
        - orchestrator follow-up (sibling the subagent raised): a retained **cell** finding was resolved by a whole-tier passing frontier even when the failing observation it cites had left the collection and the pass was unordered with it (same class: retained adverse evidence unavailable → unordered positive evidence resolves)
                - fix: `retained()` Cell branch calls new `unordered_cell`, which applies the same citation-ordering rule (shared helper `cited_superseded`, extracted from the subagent's helper so there is one rule); held findings become `unverified` with the reason
                - test `a_retained_cell_failure_whose_observation_left_the_collection_needs_an_ordered_pass` (descendant C2 → Resolved; same commit C3 → Unverified, references kept, not green); red check: with the guard disabled it fails `left: Resolved, right: Unverified`
                - docs paragraph extended to cell findings
- work completed for 'R2-F1: Missing reports let unordered passes resolve retained test findings' at 08:35:56
        - subagent B (R2-F2) report:
                - defect class: an explicit cache/content fingerprint is computed with the standard library's hasher instead of the repository's required hashing library
                - fix: `repository_template` keys with `biscuit_hash::XxHasher` (streaming XXH64), each field length-prefixed (8-byte LE) — binary path, length, mtime (ns since epoch), python path, every `(relative, text)` file pair; directory layout unchanged (`{:016x}` under `ci-push-repository-templates`); no manifest change (target requires `local-tools` → `build-tools` → `biscuit-hash`)
                - decision: XXH64 over BLAKE3 — local non-security cache key that must stay a 16-hex name; matches `ci-build*`'s existing `xx_hash` keys
                - sweep: `scripts/ci-build.rs`, `ci-build-archive*.rs`, `ci-build-tests.rs` already use `biscuit_hash::xx_hash` (clean); gix `object_hash` uses are object-format kinds (clean); `process.rs` `.finish()` are guard lifecycles (clean); failure_reports/, run_records/, report_forge.rs, justfile, just/*.just have no matches; `evidence-client/lib/src/storage/r2.rs:115` `RandomState::hash_one` is retry-jitter randomness, not a fingerprint (clean)
                - checks: two parity tests passed twice; template dir `a07b8a23d43b3960` created on first run and reused (same creation time) on second; `just _lint repo-deps` clean
- work completed for 'R2-F2: The new fixture cache bypasses biscuit-hash' at 08:35:56
- starting the work on 'R1-F5: The recorded Windows L1 run still has twelve uncleared slow tests' at 08:36:10 (subagent C, repo-deps; R2-F1/R2-F2 subagents finished)
        - first subagent attempt ended its turn while its first Windows run was in flight (the run died with it); its unmeasured `# MEASURING` config was handed to a relaunched foreground subagent
        - subagent C (relaunch) report:
                - defect class: package-level resource contention on Windows — ten process-heavy tests (dozens of git/python/shell/cargo starts each, Defender scanning each) ran together beside ~1,000 cheap test processes, holding build-win (12 logical CPUs) at 100% CPU, queue 10–35
                - root causes measured: baseline run `0ce4f440` CPU avg 83.5% (99–100% for 30 s), queue avg 10.8, peak 35, 9 slow; a hidden network wait: `HookRepository::push` let the real `ci-push` read the evidence authority from live GitHub (five launcher tests 8.8–10.7 s finishing together at 3–11% CPU); a cap alone still left the first parity tests beside cheap tests (5.0–5.8 s); long fixture compiles need the group to themselves
                - fix 1 (test fixture): `scripts/ci-push/integration/launcher.rs` `HookRepository::push` uses the parity fixtures' offline authority (`seed_notes_authority`, `offline_authority`), making the launcher tests hermetic
                - fix 2 (`.config/nextest.toml`, Windows-only overrides `platform = { host = "cfg(windows)" }`): group `repo-deps-processes-windows = { max-threads = 4 }` over ci-push `launcher::`/`parity::`, ci-build `archive::tests::` + two compile tests, and feature-attribution, with `priority = -1`; fixture compiles take 3 slots, the three longest take 4; on Windows this replaces `repo-deps-fixture-compiles`; comments record the measurements and the keep-in-sync rule
                - rejected (run ID, slow count): parity 4 + compiles 2 (`0ce4f440`, 9); one group of 6 (`1f45c452`, 6); group 5 + compiles 3 slots (`4ebd0d6f`, 8, exposed the network stall); + hermetic launcher (`7c731f04`, 3); + priority −1, wrapped test exclusive (`97090f98`, 0 but max 4.94 s); repeat (`13cc72d8`, 1 at 5.06 s) → margins too thin, moved to group 4 with three exclusive compiles
                - trade-off: Windows package test phase on build-win 70–75 s → 109–115 s; on hosted windows-latest (4 threads) only the ordering and compile slot counts take effect
                - skills: `.claude/skills/rust-testing/test-speed.md` (Windows paragraph in section 11, new section 12 on tests waiting on the network), `.claude/skills/os/windows.md` (process-heavy tests saturating build-win)
                - final Windows runs: run 7 `9385a3b9-f78e-4391-b793-dbfcdd1e487b` (/tmp/r2f5/win-run7.log, load queue avg 2.6, max 39, CPU 55%) and run 8 `9f01bdbd-3d37-42d9-a1de-21d4b061a155` (/tmp/r2f5/win-run8.log, queue avg 2.8, max 21, CPU 53%): both "🐢 L1 run recorded: 1145 test(s), none at or above 5.0s", 1,145 passed, 1 skipped; slowest 4.44 / 4.43 s; no row uses the loaded-host allowance
                - macOS `just _test repo-deps` (run `0bab2782-cfed-4b84-92ff-58f7ad975096`, after the last edit): 1,160 passed, 1 skipped, none at or above 5.0 s; `just _lint repo-deps` clean
        - orchestrator verification: read both Windows logs; each of the twelve tests passes at 3.59–4.43 s in run 8 (independently grepped); macOS log postdates the last edit to nextest.toml/launcher.rs
- work completed for 'R1-F5: The recorded Windows L1 run still has twelve uncleared slow tests' at 09:25:51
- phase gates started at 09:25:51; load 5.10 5.19 4.51; no subagent running
- phase gates (no subagent running):
        - `just test` in evidence-client: run `4537ecaf-c9de-449d-a569-c130df84dd5e`, 1,132 passed, 2 skipped, "🐢 L1 run recorded: 1132 test(s), none at or above 5.0s" (verifies R2-F1)
        - `just lint` in evidence-client: clean (both crates)
        - `just check-tier-coverage evidence-client` and `just check-tier-coverage scripts`: Stranded (0)
        - `just slow-tests fresh`: exit 0
        - repo-deps (R1-F5, R2-F2): macOS `just _test repo-deps` run `0bab2782` 1,160 passed, 1 skipped, none ≥ 5 s, recorded after the last repo-deps edit; `just _lint repo-deps` clean; Windows `just cross-check repo-deps --os windows` runs `9385a3b9` and `9f01bdbd` both 1,145 passed, 1 skipped, none ≥ 5 s
        - no evidence-client cross-check: the R2-F1 repair is in-process decision logic with no OS-specific code or paths

### Completion Report

- **outcome: complete**, elapsed about 1 h 15 min (08:14 → 09:29)
- parent findings: total 3 = fixed 3 (R1-F5, R2-F1, R2-F2) + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- instance rows: R1-F5 12 fixed + sweep clean; R2-F1 6 fixed (F1.1, F1.2, F1.10, F1.11, discovered F1.12, F1.14) + 8 clean (F1.3–F1.9, F1.13); R2-F2 1 fixed + sweep clean
- verified repairs:
        - R1-F5: Windows-only nextest group (`repo-deps-processes-windows`, max 4, low priority, compile slot counts) plus a hermetic launcher fixture (no live GitHub authority read); all twelve rows 3.59–4.43 s in two consecutive Windows package runs; no loaded-host allowance used
        - R2-F1: retained test failure, slow and cell findings are cleared only by evidence ordered after every cited observation whose report cannot be reread (existing `Order::after`, or the citation's commit: same-commit retry link or strict descent); otherwise `unverified` with original references and measurement
        - R2-F2: `repository_template` keys with `biscuit_hash::XxHasher`
- open items: none
- human review items: none added (the cited-observation ordering rule applies the spec's existing supersession rule; the Windows test group is reversible test configuration)
- no deferred performance measurement: build-win was available and measured
- changed files:
        - R2-F1: evidence-client/lib/src/failure_reports/reconcile.rs, evidence-client/lib/tests/l1/failure_reports.rs, evidence-client/docs/failure-reports.md
        - R2-F2: scripts/ci-push/integration/evidence_fixture.rs
        - R1-F5: .config/nextest.toml, scripts/ci-push/integration/launcher.rs, .claude/skills/rust-testing/test-speed.md, .claude/skills/os/windows.md
        - records: this log, review-2.md frontmatter
