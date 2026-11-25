---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F3 (high): Recorded Windows L1 timing failures remain partially repaired'
  - 'R2-F1 (high): macOS archive verification requires a bundled library at the producer path'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: true
created: 2026-11-21T05:32:25-08:00
spec: 2026-11-13-r2-evidence/spec.md
implemented: true
description: A **feature** review of `2026-11-13-r2-evidence/spec.md`
feature: 2026-11-13-r2-evidence/review-2.md
previous: 2026-11-13-r2-evidence/review-1.md
next: 2026-11-13-r2-evidence/review-3.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-13-r2-evidence/log.md
implemented_by: claude/opus
---

# Review 2

The implementation is **not production ready**. Missing-report migration and closed-pull-request discovery are repaired. The Windows timing finding is partially repaired, with thirteen tests still lacking clearance. A newly confirmed defect rejects usable macOS test archives when the producer's target directory is absent. Neither repair needs an author decision.

This review honors the spec's recorded decisions and the revised plan's production rollout after review. Provisioning, actual bucket acceptance, bootstrap publication, activation, and resource deletion remain ordered rollout operations; their missing live receipts do not create findings here. No production operation was dispatched. Review 1 has no human rulings section.

## Previous Finding Verification

Every child in the repair's Finding Ledger was checked. The rows below distinguish source inspection, tests executed in this review, and retained native-Windows measurements. A passing macOS measurement does not clear a Windows failure.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1: Import drops failure history when a version-2 report is missing | R1-F1.1–R1-F1.10 | **verified fixed** | Retaining adaptation, durable cell writes, evaluation, journal invariants, producer controls; details below | Nothing |
| R1-F2: Maintenance misses closed pull requests outside its discovery window | R1-F2.1–R1-F2.8 | **verified fixed** | Actual workflow step uses complete pagination with no date cutoff; workflow-body execution and retention controls below | Nothing |
| R1-F3: Recorded Windows L1 timing failures remain unresolved | R1-F3.1–R1-F3.13, including R1-F3.3a | **partially fixed** | Native logs clear the listed archive and evidence-client cases; macOS package reruns are clean | R1-F3.4 and all twelve cases inventoried under R1-F3.13; see Unblocked Findings |

### Required-instance evidence

