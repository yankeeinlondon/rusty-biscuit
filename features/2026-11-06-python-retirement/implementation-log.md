---
spec: /Volumes/coding/rusty-biscuit/features/2026-11-06-python-retirement/spec.md
plan: /Volumes/coding/rusty-biscuit/features/2026-11-06-python-retirement/plan.md
implemented_by: claude/opus
started_phase: "1"
source_files_during_phase_1: []
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages: []
message_to_agent: |-
  Phase 1 stopped at its start-condition assertion and did no inventory or
  fixture work. Rerun Phase 1 from the start; do not begin Phase 2. The
  blocker: the five R2 evidence modules (scripts/ci/local_evidence.py,
  observation_notes.py, hosted_observations.py, reuse_validation.py,
  evidence_index.py) still exist. R2 staged their deletion as
  features/_completed/2026-11-13-r2-evidence/notes-cleanup.patch, which lands
  only after the author's production activation to r2 authority. That patch
  no longer applies cleanly. Before rerunning, check: all five files gone,
  with a deletion commit (git log --diff-filter=D); `python3
  scripts/ci/evidence_client.py authority` prints r2; and
  .github/ci/evidence-client-pin.json exists. scripts/ci/affected_scope.py is
  already gone (7c41cf20f). Use `scripts/ci/ci-planner.sh calc select --
  <paths>` for the scope check.
phase_result:
  phase: 1
  status: blocked
  reason: "Start condition 1 failed: 2026-11-13-r2-evidence has not deleted scripts/ci/{local_evidence,observation_notes,hosted_observations,reuse_validation,evidence_index}.py. Its deletion is staged as notes-cleanup.patch and held until production activation to r2 authority; the authority is currently 'paused' and no evidence-client pin exists. The spec and plan Rule 1 forbid working around this gap."
  prerequisite: "The author completes R2's production rollout (setup receipt, bootstrap release and evidence-client pin, cutover acceptance to r2 authority), then lands R2's refreshed notes-cleanup deletion of the five modules on main."
  completed_work:
    - "Recorded the start-condition assertions with evidence in the Phase 1 log: affected_scope.py, build_key.py, and test_inputs.py were deleted in 7c41cf20f; the Rust legacy WSL2 audit reader exists (anchors/certify.rs::legacy_audits_passed); the planner, OS failure-report, and release-process prerequisites are implemented; tools/evidence-store/ remains (needed before Phase 3 only)."
---

# Implementation Log for 2026-11-06-python-retirement (3 phases)

## Phase 1

### Result: BLOCKED at the start-condition check (2026-11-27)

Plan Rule 1 and the spec's *Start conditions* say Phase 1 opens with a
machine-checkable prerequisite assertion. A failed assertion is an unmet
external dependency: implementation stops and records which condition failed.
It must not work around the gap. One condition failed, so no inventory,
fixture capture, or caller edit was done, and no plan task was checked off.

Checked at the starting worktree: branch `feat/fuzz-infra-release`, HEAD
`23da7df11`, with about 206 uncommitted files from earlier work. This phase
changed none of them.

### Start-condition assertions

| # | Condition (spec *Start conditions*, plan Rule 1) | Result | Evidence |
| --- | --- | --- | --- |
| 1 | `2026-11-13-r2-evidence` Phase 8 deleted `scripts/ci/{local_evidence,observation_notes,hosted_observations,reuse_validation,evidence_index}.py` | **FAILED** | All five files exist. `git log --diff-filter=D` finds no deletion commit for any of them. |
| 1a | `evidence-client/` is in the workspace | met | The `evidence-client/` package area exists (lib and cli). |
| 1b | The Rust anchor certifier keeps the historical WSL2 audit lookup (ruling `audit-job-discovery-owner`) | met | `evidence-client/lib/src/anchors/certify.rs` has `count_audits` (line 442), and `legacy_audits_passed` (line 593) matches `coverage-audit` and `Check required results`. |
| 2 | `scripts/ci/affected_scope.py` is gone, and the canonical Rust planner is the only scope calculation | met | Deleted in `7c41cf20f` (2026-11-26, "feat(ci-planner): replace Python scope planning with Rust"), along with `build_key.py` and `test_inputs.py`. No workflow, Just file, hook, or `scripts/ci-push` source names `affected_scope.py`; the one mention left is the "retired" note in `.github/ci/schemas/README.md`. `2026-11-06-rust-ci-planner` is `implemented: true` with `completed_phase: 6` of 6. |
| 3 | The OS failure-report and release-process prerequisites have landed | met | `2026-11-06-os-failure-reports` and `2026-10-27-release-process` are both `implemented: true` (status `human-in-the-loop`). |
| 4 | R2 Phase 9 has deleted `tools/evidence-store/` | not required to start (ruling `start-before-r2-phase-9`); required before Phase 3 | `tools/evidence-store/` still exists. |

