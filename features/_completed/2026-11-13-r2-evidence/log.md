---
implementation_1: "2026-11-21T04:08:44-08:00"
implementation_2: "2026-11-21T05:38:41-08:00"
implementation_3: "2026-11-21T06:53:04-08:00"
---

# R2 Evidence Review Implementation Log

## Implementation of Review Findings #1

> **started at:** 2026-11-21T04:08:44-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-13-r2-evidence/review-1.md'
- this is iteration 1 of the review-to-implement cycle
- the review's `implemented` flag was already `false` at start; left `false` until the cycle closes
- host load at start: load average 14.67 (macOS host)

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Import drops failure history when a version-2 report is missing | fixed | every child below verified; `cd evidence-client && just test` 560/560, none ≥ 5 s |
| R1-F1.1 | v2 import, failing cell, report absent → failure metadata retained and visible | fixed | `migration::import_keeps_a_version_2_failure_whose_report_is_gone` (0.477 s): cell written as failure, attachment unavailable, evaluation `Rejected` |
| R1-F1.2 | v2 import, passing cell, report absent → no qualifying pass | fixed | `migration::import_keeps_a_version_2_pass_whose_report_is_gone_unproved` (0.374 s): evaluation not `Accepted` |
| R1-F1.3 | v3 import, failing cell, report absent → cell retained with unavailable proof (control) | clean | `migration::import_journals_missing_report_bytes_as_unavailable_and_keeps_failure_history` passes |
| R1-F1.4 | v3 import, passing cell, report absent → cannot qualify (control) | clean | same test passes |
| R1-F1.5 | v2 adapter, mixed receipts → readable sibling cells and failing-cell metadata not lost | fixed | `import_keeps_a_mixed_version_2_receipts_failure_when_the_pass_report_is_gone`, `import_keeps_a_mixed_version_2_receipts_pass_proof_when_the_failure_report_is_gone`; identities: `retaining_adaptation_of_a_fully_readable_receipt_is_the_strict_adaptation`, `import_adapts_a_version_2_receipt_exactly_once` |
| R1-F1.6 | Journal settlement / protected import admission → lost required history never reconciled | fixed | journal invariant: an `unavailable` record must name a write; case added to `journal_refuses_each_broken_invariant_at_its_location`; `evidence_cutover.py` admission clean (Python 32/32) |
| R1-F1.7 | v1 legacy import → unchanged exact-tree record (control) | clean | `import_writes_a_version_1_receipt_unchanged_as_an_exact_tree_legacy_record` passes |
| R1-F1.8 | v3 verification after import → failure rejected, pass cannot qualify (control) | clean | as R1-F1.3 |
| R1-F1.9 | (sweep) hosted ingestion with an absent cited artifact | clean | `hosted.rs` `build_envelope` refuses loudly (exit 3, documented integrity rejection); nothing counted as success |
| R1-F1.10 | (sweep) strict `adapt_receipt` producer callers, `recording.rs`, `migration/originals.rs`, `recording/staged.rs`, `recording/public_staging.rs` | clean | producers refuse a fresh receipt that names missing reports (Python parity); recording/originals already retain cells with unavailable attachments |
| R1-F2 | Maintenance permanently misses closed pull requests outside its discovery window | fixed | every child below verified |
| R1-F2.1 | Recent closed PR on page 1 → certified (control) | clean | `maintenance_certifies_every_closed_pull_request_on_every_page`: PR #11 certified |
| R1-F2.2 | PR closed eight days ago → discovered and certified | fixed | same test: PR #12 (closed 2026-01-02) certified; seven-day mutant fails |
| R1-F2.3 | Eligible PR on page 2 → discovered and certified | fixed | same test: PR #21 (page 2) certified; unpaginated mutant fails |
| R1-F2.4 | General sweep after omission → not relied on as closed-PR reconciliation | fixed | resolved by complete discovery every dispatch; `Run::mode` unchanged by contract |
| R1-F2.5 | Explicit `retention certify --pull-request N` → closed scope (control) | clean | `closing_an_unmerged_pull_request_keeps_only_its_unresolved_failures`, `a_merged_pull_request_is_cleaned_only_once_a_completed_boundary_covers_it` pass (`just test retention` 31/31) |
| R1-F2.6 | Object-store listing pagination (control) | clean | `paged_listings_are_consumed_to_their_last_page`, `an_erroring_or_truncated_listing_cancels_everything` pass |
| R1-F2.7 | (new) a certify failure still fails the step after attempting every PR | clean | same workflow-body test, failing-certify case: non-zero exit, all PRs attempted |
| R1-F2.8 | (sweep) other cleanup/reconciliation discovery in workflows and `scripts/ci` | clean | retirement/cutover listings check `total_count`; `ci.yml`, `runner_loss.py` paginate; inbox drain uses paginated listing; others are not cleanup backlogs |
| R1-F3 | Recorded Windows L1 timing failures remain unresolved | unresolved | R1-F3.4 and R1-F3.13 remain over 5 s on native Windows after the three-attempt budget; `os_failing: windows` stays set on the spec |
| R1-F3.1 | repo-deps `a_consumer_reports_its_extraction_apart_from_its_identity_checks` ≤ 5 s | fixed | Nextest setup script builds the shared fixture before tests; macOS 0.89 alone / 0.83 package; Windows 1.44 alone / 2.01 package |
| R1-F3.2 | repo-deps `relocated_archive_runs_l1_without_a_compiler` ≤ 5 s | fixed | shared relocated fixture (`target-hidden`); macOS 1.05 / 0.94; Windows 1.65 / 2.13 |
| R1-F3.3 | repo-deps `relocated_archive_runs_l2_without_a_compiler` ≤ 5 s | fixed | macOS 0.85 / 0.73; Windows 1.61 / 1.84 |
| R1-F3.3a | (sibling) repo-deps `relocated_archive_runs_headless_web_without_a_compiler` | fixed | macOS 0.95 / 1.11; Windows 1.58 / 2.02 (was 4.905) |
| R1-F3.4 | repo-deps `a_forwarded_feature_what_if_matches_a_build_with_the_alignment_declared` ≤ 5 s | unresolved | macOS 2.83 / 2.98 (was 5.14); Windows **5.153 alone**, **6.354 package** after three attempts; about 10 inherent `cargo` builds at 0.35–1.37 s each on Windows. Next action: split its independent as-built and declared builds into separate tests, measured natively on `build-win` |
| R1-F3.5 | repo-deps `a_wrapped_fixture_build_compiles_exactly_the_predicted_configurations` ≤ 5 s | fixed | macOS 2.58 / 2.89 (was 5.51); Windows 4.975 alone, 6.222 package with the rig at 99–100% CPU and a processor queue of 14–25 on 12 cores (loaded-host rule: under 10 s in the package run and ≤ 5 s alone) |
| R1-F3.6 | evidence-client `differential_main_tip_claudine_decisions_match_the_python` package clearance | fixed | `[profile.test.package.evidence-client] opt-level = 3` (assertions and overflow checks kept); macOS 1.29 / 1.24; Windows package 4.718 |
| R1-F3.7 | evidence-client `differential_main_tip_terminal_decisions_match_the_python` package clearance | fixed | macOS 1.34 / 1.27; Windows package 4.492 |
| R1-F3.8 | evidence-client `differential_main_tip_workspace_decisions_match_the_python` package clearance | fixed | macOS 1.24 / 1.19; Windows package 4.325 |
| R1-F3.9 | evidence-client `import_reconciles_every_source_record_and_never_imports_pull_request_commits` package clearance | fixed | opt level plus a migration fixture tree cache; macOS 1.02 alone; Windows package 3.660 |
| R1-F3.10 | evidence-client CLI Windows run (control, retain) | clean | `just cross-check evidence-client-cli --os windows`: 49 passed, max 1.387 s |
| R1-F3.11 | evidence-client macOS run (control) | clean | final `cd evidence-client && just test`: 560 passed, none ≥ 5 s |
| R1-F3.12 | macOS repo-deps named cases (control) | clean | final `just _test repo-deps`: 940 passed, none ≥ 5 s |
| R1-F3.13 | (discovered, same class) 12 other repo-deps tests over 5 s on native Windows: `an_archive_file_that_names_nothing…` (8.8/10.3), `one_owner_tree_shares…` (8.5), `every_archive_mode_recipe_refuses…` (7.9), `the_canonical_{l1,l2,headless_web}_recipe…` (5.6–7.8), `produce_accepts_the_planned_head…` (7.2), `failed_and_refused_keys…` (7.0), four `ci-push parity::` tests (5.2–6.1) | unresolved | already over 5 s in the Phase 2 Windows full-suite logs (`/tmp/rb-phase2-windows-repo-deps*.log`), not regressions; untouched because the Windows three-attempt budget was used on R1-F3.1–.9. Next action: profile each on `build-win` (shared fixtures, fewer spawns) |

