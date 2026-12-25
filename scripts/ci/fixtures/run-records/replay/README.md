# Replayed scoped requests

Four offline records of one scoped `main` request (run 900 of
`yankeeinlondon/rusty-biscuit`), each one or two attempts. Two suites read the
same bytes:

- `evidence-client/lib/tests/l1/replay.rs` replays every attempt in order:
  ingestion (`collect_run`, `publish_collected`), then `validate_attempt` and
  `certify_attempt`. It then compares the anchors written for each
  environment with an expected table.
- `scripts/ci/test_post_merge_report.py` (`ReplayFixtureTests`,
  `ReplayExampleRecordTests`, `ReplayRaceTests`) proves the inputs are the
  generator's output. It writes each scenario's run record and checks the
  retry fence and the attempt-2 admission recheck against the same facts.

## Layout

| Path | What it is |
|---|---|
| `accepted-cells.json` | the two reused passes the plan overlays (`beta` L1 on Windows, `alpha` L1 on WSL2) |
| `resolved-plan.json` | the planner's `--plan-out` bytes: `../plan-push-full.json` with those passes applied |
| `<scenario>/history.json` | `main`'s commits (tree, parents) and `main`'s tip when each attempt completed |
| `<scenario>/github/run-attempt-<k>.json` | GitHub's `/actions/runs/900/attempts/<k>` once the attempt completed |
| `<scenario>/github/jobs-attempt-<k>.json` | that attempt's jobs, as `gh api --paginate --slurp` pages |
| `<scenario>/uploads/attempt-<k>/<artifact>/<member>` | every artifact attempt `k` uploaded; an attempt that uploaded nothing has no directory |
| `post-merge-record-<scenario>.json` | the `ci_post_merge_record` v1 the scenario's last attempt writes, as an example for downstream consumers; `pre-post-race` has none, because its last attempt admits nothing and `record write` exits 4 |

GitHub lists every attempt's uploads together, so a name that carries no
attempt (`status-*`, `build-status-*`) can appear once per attempt. Only its
`binding.json` says which attempt and job wrote it.

The Rust replay emits the producers' `observation-*`, `junit-*`, and
`completion-*` artifacts with `hosted::build_envelope`, from each uploaded
`status-*`. Their bytes depend only on the plan and the producer's attempt,
and the run record never reads them.

## Scenarios

Every scenario admits the plan's head `004f0dbd…` and certifies the four push
environments. "Writes" lists the anchors each attempt created or advanced.

| Scenario | Attempt 1 | Attempt 2 |
|---|---|---|
| `delayed-admission` | `main` moved from the pushed `1111…` to the plan's head while the request was queued. Writes: all four, at the admitted head, never the trigger. | — |
| `lost-runner-retry` | The Windows `alpha` L1 producer lost its runner. Writes: Linux, macOS, WSL2. Windows is blocked. | The retry reran the admission job, so every job ran again at the same head. Writes: Windows. The others are unchanged. |
| `pre-post-race` | As in `lost-runner-retry`. Writes: Linux, macOS, WSL2. | A push (`5555…`) landed after the retry's POST. The admission recheck failed as stale, every other job was skipped, and nothing was uploaded. The attempt is refused and writes nothing. |
| `partial-rerun` | `beta` L1 failed on WSL2. The replay injects a store failure on the Windows anchor write. Writes: Linux, macOS. | "Re-run failed jobs" reran that producer and `beta`'s audit, which failed before uploading `ci-results-beta-2`. `alpha`'s audit, slice, statuses, and builds are retained. Writes: Windows, from the retained outputs. WSL2 is blocked: the stale `ci-results-beta-1` never fills the missing slice. |

## Regenerating

The generator is `replay_files` in `scripts/ci/test_post_merge_report.py`. It
uses the real writers: `ci-planner apply --selection`, `build_admission`, and
`artifact_binding.write_binding`. After a contract change, run this from the
repository root and review the diff:

```bash
REPLAY_REGENERATE=1 python3 scripts/ci/test_post_merge_report.py \
    ReplayFixtureTests ReplayExampleRecordTests
```

Then run the same command without `REPLAY_REGENERATE`: a regenerating run
checks some files before it rewrites them. Without it the same tests compare the committed bytes with
the generator's output and fail on any difference. The overlaid plan comes
from:

```bash
bash scripts/ci/ci-planner.sh carried apply \
    --selection scripts/ci/fixtures/run-records/plan-push-full.json \
    --accepted-cells scripts/ci/fixtures/run-records/replay/accepted-cells.json \
    --resolved-plan --plan-out scripts/ci/fixtures/run-records/replay/resolved-plan.json
```

The area slices (`ci-results-<area>.json`, `coverage-proof.json`) are
synthesized in the `ci-rollup` shapes, as in the other run-record fixtures.
No tool produces them offline without a full rollup.