Test names in this table refer to the evidence-client package unless another package is named. Its entire 560-test L1 suite was executed during this review.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1.1: Missing version-2 failure report | Failing cell retained and rejected for reuse | verified fixed | `import_keeps_a_version_2_failure_whose_report_is_gone` checks stored outcome, unavailable attachment, journal write and public evaluation | Nothing |
| R1-F1.2: Missing version-2 pass report | Pass cannot qualify | verified fixed | `import_keeps_a_version_2_pass_whose_report_is_gone_unproved` checks retained cell and nonaccepted evaluation | Nothing |
| R1-F1.3: Version-3 failure control | Missing proof preserves failure | verified fixed | `import_journals_missing_report_bytes_as_unavailable_and_keeps_failure_history` | Nothing |
| R1-F1.4: Version-3 pass control | Missing proof cannot prove pass | verified fixed | Same public import/evaluation control | Nothing |
| R1-F1.5: Mixed version-2 receipts and identity | Missing either report preserves both cells; fully readable identities unchanged | verified fixed | Both `import_keeps_a_mixed_version_2_receipts_*` cases, `retaining_adaptation_of_a_fully_readable_receipt_is_the_strict_adaptation`, and `import_adapts_a_version_2_receipt_exactly_once`; inspected adapter's per-cell handling | Nothing |
| R1-F1.6: Journal and protected import admission | No successful settlement that discards required history | verified fixed | `MigrationJournal` requires a write for an unavailable record; `journal_refuses_each_broken_invariant_at_its_location`; all new import tests require reconciliation with cell writes; cutover companion suite passed | Nothing |
| R1-F1.7: Version-1 control | Original exact-tree receipt preserved | verified fixed | `import_writes_a_version_1_receipt_unchanged_as_an_exact_tree_legacy_record` | Nothing |
| R1-F1.8: Version-3 downstream verification | Failure rejected, unproved pass not accepted | verified fixed | Public evaluation in missing-report migration control | Nothing |
| R1-F1.9: Hosted artifact absence | Loud refusal rather than false success | verified fixed | Inspected hosted envelope validation and missing-artifact refusal; hosted tests passed in client suite | Nothing |
| R1-F1.10: Other receipt and attachment paths | Fresh producers stay strict; recording preserves unavailable failure attachments | verified fixed | `adapt_receipt` still uses strict mode; retaining mode is used by migration; inspected recording/originals, staged and public-staging paths; producer/recording tests passed | Nothing |
| R1-F2.1: Recent closed PR | Certify page-one control | verified fixed | `test-toolkit::maintenance_certifies_every_closed_pull_request_on_every_page`, executed against the shipped Bash body | Nothing |
| R1-F2.2: Older closed PR | Discover closure outside seven days | verified fixed | Same test certifies a PR closed January 2, 2026; workflow has no cutoff | Nothing |
| R1-F2.3: Later page | Discover page-two PR | verified fixed | Same test certifies page-two PR; `gh api --paginate` present | Nothing |
| R1-F2.4: General sweep | Do not rely on live-scope sweep for closure discovery | verified fixed | Inspected `retention::Run::mode`: sweep still treats unnamed scopes as live; complete explicit discovery now supplies the missing path | Nothing |
| R1-F2.5: Explicit PR certification | Unmerged cleanup and promotion-gated merged cleanup | verified fixed | `closing_an_unmerged_pull_request_keeps_only_its_unresolved_failures` and `a_merged_pull_request_is_cleaned_only_once_a_completed_boundary_covers_it` passed | Nothing |
| R1-F2.6: Storage pagination | Complete listings; partial listings cancel deletion | verified fixed | `paged_listings_are_consumed_to_their_last_page`, `an_erroring_or_truncated_listing_cancels_everything`, inspected scan paths | Nothing |
| R1-F2.7: Certification failure | Attempt remaining PRs and fail step | verified fixed | Executed workflow-body test includes failure at PR 12, attempts PR 21, and requires nonzero exit | Nothing |
| R1-F2.8: Other discovery | No sibling bounded cleanup backlog | verified fixed | Inspected paginated promotion/inbox discovery and cutover/retirement artifact completeness checks; companion tests passed | Nothing |
| R1-F3.1: Consumer extraction timing | Under-budget native Windows measurement | verified fixed | Retained full run: 2.008 s; individual log/ledger 1.44 s; review macOS package 0.833 s | Nothing for timing; archive correctness is separately R2-F1 |
| R1-F3.2: Relocated L1 timing | Same | verified fixed | Windows package 2.128 s; ledger individual 1.65 s; review macOS 0.986 s | Nothing for timing |
| R1-F3.3: Relocated L2 timing | Same | verified fixed | Windows package 1.835 s; ledger individual 1.61 s; review macOS 0.826 s | Nothing for timing |
| R1-F3.3a: Relocated browser timing | Same | verified fixed | Windows package 2.019 s; ledger individual 1.58 s; review macOS 0.963 s | Nothing for timing |
| R1-F3.4: Forwarded-feature build timing | Individual and package clearance | **unresolved** | Actual native logs: 5.153 s individually and 6.354 s in package; review macOS 2.946 s does not clear Windows | Remove redundant work or split independent assertions, then remeasure |
| R1-F3.5: Wrapped fixture timing | Individual and loaded-package clearance | verified fixed | Actual native logs: 4.975 s individually, 6.222 s in package; package sampler records CPU 99–100% and processor queues above 12 cores, satisfying the loaded-host exception; review macOS 2.904 s | Nothing |
| R1-F3.6: Claudine differential timing | Native package clearance | verified fixed | Windows package 4.718 s; optimized test profile retains assertions and overflow checks | Nothing |
| R1-F3.7: Terminal differential timing | Same | verified fixed | Windows package 4.492 s | Nothing |
| R1-F3.8: Workspace differential timing | Same | verified fixed | Windows package 4.325 s | Nothing |
| R1-F3.9: Import reconciliation timing | Same | verified fixed | Windows package 3.660 s; inspected fixture tree cache | Nothing |
| R1-F3.10: CLI control | Native Windows CLI remains under budget | verified fixed | Retained CLI run: 49 passed, none at or above five seconds | Nothing |
| R1-F3.11: Client macOS control | Both client crates under budget | verified fixed | Review `cd evidence-client && just test`: 560 passed, none at or above five seconds | Nothing |
| R1-F3.12: Repo-deps macOS control | Package under budget | verified fixed | Review `just _test repo-deps`: 940 passed, none at or above five seconds | Nothing |
| R1-F3.13: Twelve additional Windows timing cases | Each named case needs clearance | **unresolved** | Retained complete package log confirms all twelve; individually enumerated below | These are newly inventoried siblings of the original finding, not regressions established by this review |