### Progress

- starting the work on 'R1-F1 v2 import drops failure history' at 04:09:15
        - delegated to a foreground rust-developer subagent; orchestrator records its report below
        - defect class: an unavailable attachment discards the containing evidence rather than retaining the failure independently of its proof bytes
        - version-2 import now uses `adapt_receipt_retaining` (`evidence-client/lib/src/contracts/adapter.rs`): a cell whose report is gone cites the path with an all-zero digest and zero length (`UNRETAINED_REPORT_SHA256`), so retrieval journals it `unavailable`, writes the cell (failure visible, pass never qualifies); readable siblings and fully readable receipts are byte-identical to the strict adapter
        - journal invariant (`contracts/migration_journal.rs`): an `unavailable` record must name a write, so lost history can never save as `reconciled`
        - sibling sweep:
                - strict `adapt_receipt` producer callers (`cli/src/producers.rs`, parity tests): clean, fresh-run producer errors stay strict (Python parity)
                - `migration/originals.rs`, `recording.rs` attachments: clean, already retain cells with unavailable attachments
                - `recording/staged.rs`, `recording/public_staging.rs`: clean, refuse fresh receipts loudly
                - hosted ingestion `build_envelope`: clean (R1-F1.9), missing artifact is a loud exit-3 integrity rejection
                - `scripts/ci/evidence_cutover.py` admission by `reconciled`: clean once the Rust invariant holds
        - decision: zero-digest placeholder chosen over loosening the collection rule (breaks Python parity, unproved pass could default-qualify) or journal-only retention (invisible to R2 qualification)
        - docs: `evidence-client/docs/cutover.md` (new section on a v2 cell whose report is gone), `evidence-client/docs/input-validation.md`
        - verification: `just test migration` 29/29 passed, none ≥ 5 s (slowest new 0.544 s); `just test adapter` 2/2; `just test parity` 7/7; `just lint` clean
- work completed for 'R1-F1 v2 import drops failure history' at 04:17:50
- starting the work on 'R1-F2 maintenance misses closed PRs outside its discovery window' at 04:17:57
        - delegated to a foreground subagent
        - defect class: a bounded recent-history sample is treated as the complete backlog for an eventual cleanup operation
        - `.github/workflows/evidence-maintenance.yml` step renamed "Certify closed pull requests": `gh api --paginate "repos/${GITHUB_REPOSITORY}/pulls?state=closed&per_page=100"` with `select(.closed_at != null)`, no age cutoff; `sort=updated` dropped so pages stay stable mid-run; GNU-only `date -d` removed; certify loop, per-PR main-tip check and failure exit unchanged
        - new test `maintenance_certifies_every_closed_pull_request_on_every_page` (`tools/test-toolkit/tests/ci_workflow_contracts.rs`, `#[cfg(unix)]` like the existing Lint-step body tests): runs the step's real Bash body with a paginating fake `gh` (real `jq`) and a recording fake `evidence-client`; mutation-checked against the unpaginated and seven-day variants (both fail)
        - sibling sweep: `evidence_retirement.py` (`total_count == 0`) and `evidence_cutover.py` (refuses unless `total_count` matches) are complete, not samples: clean; `ci.yml`, `runner_loss.py` already paginate: clean; inbox drain uses the paginated object-store listing: clean; distribution/release/reuse lookups are not cleanup backlogs: clean
        - docs: `docs/cicd/evidence-ingestion.md` maintenance paragraph; `evidence-client/docs/retention.md` "daily" drift removed (maintenance is dispatch-only)
        - decision: each dispatch now certifies every closed PR, so each run stores one certificate and does one retention round per PR. Accepted as the review's recommended repair at this repository's scale; a durable backlog is needed only if a recent-window optimization returns
        - verification: new test 1/1 (0.27–0.73 s); `cargo nextest run --locked -p test-toolkit --test ci_workflow_contracts` 249/249 in 4.516 s, none ≥ 5 s; `cd evidence-client && just test retention` 31/31, none ≥ 5 s
