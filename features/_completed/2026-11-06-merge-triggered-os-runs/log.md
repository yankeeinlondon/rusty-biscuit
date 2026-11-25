---
feature: 2026-11-06-merge-triggered-os-runs
implementation_1: '2026-11-22T09:07:42-08:00'
implementation_2: '2026-11-22T12:05:27-08:00'
implementation_3: '2026-11-22T12:50:42-08:00'
implementation_4: '2026-11-22T14:03:25-08:00'
implementation_5: '2026-11-22T21:20:00-08:00'
implementation_6: '2026-11-22T22:36:20-08:00'
implementation_7: '2026-11-22T22:58:56-08:00'
---

## Implementation of Review Findings #1

> **started at:** 2026-11-22T09:07:42-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/review-1.md'
- this is iteration 1 of the review-to-implement cycle
- the review's `implemented` flag was confirmed `false` before repairs began
- the review has no `human_in_the_loop` items and no blocked findings

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R1-F1   | Rerun evidence is rejected when artifact names repeat | fixed | every child below fixed or clean; replay `replay::a_failed_producer_rerun_certifies_the_later_attempts_pass_and_keeps_the_earlier_failure` (failed before the fix with 14 "listed more than once" rejections) now ingests attempt 2 with no rejections and certifies Windows; `evidence-client` `just test` 826 passed, 0 slow |
| R1-F1.1 | Native test observations (`_package-ci.yml` → `observations_of`): select the verified attempt's observation | fixed | `hosted::each_repeated_name_is_read_from_the_upload_of_the_attempt_being_imported` (ubuntu, attempt 1 listed first → attempt 2's observation and report); refusal `hosted::uploads_no_verified_identity_tells_apart_are_refused_never_chosen` |
| R1-F1.2 | WSL2 observations (`_wsl-ci.yml` → `observations_of`): same attempt selection | fixed | same two tests' `wsl2-ubuntu` cases; replay WSL2 group published with no rejection |
| R1-F1.3 | Native/WSL2 JUnit archives → observation report reader: resolve reports from the selected producer attempt | fixed | same tests' `junit-` cases, selected by recorded digest; neither-matches case refused ("differs from the digest the observation recorded"); identical-bytes duplicates accepted as one |
| R1-F1.4 | Native/WSL2 test completions → observation proof reader: resolve the matching completion, keep whole-cell checks | fixed | same tests' `completion-alpha-L1-` cases; neither-matches refused ("completion.json is absent or differs from the proof") |
| R1-F1.5 | Lint/check statuses → `command_of`: select the verified command producer's status | fixed | lint `[failure, success]` case expects `("pass", 2, Some(2))`; two statuses bound to attempt 2 and unbound statuses refused |
| R1-F1.6 | Lint/check completions → `command_of`: select that producer's completion | fixed | `completion-alpha-lint-` case; a failing rerun no longer borrows attempt 1's completion (`("fail", 2, None)`, no rejection); two attempt-2 uploads refused |
| R1-F1.7 | Command attempt-proof archive → `command_of`/`command_proof`: select the verified producer's proof | fixed | `hosted::a_command_proof_is_read_from_the_attempt_it_proves`: attempt-2 proof chosen; only attempt 1's proof → command imported without proof; two attempt-2 proofs refused |
| R1-F1.8 | Protected certification slices/producer/build statuses: preserve existing bindings | clean | producer-job check moved verbatim to `run_records::bound_producer`; lost-runner and partial-rerun replays plus certify/evaluate tests pass in the full suite |
| R1-F1.9 | Resolved plan and admission selection: preserve exact-attempt checks | clean | exact-attempt plan selection unchanged except R1-F1.12's skip of later attempts; `a_foreign_expired_or_newer_than_its_producer_artifact_is_unavailable` still passes |
| R1-F1.10 | Certification and later planning after failed-then-passing rerun: retry evidence available to qualification | fixed | orchestrator decision (see Progress): `HostedRun::reruns` orders same-run hosted attempts by verified attempt; replay asserts Windows `Created` at attempt 2, attempt 1's failure still stored, next plan's Windows cell `Accepted` with no known failure; `qualification::new_a_later_hosted_attempt_of_the_same_run_supersedes_the_earlier_one`, `qualification::new_hosted_attempts_stay_unordered_across_runs_equal_attempts_and_other_producers`, `qualification::new_a_later_attempt_of_the_same_hosted_run_supersedes_a_command_failure`, `retention::a_sweep_releases_an_earlier_hosted_attempt_only_within_its_own_run`; parity `verify_cells_replay_08` preserved |
| R1-F1.11 | (new) migration import (`migration/originals.rs` `HostedArtifacts`) read JUnit/completion by first matching name | fixed | member lookup takes the recorded SHA-256 and prefers the matching copy; `migration::a_hosted_member_is_read_from_the_upload_holding_the_recorded_bytes` |
| R1-F1.12 | (new) importing an earlier attempt late, after a later attempt uploaded `ci-resolved-plan-{N}` | fixed | `run_records::select_artifact` skips later-attempt uploads; `run_records::an_earlier_attempt_read_late_ignores_a_later_attempts_upload` (also: a later upload never stands in for a missing earlier one); replay re-imports attempt 1 after attempt 2 |
| R1-F1.13 | (new) pull-request reruns: unbound statuses and a repeated unsuffixed `ci-resolved-plan` | fixed | status bindings written on every event (`every_producer_status_is_bound_on_every_event`; unused `attempt-bound` input removed); repeated PR plan chosen by the attempt's verified envelope/binding claims: `hosted::a_repeated_unsuffixed_plan_is_read_from_the_upload_the_imported_attempt_is_bound_to`, `hosted::a_repeated_unsuffixed_plan_no_binding_of_the_attempt_tells_apart_is_refused` (both failed before) |
| R1-F1.14 | (new) inbox accepted a public test observation claiming producer kind `hosted`, which could forge the run/attempt identity R1-F1.10 orders by | fixed | `inbox/payload.rs` `safe_metadata` refuses it; `inbox::inbox_refuses_a_test_observation_claiming_a_hosted_producer` |
| R1-F2   | Single-artifact downloads disappear from run reports | fixed | every child fixed or clean; shared `.github/actions/download-artifacts` + `scripts/ci/artifact_dirs.py`; `test_artifact_dirs.py` 24 passed; `ci_workflow_contracts` 288 passed |
| R1-F2.1 | Run summary's area-slice download + `find`: include the one area's results | fixed | `ci.yml` `ci-reporting` uses the shared action (`key: report`); contract `every_pattern_download_places_each_artifact_in_its_own_directory` (red when the step was temporarily reverted) |
| R1-F2.2 | Record's current-attempt pattern download → `read_area_slice`: read the single published slice | fixed | `test_a_lone_slice_in_the_actions_layout_reads_as_unpublished_and_normalized_reads_its_cells` (raw layout reproduces the defect; normalized equals the named-directory control); `test_the_whole_record_of_a_one_slice_download_keeps_that_areas_cells` |
| R1-F2.3 | Same download → `build_rows`: keep the single build's stage/result | fixed | `test_a_lone_build_status_…`: raw → `None`; normalized → `success`/`publish` |
| R1-F2.4 | Record's retained run-wide pattern download: keep directory identity before attempt checks | fixed | shared action `run-wide: "true"`; `FetchTests` (one, zero, many, newest-ID-wins, paging, digest mismatch, escaping member, expired, malformed listing) |
| R1-F2.5 | Area audit pattern downloads + status verification/rollup: attribute a single status | fixed | both `_area-ci.yml` downloads use the shared action; `AuditBoundaryTests`: lone status invisible to `verify_directories` raw, accepted normalized; `<name>/` is the layout `ci-rollup` `list_artifact_dirs`/`runner_loss` read |
| R1-F2.6 | Admission, plan, and explicit per-cell build-status named downloads: fixed-destination behavior preserved | clean | `name:` downloads always extract into `path`; unchanged in `ci.yml`, `_area-ci.yml`, `_package-ci.yml`, `_wsl-ci.yml` |
| R1-F2.7 | Rust protected ingestion/certification: no dependency on download-action layout | clean | reads ZIP members by artifact ID and filters names by prefix (`hosted.rs`), so anchor artifacts are ignored |
| R1-F2.8 | (new) `distribute-binaries.yml` `distribution-target-*` pattern download | clean | `Selection.from_json` requires the package's whole target list (≥4 matches) and each upload uses `if-no-files-found: error`; asserted by the contract test as the one allowed direct pattern download |
| R1-F2.9 | (new) `just ci-diff` (`just/devops.just`) `gh run download -p` | clean | `gh` isolates each artifact in its own directory whenever a pattern is given |

### Progress

- starting the work on 'R1-F1: Rerun evidence is rejected when artifact names repeat' at 09:08:13
        - defect class: an artifact's identity is taken from a logical name that every attempt of a run reuses, so a rerun's evidence collides with the earlier attempt's instead of being selected by its verified producer attempt
        - delegated to one foreground rust-developer subagent; its log items are recorded below when it returns
        - subagent 1 (rust-developer) report:
                - `Archives` now caches unpacked archives by artifact ID; each reader selects the upload verifiably bound to the attempt being imported: observations by the envelope's producer attempt, reports/completions/cited files by recorded digest, statuses by `bound_members` + `bound_producer` against the attempt's job listing (fetched only when a name repeats), command completions and proofs by the attempt they name
                - two uploads claiming the same attempt, or an unreadable attempt, are still refused, never chosen between; a name listed once keeps its old checks
                - the producer-job check moved unchanged from `anchors/evaluate.rs` to `run_records::bound_producer` so ingestion reuses certification's check
                - new sibling found: `migration/originals.rs` `HostedArtifacts` took the first upload by name; it now prefers the copy whose digest matches the record (R1-F1.11)
                - new replay `replay::a_failed_producer_rerun_ingests_each_attempts_own_evidence_and_qualification_weighs_both` failed before the fix with 14 "the run lists it more than once" rejections; it passes after
                - the existing lost-runner replay had been hiding 14 rejections; it now asserts `rejected == []` and published counts
                - mutation check: reverting observation/status readers to "first upload" fails the new tests
                - remaining gap: Windows ends `conflicting-evidence` rather than advancing, because the R2 qualification rules order same-commit evidence only through an in-collection `retry_of` link, and a hosted rerun attempt has none (R1-F1.10)
                - also reported: re-importing attempt 1 after attempt 2 uploaded `ci-resolved-plan-2` fails plan selection (R1-F1.12); pull-request reruns' unbound statuses/unsuffixed plan still refused (R1-F1.13)
        - orchestrator decision for R1-F1.10: the note-era merge (`scripts/ci/observation_notes.py` `_hosted_predecessor`) linked a hosted rerun attempt to the earlier attempt of the same run and cell as execution identity; the R2 rules lost that ordering, so a deliberate infra/test rerun leaves a permanent conflict. Repair: qualification orders two hosted observations of the same cell, commit, workflow run and environment by their verified attempt number (later attempt supersedes), with no timestamp or lookup-order input
                - alternatives rejected: rewriting attempt N's collection at ingestion to carry the predecessor and a `retry_of` (changes observation IDs and breaks attempt proofs bound to the original collection); leaving the conflict (a rerun could never clear a same-run failure, contradicting "completed cell proof from a partly failing run remains eligible for reuse" and the rerun acceptance case)
                - delegated to subagent 2 (rust-developer), foreground
        - subagent 2 (rust-developer) report:
                - R1-F1.10: one supersession rule, `HostedRun::reruns` (`evidence-client/lib/src/qualification/lineage.rs`), orders two stored hosted observations of the same cell, commit and workflow run by verified attempt (higher wins, pass or fail); used by the test resolver (planning, certification, release), lint/check command resolution, and retention; different runs, equal attempts, non-hosted producers and Git-note candidates stay unordered (notes keep the order the old merge wrote; parity case `verify_cells_replay_08` preserved)
                - sibling trust gap found and fixed: the inbox's `safe_metadata` did not refuse a public submission whose test observation claimed producer kind `hosted`, contrary to `recording.md`/`inbox.md`; a submission could have forged run/attempt identity and therefore the new ordering; it is now refused (R1-F1.14)
                - R1-F1.12: `run_records::select_artifact` skips uploads from attempts later than the one being imported; the "newer than its producer" refusal still covers uploads between the producer job's attempt and the imported attempt
                - R1-F1.13: on pull requests status bindings were written only when `attempt-bound` was set, so a PR rerun of a failed lint/check job lost that cell's evidence; bindings are now written on every event and the unused `attempt-bound` input was removed from `_package-ci.yml`/`_wsl-ci.yml`
                - R1-F1.13 residual: a PR "re-run all jobs" uploads the unsuffixed `ci-resolved-plan` again and that run's imports are refused (fails closed)
                - mutation checks: each rule disabled temporarily fails its tests
        - subagent 3 (rust-developer) report (R1-F1.13 residual):
                - a repeated unsuffixed `ci-resolved-plan` is now read from the upload the imported attempt's own verified claims accept: identical bytes count as one plan; otherwise the attempt's envelopes (`scope_identity`) and attempt-bound status bindings (`plan_sha256`, verified producer job) must single out one upload's bytes, else a visible refusal ("no verified binding of attempt N names …" / "cannot be told apart")
                - `Archives::members` (the name-keyed reader) had no remaining caller and was removed, so no by-name reader into a repeating listing remains
                - tests `hosted::a_repeated_unsuffixed_plan_is_read_from_the_upload_the_imported_attempt_is_bound_to` and `hosted::a_repeated_unsuffixed_plan_no_binding_of_the_attempt_tells_apart_is_refused` failed before the fix and pass after
                - trade-off accepted: only in the repeated-plan case, the import downloads the attempt's observation/status archives while choosing the plan (cached by artifact ID, same size limit)
