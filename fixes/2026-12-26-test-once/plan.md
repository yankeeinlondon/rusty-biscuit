---
kind: plan
phase: 7
total-phases: 6
created: 2026-12-27
status: planned
spec: 2026-12-26-test-once/spec.md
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

# Plan: test once

Each phase leaves the branch passing, and is built and tested locally. Nothing
reaches `main` until Phase 6, because a merge before then still tests nearly
every package on Windows and WSL2.

## Approval

The author approved all of Phases 4 to 6 in advance on 2026-12-27. Do each step
when it is ready, without asking again, and report it afterward. This covers:

- committing, and pushing `feat/fuzz-infra-release`;
- adding the bucket's keys and settings to GitHub, and installing the writer key
  on the machines that push;
- writing lists and results to the bucket, `main`'s first list included;
- running tests and lints on the Linux, Windows, and WSL2 build machines;
- opening the pull request, changing the authority from `notes` to `r2`, and
  merging once `ci-gate` passes;
- after the merge, fixing forward, or setting the authority back to `notes` or
  `paused` if the merge starts more than the expected lists.

Approval does not replace a check. A failing test or `ci-gate` is fixed, never
bypassed, and each phase's proof must pass before the next phase starts. It covers
this plan only: publishing a release still needs the author.

## The design in four rules

1. **One list per commit.** The pushing machine writes the list for a commit to
   Cloudflare under that commit's ID. Everyone else reads it by commit.
2. **An entry is `{package, test type, tests}`, required on each system.** A
   system's own column says only what it can host: run, known gap, or, for
   WSL2's lint and compile checks, answered by Linux.
3. **An entry is closed on a system by a qualifying pass** for its inputs as
   they landed on `main`, or at any later commit of `main`. A later pull
   request that edits one test therefore does not reopen the whole suites
   earlier pull requests passed. An entry reopens only when its landed inputs
   differ from the tested ones, which needs another pull request to have
   merged first.
4. **Open work is derived, never recorded.** It is every entry of every list
   that landed since a system was last complete, less the closed ones. A
   failure, a canceled job, or a superseded run leaves an entry open with no
   bookkeeping. This reuses the stored per-system "last complete" commit
   (coverage anchors), without their fallback to every package.

## Phase 1: the same list for every system

_Owner: `ci-planner`._

- Plan all four systems on every pull request comparison, whatever the event.
  The event decides only which open entries a run starts.
- Replace the Linux-only constants in `ci-planner/lib/src/tables.rs`
  (`LINT_ENVIRONMENT`, `CHECK_ENVIRONMENT`, `DEPENDENTS_ENVIRONMENT`,
  `TEST_INPUT_ENVIRONMENT`) with the systems that can host each check, read
  from `.github/ci/environments.json` (`cargo_toolchain`, `archive_only`).
- Give WSL2's lint and compile checks the state "answered by Linux".
- Apply the same test selection to all four systems. Remove what restores whole
  suites after a merge: `reduced_packages`, `lint_packages`, `--proven-event`,
  `--whole-run-proof`, and the unnarrowed deferred cells.
- Keep repository-wide script checks (the archive-path guard, `sync-recipe`)
  once, on Linux. They test the repository, not a package on a system.
- Remove the credit of one system's lint for another (`native_lint`,
  `supplied_by`): each system now has its own.
- New plan version, its validators in Rust and Python, and the frozen contract.

**Proof:** #170 replayed gives 22 packages on each system. The worked example
gives `claudine-gen` the same one test on all four.

## Phase 2: Cloudflare accepts and answers quickly

_Owner: `evidence-client`._

- Record a normal Mac push: store results that are not on the list, and never
  let them close an entry. Test with a captured real push.
- Look up results by listing once, then fetching only matches in parallel.
- Write directly from any machine that holds the writer key. Without the key,
  say which one is missing and how to add it.
- Store and read a list by commit. Two different lists for one commit are an
  error that names both.
- Let a pass of selected tests qualify on another commit when its inputs are
  unchanged, as whole suites already do. Today it needs the exact same files.
- Correct the Cloudflare token named in `evidence-client/docs/operations.md`.

**Proof:** a live test against the bucket under a test prefix: a real push
stored, then read back in under 5 seconds.

## Phase 3: the push computes, runs, and stores the list

_Owner: `scripts/ci-push`, `just/ci-local.just`._