- work completed for 'R1-F2 maintenance misses closed PRs outside its discovery window' at 04:25:48
- starting the work on 'R1-F3 recorded Windows L1 timing failures' at 04:26:01
        - delegated to a foreground subagent (only agent running; owns Windows rig measurements)
        - defect class: expensive fixture builds/imports exceed the L1 budget, either individually or under package-level contention
        - root causes and repairs:
                - archive tests: the first `shared_fixture` caller paid the whole fixture build (about 5.4 s on Windows), and each relocation case did a private rebuild. A new Nextest setup script `ci-build-archive-fixture` (`just/devops.just` `_ci_build_archive_fixture`, `.config/nextest.toml`) builds the shared fixture and a target-hidden relocated copy once per run. The tests refuse a plan or sidecar table that differs from their own; without the script they fall back to building it themselves
                - feature attribution: Cargo wrote no rustc probe cache into a missing target directory, so each `cargo tree`/`metadata` re-probed rustc. `workspace_copy()` now gives the copy an existing target directory, and the fixture profile sets `debug = 0` and `incremental = false`
                - production bug fixed in `scripts/feature-attribution.rs`: under a symlinked workspace path, `cargo tree` and `cargo metadata` spelled paths differently and nothing was attributed. Both now get the same absolute `--manifest-path`
                - evidence-client differential/import tests: CPU in unoptimized import/evaluate code. `[profile.test.package.evidence-client] opt-level = 3` in the root `Cargo.toml` (debug assertions and overflow checks stay on), plus a git-tree cache in the migration fixture
        - Windows attempts (`just cross-check repo-deps --os windows`): 1) setup script failed on a Cygwin `TMPDIR`, fixed with `cygpath -m`; 2) and 3) 929 passed, 14 at or above 5 s. Focused reruns: R1-F3.5 4.975 s and R1-F3.4 5.153 s alone. `just cross-check evidence-client --os windows` 508 passed, 0 slow; `evidence-client-cli` 49 passed, 0 slow
        - unresolved after three attempts: R1-F3.4 (5.153 s alone, 6.354 s package) and R1-F3.13 (12 pre-existing Windows contention-slow repo-deps tests). `os_failing: windows` was already set on the spec and stays set
        - discovered, not repaired: the subagent reports that `ci-build verify` on macOS treats a workspace dylib's absolute install name, which points into the producer's target directory, as an external native library, so an archive whose producer target is gone reports "missing runtime dependency". That is why the relocated fixture keeps a renamed target. Confirmed during review 2: the shipped `ci-build verify` rejects the existing target-hidden macOS fixture with `build-runtime-incompatible`, although its archived dylib and six L1 tests run successfully through standalone nextest. A different-machine consumer would lack the same producer path; local target hiding is sufficient to reproduce the defect. See R2-F1 in review-2.md
        - skills: `.claude/skills/rust-testing/test-speed.md` (rustc probe cache), `.claude/skills/os/macos.md`, `.claude/skills/os/windows.md` (Git for Windows cannot open a `/cygdrive` `TMPDIR`; use `cygpath -m`)
- work completed for 'R1-F3 recorded Windows L1 timing failures' at 05:32:00 (partial: R1-F3.4 and R1-F3.13 unresolved)

### Completion Report

- **outcome: partial.** R1-F1 and R1-F2 are fixed and verified. R1-F3 is unresolved: native Windows timings for R1-F3.4 and R1-F3.13 still exceed 5 s after the three-attempt Windows budget
- elapsed: 2026-11-21T04:08:44-08:00 → 2026-11-21T05:32:00-08:00 (about 1 h 25 min)
- parent findings: total 3 = fixed 2 (R1-F1, R1-F2) + already fixed 0 + blocked 0 + unresolved 1 (R1-F3) + disputed 0
- instance rows: R1-F1 10 children (4 fixed, 6 clean); R1-F2 8 children (3 fixed, 5 clean); R1-F3 14 children (9 fixed, 3 clean, 2 unresolved)
- verified repairs:
        - R1-F1: version-2 import keeps a cell whose report is gone as an `unavailable` cell write (failure visible, pass never qualifies); readable siblings and fully readable receipt identities are unchanged; a journal `unavailable` record must name a write
        - R1-F2: maintenance discovers every closed PR on every page with no age window, covered by a test that runs the real workflow step body
        - R1-F3: nine named timing rows cleared on macOS and native Windows (see ledger)
- open items:
        - R1-F3.4 `a_forwarded_feature_what_if_matches_a_build_with_the_alignment_declared`: Windows 5.153 s alone, 6.354 s in the package run. Reason: about ten inherent `cargo` builds per test. Next action: split its independent as-built and declared build checks into separate tests and re-measure on `build-win`
        - R1-F3.13: 12 repo-deps tests over 5 s on native Windows (listed in the ledger), pre-existing per the Phase 2 logs. Next action: profile on `build-win` and remove redundant fixture builds and spawns
        - R1-F3 parent: stays open until both of the above clear; `os_failing: windows` remains set