- work completed for 'R1-F1: Rerun evidence is rejected when artifact names repeat' at 10:30:43
- starting the work on 'R1-F2: Single-artifact downloads disappear from run reports' at 10:30:43
        - defect class: a consumer of a pattern-matched artifact download assumes each match is extracted into its own named directory, but the download action extracts a lone match directly into the destination
        - delegated to one foreground subagent
        - subagent 4 (general-purpose) report:
                - one shared composite action, `.github/actions/download-artifacts`, backed by stdlib-only `scripts/ci/artifact_dirs.py`, now serves every CI pattern download; zero, one, or many matches all land as `<path>/<artifact-name>/`
                - current-attempt form (`key:`): the job uploads a one-day anchor artifact `ci-download-anchor-<key>-<attempt>` and adds its exact name to the pattern, so a real artifact is never the lone match; a lone anchor at the root means zero matches; any other layout fails the step rather than guessing a name; the anchor is removed before readers run
                - run-wide form (`run-wide: "true"`): lists the run's artifacts through the REST API (newest per name, as the action's `run-id` mode), checks each archive's SHA-256, refuses escaping members, and extracts into `<dest>/<name>/`
                - alternatives rejected: a root-level fallback in each reader (the review ruled it out, and a flattened artifact's name cannot be recovered from its files); REST listing for current-attempt downloads (cannot separate attempts, lags uploads, and the report job has no `actions: read`); `gh run download -p` (first listed artifact of a repeated name, no digest check)
                - reproduction confirmed before the fix: raw single-match layout gives slice proof `None` ("published no ci-results-alpha-1") and build result/stage `None`
                - assumption to confirm on the first real run: a job's own anchor is visible to the in-run listing immediately after its upload; if not, the step fails loudly rather than misreading
                - `distribute-binaries.yml`'s `distribution-target-*` download is clean by invariant (always ≥4 matches) and is the one allowed direct pattern download, asserted by contract
        - orchestrator reconciliation: subagent 4 reported `every_producer_job_emits_an_explicit_status_artifact` failing and attributed it to unrelated edits; it was caused by subagent 2's R1-F1.13 change (the binding step now carries the same `always() && status_artifact != ''` guard as the upload step, so the tail count became 2); the test now checks the upload step's own guard; `ci_workflow_contracts`: 288 passed
- work completed for 'R1-F2: Single-artifact downloads disappear from run reports' at 10:47:43
- starting phase verification (full area suites) at 10:47:43
        - full `test_affected_scope.py` run: 565 tests, 1 error in `WorkflowContractTests.test_area_rollup_download_unions_current_and_run_wide_artifacts`, which still expected the audit's two pattern downloads as raw `actions/download-artifact@v7` steps; updated to assert the shared action (`key: audit-…` for the current attempt, `run-wide: "true"` for the overlay); passes
        - `test_resolved_plan.py`: 1 failure in `SuiteOwnershipCorpusTests.test_each_tooling_trigger_selects_exactly_its_owner`: three new evidence-client fixtures (`inbox.rs`, `retention.rs`, `qualification.rs`) spelled `".github/workflows/ci.yml"` as a producer-identity literal, which the test-input index counts as a read, so a `ci.yml` edit would have scheduled a narrowed evidence-client cell; they now use `evidence_client::hosted::WORKFLOW_PATH`; 130 passed
        - cross-OS check skipped: the repairs change artifact selection, qualification ordering, workflow YAML and a stdlib Python script, with no path, process, or `#[cfg]` code; CI covers the workflow paths
- phase verification completed at 11:55:42

### Completion Report

- **outcome:** complete; elapsed about 2 h 47 min (09:07:42 → 11:55)
- **parent findings:** total 2 = fixed 2 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- **instance rows:** 23 (R1-F1.1–R1-F1.14, R1-F2.1–R1-F2.9): 17 fixed, 6 clean (R1-F1.8, R1-F1.9, R1-F2.6, R1-F2.7, R1-F2.8, R1-F2.9); none open

  **Correction 2026-11-22 during review 2:** The original summary counted
  24 instances and 18 fixes. Counting the Finding Ledger's child rows gives
  14 + 9 = 23 instances; excluding the six clean controls leaves 17 fixes.
- **verified repairs**
        - R1-F1: hosted ingestion selects each repeated artifact by its verified producer attempt (envelope attempt, recorded digests, attempt-bound status bindings, attempt-named command proofs and completions); a same-attempt tie is still refused; a late import of an earlier attempt ignores later attempts' plans; a repeated pull-request plan is chosen by the attempt's own verified claims; status bindings are written on every event; qualification orders same-run hosted attempts by verified attempt (`HostedRun::reruns`), so a failed-then-passing rerun certifies while keeping the earlier failure stored; the inbox now refuses public submissions that claim a hosted producer
        - R1-F2: every CI pattern download goes through `.github/actions/download-artifacts` (`scripts/ci/artifact_dirs.py`), which yields `<path>/<name>/` for zero, one, or many matches; a contract forbids raw pattern downloads except the invariant-guarded distribution one
- **decisions recorded for the author** (also in the review's `human_review_items`)
        - same-run hosted attempts are ordered by verified attempt number (restores the note-era execution-identity link)
        - current-attempt downloads rely on a per-job anchor artifact being visible to the in-run listing immediately after upload; a violation fails the step loudly
- **changed files (this cycle)**
        - evidence-client code: `lib/src/hosted.rs`, `lib/src/run_records.rs`, `lib/src/anchors/evaluate.rs`, `lib/src/migration/originals.rs`, `lib/src/qualification/{lineage,resolve,commands,mod}.rs`, `lib/src/retention/classify.rs`, `lib/src/inbox/payload.rs`
        - evidence-client tests: `lib/tests/l1/{replay,hosted,migration,qualification,inbox,retention,run_records}.rs`
        - evidence-client docs: `docs/{hosted,input-validation,qualification,inbox}.md`
        - workflows/actions: `.github/workflows/{ci,_area-ci,_package-ci,_wsl-ci}.yml`, new `.github/actions/download-artifacts/action.yml`
        - scripts: new `scripts/ci/artifact_dirs.py`, `scripts/ci/test_artifact_dirs.py`; `scripts/ci/test_post_merge_report.py`, `scripts/ci/test_affected_scope.py`, `scripts/ci/affected_scope.py` (suite registry), `scripts/Cargo.toml`
        - contracts: `tools/test-toolkit/tests/ci_workflow_contracts.rs`
        - docs/skills: `docs/cicd/evidence-ingestion.md`, `docs/topics/ci-cd.md`, `.github/ci/schemas/README.md`, `.claude/skills/os/ci-evidence.md`, `.claude/skills/rust-devops/ci-cd.md`
- **final verification**
        - `cd evidence-client && just test`: 826 passed, 1 skipped, none ≥ 5 s (R1-F1); after the fixture-literal fix, `cargo nextest run -p evidence-client -p evidence-client-cli`: 827 passed
        - `cd evidence-client && just lint`: clean
        - `just test repo-deps test-toolkit`: 1,737 passed, 5 skipped, none ≥ 5 s (R1-F1.13, R1-F2 contracts); `cargo clippy -p repo-deps -p test-toolkit --all-targets -- -D warnings`: clean
        - `ci_workflow_contracts`: 288 passed
        - Python (`scripts/ci/suite_runner.py`): `test_artifact_dirs` 24 OK, `test_post_merge_report` 70 OK, `test_artifact_binding` 18 OK, `test_resolved_plan` 130 OK, `test_ci_local` 131 OK, `test_runner_loss` 94 OK, `test_local_evidence` 37 OK, `test_evidence_reuse` 180 OK, `test_setup_evidence_client` 35 OK, `test_permission_scope` 21 OK; `test_affected_scope` 565 with 1 error, fixed and rerun alone OK (R1-F2)
        - `actionlint` on the six reviewed workflows: only the two pre-existing `SC2153` notes in `_package-ci.yml`; whole-directory findings in `distribute-binaries.yml` (`macos-15` label) and `fuzz-nightly.yml` (`SC2043`) are in untouched files

## Implementation of Review Findings #2

> **started at:** 2026-11-22T12:05:27-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/review-2.md'
- this is iteration 2 of the review-to-implement cycle 
- the review's `implemented` flag was confirmed `false` before repairs began
- the review has no `human_in_the_loop` items and no blocked findings; one finding (R2-F1) with 13 child rows

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R2-F1   | Cache setup contract exceeds the loaded-host L1 time limit | fixed | all 13 children fixed; shared fixture `tests/common/kache.rs` repaired once for the class; `just test test-toolkit` 586 passed, 4 skipped, none ≥ 5 s (slowest test in the package 3.367 s); Linux cross-check 585 passed, none ≥ 5 s |
| R2-F1.1 | `kache_init_contracts::ensure_sets_up_a_fresh_qualifying_host_in_spec_order` (11.0 s package / 2.4 s alone): under 5 s normally, under 10 s loaded | fixed | `just test test-toolkit` (load 5.3→11.7 on 10 cores): package 2.733 s (was 11.027), alone 1.809 s (was 2.426); every setup-order, config, activation and final `kache-status` health assertion kept |
| R2-F1.2 | `kache_status_contracts::status_fails_when_the_kache_wrapper_is_another_executable`: clean under loaded allowance | fixed | `just test test-toolkit` (load 5.3→11.7 on 10 cores): package 0.773 s (was 5.181) |
| R2-F1.3 | `kache_status_contracts::status_fails_when_the_pin_names_another_store_than_kache_resolves` | fixed | `just test test-toolkit` (load 5.3→11.7 on 10 cores): package 0.674 s (was 5.170) |
| R2-F1.4 | `kache_status_contracts::status_fails_when_the_kache_wrapper_path_does_not_exist` | fixed | `just test test-toolkit` (load 5.3→11.7 on 10 cores): package 0.693 s (was 5.347) |
| R2-F1.5 | `kache_status_contracts::status_fails_when_the_store_cannot_clone_into_the_checkout` | fixed | `just test test-toolkit` (load 5.3→11.7 on 10 cores): package 0.651 s (was 5.320) |
| R2-F1.6 | `kache_status_contracts::status_fails_when_the_store_is_not_pinned` | fixed | `just test test-toolkit` (load 5.3→11.7 on 10 cores): package 0.650 s (was 5.272) |
| R2-F1.7 | `kache_status_contracts::status_fails_when_the_store_cannot_clone_into_the_worktree_base` | fixed | `just test test-toolkit` (load 5.3→11.7 on 10 cores): package 0.744 s (was 5.616) |
| R2-F1.8 | `kache_status_contracts::status_honors_an_empty_rustc_wrapper_env_over_a_kache_config` | fixed | `just test test-toolkit` (load 5.3→11.7 on 10 cores): package 0.729 s (was 5.255) |
| R2-F1.9 | `kache_status_contracts::status_reports_a_kache_rustc_wrapper_env_without_config_as_active` | fixed | `just test test-toolkit` (load 5.3→11.7 on 10 cores): package 0.692 s (was 5.351) |
| R2-F1.10 | `kache_status_contracts::status_reports_a_kache_wrapper_in_a_parent_directory_config_as_active` | fixed | `just test test-toolkit` (load 5.3→11.7 on 10 cores): package 0.667 s (was 5.263) |
| R2-F1.11 | `kache_status_contracts::status_reports_a_kache_wrapper_hidden_by_a_legacy_config_as_inactive` | fixed | `just test test-toolkit` (load 5.3→11.7 on 10 cores): package 0.865 s (was 6.653) |
| R2-F1.12 | `kache_status_contracts::status_reports_a_kache_wrapper_in_a_legacy_config_as_active` | fixed | `just test test-toolkit` (load 5.3→11.7 on 10 cores): package 1.042 s (was 6.776) |
| R2-F1.13 | `kache_status_contracts::status_reports_a_kache_config_wrapper_as_active_by_name_or_path` (9.6 s package) | fixed | `just test test-toolkit` (load 5.3→11.7 on 10 cores): package 1.820 s (was 9.614), alone 1.195 s (was 2.452); all three spellings still run |
| R2-F1.14 | Sibling sweep: other binaries sharing `common/kache.rs` (`kache_ensure_contracts`, `kache_host_contracts`) and the remaining `kache_init`/`kache_status` tests | clean | same fixture repair applies; in the package run every one is ≤ 3.367 s (`ensure_is_idempotent_on_a_second_run`), all 99 tests in the four binaries pass |

### Progress

- starting the work on 'R2-F1 — Cache setup contract exceeds the loaded-host L1 time limit' at 12:05:55
        - defect class: subprocess-heavy contract tests whose fixtures spawn more child processes (just, shell fakes, Python helpers) than the behavior under test requires, so they compete for CPU in a package run and exceed the L1 duration budget
        - delegated profiling and repair to one foreground rust-developer subagent; findings reported back below
        - subagent profiling (per run of the init test, before → after): programs started from `/usr/bin`/`/bin` 277 → 244, `bash` launches 104 → 71, bash `python3` shims 33 → 0, real `codesign` calls 4 → 0, first runs of newly written executables about 10 → 0; status test: 83 → 77 programs, 6 → 0 shims, 5 → 0 first-run executables
        - cost drivers found
                - macOS checks each newly written executable on its first run (about 30–60 ms each vs about 4 ms afterward); every fixture wrote its fakes afresh
                - on macOS the production passthrough probe copies `printenv`, ad hoc signs it with the real `codesign`, and runs the new binary — 4 times per init test
                - a bash shim in front of every `python3` call, and a Python fake daemon
        - repairs, all in `tools/test-toolkit/tests/common/kache.rs` (class fix: every test using the fixture benefits)
                - fakes are written once per test binary under `target/debug/deps/kache-fixture-tools/<binary>/<key>/`, staged and renamed into place, and symlinked into each fixture; the fakes derive their fixture root from `$0` so they carry no fixture path
                - fake daemon `install`/`start`/`restart` rewrite `daemon.json` in shell (same state changes; start/restart still exits 1 with no installed service)
                - `bin/python3` links the host Python; the checkout's `scripts/kache-config-merge.py` is a small Python wrapper that logs `config-merge <args>` then runs the real script with unchanged arguments, so the step order is logged exactly as before
                - the fake `codesign` links a byte-identical `printenv` copy to one copy signed once per binary; any other file still goes to the real `codesign`; the real signing path stays covered by `kache_host_contracts`
                - fake `cargo binstall` links `bin/kache` rather than copying it; `fail_clones_into` reads exact directory names from a file
        - orchestrator follow-up: replaced the subagent's two `DefaultHasher` keys with `biscuit_hash::xx_hash` (repository hashing rule), added `biscuit-hash` as a unix-only dev-dependency of `test-toolkit`, and recorded it in `docs/dependencies.md`
        - not changed (production behavior, outside this finding's execution-cost class in the fixture): `_ensure-kache`'s daemon wait polls the state 11 times on a host whose `kache daemon install` does not start the daemon; whether real kache's install starts it is still unknown, so the wait stays as it is. Timings stay well under budget without changing it
        - no assertion, case, tier, timeout, or nextest override changed; `common::kache` and its four binaries are `#[cfg(unix)]`, so native Windows does not compile them; Linux (`/bin/ln`, `/usr/bin/cmp`, `$0` path derivation) was verified on the Linux rig
- work completed for 'R2-F1 — Cache setup contract exceeds the loaded-host L1 time limit' at 12:43:47

### Completion Report

- **outcome: complete** — elapsed about 38 minutes (12:05:27 → 12:43:47)
- **parent findings:** total 1 = fixed 1 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- **instance rows:** 14 (13 review children fixed; 1 added sibling sweep row clean)
- **verified repair:** R2-F1 — the shared kache fixture no longer pays for first-run checks of new executables, a repeated `codesign`/`printenv` probe stub, or the bash `python3` shims; the failing test takes 2.733 s in the package run (was 11.027) and 1.809 s alone (was 2.426)
- **open findings:** none
- **changed files (this cycle)**
        - `tools/test-toolkit/tests/common/kache.rs` (R2-F1)
        - `tools/test-toolkit/Cargo.toml` (`biscuit-hash` unix dev-dependency, R2-F1)
        - `docs/dependencies.md` (records that dependency)
        - `features/2026-11-06-merge-triggered-os-runs/log.md`, `review-2.md` (records)
- **final verification**
        - `just test test-toolkit`: 586 passed, 4 skipped, **none at or above 5.0 s**; load averages 5.26 before and 11.70 after, on 10 cores; slowest test 3.367 s (R2-F1, R2-F1.1–F1.14)
        - alone: `cargo nextest run -p test-toolkit --test kache_init_contracts -E 'test(=ensure_sets_up_a_fresh_qualifying_host_in_spec_order)'` 1.809 s; `... --test kache_status_contracts -E 'test(=status_reports_a_kache_config_wrapper_as_active_by_name_or_path)'` 1.195 s (load 10.0)
        - `cargo clippy -p test-toolkit --all-targets -- -D warnings`: clean (the area has no `lint` recipe, and the root `lint` lints every area)
        - `just test repo-deps`: 1,151 passed, 1 skipped, none at or above 5.0 s (dependency documentation gates)
        - `just cross-check test-toolkit --os linux`: 585 passed, 4 skipped, none at or above 5.0 s
        - Windows cross-check not needed: the changed fixture and its tests are `#[cfg(unix)]`
        - evidence-client and the Python suites were not rerun during this repair. The changed test-toolkit dependency manifest is an input to the real-workspace Python planner suites through Cargo metadata.

**Correction 2026-11-22 during review 3:** The original final-verification
entry said this cycle changed no code the Python suites build or read. That
was incorrect: adding the `biscuit-hash` dev-dependency changes the workspace
graph those suites plan. Review 3 ran the canonical `test_resolved_plan.py`
suite: 127 passed and three errored because a hash source change selects
`test-toolkit` both as an unchanged dependent and as the archive-guard owner.
The shipped command `python3 scripts/ci/affected_scope.py --resolved-plan
--event pull_request biscuit-hash/lib/src/lib.rs` independently exits 1
with that same conflicting-package diagnostic. The timing repair remains
verified; the selection regression is recorded as R3-F1 in review 3.

## Implementation of Review Findings #3

> **started at:** 2026-11-22T12:50:42-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/review-3.md'
- this is iteration 3 of the review-to-implement cycle 
- the review's `implemented` flag was confirmed `false` before repairs began
- the review has no `human_in_the_loop` items, no blocked findings, and no recurrence

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R3-F1   | New fixture dependency breaks scoped plans for biscuit-hash source changes | fixed | every child row below fixed or clean; shipped `affected_scope.py --resolved-plan` exits 0 for `biscuit-hash/lib/src/lib.rs` and `sniff/lib/src/lib.rs` on `pull_request` and `push`; `test_resolved_plan.py` 130/130 (review saw 3 errors) |
| R3-F1.1 | Late archive-guard owner selection → existing dependent list: consistent owner/dependent accounting preserving required coverage | fixed | guard decided before attribution, owner excluded from seams; its lint cell runs Clippy over its targets when it was a seam dependent; `ArchiveGuardOnlyCellTests.test_a_guard_owner_that_depends_on_the_change_is_compiled_by_its_guard_cell` |
| R3-F1.2 | Ordinary PR and push dispatch selection (generation 10): valid scoped plan and dispatch rows | fixed | `test_the_seam_owner_shape_holds_for_both_events_and_generations` (gen 10 subtests); shipped command exit 0 both events |
| R3-F1.3 | Reporting requirements and dispatch selection (generation 11), PR and push: valid plan | fixed | same test, gen 11 subtests; `ReportingGenerationTests` pass in `test_resolved_plan.py` |
| R3-F1.4 | Incremental anchor selection and inherited-coverage projection (generations 10, 11): valid carry-forward plan | fixed | `test_the_seam_owner_shape_holds_from_a_fully_covered_anchor` (gens 10 and 11) |
| R3-F1.5 | Early source-owner selection (hash change + `tools/test-toolkit/tests/common/kache.rs`): stays clean | clean | `test_an_owner_selected_by_its_own_source_keeps_its_own_shape` |
| R3-F1.6 | Early registered-suite-owner selection (hash change + `tools/test-audit/package.json`): stays clean | clean | `test_an_owner_selected_by_a_suite_input_keeps_its_own_shape` |
| R3-F1.7 | Narrowed test-input owner selection (hash change + `scripts/kache-host.sh`): stays clean | clean | `test_an_owner_selected_by_a_test_input_keeps_the_guard_only_shape` (keeps `companions_only`, narrowed L1 present) |
| R3-F1.8 | Full dispatch and full recovery: stay valid | clean | `test_a_full_scope_request_keeps_the_ordinary_owner_lint`, `FullRecoveryAnchorTests`; guard-only shape for `claudine/lib/src/lib.rs` unchanged (18/18 in the class) |
| R3-F1.9 | Final schema validation → CLI publication / row consumers: validation kept, ordinary input reaches it consistent | clean | `schema.py` unchanged; `test_schema.ResolvedPlanValidationTests.test_a_seam_dependent_that_also_holds_a_package_record_is_refused` passes; `test_schema.py` 224 OK |
| R3-F1.10 | (sweep) `merge_selections`: seam from an anchor group that schedules no Linux check host names a package another group holds | fixed | `SelectedDependentReconciliationTests.test_f1_10_a_seam_from_a_group_without_the_check_host_adds_nothing`; probe `ubuntu-newer-claudine` 1 problem → valid |
| R3-F1.11 | (sweep, predates this cycle) `merge_selections`: full-scope group beside incremental groups; dependents reported and compiled while held | fixed | `test_f1_11_wsl2_full_beside_incremental_sniff_generation_10`/`_11`; probe `wsl-full sniff` 26+26 and `wsl-full hash` 22+21 problems → valid |
| R3-F1.12 | (orchestrator sweep) `apply_policy_delta`: reopened or policy-delta record for an unchanged seam dependent | fixed | reproduced with the pass bypassed; `ReopenedDependentReconciliationTests` (reopen gens 10/11, reopened lint is the compile, policy delta) |
| R3-F1.13 | (sweep) merged record seam differs from another group's Linux check-cell `dependents` | fixed | `test_f1_13_a_check_cell_never_compiles_a_package_another_group_selected` |
| R3-F1.14 | Consumer: dispatch `rows` / `builds` / `cell_contract` | clean | derived from final cells after reconciliation; `cell_contract` reads the rebuilt seam; F1.11 tests resolve real rows through `producer_contracts` |
| R3-F1.15 | (sweep) consumer: anchor `inherited_cells` / `inherited_probe` after an added lint cell | fixed | added cells removed from `inherited_cells` and the probe re-narrowed; `seam_conflicts` asserts no selected/inherited overlap in every anchored test |
| R3-F1.16 | Consumer: anchor `required_cells` | clean | computed before reconciliation from unmerged selections and never changed by it; added lint cells are in Linux's full-scope requirement |
| R3-F1.17 | Consumer: `reverse_dependencies` readers (`legacy_scope_document`, `local_evidence.py`) | clean | built from reconciled `reverse_ids`; tests assert no held name appears |
| R3-F1.18 | (orchestrator verification) Phase 1 corpus oracle identified the guard cell by `companions_only` | fixed | `DirectExecutionOracleTests.test_the_real_pr_shape_selects_what_the_phase_1_corpus_recorded` failed in the full suite run (it errored before this cycle); now finds the guard cell by its companion, pins the compiling reason, and asserts the owner holds that one cell only; class 5/5 OK |
| Control | Single-group plans unchanged by reconciliation | clean | `test_a_single_group_plan_is_unchanged_by_reconciliation` (canonical output identical, PR/push, gens 10/11) |

### Progress

- starting the work on 'R3-F1 — New fixture dependency breaks scoped plans for biscuit-hash source changes' at 12:52:10
        - defect class: a package selected after dependent attribution leaves the earlier seam/report naming it, so one package carries two conflicting identities in the canonical plan
        - reproduced: the shipped command exits 1 with the quoted `unknown-package` diagnostic; the existing direct-dependency control (`biscuit-test-harness/src/lib.rs`) only passes because that package is `gates = false` and has no seam
        - orchestrator design decision: decide the archive-path guard before dependent attribution and exclude its owner from every seam (the pattern `input_reader_ids` already uses for test-input selection); when the owner would have been a seam dependent, its single guard lint cell runs ordinary Clippy over the owner's declared targets (no `companions_only`), so the consumer compilation is preserved and always executes (guard cells are `never_reusable`)
                - alternatives rejected: dropping the owner from the seam only (loses compile coverage, which the review forbids); keeping it in the seam with a validator exception (weakens the "compiled in the seam because not selected" invariant every consumer relies on)
        - subagent (rust-developer) report:
                - `scripts/ci/affected_scope.py`: `guard_owner_id` is decided before the record loop and excluded by `attributed_dependents`; the guard block computes `compiled_against` (every gating package outside `suite_ids` whose reverse map holds the owner; empty when the owner is an input reader); `archive_guard_only_selection` gains keyword-only `target_kinds` and keeps only lint cells; docstrings and comments updated
                - `.claude/skills/rust-devops/ci-cd.md` describes the seam-owner variant; no `docs/cicd` page describes guard-only selection
                - six new tests in `ArchiveGuardOnlyCellTests` (regression, events × generations, shared-anchor carry-forward, three selected-before-attribution controls); slowest 2.55 s
                - shipped command exits 0 for `pull_request` and `push`; `test_resolved_plan` 130/130 (was 3 errors); 13 planner classes 94 OK
                - sweep: `select_test_inputs` is clean through its `input_reader_ids` prediction; every mode uses the same per-group selection function; **`merge_selections` does not reconcile identities across anchor groups**, so two more members of the class surfaced (added as R3-F1.10 and R3-F1.11)
        - orchestrator sweep (after subagent 1): `apply_policy_delta` also appends full-scope records after attribution (reopened and policy-delta cells), the same class; added as R3-F1.12
        - orchestrator design decision for the cross-group and late-addition sites: one reconciliation pass on the final selection (after `merge_selections` and every `apply_policy_delta`, before generation-11 projection) removes every record-holding package from `reverse_ids`, seams and check-cell `dependents`, and moves a real consumer compile to the dependent's own Linux lint cell (existing, upgraded guard cell, or added ordinary lint); validation unchanged
                - alternative rejected: a per-environment validator rule (weakens a plan-wide invariant read by every consumer; the review forbids bypassing validation); re-running selection in two passes (repeats the evidence probe and restructures `calculate_scope`)
        - subagent 2 (rust-developer) report:
                - new `reconcile_selected_dependents` in `scripts/ci/affected_scope.py`; helpers extracted rather than copied: `dependent_seam_reason`, `seam_native`, `archive_guard_lint_reason`, `compile_guard_owner` (`archive_guard_only_selection` output unchanged); `guard_reason` carried through `select_group`/`merge_selections`; docstrings of `merge_selections` and `apply_policy_delta` state the invariant
                - two more class members found and fixed: R3-F1.13 (a merged record kept the first group's seam while another group's check cell compiled a record holder; the schema did not notice) and R3-F1.15 (an added lint cell was also listed in the anchor's `inherited_cells`; it is now removed and `inherited_probe` re-narrowed)
                - consumers checked clean: R3-F1.14 (`rows`/`builds`), R3-F1.16 (`required_cells`), R3-F1.17 (`reverse_dependencies` readers)
                - the guard-upgrade branch is unreachable from `calculate_scope` today (the owner and every dependents check share the lint-host group); covered by a direct test
                - tests: `SelectedDependentReconciliationTests` (6) and `ReopenedDependentReconciliationTests` (4), 0.18–0.29 s each; with the pass patched out every new test fails except the control and one positive baseline
                - docs: a paragraph each in `.claude/skills/rust-devops/ci-cd.md` and `docs/topics/ci-cd.md` ("How the planner uses an anchor")
                - probe: `wsl-full sniff` (26 reported + 26 seam), `wsl-full hash` (22 + 21), `ubuntu-newer-claudine` (1 seam) all now valid; control unchanged
        - orchestrator verification: full `test_affected_scope.py` run (suite runner) gave 581 tests with 1 failure, R3-F1.18 (the oracle set the guard cell aside by `companions_only`, which the compiling guard shape no longer carries); fixed in the test and its class rerun 5/5 OK
- work completed for 'R3-F1 — New fixture dependency breaks scoped plans for biscuit-hash source changes' at 13:44:00

### Completion Report

- **outcome: complete**; elapsed about 54 minutes (12:50:42 → 13:44:30)
- **parent findings:** total 1 = fixed 1 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- **instance rows:** 19 (9 review children: 4 fixed, 5 clean; 9 sweep rows: 6 fixed, 3 clean; 1 control clean)
- **verified repairs**
        - R3-F1: the archive-path guard owner is decided before dependent attribution and kept out of every seam; when it would have been a seam dependent, its guard lint cell runs Clippy over its targets, so the consumer compile is kept
        - R3-F1.10–F1.13, F1.15: `reconcile_selected_dependents` runs once on the final selection, after the anchor-group merge and the policy-delta/reopen additions; a package holding a record is never reported or compiled as an unchanged dependent, and any real consumer compile moves to its own Linux lint cell
        - R3-F1.18: the Phase 1 corpus oracle recognizes the compiling guard shape
- **open findings:** none
- **decisions (ledger only; not worth a human ruling):** the compile vehicle for a displaced dependent is its own Linux lint cell (Clippy `--all-targets` covers the seam's `cargo check`); validation is unchanged rather than made per-environment
- **pre-existing slow L1 Python companion tests (not executed by nextest; not changed by this cycle; timings unchanged with the new pass patched out; their duration gate remains failing):** `test_resolved_plan.SuiteOwnershipCorpusTests.test_each_tooling_trigger_selects_exactly_its_owner` 32.1 s alone, `test_resolved_plan.AreaGroupingTests.test_every_workspace_members_area_matches_sniff` 13.9 s alone, `test_affected_scope.ArchiveGuardConfigurationInputTests.test_a_configuration_input_adds_no_cell_at_all` 6.3 s alone
- **changed files (this cycle)**
        - `scripts/ci/affected_scope.py` (R3-F1.1–F1.4, F1.10–F1.13, F1.15)
        - `scripts/ci/test_affected_scope.py` (tests for all rows; R3-F1.18 oracle)
        - `.claude/skills/rust-devops/ci-cd.md`, `docs/topics/ci-cd.md` (seam-owner and cross-group reconciliation behavior)
        - `features/2026-11-06-merge-triggered-os-runs/log.md`, `review-3.md` (records)
- **final verification**
        - `python3 scripts/ci/affected_scope.py --resolved-plan --event {pull_request,push} {biscuit-hash/lib/src/lib.rs,sniff/lib/src/lib.rs}`: all four exit 0 (R3-F1, F1.1–F1.3)
        - `python3 scripts/ci/suite_runner.py test_resolved_plan.py`: 130 passed (R3-F1.2–F1.4, F1.9)
        - `python3 scripts/ci/suite_runner.py test_schema.py`: 224 passed (R3-F1.9)
        - `python3 scripts/ci/suite_runner.py test_affected_scope.py`: 581 run, 580 passed, 1 failure (R3-F1.18), fixed; `python3 -m unittest test_affected_scope.DirectExecutionOracleTests` 5/5 OK after the fix
        - cross-group probe (`/tmp/r3f1/probe3.py`): all four cases valid (R3-F1.10, F1.11)
        - `just test test-toolkit`: 586 passed, 4 skipped, none at or above 5.0 s (its workflow contracts read the changed planner and skill)
        - `just test repo-deps`: 1,151 passed, 1 skipped, none at or above 5.0 s (owner of the Python suites; its tests read `affected_scope.py`)
        - lint: no Rust code changed this cycle; the repository has no Python linter; `python3 -m py_compile` on both changed Python files succeeds
        - cross-OS check not run: the change is OS-independent Python plan logic, which CI exercises on Linux


**Correction 2026-11-22 during review 4:** The Review 3 completion report
previously excluded the recorded 32.1 s, 13.9 s, and 6.3 s Python contract
tests from the L1 duration gate by calling them “not L1 nextest tests.”
They run outside nextest, but they are local, noninteractive L1 companion
tests of `repo-deps`, declared in `scripts/Cargo.toml` and registered in
`scripts/ci/affected_scope.py`. The review instructions apply the timing
gate to those tests too. Review 4 instrumented the canonical
`suite_runner.run_suite` result callbacks: the resolved-plan suite's
assertions all pass, while the all-member Sniff comparison takes 16.697 s
and the tooling-trigger matrix takes 25.466 s. Those are failing duration
results even under the loaded-host allowance. The planner-selection repair
remains verified; the separate test-cost finding is R4-F1. Historical
assertion counts above have not been changed into timing passes.

## Implementation of Review Findings #4

> **started at:** 2026-11-22T14:03:25-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/review-4.md'
- this is iteration 4 of the review-to-implement cycle 
- the review's `implemented` flag was confirmed `false` before repairs began
- the review has no `human_in_the_loop` items and no blocked findings

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R4-F1 | Python planner contracts exceed the Level 1 time limit | fixed | every child is fixed or clean. Final timed runs: `test_affected_scope` 707 passed in 202.0 s, slowest 3.66 s; `test_resolved_plan` 141 passed in 36.4 s, slowest 2.19 s; load 4–5 |
| R4-F1.1 | `SuiteOwnershipCorpusTests.test_each_tooling_trigger_selects_exactly_its_owner` (25.5 s) below 5 s | fixed | split into 11 tests from `TOOLING_TRIGGERS`, with guard `test_every_tooling_trigger_has_its_own_test`; max 1.92 s in the suite, 2.68 s alone (was 25.5 s / 25.2 s) |
| R4-F1.2 | `AreaGroupingTests.test_every_workspace_members_area_matches_sniff` (16.7 s) below 5 s | fixed | one `sniff filesystem --json` discovery replaces 86 per-member processes; the five-layout test checks that both answers agree; 0.69 s in the suite, 0.67 s alone (was 16.7 s / 14.0 s) |
| R4-F1.3 | `ArchiveGuardConfigurationInputTests.test_a_configuration_input_adds_no_cell_at_all` (6.9 s) below 5 s | fixed | split into 2 tests with guard `test_every_configuration_input_has_its_no_cell_test`; 1.87 s in the suite, 2.56 s alone (was 6.9 s / 5.0 s) |
| R4-F1.4 | `ArchiveGuardConfigurationInputTests.test_a_workflow_without_a_trigger_keeps_the_ordinary_attachment` (16.2 s in suite) below 5 s | fixed | the content-keyed scan cache removes the in-suite contention; 0.61 s in the suite, 2.50 s alone (was 16.2 s / 1.9 s) |
| R4-F1.5 | `RealWorkspaceDocumentationOnlyTests.test_each_ownership_level_selects_nothing_and_names_its_document` (7.6 s) below 5 s | fixed | split into 3 tests with guard `test_every_ownership_level_has_its_selection_test`; 1.40 s in the suite, 3.63 s alone (was 7.6 s / 7.3 s) |
| R4-F1.6 | `RealWorkspaceTestInputTests.test_each_document_the_live_test_reads_selects_it` (5.8 s) below 5 s | fixed | split into 2 tests, guarded by `test_every_matrix_row_has_its_own_test`; 2.11 s in the suite, 3.14 s alone (was 5.8 s / 5.8 s) |
| R4-F1.7 | `RealWorkspaceTestInputTests.test_every_declared_source_input_is_read_by_its_declarer` (574 s) below 5 s | fixed | 105 per-path tests from `DECLARED_SOURCE_INPUTS`; guard `test_every_declared_source_input_has_its_own_test` compares the table with the manifests' `source-inputs`; one plan per path instead of per declarer; max 2.18 s in the suite, 4.02 s alone (was 574 s / 577 s) |
| R4-F1.8 | `RealWorkspaceTestInputTests.test_shipped_schema_inputs_select_each_downstream_freshness_test` (63 s) below 5 s | fixed | 11 row tests plus one artifact test; one plan per changed path; max 2.10 s in the suite, 4.05 s alone (was 63.2 s / 64.5 s) |
| R4-F1.9 | `RealWorkspaceTestInputTests.test_unread_readme_typos_schedule_nothing` (8.5 s) below 5 s | fixed | split into 3 tests, guarded by `test_every_matrix_row_has_its_own_test`; 0.72 s in the suite, 3.64 s alone (was 8.5 s / 8.6 s) |
| R4-F1.10 | Remaining 702 planner tests stay below 5 s and keep coverage | clean | all other tests stay below 5 s in the final runs (maximums above). The kache-script matrix sibling was split (+1 test). `scan` output is identical to `HEAD` over 116 candidate sets |
| R4-F1.11 | Four kache contract binaries stay below 5 s (R2-F1 stays fixed) | clean | `just test test-toolkit`: 586 passed, 4 skipped, none at or above 5.0 s |
| R4-F1.12 | Evidence-client slow-marked tests stay cleared | clean | `evidence-client` `just test`: 829 passed, 1 skipped, none at or above 5.0 s (load 7.6–8.0) |
| R4-F2 | Artifact listing limits reject a supported full recovery run | fixed | every child is fixed or clean. Both readers now read up to 100 pages and stop at `total_count`; the reviewer's reproductions accept 999, 1,000, and 1,144 |
| R4-F2.1 | Python `list_artifacts` → `fetch`: enumerate 999 / 1,000 / 1,144-entry listings completely | fixed | `ListingCapacityTests` in `test_artifact_dirs.py`: a full-scope inventory (1,144 + 3, pages 1–12); a listing ending at `total_count` (0 / 999 / 1,000 / 1,144 / 10,000, asserting the pages requested, so 1,000 needs no 11th request); refusals for over-cap, short-page, over-count, oversized-page, and six malformed counts. 27 passed |
| R4-F2.2 | Shared action run-wide area-audit download: works on full-run inventory | fixed | the full-scope test fetches the area-audit overlay pattern, including a rerun's newer upload that replaces an earlier name |
| R4-F2.3 | Shared action retained run-record download: works on full-run inventory | fixed | the same test fetches the run record's `{ci-results-*,build-status-*}` pattern |
| R4-F2.4 | Rust `hosted::list_artifacts` → `collect_run`: enumerate full-run inventory | fixed | `hosted::a_full_scope_runs_inventory_is_listed_completely_and_its_cells_still_import` (`collect_run` over 1,150 artifacts on 12 pages); `hosted::an_artifact_listing_ends_at_its_total_count_and_its_page_cap`; `hosted::an_incomplete_or_miscounted_artifact_listing_is_refused` |
| R4-F2.5 | Protected attempt validation/certification (`collect_run`, `read_admission`) | fixed | validation and certification reach the repaired shared reader through `collect_run`; `hosted`/`run_records`/`replay`/`anchors`/`qualification` filters: 197 passed; full `evidence-client` suite: 829 passed |
| R4-F2.6 | Migration `HostedArtifacts::load` and historical-anchor discovery | fixed | migration `HostedArtifacts::load` and historical-anchor discovery use the same repaired reader; the migration filter passes in the 197-test run |
| R4-F2.7 | Named downloads and layout normalization stay unchanged | clean | named downloads use `name=` lookups, not run-wide enumeration; the zero/one/many normalization tests are unchanged and pass (27 passed) |
| R4-F2.8 | Exact-attempt job pagination covers 475 jobs; identity checks kept | clean | the job reader (`MAX_PAGES` 10, now documented as the job cap) is unchanged. It already requires `total_count` jobs, and 475 jobs fit in 10 pages; its identity checks are untouched |
| R4-F2.9 | `_area-ci.yml` overlay capacity comment updated | fixed | the `_area-ci.yml` comment now gives at least 1,144 artifacts across 35 areas and 12 or more pages; `actionlint` reports only the two earlier `SC2153` diagnostics |
| R4-F2.S1 | Sibling: `scripts/ci/hosted_observations.py` `list_artifacts` (same 10-page cap; `ci.yml` `publish --run-id` reads every run) | fixed | same `total_count` contract and 100-page cap; `ListingCapacityTests` (2 tests); `test_hosted_observations.py` 46 passed, max 3.34 s |
| R4-F2.S2 | Sibling sweep: `github.rs` pull-request and release listings, `name=`-filtered lookups (`reuse.rs`, `reuse_validation.py`, `runner_loss.py`), `distribution.py` `run_artifacts`, job pagination (`anchors/certify.rs`, `reuse_validation.py`), `historical.rs` run listing | clean | none grows with a `ci.yml` run's artifact count: name-filtered lookups return a few entries, release and pull-request listings follow repository history, and job listings follow the 475-job plan size, below their caps |

### Progress

- starting the work on 'R4-F1 Python planner contracts exceed the Level 1 time limit' at 14:04:07
        - defect class: individual local contract tests repeat whole-repository discovery, index construction, or process spawns per matrix row, so a single test's wall-clock grows with the matrix and exceeds the L1 budget
        - delegated to one foreground subagent (serial orchestration; it reports log items back to the orchestrator)
        - profiling cause: about 99% of each real-workspace plan was `test_inputs.scan` re-running per-file regex work that no candidate set changes (`_MOD_LINE` about 1.5 s, `_ANY_ROOT` about 1 s, `_LITERAL` plus `may_match` about 0.8 s, `_bindings` about 0.3 s). That is about 3.3 s per plan, multiplied by per-row and per-(row, package) loops; F1.7 made 174 plans for 105 distinct paths. F1.2 spawned 86 whole-repository `sniff repo package-area` processes
        - production repair (`scripts/ci/test_inputs.py`): those per-file facts are memoized by file text (`functools.lru_cache`, 32768 entries), so a rewritten file or a different tree never reuses a stale result. Bindings are returned read-only (`MappingProxyType`). Two sound substring pre-checks skip a regex when it cannot match (`mod … ;` tail, root spellings). The `needles.isdisjoint` check is the same test as `any(may_match(...))`
                - scan equivalence: the `HEAD` and repaired `scan` were compared over 116 candidate sets (each of the 105 declared paths, 10 documentation and config paths, and all 105 together) with no difference. The orchestrator checked by reading the code that both pre-checks are implied by the regexes they guard
        - test repairs: the matrix loops are split into individually discovered tests (`stamp_row_tests`, which refuses colliding names), and five guard tests prove every source row still has a test. Each guard was broken on purpose and failed. F1.2 uses one `sniff filesystem --json` discovery plus a per-directory call only for members it does not discover; the five-layout test also checks that the two answers agree. F1.8 plans once per changed path; real-workspace file reads are hoisted to class level
        - sibling sweep: both suites' syntax trees were walked for tests that plan inside a loop. The kache-script matrix was split (+1 test). The remaining sites are under 2.5 s warm; the slowest is `test_each_shipped_artifact_selects_its_owners_full_suite`, at 2.6 s in the suite and 3.7 s alone
        - results (load 2–4): `test_affected_scope` went from 581 tests in 750.1 s to 707 tests in 200.7 s, slowest 3.68 s. `test_resolved_plan` went from 130 tests in 81.6 s to 141 tests in 37.1 s, slowest 2.28 s. The cold-process isolated maximum is 4.05 s (F1.8 row)
        - skill notes updated: `.claude/skills/rust-devops/ci-cd.md` (where the Sniff area evidence comes from) and `.claude/skills/rust-testing/test-speed.md` (a content-keyed cache is shared across a Python companion suite)
- work completed for 'R4-F1 Python planner contracts exceed the Level 1 time limit' at 15:05:58
- starting the work on 'R4-F2 Artifact listing limits reject a supported full recovery run' at 15:05:58
        - defect class: run-wide artifact enumeration stops at a fixed page capacity smaller than the supported job count produces, and it treats a listing that ends exactly at that capacity as truncated
        - delegated to one foreground subagent
        - design decision: each reader now requires `total_count`, matching the existing contract of the Rust job reader (`run_records::list_attempt_jobs`) and of `artifact_binding`. A listing ends when it holds that count, so a full last page needs no extra request. It is refused, with a located error, when `total_count` is absent, null, a string, negative, fractional, or boolean; when the count exceeds 10,000; when a page is short before the count is reached; when more artifacts are listed than counted; or when a page holds more than 100 entries
                - rejected alternatives: short-page termination plus an empty terminal-page request (no truncation check); raising only the cap (still refuses a listing that ends exactly at the cap); unbounded reading (the review forbids it)
                - cap: 100 pages (10,000 artifacts) in Python `artifact_dirs.MAX_PAGES`, `hosted_observations`, and Rust `hosted::ARTIFACT_MAX_PAGES`. Comments couple the three bounds and replace the stale `hosted_observations.py` note. Rust `MAX_PAGES` stays 10 and is now documented as the job cap
        - sibling fixed: `scripts/ci/hosted_observations.py` `list_artifacts` had the same 10-page cap on a run-wide listing
        - docs updated: `docs/topics/ci-cd.md`, `evidence-client/docs/input-validation.md` (listing row), `.claude/skills/rust-devops/ci-cd.md`, and the `_area-ci.yml` capacity comment
        - observations, not defects of this finding: (1) the overlay lists while other jobs may still be uploading, so a `total_count` that disagrees with the pages is refused rather than truncated. This is fail-safe but has not been exercised against the live API. (2) At 1,144 or more artifacts, a rerun's overlay costs 12 or more listing requests in each of 35 areas, about 420 or more requests against the token's hourly budget. That is within the budget today but tighter than the old comment assumed
- work completed for 'R4-F2 Artifact listing limits reject a supported full recovery run' at 15:38:00

### Completion Report

- **outcome: complete.** Elapsed time was about 1 h 35 min (14:03:25 to 15:38), and both findings are repaired
- parent findings: total 2 = fixed 2 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
        - R4-F1: fixed (F1.1–F1.9 fixed; F1.10–F1.12 clean)
        - R4-F2: fixed (F2.1–F2.6, F2.9, F2.S1 fixed; F2.7, F2.8, F2.S2 clean)
- open finding or child IDs: none
- the subagents' reports were reconciled against the code: the `test_inputs.py` memoization and both pre-checks were read and checked as equivalent to the regexes they guard, the Rust `list_artifacts` diff was read, and every phase gate below was rerun by the orchestrator after all subagents finished
- no deferred performance measurement; `deferred_perf_measurement` is not set
- cross-OS check not run: both repairs are OS-independent (Python regex memoization run on Linux CI, and JSON pagination)
- changed files this cycle:
        - R4-F1: `scripts/ci/test_inputs.py`, `scripts/ci/test_affected_scope.py`, `scripts/ci/test_resolved_plan.py`, `.claude/skills/rust-devops/ci-cd.md`, `.claude/skills/rust-testing/test-speed.md`
        - R4-F2: `scripts/ci/artifact_dirs.py`, `scripts/ci/test_artifact_dirs.py`, `scripts/ci/hosted_observations.py`, `scripts/ci/test_hosted_observations.py`, `evidence-client/lib/src/hosted.rs`, `evidence-client/lib/tests/l1/hosted.rs`, `.github/workflows/_area-ci.yml` (comment only), `docs/topics/ci-cd.md`, `evidence-client/docs/input-validation.md`, `.claude/skills/rust-devops/ci-cd.md`
- final verification (orchestrator, after all changes, with no subagent running):
        - `evidence-client` `just test`: 829 passed, 1 skipped, none at or above 5.0 s (R4-F2.4–F2.6, R4-F1.12)
        - `evidence-client` `just lint`: clean (R4-F2)
        - `just test test-toolkit`: 586 passed, 4 skipped, none at or above 5.0 s (R4-F1.11; workflow contracts over the changed workflow and skills)
        - `just test repo-deps`: 1,151 passed, 1 skipped, none at or above 5.0 s. This recipe runs only the Rust tests, so the companion suites were run separately below
        - timed `suite_runner.run_suite("test_affected_scope")`: 707 passed in 202.0 s, slowest 3.66 s (R4-F1.3–F1.10)
        - timed `test_resolved_plan`: 141 passed in 36.4 s, slowest 2.19 s (R4-F1.1, F1.2)
        - timed `test_artifact_dirs`: 27 passed, slowest 0.03 s (R4-F2.1–F2.3, F2.7)
        - timed `test_hosted_observations`: 46 passed, slowest 3.34 s (R4-F2.S1)
        - `actionlint` on `_area-ci.yml`, `ci.yml`, `_package-ci.yml`, and `_wsl-ci.yml`: only the two earlier `SC2153` informational diagnostics (R4-F2.9)
        - the reviewer's reproductions, rerun by the subagent: Python and Rust each accept 999, 1,000, and 1,144 entries
        - load average during the final runs: 4–10 on 10 logical cores

## Implementation of Review Findings #5

> **started at:** 2026-11-22T21:20:00-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/review-5.md'
- this is iteration 5 of the review-to-implement cycle
- the review's `implemented` flag was confirmed `false` before repairs began
- the review has no `human_in_the_loop` items and no blocked findings
- approach change: reviews 2, 4, and 5 each found slow tests in suites the previous cycle had not timed. This cycle first made per-test duration visible in the canonical Python runner, then timed **all 30** `scripts/ci/test_*.py` suites serially (load 3.4–4.5) and repaired every test at or over 5 s, not only the review's inventory

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R5-F1 | Evidence contract matrices exceed the Level 1 time limit | fixed | every child fixed or clean; the full-sweep siblings below are fixed |
| R5-F1.1 | Hosted `DiscoveryTests.test_altered_expired_or_missing_artifacts_earn_no_credit` (11.6 s) | fixed | split into 8 `test_artifact_damage__*` tests from `ARTIFACT_DAMAGE`, guard `test_every_artifact_damage_scenario_has_its_own_test`; `test_hosted_observations` 54 passed, none at or above 5 s |
| R5-F1.2 | Evidence reuse `ObservationMatrixTests.test_cell_fields` (5.75 s alone) | fixed | 13 `test_cell_field__*` tests from `CELL_FIELDS`, positive control `test_cell_control_is_credited`, guard `test_every_cell_field_has_its_own_test`; every shape and outcome kept |
| R5-F1.3 | Evidence reuse `ObservationMatrixTests.test_producer_and_proof_fields` (5.33 s alone) | fixed | 10 `test_producer_or_proof_field__*` tests from `PRODUCER_AND_PROOF_FIELDS`, control `test_producer_and_proof_control_is_credited`, guard `test_every_producer_and_proof_field_has_its_own_test`. `walk` no longer checks the control itself; each remaining caller asserts it with `assert_control_credited` |
| R5-F1.4–F1.6 | Cleared hosted recovery and evidence-reuse matrices | clean | none at or above 5 s in the final runs |
| R5-F1.7–F1.10 | Remaining hosted, evidence-reuse, planner, and Rust suites | clean | `test_evidence_reuse` 205 passed, `test_affected_scope` 709 passed, both with none at or above 5 s. No Rust code changed |
| R5-F2 | Rig publication failure test waits through production retry backoff | fixed | `RigQualificationTests.test_an_unreachable_remote_keeps_the_proof_local_and_others_scheduled` calls `publish_rig_cell` in-process with `observation_notes.publish` patched to delegate with a recording no-op `sleep`. It asserts exit 4, the local-only message, `MAX_ATTEMPTS - 1` backoffs, retained local proof, and no proof for the remote-only reader. The class takes 5.6 s for 9 tests; the test was 6.65 s alone. The CLI wiring stays covered by the successful and `--no-push` rig tests. No production delay flag, environment variable, or retry change |
| R5-F2.2–F2.4 | Other publication callers | clean | unchanged; final suites pass |
| R5-S1 | Sweep sibling: 19 `test_ci_local.WorkflowScopeStepTests` tests at 6.0–12.6 s | fixed | cause: the fixture changed `README.md` between `base` and `head`. A changed non-source file makes every real planner run scan the whole workspace for its readers (about 3 s), twice per test (receipt and step). `seed_repository` now changes only Rust source in `base..head`, and `planned_documents` names only that path. The cells are identical (5 cells compared), and a planner run takes 0.22 s instead of 3.3 s. `test_a_recheck_is_planned_exactly_as_a_scoped_push` (4 runs, 4.6 s alone) is split by authority |
| R5-S2 | Sweep sibling: `test_ci_local.ArchiveGuardLocalExecutionTests.test_no_guard_runs_without_an_executing_ubuntu_guard_attachment` (4.0–6.8 s alone) | fixed | 4 `test_no_guard_runs__*` tests from `UNGUARDED_CELLS`, guard `test_every_unguarded_cell_has_its_own_test` |
| R5-S3 | Sweep sibling: `test_cross_check.RigPublicationRunTests.test_an_unreachable_origin_keeps_the_observation_local` (6.5 s; same backoff class as R5-F2, through `cross-check.sh`) | fixed | the fixture's copied `observation_notes.py` is replaced, in its committed tree, by a wrapper that loads the real module and gives `publish` a no-op `sleep`. The script, publisher, and assertions stay real. Now 1.95 s alone |
| R5-S4 | Sweep siblings: `test_cross_check` `test_every_captured_leg_writes_no_bytecode_before_its_first_command` (6.1 s alone, 7 legs) and `test_under_r2_the_publishers_exits_keep_their_meaning` (5.2 s, 4 exits) | fixed | `test_no_bytecode_before_the_first_command__*` (7, from `CAPTURED_LEGS`) and `test_under_r2_the_publishers_exit__*` (4, from `R2_PUBLISHER_EXITS`), each with a guard; `test_cross_check` 93 passed, none at or above 5 s |
| R5-S5 | Prevention: no per-test timing in the canonical Python runner | fixed | `suite_runner.py` records each test's duration (`TimedResult`) and lists every test at or over `SLOW_SECONDS` (5 s) on stderr after the run. A slow test does not fail the suite, the same as Nextest's SLOW. Tests: `test_every_test_is_timed_and_those_at_the_threshold_are_slow`, and `test_the_slow_threshold_is_nextests_slow_period`, which ties the 5 s value to `.config/nextest.toml` |

### Progress

- `stamp_row_tests`, `assert_rows_have_tests`, and `row_test_name` moved from `test_affected_scope.py` to the new `scripts/ci/row_tests.py` and are shared by the four suites that now use them
- `.claude/skills/rust-testing/test-speed.md` names the module and the runner's slow listing, and says to give a retrying failure path a no-op sleep
- the full sweep found one non-timing failure: `test_distribution` cannot import `semver` under the bare `python3`. That is the environment; its canonical runner `scripts/distribution/run_suites.py` provides the dependency
- not changed: the evidence-client qualification corpus (`evidence-client/tests/fixtures/qualification/`) names some renamed Python test IDs in its case file names. Those are frozen recordings that the Rust replay reads by file, not live test references. Earlier changes under `scripts/ci/` in this feature did not regenerate it either
- noted, not repaired: `CiLocalTests.test_a_run_that_cannot_earn_reuse_says_why_and_never_starts_the_hook` took 5.23 s in a suite run at load 5.5 and 2.7–2.9 s alone. That recorded run does not qualify for the loaded-host allowance: load 5.5 is below the host's 10 logical cores. The isolated 2.7–2.9 s result does not clear a quiet-run duration above 5 s

### Completion Report

- **outcome: complete.** Both review findings are repaired, plus five siblings the full sweep found
- parent findings: total 2 = fixed 2 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- open finding or child IDs: none
- final verification (`python3 scripts/ci/suite_runner.py <suite>`, load 3.8–5.9 on 10 logical cores):
        - `test_affected_scope`: 709 passed, no SLOW
        - `test_evidence_reuse`: 205 passed, no SLOW
        - `test_hosted_observations`: 54 passed, no SLOW
        - `test_local_evidence`: 37 passed, no SLOW
        - `test_cross_check`: 93 passed, no SLOW
        - `test_ci_local`: 136 passed, one SLOW at 5.23 s (2.7–2.9 s alone, noted above); the recorded load does not qualify for the loaded-host allowance
        - the other 23 suites from the initial sweep: passed with no SLOW, apart from `test_distribution`'s missing `semver` under bare `python3`
- changed files this cycle: `scripts/ci/suite_runner.py`, `scripts/ci/row_tests.py` (new), `scripts/ci/test_affected_scope.py`, `scripts/ci/test_evidence_reuse.py`, `scripts/ci/test_hosted_observations.py`, `scripts/ci/test_ci_local.py`, `scripts/ci/test_cross_check.py`, `.claude/skills/rust-testing/test-speed.md`
- no production behavior changed; no Rust, workflow, or schema file changed

**Correction 2026-11-22 during review 6:** The review-5 repair described the
5.23 s `CiLocalTests.test_a_run_that_cannot_earn_reuse_says_why_and_never_starts_the_hook`
result as cleared by the loaded-host allowance. That was incorrect: its
recorded load of 5.5 (final-run range 3.8–5.9) is below the recorded ten
logical cores, whereas the review rule requires load well above the core
count. Reading the recorded measurements against that rule verifies the
classification error; `sniff cpu --json` independently confirms ten logical
cores on this host. The 2.7–2.9 s isolated measurement remains valid as
historical evidence, but does not clear this quiet-run failure. Review 6
assesses the remaining four-scenario test as a separate timing sibling.

## Implementation of Review Findings #6

> **started at:** 2026-11-22T22:36:20-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/review-6.md'
- this is iteration 6 of the review-to-implement cycle 
- the review's `implemented` flag was confirmed `false` before repairs began
- the review has no `human_in_the_loop` items and no blocked findings; R6-F1 is its only finding
- R6-F1 is two test splits in one file, so the orchestrator made the repair itself rather than dispatching a subagent (a subagent would have needed the same few edits and more context)
- starting the work on 'R6-F1 — Two local-validation matrices retain Level 1 duration failures' at 22:36:50
        - defect class: a single discovered test runs a repeated set of subprocess-backed scenarios, so their combined cost lands inside one Level 1 test's five-second budget
        - sweep: every loop in `scripts/ci/test_ci_local.py` that calls `run_recipe` or `run_policy`, plus the cross-check, evidence-reuse and hosted loop sites review 6 listed as R6-F1.3–.30
        - `test_a_run_that_cannot_earn_reuse_says_why_and_never_starts_the_hook` became `SMOKE_RUNS` (four rows) stamped by `row_tests.stamp_row_tests` as `test_smoke_run__{smoke_flag,all_packages,lint_only,dirty_checkout}`, with guard `test_every_smoke_run_has_its_own_test`; arguments, checkout state, reason strings and both assertions are unchanged
        - `test_each_ci_marker_keeps_all_cores_on_small_runners` became `CI_MARKERS` (three rows) stamped as `test_ci_marker__{ci,github_actions,biscuit_ci_environment}`, each still asserting all seven core counts, with guard `test_every_ci_marker_has_its_own_test`
        - the class sweep also split R6-F1.6, `test_l2_policy_takes_half_the_cores_rounded_down_on_every_host` (28 `just` runs in one test, 3.945 s in review 6's run, the next one over the bar under load), into `L2_POLICY_HOSTS` (four rows) stamped as `test_l2_policy__{local,ci,github_actions,biscuit_ci_environment}` with guard `test_every_l2_policy_host_has_its_own_test`; a choice the review did not require, recorded here
        - the other loop sites hold 2–7 subprocess runs and measured below 2 s; they are left as they are (clean)
        - guards are load-bearing: deleting `test_ci_marker__ci` fails `test_every_ci_marker_has_its_own_test` ("rows without their own test"), and adding an unstamped `SMOKE_RUNS` row fails `test_every_smoke_run_has_its_own_test`
        - one-minute load was 5.47 before and 5.73 after the full-suite run on ten logical cores (a quiet host by the rule), so the five-second bar applies
- work completed for 'R6-F1 — Two local-validation matrices retain Level 1 duration failures' at 22:42:40

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R6-F1   | Two local-validation matrices retain Level 1 duration failures | fixed | both required children fixed, the class sibling R6-F1.6 split too, every other site clean; canonical `python3 scripts/ci/suite_runner.py test_ci_local.py`: 147 passed, 0 SLOW, maximum 3.800 s (`WorkflowScopeStepTests`, untouched) |
| R6-F1.1 | Smoke/no-hook test: all four scenarios below 5 s each, in discovered tests | fixed | four `test_smoke_run__*` tests: in suite 0.727–0.792 s, alone 0.642–0.773 s; guard passes and fails when a row is unstamped |
| R6-F1.2 | CI-marker thread policy: all 3 markers × 7 core counts below 5 s | fixed | three `test_ci_marker__*` tests: in suite 0.821 / 0.968 / 2.790 s, alone 0.633–0.654 s; guard passes and fails when a row's test is removed |
| R6-F1.3 | `test_explicit_thread_override_is_preserved_for_every_package` | clean | 1.369 s in suite; 2 runs |
| R6-F1.4 | `test_an_unhostable_l2_cell_fails_only_where_the_plan_executes_it` | clean | 1.923 s in suite |
| R6-F1.5 | `test_local_policy_leaves_two_cores_with_one_thread_floor` | clean | 0.862 s in suite; 7 runs |
| R6-F1.6 | `test_l2_policy_takes_half_the_cores_rounded_down_on_every_host` | fixed | class sweep: 28 runs in one test at 3.945 s; now four `test_l2_policy__*` tests, 0.867–0.968 s in suite, 0.708–0.772 s alone; guard added |
| R6-F1.7–.23 | `test_cross_check` loop sites (17 rows) | clean | file not changed by this cycle; review 6 measured each in the complete suite at 1.595–4.535 s, all below 5 s |
| R6-F1.24–.26 | `test_evidence_reuse` loop sites (3 rows) | clean | file not changed; review 6: 0.609–2.040 s |
| R6-F1.27 | `test_hosted_observations` digest matrix | clean | file not changed; review 6: 1.963 s |
| R6-F1.28 | `test_false_ci_markers_keep_local_policy` | clean | 0.129 s in suite |
| R6-F1.29 | `test_platform_fallback_retains_policy_when_sniff_fails` | clean | 0.470 s in suite |
| R6-F1.30 | `test_canonical_l1_forwards_default_and_preserves_explicit_override` | clean | 1.298 s in suite; 3 runs |

### Completion Report

- outcome: **complete**; elapsed about 7 minutes (22:36:20 → 22:43)
- parent findings: total 1 = fixed 1 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- instance rows: R6-F1.1, R6-F1.2 and R6-F1.6 fixed; R6-F1.3–.5 and R6-F1.7–.30 clean
- verified repairs: the two slow matrices, and the 28-run L2 policy matrix found by the class sweep, now run one discovered test per row through the existing `stamp_row_tests` helper, each with an `assert_rows_have_tests` guard; no assertion, fixture, tier, timeout or production code changed
- open findings: none
- changed files:
        - `scripts/ci/test_ci_local.py` (R6-F1.1, R6-F1.2, R6-F1.6)
        - this log, and review 6's frontmatter
- verification:
        - `python3 scripts/ci/suite_runner.py test_ci_local.py --counts-out …` → 147 total, 147 passed, 0 failed, 0 SLOW lines, 123.7 s; load 4.58 → 5.77 on ten cores (R6-F1)
        - the in-process `run_suite` timing run → 147 passed, slowest 3.800 s; per-row timings in the ledger (R6-F1.1, .2, .6)
        - isolated run of the eleven new row tests → all passed, 0.633–0.773 s each; both guard negative controls fail as expected
        - `python3 -m py_compile scripts/ci/test_ci_local.py` → ok
        - no Rust source, other suite, or workflow changed, so the Rust package runs and the other Python suites review 6 recorded are unaffected and were not rerun; no cross-OS risk (test-only split of POSIX-stub suites), so no cross-check was run

## Implementation of Review Findings #7

> **started at:** 2026-11-22T22:58:56-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/review-7.md'
- this is iteration 7 of the review-to-implement cycle 
- the review's `implemented` flag was confirmed `false` before repairs began
- the review has no `human_in_the_loop` items and no blocked findings; R7-F1 is its only finding
- R7-F1 is test-only splits in three Python suites, so the orchestrator made the repair itself rather than dispatching a subagent (a subagent would have needed the same edits and more context)
- starting the work on 'R7-F1 — Four previously clean matrices exceed the Level 1 duration limit' at 22:59:40
        - defect class: a discovered test runs a table of independent subprocess-backed scenarios, so their summed cost lands in one Level 1 test's five-second budget and climbs toward it as fixtures grow or the host is busy
        - why the previous sweep missed these: it cleared every looped site that measured below 5 s, and four sites at 1.9–4.9 s crossed the bar in the reviewer's run; this cycle's sweep therefore also splits every looped or repeated-scenario test that measured 3.3 s or more in the reviewer's or this cycle's complete-suite run, not only those over 5 s
        - the four required sites now give each row its own test through `row_tests.stamp_row_tests`, each with an `assert_rows_have_tests` guard; fixtures, expected values and assertions are unchanged:
                - R7-F1.1 `UNHOSTABLE_L2_EXECUTIONS` (`execute`, `omit`, `reuse`) → `test_unhostable_l2_cell__*`
                - R7-F1.2 `COMPANION_EXCLUSIONS` (`wsl`, `macos`, `windows`, `filtered_linux`, `linux_without_companions`) → `test_leg_owes_no_companion__*`; the row records whether the exit is asserted, which the original asserted only for the three non-Linux legs
                - R7-F1.3 `INCOMPLETE_CAPTURES` (`both_absent`, `before_unavailable`, `after_unavailable`) → `test_incomplete_capture__*`; the `after_unavailable` row's before digest is the literal `"b" * 64`, the same value as `RigPublicationRunTests.BEFORE`
                - R7-F1.4 `OBSERVATION_FIELDS` (all nine fields) → `test_observation_field__*`; `observation_id` and `retry_of` keep their own non-`walk` loops (so the reseal does not repair a deliberately wrong id), and the positive control is `test_hook_control_is_credited`
        - class sweep, split by the same rule (each was clean by the bar but at 3.3–4.5 s in one run):
                - R7-F1.10 `test_without_a_mode_every_leg_runs_and_captures_the_archive` → `test_default_leg_captures_the_archive__{linux,windows,wsl,macos}` (`SHIPPED_OSES`)
                - R7-F1.11 `test_an_explicit_archive_mode_is_the_default_sequence` → `test_explicit_archive_mode_is_the_default__{wsl,windows}` (`ARCHIVE_OSES`)
                - R7-F1.14 `test_no_host_is_ever_asked_to_apply_a_patch` → `test_host_applies_no_patch__*` (`SHIPPED_OSES`)
                - R7-F1.16 `test_under_r2_a_leg_names_its_branch_and_the_client_decides_the_scope` → `test_r2_leg_names_its_branch__{feature_branch,detached}` (`R2_CHECKOUTS`)
                - R7-F1.18 `test_every_captured_leg_is_offered_to_the_client_on_every_os` → `test_captured_leg_is_offered_to_the_client__{linux,macos}` (`UNIX_LEG_ENVIRONMENTS`)
                - R7-F1.19 `test_a_failed_manifest_step_declines_but_the_tests_ran` → `test_failed_manifest_step_declines__{wsl,windows}` (3.795 s in this cycle's first run)
                - R7-F1.32 `test_report_reference_fields` → `test_report_reference_field__{path,sha256,bytes,store}` (`REPORT_REFERENCE_FIELDS`)
                - R7-F1.33 (new row) `ObservationMatrixTests.test_collection_envelope`, 3.649 s, not in the review's inventory → `test_envelope_field__*` (`ENVELOPE_FIELDS`); `observations` keeps its own zero-proof and rejection checks
                - R7-F1.34 (new row) `RigPublicationRunTests.test_the_remote_reports_are_discarded_after_each_leg`, two legs unrolled, 3.334 s → `test_remote_reports_are_discarded__{wsl,windows}`
                - R7-F1.35 (new row) `WorkflowScopeStepTests.test_a_scoped_request_never_consults_a_matching_receipt`, two scope-step runs, 3.530 s → `test_scoped_request_ignores_receipt__{push,recheck}` (`SCOPED_REQUEST_EVENTS`)
        - `ObservationMatrixTests.R` and `.ALL_REJECT` were removed: `ALL_REJECT` was read only by the matrices moved into module tables, and `R` was read nowhere
        - checked and left as they are: `test_a_receipt_for_another_base_falls_back_with_its_code` (3.8–3.9 s, one scope-step run, no matrix) and `test_a_leg_retries_the_observation_that_existed_when_it_started` (3.4 s, two dependent legs, not independent rows); neither belongs to this class, and both are below 5 s
        - the evidence-client qualification corpus (`evidence-client/tests/fixtures/qualification/`) names the old `test_collection_envelope`/`test_observation_fields`/`test_report_reference_fields` IDs; it is a frozen 2026-11-15 parity snapshot that already names `test_cell_fields` and `test_producer_and_proof_fields`, which earlier cycles split. Its cases record calls, not whether a test name exists, so it is unaffected and was not recaptured
        - guards are load-bearing: all 14 new guards pass, and each fails both when one of its stamped tests is deleted and when an unstamped row is added (28 negative controls, run in-process; no repository file was mutated)
- work completed for 'R7-F1 — Four previously clean matrices exceed the Level 1 duration limit' at 23:27:00

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R7-F1   | Four previously clean matrices exceed the Level 1 duration limit | fixed | all four required children fixed; sweep split ten more near-limit sites; every other site clean; final complete-suite runs: `test_ci_local` 152 passed, max 3.827 s; `test_cross_check` 119 passed, max 3.371 s; `test_evidence_reuse` 224 passed, max 2.447 s; load 3.0–4.1 on ten cores |
| R7-F1.1 | Backend-policy matrix: execute/omit/reuse, each below 5 s | fixed | `test_unhostable_l2_cell__*`: 0.609–0.639 s in suite; guard passes and fails both mutations |
| R7-F1.2 | Companion exclusions: WSL2, macOS, Windows, filtered Linux, Linux without suites | fixed | `test_leg_owes_no_companion__*`: 0.857–0.888 s; guard verified |
| R7-F1.3 | Incomplete capture: three marker pairs | fixed | `test_incomplete_capture__*`: 1.375–1.404 s; guard verified |
| R7-F1.4 | Observation fields: nine fields, special id/retry handling, positive control | fixed | `test_observation_field__*`: 0.527–1.171 s; `test_hook_control_is_credited` 0.378 s; guard verified |
| R7-F1.5 | `test_explicit_thread_override_is_preserved_for_every_package` | clean | file region unchanged; below 2 s in every complete run this cycle |
| R7-F1.6 | `test_local_policy_leaves_two_cores_with_one_thread_floor` | clean | unchanged; below 1.1 s |
| R7-F1.7 | `test_each_unix_host_is_shipped_the_producer_consumer_sequence` | clean | unchanged; 2.529 s (run 2), below 3 s every run |
| R7-F1.8 | `test_no_unix_consumer_can_reach_a_compiler_for_the_package` | clean | unchanged; 2.463–2.784 s |
| R7-F1.9 | `test_the_run_script_is_not_handed_to_a_login_shell` | clean | unchanged; 2.459 s (run 2) |
| R7-F1.10 | `test_without_a_mode_every_leg_runs_and_captures_the_archive` | fixed | class sweep (3.857 s in review); four rows 0.864–0.883 s; guard verified |
| R7-F1.11 | `test_an_explicit_archive_mode_is_the_default_sequence` | fixed | class sweep (4.178 s in review); two rows 1.732–1.777 s; guard verified |
| R7-F1.12 | `test_a_linux_leg_runs_its_cells_companion_suites_into_the_staged_reports` | clean | unchanged; below 2.5 s |
| R7-F1.13 | `test_every_capture_declares_the_workspace_install_directories` | clean | unchanged; below 2.5 s |
| R7-F1.14 | `test_no_host_is_ever_asked_to_apply_a_patch` | fixed | class sweep (4.466 s in review, 4.247 s this cycle); four rows 0.922–0.971 s; guard verified |
| R7-F1.15 | `test_a_unix_host_defaults_to_its_home_coding_dir` | clean | unchanged; below 3 s |
| R7-F1.16 | `test_under_r2_a_leg_names_its_branch_and_the_client_decides_the_scope` | fixed | class sweep (3.725 s in review); two rows 1.404–1.490 s; guard verified |
| R7-F1.17 | `test_paused_keeps_the_leg_as_a_pending_bundle_and_names_no_predecessor` | clean | unchanged single-row loop; below 2 s |
| R7-F1.18 | `test_every_captured_leg_is_offered_to_the_client_on_every_os` | fixed | class sweep (3.931 s in review); two rows 1.399–1.409 s; guard verified |
| R7-F1.19 | `test_a_failed_manifest_step_declines_but_the_tests_ran` | fixed | class sweep (3.795 s this cycle); two rows 1.294–1.329 s; guard verified |
| R7-F1.20 | `test_a_native_mode_run_publishes_nothing_and_fetches_nothing` | clean | unchanged; below 2.5 s |
| R7-F1.21 | `test_every_rig_lists_its_expected_tests_before_running_them` | clean | unchanged; below 2.5 s |
| R7-F1.22 | `test_a_rig_pass_is_rechecked_against_the_documents_its_proof_cites` | clean | unchanged; below 1.3 s |
| R7-F1.23 | `test_a_delayed_pass_published_after_a_newer_failure_is_not_its_retry` | clean | unchanged; 1.924–2.447 s |
| R7-F1.24 | `test_a_retry_naming_its_predecessor_supersedes_it` | clean | unchanged; 1.969–2.324 s |
| R7-F1.25 | `test_hosted_observations` digest matrix | clean | file not changed; review 7: 2.317 s |
| R7-F1.26 | `test_false_ci_markers_keep_local_policy` | clean | unchanged; one run |
| R7-F1.27 | `test_platform_fallback_retains_policy_when_sniff_fails` | clean | unchanged; two runs |
| R7-F1.28 | `test_canonical_l1_forwards_default_and_preserves_explicit_override` | clean | unchanged; below 2 s |
| R7-F1.29 | Four smoke rows and guard | clean | unchanged; below 1.1 s |
| R7-F1.30 | Three CI-marker rows and guard | clean | unchanged; below 3 s |
| R7-F1.31 | Four L2-policy rows and guard | clean | unchanged; below 3.2 s |
| R7-F1.32 | `test_report_reference_fields` | fixed | class sweep (3.025–3.142 s); four rows 0.890–0.898 s; guard verified |
| R7-F1.33 | `test_collection_envelope` (found by this sweep) | fixed | 3.649 s; five rows 0.788–0.910 s; guard verified |
| R7-F1.34 | `test_the_remote_reports_are_discarded_after_each_leg` (found by this sweep) | fixed | 3.334 s; two rows 1.608–1.647 s; guard verified |
| R7-F1.35 | `test_a_scoped_request_never_consults_a_matching_receipt` (found by this sweep) | fixed | 3.530 s; two rows 1.672–1.676 s; guard verified |
| R7-F1.36 | Generated matrices the review called clean (hosted damage, cell, producer/proof, archive-guard, capture legs, publisher exits) | clean | unchanged; every row below 2 s in this cycle's runs |
| R7-F1.37 | evidence-client qualification corpus naming the renamed tests | clean | frozen parity snapshot keyed on recorded calls; already names tests split in earlier cycles; no consumer requires the names to exist |

### Completion Report

- outcome: **complete**; elapsed about 29 minutes (22:58:56 → 23:28)
- parent findings: total 1 = fixed 1 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- instance rows: R7-F1.1–.4 fixed (required); R7-F1.10, .11, .14, .16, .18, .19, .32, .33, .34, .35 fixed by the class sweep; the other 23 rows clean
- verified repairs: 14 looped or repeated-scenario tests now give each row its own discovered test through the existing `stamp_row_tests` helper, each with a guard; no assertion, fixture, case, tier, timeout or production code changed
- open findings: none
- changed files:
        - `scripts/ci/test_ci_local.py` (R7-F1.1, R7-F1.35)
        - `scripts/ci/test_cross_check.py` (R7-F1.2, .3, .10, .11, .14, .16, .18, .19, .34)
        - `scripts/ci/test_evidence_reuse.py` (R7-F1.4, .32, .33)
        - this log, and review 7's frontmatter
        - the uncommitted review-6 repair in `scripts/ci/test_ci_local.py` is still in the working tree, unchanged by this cycle
- verification:
        - `run_suite` (what `suite_runner.py` runs) per-test timing, final run, serial: `test_ci_local` 152 passed, max 3.827 s, load 3.99 → 3.00; `test_cross_check` 119 passed, max 3.371 s, load 3.00 → 3.28; `test_evidence_reuse` 224 passed, max 2.447 s, load 3.28 → 4.07; ten logical cores, so the five-second bar applies; 0 tests at or above 5 s (R7-F1)
        - `python3 scripts/ci/suite_runner.py test_evidence_reuse.py` → 224 tests OK, no SLOW lines
        - discovered counts moved 147 → 152, 93 → 119 and 205 → 224, exactly the rows and guards added minus the tests they replace
        - guard controls: 14 guards pass; 28 in-process mutations (one deleted stamped test, one unstamped row per guard) each fail their guard
        - `python3 -m py_compile` on the three files → ok
        - `just test repo-deps` → 1151 passed, 1 skipped, "none at or above 5.0s", exit 0; host load spiked to 15 after it finished, from other work on the host
        - `just lint` was not run: no Rust source changed, the root recipe lints every area's Rust, and the repository has no Python linter. `py_compile` is the only check that applies to the changed files
        - no workflow, Rust, schema or production code changed, so `actionlint`, cross-OS checks and the other Python suites are unaffected and were not rerun; the split suites run POSIX stubs in-process and carry no OS-specific risk