The timing repair is partial, rather than a fresh failure of every original case. The twelve additional cases were already inventoried in the repair ledger; this review expands that aggregate into a repairable list. No finding was blocked by an author decision, and none became newly unblocked.

## Unblocked Findings

### R1-F3 (high): Recorded Windows L1 timing failures remain partially repaired

**Authority: review acceptance rule.** “An L1 test over 5 s is a failing test.” A loaded package measurement below ten seconds requires an individual measurement of five seconds or less. The recorded native-Windows package run contains fourteen tests above five seconds. One has valid clearance, leaving thirteen. A three-attempt implementation budget and `os_failing: windows` do not clear these failures.

**Defect class:** repeated fixture builds, subprocess setup, or resource contention exceed the L1 execution budget for ordinary package tests.

Verified the measurements in `/tmp/r1f3-win3-repodeps.log`, the two `/tmp/r1f3-win3-a_*.log` focused runs, and `/tmp/r1f3-winload-3.txt`. The package reported 929 assertion passes in 68.538 seconds and fourteen slow cases. That is a failing timing gate. The loaded-host sampler permits the stated exception for the wrapped fixture, not blanket clearance of the other cases. In particular, the 10.295-second case fails even under load.

The table enumerates the entire remaining set from that run. Child IDs under R1-F3.13 expand the repair ledger's existing aggregate; they do not rename the carried parent finding. All sites are in the repo-deps package. Names beginning `archive::tests::` belong to its `ci-build` binary; `parity::` names belong to `ci-push`.

| Instance | Site / shape tested | Observed Windows result | Expected result |
| --- | --- | --- | --- |
| R1-F3.4 | feature-attribution: `a_forwarded_feature_what_if_matches_a_build_with_the_alignment_declared` | 5.153 s alone; 6.354 s package | Individual at most 5 s and qualifying package measurement |
| R1-F3.13.1 | `archive::tests::an_archive_file_that_names_nothing_is_refused_before_the_tier_starts` | 10.295 s package | Under budget; cannot clear by loaded-host exception |
| R1-F3.13.2 | `archive::tests::one_owner_tree_shares_a_dependency_compile_without_unifying_features` | 9.208 s package; no qualifying individual clearance supplied | Under budget or valid loaded-run clearance |
| R1-F3.13.3 | `archive::tests::every_archive_mode_recipe_refuses_to_run_without_a_nextest_driver` | 8.514 s; uncleared | Same |
| R1-F3.13.4 | `archive::tests::the_canonical_headless_web_recipe_runs_the_fixture_archive_without_rebuilding_it` | 8.282 s; uncleared | Same |
| R1-F3.13.5 | `archive::tests::the_canonical_l1_recipe_runs_the_fixture_archive_without_rebuilding_it` | 8.823 s; uncleared | Same |
| R1-F3.13.6 | `archive::tests::the_canonical_l2_recipe_runs_the_fixture_archive_without_rebuilding_it` | 7.925 s; uncleared | Same |
| R1-F3.13.7 | `archive::tests::produce_accepts_the_planned_head_and_refuses_the_merge_revision` | 7.538 s; uncleared | Same |
| R1-F3.13.8 | `archive::tests::failed_and_refused_keys_report_themselves_and_let_an_unrelated_key_finish` | 6.959 s; uncleared | Same |
| R1-F3.13.9 | `parity::a_stacked_pull_request_records_its_target_tip_as_the_receipt_base` | 5.351 s; uncleared | Same |
| R1-F3.13.10 | `parity::an_advanced_non_main_target_publishes_exact_receipts` | 5.611 s; uncleared | Same |
| R1-F3.13.11 | `parity::an_advanced_non_main_target_reuses_prior_cells_and_publishes_exact_receipts` | 5.361 s; uncleared | Same |
| R1-F3.13.12 | `parity::seeded_evidence_is_what_a_hook_push_records` | 5.440 s; uncleared | Same |
| R1-F3.5, clean | Wrapped fixture, same native package run | 6.222 s loaded; 4.975 s individually | Valid loaded-host clearance |
| R1-F3.1–.3a, clean | Extraction and three relocated archive cases | 1.835–2.128 s package | Under budget |
| R1-F3.6–.10, clean | Evidence-client differential/import and CLI package runs | Named cases 3.660–4.718 s; CLI all under 5 s | Under budget |
| R1-F3.11–.12, clean | Review's macOS client and repo-deps package runs | 560 and 940 passed; neither run has slow tests | Under budget on macOS |