- no performance measurement was deferred for host load; `deferred_perf_measurement` not set
- changed files:
        - R1-F1: `evidence-client/lib/src/contracts/adapter.rs`, `evidence-client/lib/src/contracts.rs`, `evidence-client/lib/src/migration/import.rs`, `evidence-client/lib/src/contracts/migration_journal.rs`, `evidence-client/lib/tests/l1/migration.rs`, `evidence-client/docs/cutover.md`, `evidence-client/docs/input-validation.md`
        - R1-F2: `.github/workflows/evidence-maintenance.yml`, `tools/test-toolkit/tests/ci_workflow_contracts.rs`, `docs/cicd/evidence-ingestion.md`, `evidence-client/docs/retention.md`
        - R1-F3: `scripts/ci-build-archive-tests.rs`, `scripts/feature-attribution-tests.rs`, `scripts/feature-attribution.rs`, `scripts/ci/fixtures/feature-attribution/Cargo.toml`, `just/devops.just`, `.config/nextest.toml`, `Cargo.toml`, `evidence-client/lib/tests/l1/migration.rs`, `.claude/skills/rust-testing/test-speed.md`, `.claude/skills/os/macos.md`, `.claude/skills/os/windows.md`
- final verification (macOS, load 4.5–10 on 10 cores, run by the orchestrator after every change):
        - `cd evidence-client && just test`: 560 passed, 1 skipped (opt-in live R2), none ≥ 5 s (R1-F1, R1-F3.6–.9, R1-F3.11)
        - `cd evidence-client && just lint`: clean for both crates
        - `just _test repo-deps`: 940 passed, 1 skipped, none ≥ 5 s (R1-F3.1–.5, R1-F3.12)
        - `just _lint repo-deps`: clean
        - `cargo nextest run --locked -p test-toolkit --test ci_workflow_contracts`: 249 passed, none ≥ 5 s (R1-F2); `cargo clippy -p test-toolkit --tests`: clean
        - `cd scripts/ci && python3 -m unittest test_evidence_retirement test_evidence_cutover test_evidence_client`: 32 passed (R1-F1.6 admission)
        - `just slow-tests fresh`: exit 0
        - native Windows (by the R1-F3 subagent): `just cross-check evidence-client --os windows` 508 passed, 0 slow; `evidence-client-cli` 49 passed, 0 slow; `repo-deps` 929 passed with 14 at or above 5 s (R1-F3.4, R1-F3.13)

### Review 2 verification correction (2026-11-21)

The progress entry above previously left the macOS bundled-dylib verification problem unverified and required a cross-machine consumer to confirm it. The defect is now confirmed locally: `target/debug/ci-build verify` accepted the shared control under `target/ci-build-archive-fixture/run-c87e5b92/shared/` and rejected the corresponding `relocated/` fixture with exit 3, `build-runtime-incompatible`, and a missing dependency at its original `target/aarch64-apple-darwin/debug/deps/libarchive_portability_dylib.dylib` path. That fixture already renames the producer target to `target-hidden`. Standalone nextest, using the same relocated archive, workspace remap and declared sidecar directory on PATH, ran all six L1 tests successfully in 0.121 seconds, including loading the dylib. The earlier implication that a second machine was needed to establish the failure was incorrect; the target-hidden fixture supplies the missing-path condition. This correction changes the verification record, not the implementation.

## Implementation of Review Findings #2

