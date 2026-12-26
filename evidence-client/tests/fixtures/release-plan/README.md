# Release-readiness plan fixture

`plan.json` is a resolved plan written by the retired Python CI planner's
release mode (`scripts/ci/affected_scope.py --release-packages-file`) for
the request in `release-packages.json`. Rust code may read and evaluate it.
It must not add cells to it: the planner is the only thing that decides
which cells a release needs. Both files hold canonical bytes (sorted keys,
no whitespace). To read the plan, pretty-print it with
`python3 -m json.tool plan.json`.

## What the plan shows

The input is a small, made-up workspace, not the live repository, so the
fixture changes only when the planner's behavior changes. The workspace has
four packages, and the environment table schedules Windows and WSL2 only on
the nightly event:

| Package | Role in the fixture | Where it shows up in `plan.json` |
|---|---|---|
| `alpha-core` | release candidate; a library with L1 and tmux L2 tests | `release_scope.packages`, `packages[]`, and cells on all four environments |
| `beta-app` | unchanged consumer of `alpha-core` | `reverse_dependencies`, plus the `dependents` of `alpha-core`'s `ubuntu-latest` check cell. It has no record and no cell of its own |
| `delta-tool` | requested, but not enabled in `release-plz.toml` | `release_scope.ineligible_packages` only |
| `gamma-pending` | eligible but not requested | nowhere |

Windows and WSL2 cannot host tmux, so `alpha-core`'s L2 cells there are
governed capability gaps, listed in `policy_gaps`. Every environment owns at
least one cell, so `release_scope.environments_without_cells` is empty.

## Regenerate and check

These are historical tools: they need a checkout that still has the retired
Python planner and its suite (last present at revision `41df3cce5`).

```sh
python3 -I evidence-client/tests/fixtures/release-plan/capture.py           # rewrite both files
python3 -I evidence-client/tests/fixtures/release-plan/capture.py --check   # exit 1 and name files that differ
```

The workspace, the eligible set (`alpha-core` and `gamma-pending`, passed in
rather than read from `release-plz.toml`), and the request are defined by
`release_plan_fixture` in the retired `scripts/ci/test_affected_scope.py`,
whose `ReleasePlanTests.test_the_committed_fixture_is_what_the_planner_resolves`
failed when the committed bytes differed from what the planner resolved.