### Why condition 1 fails, and why it cannot be fixed here

R2 was re-planned from 9 phases to 7 and is now `implemented: true`. Its
Phase 6 did not delete the five modules. It staged the deletion as
`features/_completed/2026-11-13-r2-evidence/notes-cleanup.patch`, and the plan
says to hold it back: "The branch used for production bootstrap preserves the
notes-only inputs until the R2 activation receipt exists." The R2
*Production rollout after review* gives the order: author setup, bootstrap
release, pin, and cutover acceptance. All of these need production credentials
and protected dispatches that only the author can run.

The current state shows that activation has not happened:

- `python3 scripts/ci/evidence_client.py authority` prints `paused`, because
  `.github/ci/evidence-authority.json` is absent at the resolved main commit
  (HTTP 404).
- `.github/ci/evidence-client-pin.json` and `.github/ci/ci-planner-pin.json`
  do not exist.
- The five modules still have live callers outside their own tests (files
  under `.github`, `just`, `justfile`, `scripts/ci-push`, `scripts/*.sh`,
  `.githooks`, and `scripts/ci`): `local_evidence` 22, `observation_notes` 12,
  `hosted_observations` 9, `reuse_validation` 4, `evidence_index` 1.
- `git apply --check` of `notes-cleanup.patch` fails against this tree. The
  patch no longer applies to `.claude/skills/rust-devops/ci-cd.md`,
  `.github/ci/README.md`, or `.github/ci/schemas/README.md`, which have changed
  since it was written. Even if it applied, landing it before activation would
  break hosted CI and the pre-push hook, the outcome R2's own Phase 8 log
  warned about.

The spec forbids porting the evidence path or deleting its modules as a
workaround. R2 owns them, and their removal waits on production activation.
This is a prerequisite outside this repository, not work left in the checkout.

### What unblocks Phase 1

1. The author completes R2's *Production rollout after review*, steps 1–3:
   setup receipt, bootstrap release and evidence-client pin, and cutover
   acceptance to `r2` authority.
2. R2's notes cleanup lands on main: `notes-cleanup.patch` is refreshed
   against the current tree and applied after the activation receipt, so
   `git log --diff-filter=D` shows a deletion commit for each of the five
   modules.
3. Phase 1 is rerun from the start. Condition 4 (`tools/evidence-store/`
   deleted) must also hold before Phase 3's guard activation.

### Notes for the rerun

- The scope command in the phase prompt, `python3 scripts/ci/affected_scope.py`,
  no longer exists. Its replacement is the Rust planner's `select`, which
  `ci-planner/docs/overview.md` says takes the same flags:
  `scripts/ci/ci-planner.sh calc select <paths>`.
- The `.claude/skills/rust-devops/ci-cd.md` passage on affected scope still
  says `install.py` validates the planner pin. That is expected until this
  feature's Rule 11 replaces it with the shell installer.

### Gates

This phase changed only this log and the plan's frontmatter. The Rust planner
replaces the retired `affected_scope.py` as the scope calculator.

- This phase's files only:
  `scripts/ci/ci-planner.sh calc select -- features/2026-11-06-python-retirement/plan.md features/2026-11-06-python-retirement/implementation-log.md`
  gives `"packages": []` and `change_class: documentation`.
- The whole working tree, as the phase prompt specifies:
  `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs scripts/ci/ci-planner.sh calc select --`
  gives `change_class: package` and packages `ci-planner`, `ci-planner-cli`,
  `evidence-client`, `evidence-client-cli`, `repo-deps`, `test-toolkit`,
  `darkmatter`, `darkmatter-cli`. Every one of these comes from the roughly
  206 uncommitted files that were in the tree before this phase started. None
  is a change made here.

`just test` and `just lint` were not run. The phase stopped at its
prerequisite assertion, so it produced no code to verify. The packages the
full-tree run selects belong to earlier, uncommitted work, so running their
gates would not test anything this phase did. No cross-OS check was needed.