> **started at:** 2026-11-21T05:38:41-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-13-r2-evidence/review-2.md'
- this is iteration 2 of the review-to-implement cycle
- the review's `implemented` flag was already `false` at start; left `false` until the cycle closes
- host load at start: load average 6.36 (macOS host)
- order: R2-F1 first (it changes the archive verifier and fixture that the R1-F3.13 `archive::tests` cases exercise), then R1-F3

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R2-F1 | macOS archive verification requires a bundled library at the producer path | fixed | every child below fixed or clean; reviewer's shipped `ci-build verify` reproduction now exits 0 on both the shared and target-hidden fixtures |
| R2-F1.1 | macOS `runtime::dependencies`: dylib named by absolute producer path that the archive ships → recognized as bundled | fixed | `scripts/ci-build-runtime.rs`: install-name (`LC_ID_DYLIB`) match against shipped payloads before opening the producer path; mutation (old classification) fails the relocation tests |
| R2-F1.2 | producer `runtime::observe` in `produce_one` → shipped dylib not listed as an external native library | fixed | fresh fixture manifests list only `/usr/lib/libSystem.B.dylib@…` and `macos-build:26B131`; the shipped dylib is no longer external |
| R2-F1.3 | consumer `check_inventory` / `ci-build verify` on the target-hidden archive → accepted | fixed | `ci-build verify` on the target-hidden archive: exit 0, accepted (old and fresh fixtures); in-process `run_verify` asserted in the relocation tests |
| R2-F1.4 | `_ci_build_verify` in `just/devops.just` → consumer reaches tests | fixed | `_ci_build_verify` calls the fixed verifier unchanged; canonical L1/L2/headless-web recipe tests pass (macOS 2.06–2.45 s) |
| R2-F1.5 | `relocated_archive_runs_l1_without_a_compiler` → covers verify-then-run | fixed | admits through `run_verify` before running, via the shared helper; macOS 1.184 s; fails against the old code |
| R2-F1.6 | `relocated_archive_runs_l2_without_a_compiler` → same | fixed | same shared helper; macOS 1.000 s |
| R2-F1.7 | `relocated_archive_runs_headless_web_without_a_compiler` → same | fixed | same shared helper; macOS 1.119 s |
| R2-F1.8 | genuine external dylib present/changed/removed → still refused when removed (control) | clean | `a_real_external_dynamic_dependency_is_discovered_and_refused_when_removed` passes (3.808 s); an unshipped library never matches a shipped install name, so removal is still refused |
| R2-F1.9 | Linux and Windows dependency readers (clean contract) | clean | Linux skips resolved shipped paths, with shipped directories on `LD_LIBRARY_PATH`; Windows imports are bare DLL names compared case-insensitively; no other producer-path comparison in `scripts/ci-build*.rs` |
| R1-F3 | Recorded Windows L1 timing failures remain partially repaired | fixed | every child below fixed or cleared; final-tree native Windows run 934 passed, none ≥ 10 s, every 5–10 s case ≤ 4.957 s alone |
| R1-F3.4 | `a_forwarded_feature_what_if_matches_a_build_with_the_alignment_declared` ≤ 5 s alone and qualifying package run | fixed | split into two tests; Windows declared build 3.070 alone / 4.573 package (attempt 3), as-built `a_forwarded_feature_as_built_matches_the_model_and_credits_the_removed_sidecar_compile` 2.693 / 3.904 |
| R1-F3.13.1 | `archive::tests::an_archive_file_that_names_nothing_is_refused_before_the_tier_starts` (10.295 s) | fixed | split per recipe (`…_l1_tier_starts`, `…_l2_tier_starts`, `…_headless_web_tier_starts`); Windows 1.27–1.95 alone, 3.22–4.33 package |
| R1-F3.13.2 | `archive::tests::one_owner_tree_shares_a_dependency_compile_without_unifying_features` (9.208 s) | fixed | setup script produces the shared-deps records; Windows 0.549 alone / 0.898 package |
| R1-F3.13.3 | `archive::tests::every_archive_mode_recipe_refuses_to_run_without_a_nextest_driver` (8.514 s) | fixed | split per recipe; Windows 1.02–1.62 alone, 2.18–3.53 package |
| R1-F3.13.4 | `archive::tests::the_canonical_headless_web_recipe_runs_the_fixture_archive_without_rebuilding_it` (8.282 s) | fixed | hard-linked `cargo-nextest.exe`/`just.exe`; Windows 3.248 alone / 7.342 attempt-3 package (loaded) / 7.024 final run; loaded-host clearance |
| R1-F3.13.5 | `archive::tests::the_canonical_l1_recipe_runs_the_fixture_archive_without_rebuilding_it` (8.823 s) | fixed | hard links; Windows 3.744 alone / 7.905 attempt 3 (loaded) / 7.510 final run (was 10.311 in attempt 1); loaded-host clearance |
| R1-F3.13.6 | `archive::tests::the_canonical_l2_recipe_runs_the_fixture_archive_without_rebuilding_it` (7.925 s) | fixed | hard links; Windows 3.206 alone / 6.850 attempt 3 / 6.633 final run; loaded-host clearance |
| R1-F3.13.7 | `archive::tests::produce_accepts_the_planned_head_and_refuses_the_merge_revision` (7.538 s) | clean | no code change; Windows 4.303 alone / 7.511 attempt 3 (loaded) / 7.188 final run; loaded-host clearance |
| R1-F3.13.8 | `archive::tests::failed_and_refused_keys_report_themselves_and_let_an_unrelated_key_finish` (6.959 s) | clean | Windows 3.696 alone / 7.043 attempt 3 / 6.746 final run; loaded-host clearance |
| R1-F3.13.9 | `parity::a_stacked_pull_request_records_its_target_tip_as_the_receipt_base` (5.351 s) | clean | Windows 2.864 alone / 5.443 attempt 3 / under 5 s in the final run; loaded-host clearance |
| R1-F3.13.10 | `parity::an_advanced_non_main_target_publishes_exact_receipts` (5.611 s) | clean | Windows 2.928 alone / 5.391 attempt 3 / under 5 s in the final run; loaded-host clearance |
| R1-F3.13.11 | `parity::an_advanced_non_main_target_reuses_prior_cells_and_publishes_exact_receipts` (5.361 s) | clean | Windows 2.829 alone / 5.898 attempt 3 / under 5 s in the final run; loaded-host clearance |
| R1-F3.13.12 | `parity::seeded_evidence_is_what_a_hook_push_records` (5.440 s) | clean | Windows 3.176 alone / 5.926 attempt 3 / 5.472 final run; loaded-host clearance |
| R1-F3.5 | wrapped fixture loaded-host clearance (control, retain) | clean | Windows 4.957 alone / 6.405 attempt 3 / 6.207 final run; loaded-host clearance retained |
| R1-F3.1–.3a, .6–.12 | previously cleared timing controls (retain) | clean | relocation 1.13–1.31 alone, 2.10–2.38 attempt 3; extraction 1.075 / 1.914; evidence-client crates untouched this cycle; macOS `just _test repo-deps` 945 passed, none ≥ 5 s |
| D2-1 | (discovered) fixture git calls guard background repacks with `gc.auto=0` only; Git 2.54 repacks via `git maintenance run --auto` | fixed | `-c maintenance.auto=false` at all four sites (`fixture_git`, the consumer clone, `_ci_build_archive_fixture`'s `fixture_git`/`deps_git`); the opt-in relocation test no longer fails at its clone |
| D2-2 | (discovered) `copy_repository` walks ignored trees (a 4 GB `.gitnexus/` index) the producer never commits | fixed | copies `git ls-files --cached --others --exclude-standard` minus `UNCOPIED`; the equivalent copy takes about 1 s |
| D2-3 | (discovered) opt-in `slow_real_package_archives_read_their_fixtures_from_the_consumers_checkout` exceeds its 90 s leash on this host | unresolved | after D2-1/D2-2 it times out at 90 s while compiling two real packages from an empty target directory, at load 10–19 on this host from other processes (foreign rustc builds, `syspolicyd` scanning). Not L1: no recipe, hook or CI cell selects it. Next action: measure on a quiet host; if it still exceeds 90 s, reuse a warm target directory rather than widening the leash |
| D2-4 | (discovered) `workspace_dependency_cause_is_the_dependency_not_the_dependent` failed once in a package run | clean | the `kache` rustc wrapper exited 1 during `cargo metadata`'s rustc probe although rustc printed its full output; passed 3/3 alone (0.47–0.50 s) and in the next package run. Load-sensitive host wrapper fault, not a test defect |

### Progress

- starting the work on 'R2-F1 macOS archive verification requires a bundled library at the producer path' at 05:39:40
        - delegated to a foreground rust-developer subagent; orchestrator records its report and inspected the runtime diff
        - defect class: runtime dependency classification uses the producer's path spelling instead of recognizing a library supplied by the archive
        - discovery: a Cargo-built macOS workspace dylib's install name (`LC_ID_DYLIB`) is its absolute producer path, and the shipped copy declares that same name
        - repair (`scripts/ci-build-runtime.rs`): before opening an absolute dependency path, the macOS reader skips a linked name that a shipped payload with the same file name declares as its exact install name. The install name is read in-process with the `object` crate (no tool spawn). A missing library the archive does not ship is still refused, and a file-name match alone does not count. If a payload cannot be parsed (a fat binary, say), the reader falls back to the previous strict path, so no false acceptance is possible
        - producer (`observe`) and consumer (`check_inventory`) both go through `dependencies`, so they now classify the same way. Fresh fixture manifests list only `/usr/lib/libSystem.B.dylib@…` and `macos-build:26B131`
        - an older manifest that still lists the dylib is accepted by the fixed consumer with a `build-runtime-drift` warning (confirmed on the old `run-c87e5b92` fixture pair)
        - tests: the three relocation tests share `relocated_archive_runs_tier_without_a_compiler`. It now admits the archive through the in-process `run_verify` before running it, and asserts the manifest does not list the shipped dylib as external. Mutation check: with the old classification restored, all three failed on the manifest assertion, and with that assertion also disabled the L1 case failed with `build-runtime-incompatible`
        - sibling sweep: Linux `ldd` reader clean (shipped directories are on `LD_LIBRARY_PATH`, and resolved shipped files are skipped by path); Windows reader clean (imports are bare DLL names, compared case-insensitively); no other `scripts/ci-build*.rs` site compares producer paths
        - drift fixed: the `relocated_fixture` doc comment in `scripts/ci-build-archive-tests.rs` and the `_ci_build_archive_fixture` comment in `just/devops.just` both said `verify` needs the producer path; docs: `docs/topics/ci-cd.md`, `.claude/skills/os/macos.md` (new install-name note)
        - noted, not a defect under nextest: the `check_inventory` scratch directory is named from pid and key, which would collide only under threaded `cargo test`; nextest runs each test in its own process
        - verification: reviewer's shipped `ci-build verify` reproduction on the old and fresh fixtures → shared and relocated both exit 0 / accepted; `cargo nextest run --locked -p repo-deps --bin ci-build` focused filter (relocation, external dynamic, verify, runtime, canonical, refused) 39 passed, slowest 3.808 s; relocation tests 1.000–1.184 s on macOS; `just _lint repo-deps` clean
- work completed for 'R2-F1 macOS archive verification requires a bundled library at the producer path' at 05:45:10
- starting the work on 'R1-F3 recorded Windows L1 timing failures remain partially repaired' at 05:45:20
        - delegated to a foreground rust-developer subagent (the only agent running; owns the `build-win` measurements). The orchestrator re-read its Windows logs and load samples
        - defect class: repeated fixture builds, subprocess setup, or resource contention exceed the L1 execution budget for ordinary package tests
        - Windows baseline alone (`--test-threads=1`, `/tmp/r1f3b-win-alone0.log`): R1-F3.4 5.221 s; every R1-F3.13 case ≤ 4.78 s alone, so twelve of the thirteen were contention-slow, not slow by themselves
        - discoveries on `build-win`:
                - every `just <recipe>` invocation costs about 0.25 s, because two load-time backticks are evaluated before the script starts; `_storage_preflight` costs 0.62 s. One archive-mode `just _test` makes about 10 such calls, about 3.5 s. That chain is the boundary the canonical recipe tests exist to check, so it was left in place
                - copying a 19–21 MB `.exe` costs 8–20 ms, but Defender scans a newly copied executable on its first launch
                - `one_owner_tree…` breakdown: 0.45 s git plan, 4.5 s coordinator (`ci-build produce` 1.7 s alpha, 1.3 s beta), 0.25 s per archive run
        - repairs:
                - R1-F3.4: split into two tests, one per independent cargo build. The declared-build comparison never used the as-built build's timings. The original name keeps the declared build; the as-built build and the credited sidecar seconds moved to `a_forwarded_feature_as_built_matches_the_model_and_credits_the_removed_sidecar_compile`. No assertion dropped; both added to the `.config/nextest.toml` feature-attribution filters
                - R1-F3.13.1 and R1-F3.13.3: each looped over three tier recipes in one test. Now one test per recipe through a shared helper, the same shape the canonical recipe tests already use
                - R1-F3.13.4–.6 and relocation tests: `toolchain_free_path` hard-links `cargo-nextest.exe` and `just.exe` instead of copying them, with copy as the fallback, which avoids the Defender first-launch scan
                - R1-F3.13.2: the `_ci_build_archive_fixture` setup script also produces the two measured shared-deps records, in parallel with its existing builds. The test reuses them only if the setup's plan and sidecar table exactly match its own, and otherwise produces them itself, as before (checked with `cargo test`, 3.71 s). Removed from the `repo-deps-fixture-compiles` group, since it no longer compiles under nextest
                - R1-F3.13.7–.12: no code change; cleared under the loaded-host rule (≤ 5 s alone, < 10 s in a loaded package run)
        - native Windows package runs (three-attempt budget, all used):
                - attempt 1 (`/tmp/r1f3b-win-pkg1.log`): 934 passed; `one_owner_tree…` 10.394 s and canonical L1 10.311 s, which led to the shared-deps setup production and the hard links
                - attempt 2 (`pkg2.log`): 934 passed, max 7.956 s, rig 84–100% CPU with a queue up to 37 on 12 cores
                - attempt 3, final tree (`/tmp/r1f3b-win-pkg3.log`, load `/tmp/r1f3b-winload-pkg3.txt`): 934 passed, 1 skipped, 69.512 s; max 7.905 s; rig at 91–100% CPU with a processor queue of 6–30 on 12 cores while the slow cases ran
                - alone after attempt 2 (`/tmp/r1f3b-win-alone2.log`, rig mostly 17–25% CPU): every row ≤ 4.957 s
        - orchestrator check: every attempt-3 test at or above 5 s is ≤ 4.957 s alone and under 10 s in a package run sampled as loaded; none at or above 10 s
        - skills: `.claude/skills/os/windows.md` (hard-link example, `just` recipe cost), `.claude/skills/rust-testing/test-speed.md` (shared-deps and split-test worked examples)
        - macOS (by the subagent): focused run 132/132 passed, max 4.455 s at load 9.6; `just _lint repo-deps` exit 0
- work completed for 'R1-F3 recorded Windows L1 timing failures remain partially repaired' at 06:19:50
- starting the work on 'discovered: slow_real_package_archives_read_their_fixtures_from_the_consumers_checkout fails on macOS' at 06:21:00
        - reported by the R1-F3 subagent as unrelated; the orchestrator took it on rather than leaving it, since the cycle does not allow "out of scope"
        - this `slow_` test is opt-in: `repo-deps` does not set `l1-include-slow`, so no recipe, hook or CI cell selects it. It has a 90 s leash in `.config/nextest.toml`
        - reproduced alone: `fatal: unable to parse commit …`, then on rerun `update_ref failed … nonexistent object` at the consumer `git clone`
        - root cause: on this host's Git 2.54, the fixture's `git commit` of about 25k objects starts a detached `git maintenance run --auto`, observed as `git repack -d -l --cruft … --write-midx`, which `-c gc.auto=0` no longer stops. The repack deletes loose objects while the concurrent clone reads them, the race the `fixture_git` comment already describes
        - defect class: fixture git invocations guard against background repacks with `gc.auto=0` only, not `maintenance.auto=false`
        - sweep: four sites in this spec's archive-fixture code, all fixed with `-c maintenance.auto=false`: `fixture_git` and the consumer clone in `scripts/ci-build-archive-tests.rs`, and the `fixture_git`/`deps_git` helpers in `_ci_build_archive_fixture` (`just/devops.just`). The `worktree` package's `gc.auto` sites are clean: its live-fetch paths already pass `maintenance.auto=false`, and its fixtures disable maintenance in an isolated global config
        - a second cost turned up once the race was fixed: `copy_repository` walked every ignored tree, including a 4 GB local `.gitnexus/` index, though the producer's `git add -A` never commits ignored files. It now copies `git ls-files -z --cached --others --exclude-standard` minus `UNCOPIED` (tracked and non-ignored untracked files, so the uncommitted working tree is still what relocates); doc comment updated. The equivalent copy takes about 1 s
        - still unresolved (D2-3): the test then times out at its 90 s leash while compiling two real packages from an empty target directory, at load 10–19 on this host from other processes. It was measured at 58 s on a quiet 16-core host. The leash was not widened
        - diagnostic edits were temporary and restored from `/tmp/r2-archive-tests.bak` before the fix
- work completed for 'discovered: slow_real_package_archives_read_their_fixtures_from_the_consumers_checkout fails on macOS' at 06:44:00 (D2-1 and D2-2 fixed, D2-3 unresolved)
- orchestrator verification after every change (see Completion Report); one transient `kache` wrapper failure in a package run recorded as D2-4

### Completion Report

- **outcome: complete.** Both review findings are repaired and verified, and every required check passes. One discovered item outside the review (D2-3, an opt-in non-L1 test's compile-time leash on a loaded host) remains open and is listed below
- elapsed: 2026-11-21T05:38:41-08:00 → 2026-11-21T06:48:00-08:00 (about 1 h 10 min)
- parent findings: total 2 = fixed 2 (R2-F1, R1-F3) + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- instance rows:
        - R2-F1: 9 children (7 fixed, 2 clean)
        - R1-F3: 13 required children (R1-F3.4 and R1-F3.13.1–.12) with 6 fixed by code and 7 cleared by the loaded-host rule with no code change (3 of the 6 code fixes also rely on loaded-host clearance), plus 2 retained-control rows (clean)
        - discovered: D2-1 fixed, D2-2 fixed, D2-3 unresolved, D2-4 clean
- verified repairs:
        - R2-F1: macOS runtime inspection recognizes a dependency the archive ships by its declared install name, so producer and consumer no longer treat a bundled workspace dylib as external. A target-hidden archive is accepted by `ci-build verify` and runs, and the three relocation tests now cover the verify-then-run boundary. Genuine external libraries are still refused when missing
        - R1-F3: the forwarded-feature test and the two three-recipe loop tests were split; shared-deps records are produced once by the setup script; Windows tool executables are hard-linked rather than copied (avoids Defender's first-launch scan). Every remaining 5–10 s Windows case measures ≤ 4.957 s alone, with a loaded package run recorded
- open items (no parent finding):
        - D2-3 `archive::tests::slow_real_package_archives_read_their_fixtures_from_the_consumers_checkout`: times out at 90 s on this loaded host, compiling two real packages from scratch. Opt-in only (no recipe, hook or CI cell selects it). Next action: measure on a quiet host; if it still exceeds 90 s, reuse a warm target directory rather than widening the leash
- `os_failing: windows` on the spec was left as set by a previous cycle; the final-tree native Windows run passes with no test at or above 10 s, so the next review can clear it
- no performance measurement was deferred for host load; `deferred_perf_measurement` not set
- changed files this cycle:
        - R2-F1: `scripts/ci-build-runtime.rs`, `scripts/ci-build-archive-tests.rs`, `just/devops.just` (comment), `docs/topics/ci-cd.md`, `.claude/skills/os/macos.md`
        - R1-F3: `scripts/feature-attribution-tests.rs`, `scripts/ci-build-archive-tests.rs`, `just/devops.just`, `.config/nextest.toml`, `.claude/skills/os/windows.md`, `.claude/skills/rust-testing/test-speed.md`
        - D2-1/D2-2: `scripts/ci-build-archive-tests.rs`, `just/devops.just`
- final verification:
        - macOS `just _test repo-deps`: 945 passed, 1 skipped, none ≥ 5 s (`/tmp/r2-impl-repo-deps3.log`). An earlier run had one transient `kache` wrapper failure (D2-4) (R2-F1, R1-F3, D2-1)
        - macOS `just _lint repo-deps`: clean
        - macOS `just _test test-toolkit`: 586 passed, 4 skipped, none ≥ 5 s (it reads the changed `devops.just` and `nextest.toml`)
        - `just check-tier-coverage repo-deps`: no stranded tests; `just slow-tests fresh`: exit 0
        - native Windows `just cross-check repo-deps --os windows`, final tree (`/tmp/r2-impl-win-final.log`): 934 passed, 1 skipped, 66.827 s; 7 tests between 5.47 and 7.51 s, each ≤ 4.957 s alone (`/tmp/r1f3b-win-alone2.log`), none ≥ 10 s (R1-F3). Load evidence for those cases comes from attempt 3 on the same code, which the rig sampled at 91–100% CPU with a queue of 6–30 (`/tmp/r1f3b-winload-pkg3.txt`); the final run itself was not load-sampled
        - reviewer's shipped `ci-build verify` reproduction: shared and relocated both exit 0 / accepted (R2-F1.3)
        - evidence-client crates were not touched this cycle; their last runs stand (macOS 560 passed, Windows 508 + 49, none slow)

## Implementation of Review Findings #3

> **started at:** 2026-11-21T06:53:04-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-13-r2-evidence/review-3.md'
- this is iteration 3 of the review-to-implement cycle
- the review's `implemented` flag was already `false` at start; left `false` until the cycle closes
- one documentation-only finding; handled directly by the orchestrator (no subagent: four prose passages, no code or tests to parallelize)

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R3-F1 | Release documentation still describes superseded workflows | fixed | all four required sites corrected; sibling sweep found no further stale claim; test-toolkit contract tests that read these docs pass |
| R3-F1.1 | Rust DevOps skill release contract, item 1: replace request/reconcile/publish sequence and "nothing opens a release proposal" with `admit` → draft calculation → `propose` → accepted-commit publication; keep bootstrap exception | fixed | `.claude/skills/rust-devops/ci-cd.md` item 1 now names the `draft`, `publish`, `recover` modes selected by `admit`, matching `release-publication.yml:129-246`; bootstrap paragraph untouched |
| R3-F1.2 | CI/CD topic Release Strategy: describe draft approval and four-environment readiness; separate implemented enforcement from pending production activation | fixed | `docs/topics/ci-cd.md` rewritten as propose/publish/recover with a Mermaid flow; "release evidence gate is also planned" replaced by the fact that the job runs only under `r2` authority (`release-publication.yml:101`); notes the draft PR vs draft GitHub Release distinction and the bootstrap exception |
| R3-F1.3 | Release App setup: pull-request permission and "it opens no pull request" | fixed | `docs/releases.md` permission row now says the App opens and maintains the draft Release PR; setup paragraph says it pushes only `release-plz-*` (`release_path.py:2429`) and opens the draft (`release_path.py:776`), needs no `main` bypass, and the Actions PR setting governs only `GITHUB_TOKEN` |
| R3-F1.4 | Integration release workflow summary: App token, tag-commit checkout | fixed | `docs/topics/ci-cd.md` `build-integrations.yml` section now states App-token publication, `integration_release.py select`, checkout of `needs.select.outputs.commit` and its equality assertion (`build-integrations.yml:57-65`) |
| R3-F1.5 | Sibling sweep: other docs/skills claiming direct publication, ordinary version-changing PRs, removed commands (`release-plz-pr`, `release_path.py request`/`release-pr`, `select prepare`), App opening no PR | clean | `grep` over `docs/`, `.claude/skills/`, `evidence-client/docs`, `evidence-client/README.md`, `.github/ci/README.md`, `CLAUDE.md`, caller skills: no hits. Remaining "ordinary pull requests" in `docs/releases.md:160` correctly describes merging code before the draft; `docs/distribution.md:354,498` correctly describe historical proposals and the reviewed release PR |
| R3-F1.6 | Controls named by the review: `docs/releases.md` walkthrough and `evidence-client/docs/release.md` | clean | left unchanged; they already describe the draft/acceptance flow |

- starting the work on 'R3-F1: Release documentation still describes superseded workflows' at 06:53:15
        - defect class: prose describing the release path that still documents the pre-approval direct-publication workflow (or its removed commands and token) after the workflow moved to an author-accepted draft Release PR
        - verified the current behavior against `.github/workflows/release-publication.yml`, `scripts/ci/release_path.py` (`admit`, `draft-calculate`, `propose`, `open_draft`, branch push) and `.github/workflows/build-integrations.yml` before editing
        - decision: no subagent; four prose passages with no code or tests, so delegating would only add handoff cost
        - no behavior, parser, or test change; Input Robustness Matrix not applicable (no reader changed)
- work completed for 'R3-F1: Release documentation still describes superseded workflows' at 06:55:54

### Completion Report

- outcome: **complete**; elapsed about 3 minutes (06:53:04 → 06:56)
- parent findings: total 1 = fixed 1 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- instance rows: 4 fixed (R3-F1.1–.4), 2 clean (R3-F1.5 sweep, R3-F1.6 controls)
- open findings: none
- changed files (all R3-F1):
        - `.claude/skills/rust-devops/ci-cd.md`
        - `docs/topics/ci-cd.md`
        - `docs/releases.md`
- verification:
        - `git diff --check` on the three files: clean
        - `just _test test-toolkit` (its CI-workflow contract tests read `docs/topics/ci-cd.md` and the rust-devops skill): first run 586 passed, 4 skipped, but 3 tests between 5.067 and 5.113 s (`junit_staging_contracts::{first_package_failure_still_runs_and_stages_the_rest, absent_ci_identity_is_empty_not_invented, hyphenated_package_names_round_trip}`) at load 8.4–9.6 on 10 cores (`/tmp/r3-impl-toolkit.log`)
                - measured alone: 2.904, 2.979, 3.088 s; these are untouched tests that compete for CPU when the package runs, not slow on their own; review 3's run had none
                - package rerun: 586 passed, 4 skipped, **none at or above 5 s**, nextest 23.502 s (`/tmp/r3-impl-toolkit-2.log`); `just slow-tests fresh`: exit 0
        - no Rust or Python source changed, so `just lint`, the evidence-client and repo-deps suites, and a cross-OS check do not apply; their review-3 runs stand
