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
message-to-agent: |-
  Do not remove the `notes` route of ci.yml's scope step (`select_from_checkout`) or `reuse_validation.py` before the authority switches: the Phase 6 pull request itself runs under `notes`. `mode: full` also uses that function.
  Now unused on the hosted path and safe to look at: `ci-pristine-selection` ingestion and the "Report the shared selection handoff" step of evidence-ingest.yml, `plan candidates` and `resolve --candidates`, `anchors read`, and anchor certification (release still needs the attempt validation `certify` does).
  Docs that still describe those: evidence-client/docs/{anchors,hosted,operations}.md, ci-planner/docs/{operations,plan-reuse}.md, docs/cicd/evidence-ingestion.md ("Certify each environment").
  Not yet exercised: the real client against the real bucket from a hosted job. The script tests stub it.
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