- The hook computes the list once, stores it, runs this system's open entries
  (now with lint and compile checks), and stores each result.
- A push whose list or results cannot be stored fails with the reason. It does
  not go out without a list.
- `just test-evidence` reads the stored list, or computes one for uncommitted
  work and says so. Remove its correction for narrowed Windows and WSL2 suites:
  the lists no longer differ.
- Keep "run a stored list's open entries here" callable by commit. Chained
  evidence needs only that plus a command, which follows this fix.

**Proof:** on a temporary repository, one push computes one list, and a second
push of the same commit runs nothing.

## Phase 4: GitHub reads the list and computes nothing

_Owner: `.github/workflows/ci.yml` and its helpers._

- A pull request reads the list for its head commit and starts the open Linux
  and macOS entries. No list fails at once, naming the command that makes one.
- A push to `main` finds each pull request that landed (the merge verification
  in `evidence-client promote` already does this), reads their lists, and
  starts the open Windows and WSL2 entries, plus any entry left open by an
  earlier run.
- Build only what the started entries need.
- Build `evidence-client` from the checkout until a release is pinned, as
  `ci-planner` already is.
- Remove planning from the `scope` and `promote` jobs. `mode: full` remains the
  only way to test everything.

**Proof:** workflow contract tests, plus the script behind each job run locally
against stored lists for every row of the spec's "Done when".

## Phase 5: remove what this replaces

- The whole-run receipt (`scripts/ci/reuse_validation.py`), evidence in Git
  notes, and the full-recovery path that plans every package.
- `just ci-seed` becomes "run the open entries of `main` on this machine".
- Update `docs/topics/ci-cd.md`, `docs/cicd/`, both packages' docs, the
  `rust-devops` and `os` skills, and `CLAUDE.md`.

**Proof:** the full local suites of every changed package on all four systems.

## Phase 6: switch on

Pre-approved: see [Approval](#approval).

1. [x] Add the bucket's read key to GitHub, and complete the writer settings in the
   `evidence-operator` environment.
2. [x] Store #170's 22 packages as `main`'s first open list, for Windows and WSL2.
   A push to `main` also runs Linux, so Linux needed a starting point too: #170's
   merge commit, whose exact files had passed there.
3. [ ] _(The authority file is changed in the working tree. The commit, push, and
   pull request are not done.)_ Open the pull request that carries this fix and changes the authority from
   `notes` to `r2`. The authority is read from `main`, so the first pull
   request still runs under the old rules; the merge is the first run under
   the new ones. The push happens under `notes`, so the hook stores no list:
   run `just store-list` on the final head before step 4, or the merge fails.
4. [ ] Merge it once `ci-gate` passes, and watch that merge. It must start only #170's list and this fix's own.
5. [ ] After that merge, in a pull request of its own, remove the evidence that
   stays in Git notes until the switch: the hook's note
   (`scripts/ci-push/evidence.rs`), the rigs' note (`scripts/cross-check.sh`),
   `scripts/ci/local_evidence.py`, `observation_notes.py`,
   `hosted_observations.py`, and the scope step's own selection for a pull
   request in `ci.yml` (`mode: full` keeps it). Phase 5 could not: step 3's pull
   request runs under `notes`, and the Mac's results reach it only that way.

## What #170 would have cost

Counted from its real plan: 22 packages, 8 with a compile check, 5 with
terminal tests, 1 with browser tests.

|                         | What ran             | Under this plan                                         |
| ----------------------- | -------------------- | ------------------------------------------------------- |
| Windows after the merge | 76 packages          | 22 packages: 22 unit suites, 22 lints, 8 compile checks |
| WSL2 after the merge    | 73 packages built    | 22 unit suites                                          |
| Linux after the merge   | builds for WSL2 only | the same, for 22 packages                               |

## Risks

- **Linux build disk and time.** WSL2's tests are still built on Linux. 22
  packages should fit where 73 did not; Phase 6 measures it.
- **Windows lint has never run in CI.** The first runs will report warnings
  nobody has seen. Run it on the Windows machine during Phase 1 and fix them
  before Phase 6.
- **The pushing machine does more**: lint and compile checks for every listed
  package, on top of its tests.
- **A missed test stays missed.** With no full rerun after a merge, a
  test-only change that breaks a test the search did not find is caught only
  when that package next changes.