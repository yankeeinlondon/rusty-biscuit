---
spec: "fixes/2026-12-26-test-once/spec.md"
plan: "fixes/2026-12-26-test-once/plan.md"
implemented-by: "claude/opus"
started-phase: "4"
decisions-for-review:
  - |-
    Without a pinned client release, the new evidence formats are switched on as soon as the authority is `r2`, because every client is then built from the checkout.
    The alternative was to stay on the old formats until a release exists, but the stored lists use the new one. To undo: `evidence-client/lib/src/activation.rs` and its mirrors.
  - |-
    The "last complete" commit of each system is a new small record, `rb/complete/<system>.json`, instead of the existing coverage anchors the plan named.
    An anchor can only be written from a full certification, which a run of leftover work cannot produce. The first value must be set by hand with `evidence-client open-work start-at` (for the switch: `58534ef5ac9202d14895d8397800b0aa094446b6`, the commit of main before #170). Without it a merge fails and starts nothing.
  - |-
    When two landed lists each ask for different selected tests of one package on one system, the whole suite runs there.
    Merging the two test filters would run less but needs a new way to combine and prove them.
  - |-
    Python and Bash suites that store no result of their own (mostly in `repo-deps`) never keep an entry open, and the area drift check does not run again after a pull request merges.
    Otherwise those entries could never close.
  - |-
    While the authority is `paused` or unreadable, a run fails and starts nothing, except `mode: full`. It used to test everything.
    This follows the rule that only `mode: full` tests everything. The cost is that CI is blocked during an outage.
  - |-
    Under `notes`, `ci.yml` still selects tests itself. The pull request that switches to `r2` runs under `notes`, so removing that now would break it.
  - |-
    `plan publish` and `open-work start-at` also work while the authority is `notes`, so the first lists can be stored before the switch. A new `just store-list` makes a list for a commit that has none.
  - |-
    The scope, promote, preflight, and ingestion jobs share the client they build as a one-day artifact of the run, rather than adding a job that builds it. The first job on each system pays for the build.
  - |-
    A Release pull request also needs a stored list, so whatever pushes its branch must store one. A bot push without the hook fails until someone runs `just store-list`.
  - |-
    A client that cannot say which formats to use is now refused under `r2` even when no release is pinned. It was treated as the old format before.
  - |-
    If a package was removed after its list landed, an entry for a check of its former dependents may stay open until a later list covers it or someone runs `open-work start-at`.
  - |-
    The advisory "candidate selections" steps in the scope job were kept. They still search on GitHub but start nothing, and they are being actively developed.
  - |-
    Evidence in Git notes is only partly removed. Everything that used it after a merge is gone: the whole-run receipt, the plan of every package, and the GitHub job that wrote notes. The hook's note, the build machines' notes, and the pull request's reading of them stay.
    The Phase 6 pull request still runs under `notes`, and the Mac's results reach it only through a note. Removing the rest now would leave its macOS tests with nowhere to run. The plan's Phase 6 has a new step 5 for it, after the switch.
  - |-
    After a merge, `notes` now starts no test and fails. It used to test nearly every package.
    Setting the authority back to `notes` therefore keeps pull requests working but not merges: those need `r2` again, or a `mode: full` run by hand. This is the fallback the plan's Approval section names.
  - |-
    `just ci-seed` runs on the current machine only. It no longer drives the Windows and WSL2 machines from a Mac; `just cross-check <package> --os …` does that.
    It can finish entries only on native Windows and x86_64 Linux. `main` never owes macOS anything, and only the test archive GitHub builds counts for WSL2, so on those it says so and runs nothing.
  - |-
    `just ci-seed --plan` also needs the `r2` authority, because the stored lists are what it reads.
    So the new command has been tested with stand-ins only, and cannot be tried for real until the switch.
  - |-
    The stored formats keep the fields `whole_run_proof` and `proven_environments`, although nothing writes a value to them now.
    Documents already stored may carry them. Removing them needs a new format version.
  - |-
    Coverage anchors, `plan candidates`, and `resolve --candidates` were left in place. No CI job reads an anchor any more, but the plan did not name them and the release uses part of that code.
    Removing them is a separate cleanup.
  - |-
    Linux also got a starting point for open work: the merge commit of #170. The plan named only Windows and WSL2, but a push to main runs Linux too, and the first merge would have failed without one.
    Linux had passed #170 on exactly the files that landed, so nothing of #170 runs there again. The alternative, the commit before #170, would have repeated all 22 packages on Linux. A starting point can move forward but never back.
  - |-
    The first release of the evidence client can no longer use its one-time bootstrap workflow once the authority is `r2`: that workflow insists on `notes`. It could not have worked under `notes` either, because it needs a passing run on main and a merge there now starts nothing.
    The switch was kept as planned. Someone must change the bootstrap to accept proof from the bucket before that release.
message-to-agent: |-
  Phase 6 is NOT finished: steps 1 and 2 are done, steps 3 to 5 are not, because its run was told not to commit. Phase 5's work was also still uncommitted.
  Remaining, in order: commit and push; run `just store-list` on the final pull-request head (the push happens under `notes`, so the hook stores no list, and the merge fails without one); merge once `ci-gate` passes; watch that the merge starts only #170's 52 Windows and 20 WSL2 entries plus this fix's own; then step 5 in its own pull request.
  Do not run step 5's removals before that merge: the pull request still needs the Git-note code.
  A stored list cannot be replaced, so store the pull request's list only when its head is final.
  Never store #170's list again: the current planner refuses that commit, because the companion suites it declares have changed.
source_files_during_phase_4:
  - .github/actions/setup-evidence-client/action.yml
  - .github/ci/schemas/contract.json
  - .github/workflows/_wsl-ci.yml
  - .github/workflows/ci.yml
  - .github/workflows/evidence-ingest.yml
  - ci-planner/cli/src/main.rs
  - ci-planner/cli/tests/l1/wiring.rs
  - ci-planner/lib/src/adapter/verification.rs
  - ci-planner/lib/src/lib.rs
  - ci-planner/lib/src/selection/anchors.rs
  - ci-planner/lib/src/selection/scope.rs
  - ci-planner/lib/src/tables/suite_registry.json
  - ci-planner/lib/tests/l1/adapter.rs
  - ci-planner/lib/tests/l1/main.rs
  - ci-planner/lib/tests/l1/policy.rs
  - ci-planner/lib/tests/l1/reference.rs
  - evidence-client/cli/src/main.rs
  - evidence-client/cli/src/maintenance.rs
  - evidence-client/cli/src/release.rs
  - evidence-client/cli/src/support.rs
  - evidence-client/cli/tests/l1/main.rs
  - evidence-client/lib/src/activation.rs
  - evidence-client/lib/src/anchors/evaluate.rs
  - evidence-client/lib/src/client.rs
  - evidence-client/lib/src/contracts.rs
  - evidence-client/lib/src/contracts/anchor_envelope.rs
  - evidence-client/lib/src/keys.rs
  - evidence-client/lib/src/lib.rs
  - evidence-client/lib/src/operator/inventory.rs
  - evidence-client/lib/src/plan_contract/fields.rs
  - evidence-client/lib/src/plan_contract/validate.rs
  - evidence-client/lib/src/promotion.rs
  - evidence-client/lib/src/qualification/plan.rs
  - evidence-client/lib/tests/l1/activation.rs
  - evidence-client/lib/tests/l1/certify_attempt.rs
  - evidence-client/lib/tests/l1/main.rs
  - evidence-client/lib/tests/l1/plan_contract.rs
  - evidence-client/lib/tests/l1/promotion.rs
  - just/ci-local.just
  - scripts/Cargo.toml
  - scripts/ci-push/tests/capture.rs
  - scripts/ci-push/tests/lists.rs
  - scripts/ci/evidence_client.py
  - scripts/ci/schema.py
  - scripts/ci/test_ci_local.py
  - scripts/ci/test_evidence_client.py
  - scripts/ci/test_release_path.py
  - scripts/ci/test_schema.py
  - scripts/ci/test_setup_evidence_client.py
  - tools/test-toolkit/tests/ci_workflow_contracts.rs
  - ci-planner/lib/src/start.rs
  - ci-planner/lib/tests/l1/start.rs
  - evidence-client/cli/src/open_work.rs
  - evidence-client/cli/tests/l1/open_work.rs
  - evidence-client/lib/src/open_work.rs
  - evidence-client/lib/tests/l1/open_work.rs
  - scripts/ci/start-list.sh
  - scripts/ci/store-list.sh
  - scripts/ci/test_start_list.py
docs_updated_during_phase_4:
  - .github/ci/README.md
  - ci-planner/docs/overview.md
  - docs/cicd/evidence-ingestion.md
  - docs/cicd/evidence.md
  - docs/cicd/schema-versions.md
  - docs/topics/ci-cd.md
  - evidence-client/README.md
  - evidence-client/docs/cli.md
  - evidence-client/docs/cutover.md
  - evidence-client/docs/hosted.md
  - evidence-client/docs/input-identity.md
  - evidence-client/docs/installation.md
  - evidence-client/docs/overview.md
  - evidence-client/docs/storage.md
docs_created_during_phase_4:
  - evidence-client/docs/open-work.md
skills_files_updated_during_phase_4:
  - .claude/skills/rust-devops/ci-cd.md
packages:
  - ci-planner
  - ci-planner-cli
  - evidence-client
  - evidence-client-cli
  - repo-deps
  - test-toolkit
source_files_during_phase_5:
  - .github/workflows/_area-ci.yml
  - .github/workflows/_package-ci.yml
  - .github/workflows/ci.yml
  - .github/workflows/evidence-ingest.yml
  - ci-planner/cli/src/main.rs
  - ci-planner/cli/tests/l1/prebuilt_smoke.rs
  - ci-planner/lib/src/adapter.rs
  - ci-planner/lib/src/admission.rs
  - ci-planner/lib/src/context.rs
  - ci-planner/lib/src/request.rs
  - ci-planner/lib/src/selection.rs
  - ci-planner/lib/src/selection/anchors.rs
  - ci-planner/lib/src/selection/readers.rs
  - ci-planner/lib/src/selection/schedule.rs
  - ci-planner/lib/src/selection/scope.rs
  - ci-planner/lib/src/start.rs
  - ci-planner/lib/src/tables.rs
  - ci-planner/lib/src/tables/suite_registry.json
  - ci-planner/lib/tests/l1/adapter.rs
  - ci-planner/lib/tests/l1/context.rs
  - ci-planner/lib/tests/l1/decisions.rs
  - ci-planner/lib/tests/l1/golden.rs
  - ci-planner/lib/tests/l1/policy.rs
  - ci-planner/lib/tests/l1/projection.rs
  - ci-planner/lib/tests/l1/reference.rs
  - ci-planner/lib/tests/l1/selection.rs
  - ci-planner/lib/tests/l1/test_code.rs
  - ci-planner/tests/fixtures/reference/blobs/07d323824841c956464a2503d6e7b4700d3e1b96ef8320ea6c796a7cc8920653
  - ci-planner/tests/fixtures/reference/blobs/1f5f0c9a2451a55402374558d53454bd4a9ee047cde7a41a5aeb3ba97cf5908f
  - ci-planner/tests/fixtures/reference/blobs/3756777ba87216fa306ce352944d6c9102f32d3c026adf432d4c5f503aee4d62
  - ci-planner/tests/fixtures/reference/blobs/7e122068429f6eecc780738935932dab3c4ffe6ff70ba49bb3a3c7b93f8cf583
  - ci-planner/tests/fixtures/reference/blobs/83fffaeb44eec4817e7a4405f0598290256eec2c768a1ee268f34173aa2d0b99
  - ci-planner/tests/fixtures/reference/blobs/b1b9bcc47b9497f1ce4b9978b711a6f3bb5d0bf7049b7b9ae83c8a32e91d2292
  - ci-planner/tests/fixtures/reference/capture.py
  - ci-planner/tests/fixtures/reference/cases/a816f1447-proven-push/case.json
  - ci-planner/tests/fixtures/reference/cases/a816f1447-proven-push/plan.json
  - ci-planner/tests/fixtures/reference/cases/a816f1447-proven-push/stdout.json
  - ci-planner/tests/fixtures/reference/cases/a816f1447-unproven-push/case.json
  - ci-planner/tests/fixtures/reference/cases/post-merge-full-recovery/case.json
  - ci-planner/tests/fixtures/reference/cases/push-darkmatter-proven/case.json
  - ci-planner/tests/fixtures/reference/cases/push-darkmatter-proven/plan.json
  - ci-planner/tests/fixtures/reference/cases/push-darkmatter-proven/stdout.json
  - ci-planner/tests/fixtures/reference/manifest.json
  - evidence-client/cli/src/actions.rs
  - evidence-client/cli/src/main.rs
  - evidence-client/cli/src/maintenance.rs
  - evidence-client/cli/src/reuse_actions.rs
  - evidence-client/cli/tests/l1/maintenance.rs
  - evidence-client/lib/src/actions_api.rs
  - evidence-client/lib/src/anchors.rs
  - evidence-client/lib/src/anchors/certify.rs
  - evidence-client/lib/src/anchors/historical.rs
  - evidence-client/lib/src/contracts/anchor_envelope.rs
  - evidence-client/lib/src/lib.rs
  - evidence-client/lib/src/reuse.rs
  - evidence-client/lib/tests/l1/anchors.rs
  - evidence-client/lib/tests/l1/differential.rs
  - evidence-client/lib/tests/l1/hosted.rs
  - evidence-client/lib/tests/l1/plan_contract.rs
  - evidence-client/tests/fixtures/differential/capture.py
  - evidence-client/tests/fixtures/differential/manifest.json
  - evidence-client/tests/fixtures/differential/python.json
  - evidence-client/tests/fixtures/differential/report.json
  - evidence-client/tests/fixtures/differential/tapes.json
  - justfile
  - scripts/Cargo.toml
  - scripts/ci-push.rs
  - scripts/ci-push/bucket.rs
  - scripts/ci-push/capture.rs
  - scripts/ci-push/evidence.rs
  - scripts/ci-push/mod.rs
  - scripts/ci-push/open_entries.rs
  - scripts/ci-push/review.rs
  - scripts/ci-push/tests/lists.rs
  - scripts/ci-push/tests/mod.rs
  - scripts/ci-push/tests/open_entries.rs
  - scripts/ci-push/tests/orchestration.rs
  - scripts/ci/open-entries.sh
  - scripts/ci/post_merge_report.py
  - scripts/ci/reuse_validation.py
  - scripts/ci/schema.py
  - scripts/ci/seed.py
  - scripts/ci/store-list.sh
  - scripts/ci/test_ci_local.py
  - scripts/ci/test_open_entries.py
  - scripts/ci/test_post_merge_report.py
  - scripts/ci/test_reuse_validation.py
  - scripts/ci/test_seed.py
  - tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_5:
  - .github/ci/README.md
  - .github/ci/schemas/README.md
  - CLAUDE.md
  - ci-planner/docs/operations.md
  - ci-planner/docs/overview.md
  - ci-planner/docs/plan-reuse.md
  - ci-planner/fixes/2026-12-27-better-test-reduction/plan.md
  - ci-planner/tests/fixtures/reference/README.md
  - docs/cicd/evidence-ingestion.md
  - docs/cicd/evidence.md
  - docs/cicd/release-planning.md
  - docs/cicd/schema-versions.md
  - docs/cicd/test-inputs.md
  - docs/topics/ci-cd.md
  - evidence-client/README.md
  - evidence-client/docs/anchors.md
  - evidence-client/docs/cli.md
  - evidence-client/docs/cutover.md
  - evidence-client/docs/differential.md
  - evidence-client/docs/hosted.md
  - evidence-client/docs/open-work.md
  - evidence-client/docs/operations.md
  - evidence-client/docs/overview.md
  - evidence-client/docs/plan-transport.md
  - evidence-client/docs/recording.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
  - .claude/skills/os/SKILL.md
  - .claude/skills/os/build-hosts.md
  - .claude/skills/os/ci-evidence.md
  - .claude/skills/os/ci-runners.md
  - .claude/skills/os/windows.md
  - .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_6:
  - .github/ci/evidence-authority.json
  - scripts/ci/store-list.sh
docs_updated_during_phase_6:
  - .github/ci/README.md
  - docs/cicd/evidence.md
  - docs/topics/ci-cd.md
  - evidence-client/docs/cutover.md
  - evidence-client/docs/open-work.md
docs_created_during_phase_6: []
skills_files_updated_during_phase_6: []
---

# Implementation Log for 2026-12-26-test-once (6 phases)

## Phase 4

GitHub now reads stored lists of tests and selects nothing itself, once the
evidence authority is `r2`. Nothing was committed.

- **Pull request:** `scripts/ci/start-list.sh pull_request` reads the head
  commit's list, starts its Linux and macOS entries, and leaves out what a stored
  pass closes. No list fails the job, naming `just store-list`.
- **Push to main:** `promote` runs `evidence-client open-work advance`, then
  `scope` runs `start-list.sh push`, which starts every entry of every landed
  list that is still open.
- **Builds** are derived from the started entries by `ci-planner start`.
- **Client:** built from the checkout until a release is pinned.

### Proof for each "Done when" row

| Row | Proof |
|---|---|
| #170's list, and its merge runs only that | `store-list.sh` in a clone at #170's head gave 22 packages on four systems. `start-list.sh push` over that list started 52 Windows and 20 WSL2 cells, 22 packages, 41 builds, no Linux |
| A one-test change runs one test per system | `open_work::selected_tests_stay_open_until_they_or_the_whole_suite_pass_on_that_tree`, `start::a_merge_starts_only_the_open_entries_of_its_list` |
| Stored Windows results start no Windows job | `open_work::a_merge_owes_only_the_systems_its_pull_request_did_not_test`, `start::nothing_open_starts_nothing` |
| A push from Linux leaves macOS to the pull request, one from a Mac does not | `test_a_pull_request_starts_the_linux_and_macos_entries_of_its_stored_list`, `test_stored_results_leave_out_what_they_close` |
| A failed Windows entry runs again; two quick merges leave nothing untested | `open_work::a_failed_entry_is_open_again_at_the_next_merge_that_does_not_touch_its_package`, `open_work::two_quick_merges_leave_nothing_untested_when_the_first_run_never_started` |
| No list fails and runs nothing | `test_a_request_with_no_stored_list_starts_nothing_and_names_the_command`, for a pull request and a push |
| Results added from a second machine | the same check of stored results: `test_stored_results_leave_out_what_they_close`, `open_work::a_pass_at_a_later_commit_closes_the_earlier_entry` |

The scripts ran with the real planner. The evidence client was a stub, and its
rules were tested in Rust against an in-memory bucket. No hosted run and no read
of the real bucket has happened.

### Checks

- `just test` on the four areas: ci-planner 991, and evidence-client, repo-deps,
  and test-toolkit 3,543, all passed. Four darkmatter tests that read the changed
  docs passed (14 run).
- Python suites of `scripts/ci` that cover the changed files passed.
- Clippy passed on all six packages. Tier coverage of ci-planner and
  evidence-client: none stranded. The workspace-wide `just check-tier-coverage`
  was stopped after ten minutes, and the workspace-wide `just lint` was not run,
  so only the changed packages were checked.
- Cross-OS, needed because the new CLI commands read and write files:
  `evidence-client-cli` passed on Linux (97), Windows (96), and WSL2 (97).
  `ci-planner` and `evidence-client` were not cross-checked.
- `actionlint` is not installed here. Workflows were parsed as YAML, their
  scripts checked with `bash -n`, and the two new scripts with `shellcheck`.

### Defects found on the way

- A plan of leftover work could have certified a system. `anchors certify` now
  blocks it.
- `start-list.sh` left an empty `scope.json` after a refusal. It removes it now.

## Phase 5

What the stored lists replace is gone, except the Git-note code that the
Phase 6 pull request still needs. Nothing was committed.

- **Removed:** `reuse_validation.py` and its receipt, the planner's
  `--full-recovery-anchors`, `--proven-event`, and `--whole-run-proof`, the
  client's `reuse check` and `reuse record`, `ci.yml`'s `publish-observations`
  job, and the unused selection report in `evidence-ingest.yml`.
- **After a merge under `notes`,** the scope step fails and starts nothing.
- **`just ci-seed`** runs `scripts/ci/open-entries.sh`, which reads what `main`
  owes, plans it, and hands the plan to `ci-push --open-entries`. That checks
  the stored results again, runs this machine's entries, and stores each result
  on `main`.
- **Kept until the switch:** the hook's and build machines' Git notes, their
  reader, and the scope step's own selection for a pull request. The plan's
  Phase 6 now has a step 5 that removes them.

### Requirement to test

| Requirement | Proof |
|---|---|
| No receipt excuses work after a merge | `ci_workflow_contracts::no_pull_request_run_excuses_work_after_the_merge` |
| A merge without the bucket starts nothing | `ci_workflow_contracts::a_scoped_request_without_the_bucket_starts_nothing`, `test_a_merge_under_notes_starts_nothing` |
| No GitHub job writes Git notes | `ci_workflow_contracts` (no job holds `contents: write`; 12 jobs) |
| The planner refuses the removed options | `selection::request_validation::options_that_claim_earlier_work_are_unknown` |
| Audit jobs are still recognized after the move | `AuditJobNameTests` in `test_post_merge_report.py` |
| A pass closes the entry on `main` and is not run again | `open_entries::a_passing_entry_is_stored_on_main_and_never_run_again` |
| A failure stays open until a pass replaces it | `open_entries::a_failed_entry_stays_open_until_a_pass_replaces_it` |
| Other systems' entries are not touched | `open_entries::another_systems_entries_are_neither_run_nor_stored` |
| A result that is not stored is a failure | `open_entries::a_pass_that_is_not_stored_is_a_failure` |
| A run that cannot count starts nothing | `open_entries::a_run_that_could_not_be_stored_on_main_starts_nothing`, `open_entries::a_machine_whose_results_would_prove_nothing_runs_nothing`, `open_entries::a_plan_that_is_not_of_open_entries_is_refused` |
| The hook still stores nothing for a push to `main` | `open_entries::a_push_to_main_still_withholds_its_results` |
| `just ci-seed`'s order, refusals, and `--plan` | `test_open_entries.py` (11 tests) |

`just ci-seed` ran only against stand-ins, because the authority is `notes`.
The tests of the removed code were deleted with it. Two planner reference cases
that only a proven run could produce were deleted too.

### Checks

- **Bracket 1:** `claudine blast-radius select-tests --base head` printed three
  filters, 200 tests; all passed.
- **Bracket 2, macOS:** ci-planner 981, evidence-client 1,541, repo-deps 1,353,
  and test-toolkit 662, all passed. Clippy passed on all six packages, and tier
  coverage of ci-planner, evidence-client, and tools found nothing stranded.
  Workspace-wide `just lint` and `just check-tier-coverage` were not run.
- **Bracket 3:** no dependent code to test. Of the public code of these packages,
  only the client's whole-run reuse was removed, and its users are tested above.
  Darkmatter's tests of the repository's own schemas and documents passed
  (41 of 41).
- **Python suites, macOS:** the nine that cover the changed scripts passed. One
  test of `test_cross_check.py`
  (`test_an_interrupted_leg_records_nothing_and_keeps_earlier_proof`) failed
  while nine suites ran at once and passed alone: load-sensitive.
- **Linux:** all six packages passed. Its `distribution` suite could not start,
  because the build machine has no `python3-venv`; it passed on macOS.
- **Windows:** all six packages passed. `test_open_entries.py`, run by hand there,
  found a defect (below) and passed after five fixes: two to the script and three
  to the test's stand-ins. That is more than the three rounds the task allows.
  `test_start_list.py` does not pass on Windows: its stand-ins need a Unix shell.
- **WSL2:** five packages passed. `repo-deps` never finished a whole leg, because
  the machine's disk filled every time. Its 1,353 Rust tests passed with
  `--mode native`, which builds once instead of twice. The disk then filled in
  the Python suites, so the 14 that cover this work were run by hand and passed. The other Python suites were not run on WSL2.
- `actionlint` is not installed here. Workflows were parsed as YAML and their
  128 scripts checked with `bash -n`; the new script passed `shellcheck`.

### Slow tests

Windows only, none added or changed here, none worked on. The clear one is
`workspace_audit::every_declared_source_input_is_spelled_by_a_declarer_l1_test`
(ci-planner): 14.4 s in the run, 16.0 s alone. Twelve others took 5.0 to 6.7 s in
the run and were not timed alone.

### Defects found on the way

- On Windows under Cygwin's Bash, `open-entries.sh` and `store-list.sh` gave
  Python paths it cannot open. Both now pass native paths. Only
  `open-entries.sh` was then tested to the end on Windows.

## Phase 6

Steps 1 and 2 came first, before any commit. [Steps 3 to 5](#steps-3-to-5) are
below.

### Done outside the repository

- **GitHub:** the four `EVIDENCE_R2_READ_*` repository secrets were added. All four
  `EVIDENCE_R2_*` secrets were set in `evidence-operator`: two were missing, and
  the two from 2026-11-20 were replaced so all four belong to the same Cloudflare
  key. Both keys listed the bucket successfully first. The metrics key was not added.
- **This Mac:** the writer key is installed as `writer.env`. The build machines did
  not get it.
- **Cloudflare R2:** #170's list is stored under its head `e9be55fdfd` and reads
  back byte for byte. Windows and WSL2 start at `58534ef5ac`, Linux at
  `829512cb91`. Run 52001493246 passed on Linux at that head, whose tree equals the
  merge's.

Before the list was stored, the real `ci-planner start` was given it as open work.
It started 22 packages: on Windows 22 unit suites, 22 lints, and 8 compile checks,
and on WSL2 20 unit suites (the other 2 are recorded gaps). Linux got nothing.

### How #170's list was made

`store-list.sh --repo` refused #170's commit: the planner requires a commit to
declare exactly the companion suites in its own compiled registry, and Phase 5
changed them. The list came from the current planner source built in a temporary
clone with only `suite_registry.json` taken from #170. The script's comment claimed
any older commit could be listed; it now states this limit.

### Changed in the repository

The authority file now says `r2`. It has no effect until it is on `main`. The docs
that called `notes` current were updated, and `open-work.md` now says every system
a push runs needs a starting point.

| Behavior | Test |
| --- | --- |
| The shipped authority file loads, and is read from the exact commit of main | `authority_http_pins_the_shipped_document_to_the_exact_main_commit` |
| A system with no starting point is an error | `open_work::a_system_without_a_starting_commit_is_an_error_never_every_package` |
| #170's stored list starts only its own entries | the real planner run above; no test was added |

### Tests

- **Bracket 1, macOS:** 200 selected tests passed (83 evidence-client, 117 ci-planner).
  Another 466 reached tests were over the budget; bracket 2 covers them.
- **Bracket 2, macOS:** all 4,537 Level 1 tests of `ci-planner`, `ci-planner-cli`,
  `evidence-client`, `evidence-client-cli`, `repo-deps`, and `test-toolkit` passed,
  none slow. The two Darkmatter tests that read the changed docs passed. Eight
  Python suites passed: `test_start_list`, `test_resolved_plan`,
  `test_open_entries`, `test_ci_local`, `test_evidence_cutover`,
  `test_evidence_retirement`, `test_permission_scope`, `test_evidence_client`.
- **Bracket 3** was skipped: this phase changed no Rust code.
- **Lint:** clean for all six packages.
- **Other systems:** `evidence-client`, the only package that compiles a file changed
  here, passed on Linux (1,448), Windows (1,446), and WSL2 (1,448), none slow. The
  other five were not rerun there; their last runs are Phase 5's, above.

**Slow, not worked on:** 12 tests of `test_ci_local.WorkflowScopeStepTests` took 5.3
to 9.2 s on macOS inside the suite. Four run alone took 15 to 22 s, class setup
included. Each runs the real scope step and planner over a full checkout. They
test the Git-note path that step 5 removes, so no attempt was made:
`a_calculated_selection_sets_up_the_toolchain_once_before_it`,
`a_pull_request_declares_every_deletion_to_the_planner`,
`a_crashing_verifier_retains_the_plan_and_reuses_nothing`,
`the_projection_on_an_evidence_hit_is_derived_from_the_written_plan`,
`a_verifier_printing_garbage_is_a_failure_not_evidence`,
`evidence_is_applied_to_the_selection_after_one_selection_run`,
`all_rejected_evidence_still_publishes_its_rejections`,
`accepted_evidence_is_reused_and_reported`,
`dispatch_ignores_published_validation_outcomes`,
`passing_cells_are_reused_and_failing_cells_are_retained`,
`a_pull_request_passes_no_blocking_evidence`,
`a_crashing_overlay_retains_the_plan_and_reuses_nothing`.

### Steps 3 to 5

[Lessons learned](lessons-learned.md) tells how the merges went. This section
records what changed in the code and what was decided.

**The switch (#171).** Merged at 12:25 PM Pacific on 2026-12-28 as `a60857738f`,
with an administrator bypass the author approved for that pull request only. The
one job that had not passed was `claudine-cli`'s Linux suite, stopped at its time
limit with no failure; the whole suite had passed on the Linux build machine.
Linux was then marked complete at `a60857738f` with `open-work start-at`, because
that result was not stored where CI could read it.

**Repairs after the switch (#172).**

| Defect | Repair |
| --- | --- |
| Copying results over after a merge exceeded the job's 30 minutes | It lists each pull request's results once instead of searching per planned cell |
| `claudine` prepared every schema location at each launch | Schema defaults are compiled on demand |
| One test named with a raw identifier (`r#…`) made the client refuse six packages' results | The client accepts raw identifiers |
| The L1 limit of 45 minutes, then 330 | 150 minutes, from measurements |

**The removal (step 5).** Nothing writes or reads evidence in Git notes any more.
Beyond what the plan listed, this removed `ci-planner notes-helper`, the cutover's
comparison of notes with the bucket, and `verify --migration-comparison`.

Decisions made on the way:

- **An authority document that says `notes` now behaves as `paused`.** It still
  parses, so old commits can be read. To turn R2 off, commit `paused`. This
  replaces the decision above that `notes` keeps pull requests working.
- **The client's first release is proved from the bucket**, by a client built from
  the checkout. This settles the bootstrap problem in the decisions above.
- **A hosted job whose client could not be set up records nothing.** The Python
  recorder used to cover that case. The cell stays open and runs again later.
- **Kept on purpose:** `evidence_report.py` still reads old notes for its history
  of test times, and `evidence-client migration` can still import and export them.

**Lost test coverage.** No test now runs the real hook binary for a follow-up push
that reuses a pass, or reruns a failed or changed cell. Unit tests cover those
decisions with a store in memory.

**WSL2 on GitHub.** In `main`'s run of 2026-12-26, 73 of 74 WSL2 jobs failed. For
23 the Linux build had reached its 3-hour limit before building their package. The
other 50 had their build and still ran no test, for two reasons: `ubuntu-latest`
had become Ubuntu 26.04 while the guest was still 24.04, so some binaries could
not load; and the verify step, run as root, left a directory the test user could
not write to. This pull request fixes those two. The fixes have not yet run on
GitHub.

**Windows short names.** GitHub's Windows machines reach the temporary folder
through a short name, and `claudine` then had two spellings for one file. It now
resolves its launch directory once at startup, as it already did elsewhere, so
`ctx.cwd` and `AGENT_CWD` show the long name on Windows. Three comparisons that a
linked folder could still confuse, on any system, now use the file's identity. The
whole `claudine-cli` suite was run on the Windows machine with such a folder:
8,154 of 8,155 passed, and the last one passes since its expectation was corrected.

**Results of a pull request merged at once.** GitHub empties a run's list of pull
requests when they close, so #172's results were refused after its quick merge. The
client now falls back to the run's head commit
(`a_run_whose_pull_request_already_merged_is_matched_by_its_head_commit`).

**Build machines.** `just cross-check` now stores a Linux or macOS machine's
result. It previously ran the suites and then recorded nothing.
