---
kind: log
feature: 2026-11-06-publish-more-channels
implementation_1: "2026-11-25T12:13:39-08:00"
---

# Log: Publish More Channels

## Implementation of Review Findings #1

> **started at:** 2026-11-25T12:13:39-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-06-publish-more-channels/review-1.md'
- this is iteration 1 of the review-to-implement cycle
- review frontmatter `implemented` confirmed `false` before repairs began
- one parent finding (R1-F1, medium); no `human_in_the_loop` items, no blockers, no recurrence list

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R1-F1   | Registry authorization ignores a newly set prerelease flag | fixed | every child row below is fixed or clean; 5 new test cases fail without the repair and pass with it |
| R1-F1.1 | `select_release` (npm, uv): Release already flagged before preflight → refuse | clean | `scripts/ci/distribution.py` `select_release` passes the fetched `release.prerelease` to `require_registry_stable`; review's reproduction refused both channels; existing preflight tests pass |
| R1-F1.2 | `Selection.from_json` (npm, uv): saved flag `true` → refuse; `false` control accepts | clean | validates only the saved record, with no fetched Release to compare; existing `AuthorizeWriteTests.test_refusals` (`selection: prerelease`) and publisher refusal tests pass |
| R1-F1.3 | `check_release_identity` → `authorize_write` (npm, uv): fresh flag `true`, saved `false` → refuse | fixed | `authorize_write` now runs `require_registry_stable` on the fetched `state.prerelease` before the rollout gate; `test_a_release_marked_prerelease_after_preflight_refuses_every_registry` (npm and uv subtests: stable control accepted, late flag refused with `release {tag}: prerelease`, no supporting-run reads) |
| R1-F1.3a | archive channels through the same guard: late flag → still permitted (prerelease handling kept) | fixed | `test_a_late_prerelease_flag_still_permits_an_archive_write`: `brew` alone authorized; `brew`+`npm` refused |
| R1-F1.4 | `registry_publish.publish_npm` with real shared guard: late flag → no publish call, refusal receipt | fixed | `PublishTests.test_a_release_marked_prerelease_before_the_write_is_never_published`: stable control exit 0 `complete`, one publish, two authorizations; late flag exit 2 `failed`, route `None`, file `missing`, zero npm publishes |
| R1-F1.5 | `registry_publish.prepare_pypi` with real shared guard: late flag → refuse, empty stage | fixed | `PypiPublishTests.test_a_release_marked_prerelease_before_staging_leaves_the_stage_empty`: stable control plan `publish` with 4 staged wheels; late flag exit 2, plan `failed`, nothing staged, stage directory empty |
| R1-F1.6 | GitHub Release reader and `FixtureForge.release`: boolean preserved, malformed refused | clean | review's matrix: both readers preserve `true`/`false` and refuse absent/null/wrong-type with a location; reader unchanged; the new tests consume the parsed `ReleaseState.prerelease` |
| R1-F1.7 | sweep: `verify-select` stability check passes literal `False` | clean | a nonpublishing verification selection has no GitHub Release (`publishable: false`; every writer refuses it), so there is no Release flag to read |
| R1-F1.8 | sweep: publisher pre-checks on `selection.prerelease` (`publish_npm`, `_pypi_inputs`) | clean | saved-flag early refusals before any registry read; each publisher then calls `authorize()` before planning and before the write, which now checks the fresh flag (R1-F1.4/5) |
| R1-F1.9 | sweep: GitHub asset upload's `check_release_identity` | clean | archive channels accept prereleases by design (spec restricts stable-only to registry channels); unchanged |
| R1-F1.10 | sweep: `gather_facts` Release fetch | clean | the fetched Release becomes preflight's `release`, which `select_release` checks (R1-F1.1) |

### Work

- orchestration note: the finding is a one-line repair at one shared guard, so it was implemented directly rather than through a subagent; no subagents ran
- starting the work on 'R1-F1: Registry authorization ignores a newly set prerelease flag' at 12:14:30
        - defect class: a publication decision validates a saved eligibility flag while ignoring the value it has just fetched fresh for the same decision
        - swept every `require_registry_stable` call and every `forge.release(...)` fetch in `scripts/ci/distribution.py` and `scripts/distribution/registry_publish.py` (rows R1-F1.1–R1-F1.10); only `authorize_write` discarded a fetched flag
        - repair: `authorize_write` repeats `require_registry_stable` against the fetched `ReleaseState.prerelease`, located at `release {tag}: prerelease`, before the rollout gate; saved-flag check retained
        - tests: two `AuthorizeWriteTests` cases in `scripts/ci/test_distribution.py`; a `SharedGuard` helper in `scripts/distribution/test_registry_publish.py` that wires the real `authorize_write` (with `test_distribution`'s approved bh fixtures) into both publishers and flips the Release flag after the planning check
        - confirmed load-bearing: with the new check disabled, all 5 new cases fail (`FAILED (failures=5)`); with it, they pass
        - docs: `docs/distribution.md` (approval section) and the `distribution.py` module docstring and `authorize_write` docstring now say the flag is rechecked at each registry write
- work completed for 'R1-F1: Registry authorization ignores a newly set prerelease flag' at 12:18:30

### Completion Report

- **outcome: complete**; elapsed about 6 minutes (12:13:39 → 12:19)
- parent findings: total 1 = fixed 1 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- instance rows: 5 fixed (R1-F1.3, R1-F1.3a, R1-F1.4, R1-F1.5, parent), 7 clean (R1-F1.1, .2, .6, .7, .8, .9, .10); no open rows
- no `human_review_items` added; no decisions needed beyond the review's recommended repair
- changed files
        - `scripts/ci/distribution.py` — fresh Release flag check in `authorize_write`; docstrings
        - `scripts/ci/test_distribution.py` — late-flag and archive-control tests (R1-F1.3, R1-F1.3a)
        - `scripts/distribution/test_registry_publish.py` — `SharedGuard`; npm and PyPI boundary tests (R1-F1.4, R1-F1.5)
        - `docs/distribution.md` — recheck behavior documented
- verification
        - `just distribution-check`: 740 Python tests OK in 34.1 s (736 before + 4 new methods); 14/14 Rust `distribution_*` workflow checks passed in 0.092 s (longest 0.073 s)
        - focused run (`AuthorizeWriteTests`, `PublishTests`, `PypiPublishTests`): 44 tests OK in 1.05 s, so no new test approaches the 5 s limit
        - negative control: new check disabled → 5 failures, restored
        - `py_compile` of the three changed Python files passed; there is no Python lint recipe, and no Rust source changed, so no workspace `just lint`/`just test` run was required
        - no cross-OS check: pure-Python logic with no path or OS-specific behavior