**Recommended repair:** first obtain individual measurements for the twelve newly inventoried cases; where the existing loaded run plus an under-five-second individual measurement supplies valid clearance, record it without adding code. Fix the over-ten-second case and the individually slow forwarded-feature case. Reuse immutable fixture preparation and separate independent build assertions where needed, then measure the affected cases inside the package as well as alone. Preserve the tested refusal, attribution, archive, and publication boundaries. Do not exclude cases, increase timeouts, add retries, or leave known failures for CI.

### R2-F1 (high): macOS archive verification requires a bundled library at the producer path

**Authority: defect.** In the repo-deps package, the macOS dependency reader in [scripts/ci-build-runtime.rs](../../scripts/ci-build-runtime.rs#L76) treats a library already shipped inside a test archive as an external dependency when Mach-O names it by its absolute producer path. A normal consumer on a different machine lacks that path. The shipped `ci-build verify` returns exit 3 with `build-runtime-incompatible`, preventing the test stage even though the archive's library loads and its tests pass. This code predates this repair; the repair changed the fixtures and explicitly noticed the problem, so it is reported as a defect rather than a claimed regression.

**Defect class:** runtime dependency classification uses the producer's path spelling instead of recognizing a library supplied by the archive.

**Reproduction through the shipped command.** Used the repair's real `archive-portability` fixture pair under `target/ci-build-archive-fixture/run-c87e5b92/`. The shared control retains its producer target; the relocated fixture has its target renamed to `target-hidden`. Ran the following with `ROOT` equal to each fixture directory and absolute paths throughout:

```sh
target/debug/ci-build verify \
  --manifest "$ROOT/out/build-archive-portability-local-host-0f1e2d3c4b5a6978.manifest.json" \
  --environment local-host --plan "$ROOT/plan.json" \
  --workspace "$ROOT/workspace" --json
```

The shared control returned exit 0 and `accepted: true`. The relocated archive returned exit 3 and `accepted: false`, with `inventory_checked: true` and:

```text
build-runtime-incompatible:
missing runtime dependency .../relocated/target/aarch64-apple-darwin/debug/deps/libarchive_portability_dylib.dylib:
No such file or directory (os error 2)
```

Then extracted that same relocated archive through standalone nextest, remapped the workspace and supplied its declared sidecar directory on `PATH`. All six L1 fixture tests passed in 0.121 seconds, including the dynamic-library load and spawned executable. The failure therefore comes from the verifier, not from a missing runtime payload. An initial manual test invocation omitted the sidecar path; the corrected invocation supplies it and passes.

### R2-F1 instance sweep

Followed the classification into both manifest production and consumer admission, then checked the tests that claim relocation coverage. All three tier relocation tests share the same helper and were executed by the repo-deps L1 suite; their tier names describe fixture content, not real-terminal tests.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F1.1 | macOS `runtime::dependencies` | Bundled dylib named by absolute producer path | Only exact path or an `@`-prefixed basename match counts as bundled; absolute path is opened externally | Recognize the archived dependency without requiring the producer path |
| R2-F1.2 | Producer `runtime::observe` in `produce_one` | Actual shared and relocated fixture manifests | Both include `libarchive_portability_dylib.dylib@blake3:…` in external native-library inventory | Shipped payload must be classified consistently at producer and consumer |
| R2-F1.3 | Consumer `check_inventory` / `ci-build verify` | Shared control versus target-hidden archive | Exit 0 versus exit 3; same archive's six L1 cases execute successfully | Usable relocated archive accepted |
| R2-F1.4 | `_ci_build_verify` in `just/devops.just` | Normal hosted consumer with workspace remap | Calls the same rejecting verifier before emitting test-stage outputs; `set -e` stops the stage | Consumer reaches tests when the bundled dependency resolves |
| R2-F1.5 | `relocated_archive_runs_l1_without_a_compiler` | Target-hidden L1 archive | Passes in 0.986 s, but invokes nextest directly and never checks verifier admission | Cover the actual verify-then-run boundary |
| R2-F1.6 | `relocated_archive_runs_l2_without_a_compiler` | Target-hidden L2 fixture | Passes in 0.826 s through the same bypass | Same |
| R2-F1.7 | `relocated_archive_runs_headless_web_without_a_compiler` | Target-hidden browser fixture | Passes in 0.963 s through the same bypass | Same |
| R2-F1.8, clean control | `a_real_external_dynamic_dependency_is_discovered_and_refused_when_removed` | Truly external native library present, changed, then removed | Test passed in 4.563 s; present/changed accepted, removed refused | Preserve genuine missing-library refusal |
| R2-F1.9, clean contract | Linux and Windows dependency readers | Library that resolves to an included payload | Linux excludes resolved paths in `files`; Windows excludes bundled DLL names case-insensitively | Inspected platform rules exclude this specific absolute-Mach-O-path defect; no new native execution claimed |

**Recommended repair:** teach macOS runtime inspection to associate a dependency with its shipped Mach-O library identity/install name before trying an external producer path. Keep genuine external dependencies subject to the existing missing-library check; blanket acceptance of any missing dylib would be wrong. Add an L1 verify-then-run regression using the existing target-hidden fixture, and keep the three tier controls and genuine external-library test. No new CI environment or cross-machine dispatch is needed to reproduce or protect this defect.

## Blocked Findings

None. Both repairs have safe recommendations within the existing contract.

## Recurrence

R1-F3 repeats **review-1.md, “Recorded Windows L1 timing failures remain unresolved.”** The forwarded-feature instance is unchanged in outcome despite optimization; it is not a new defect class. The twelve cases under R1-F3.13 are siblings the first review's timing sweep missed and the repair subsequently inventoried. That sweep should have examined every slow entry in the recorded repo-deps Windows package runs, including the archive recipe/production cases and the four ci-push parity cases, rather than stopping at the five originally named repo-deps tests. This review carries the complete recorded remaining list. No evidence establishes that the repair introduced those siblings.

R2-F1 is a distinct dependency-classification defect, not recurrence of migration history loss, incomplete cleanup discovery, or slow tests. Its related test gap is included in the same finding rather than filed as a separate issue.

## Spec coverage and verification level

Read the specification, revised delivery plan, previous review, cumulative implementation record, repair ledger and relevant implementation paths. Rechecked the repair changes and the storage, trust, promotion, retention, authorization and cutover boundaries below. Execution was focused on the affected packages and workflow/operation companions; historical and live rollout claims were not treated as newly executed evidence.

| User-facing requirement | Appropriate / present verification | Assessment |
| --- | --- | --- |
| Host submission, eligible early inbox reuse, acknowledgment and replay | L1 public client/CLI tests with Git and forge fixtures | Client suite passed; trust, scope and missing-proof refusal covered |
| Conditional appends, conflicts, pointer ancestry and cleanup races | L1 public APIs with local storage/failure interleavings | Append, retention and promotion cases passed; actual R2 semantics remain the planned opt-in live check |
| Merge promotion, missing work on four environments and anchor refusal | L1 promotion/anchor tests and workflow contracts | No new failure established; cross-OS production receipts remain CI/rollout work |
| Draft release approval, accepted-commit guard, exact pins and partial recovery | L1 release/guard tests and inspected protected orchestration | Client cases passed; no actual publication performed |
| Shared cutover authority with and without credentials | L1 HTTP/Git fixtures and CLI refusal tests | Client cases passed; unavailable authority does not reactivate notes |
| Missing-report migration, import reconciliation and rollback history | L1 public import/evaluate tests, journal validation and Python cutover companions | R1-F1 verified fixed |
| Closed-PR reconciliation and safe retention | L1 execution of real workflow Bash with API/command fakes; public retention tests | R1-F2 verified fixed |
| Exact retirement and protection of unrelated resources | L1 fake Cloudflare/public client tests plus protected orchestration companions | Tests passed; live deletion deliberately awaits rollout |
| Local/rig archive consumption | L1 actual produced archive and shipped verifier | R2-F1 exposes a boundary missed by direct-nextest relocation tests |
| Test execution budget | Package and individual native measurements | R1-F3 remains partially fixed |

No requirement here depends on terminal rendering or keyboard encoding, so L2/L3 terminal evidence is unnecessary. The opt-in live bucket test is a real-resource test; it is not silently counted as L1 coverage. The newly added migration tests compile in the declared `l1` binary through `mod migration`; their names keep them in L1. The new workflow test is an ordinary L1 Unix test of a Linux-hosted Bash step and was selected and executed in this review.

### Input robustness

Default outcome remains a located refusal with no reuse or publication from invalid input. Historical evidence with missing attachment bytes is an explicit exception: preserve its outcome and an unavailable attachment, never accept an unproved pass. Version-1 history keeps its exact-tree legacy semantics.

The repair adds no document loader. Reviewed the existing strict JSON loader and shared field validators, the retaining adapter's initial `validate_receipt`, and the journal's added unavailable-write invariant. The client suite exercises absent, null, wrong whole type, mixed/all-invalid collection elements, empty collections, duplicate keys, trailing/invalid content, invalid encoding and size/depth limits through public results. Existing contract controls continue to cover authority, inbox, records, proposals and operator inputs. The grep sweep of the changed readers included `serde(default)`, `Option`, `filter_map`, `unwrap_or_default()` and `.ok()`. Adapter defaults occur after receipt validation or on constructed values; migration's optional prior journal and rejected-note diagnostic classification do not grant reuse. No additional realistic permissive-default defect was established.

The missing-report repair is an availability change rather than a new field validator. Its public matrix covers readable controls, missing pass reports, missing failure reports, both mixed-receipt variants, strict/retaining identity agreement, version-3 controls, version-1 exclusion and downstream reconciliation/evaluation. The journal invariant test covers unavailable disposition without a write, alongside existing field-shape and broken-reference cases. R2-F1 is a runtime dependency classification defect, not a configuration-shape finding.

### Commands and results

- `cd evidence-client && just test`: 560 passed, one opt-in live case excluded, zero tests at or above five seconds; nextest 7.635 seconds, canonical recorded L1 duration 11 seconds.
- `just _test repo-deps`: 940 passed, one excluded case, zero tests at or above five seconds; nextest 22.498 seconds, canonical L1 duration 25 seconds. Log: `/tmp/r2-review-repo-deps.log`.
- `cargo nextest run --locked -p test-toolkit --test ci_workflow_contracts -E 'test(=maintenance_certifies_every_closed_pull_request_on_every_page)'`: one passed in 0.236 seconds; log `/tmp/r2-review-maintenance.log`.
- `cd scripts/ci && python3 -m unittest test_evidence_retirement test_evidence_cutover test_evidence_client`: 32 passed in 1.750 seconds.
- Shipped `ci-build verify` against shared/relocated repair fixtures: accepted control and reproduced `build-runtime-incompatible`, respectively. Standalone nextest of the relocated archive with its declared sidecar path: six L1 tests passed in 0.121 seconds.
- Inspected retained native Windows package, individual and load logs; no new remote dispatch and no full-workspace run.

## Implementation record corrections

Updated the repair log's archive-verification entry in place and added a dated verification note. It previously left the reported problem unverified and called for cross-machine confirmation. The local target-hidden archive proves the failure through the shipped verifier, while the same archive's L1 tests pass. A second machine is unnecessary to establish this missing-path defect. Historical timing assertion counts remain unchanged; the current repair log correctly calls its timing outcome partial.
