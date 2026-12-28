# Spike 2 — How local are merged Rust changes?

**Analyze each package independently before widening scope.** In 57 of the
63 broad PRs, at least one package had just one to three changed Rust paths.
Those small edits merit analysis even when another package in the same PR
requires its full suite. Preserve cross-package effects when combining the
results. The sample provides no defensible percentage of CI time saved.

## Scope of 120 merged pull requests

The sample starts at local `main` commit `829512cb91` and follows the most
recent 120 first-parent merges, August 10 through December 26, 2026. Each
merge subject identified a PR. Comparing the first parent with the merge
captures what landed, including conflict resolution. This omits intermediate
pushes and abandoned PRs.

| Changed Rust paths per PR | PRs | Median Rust paths | Median owners | Owner and PR pairs | Pairs with 1–3 Rust paths | PRs with such a pair |
|---|---:|---:|---:|---:|---:|---:|
| 0 | 19 | 0 | 0 | 0 | 0 | 0 |
| 1–3 | 17 | 1 | 1 | 23 | 23 | 17 |
| 4–15 | 21 | 9 | 3 | 68 | 50 | 18 |
| 16+ | 63 | 124 | 10 | 689 | 303 | 57 |
| All | 120 | | | 780 | 376 | 92 |

The same package in three PRs contributes three observations. **376 of
780 observations (48.2%)** contained at most three Rust paths. Of these,
156 had Rust edits only under a `tests/` directory. Some of that opportunity
already belongs to test-only narrowing. The remaining 220 can include inline
tests, examples and fixtures. The path count cannot distinguish them from
shipped code or tell whether a file was only formatted.

An owner here is the closest ancestor with a non-root `Cargo.toml` at the
merge, a proxy that can include nested fixtures and exclude removed
packages. Of 16,958 changed Rust paths, 88 had no matching owner and were
excluded from the package counts. Renames count both paths. This census
omits downstream-only packages, non-Rust triggers, CI policy and evidence.

## What Tree Hugger found

For each nonempty size group, take eight evenly spaced PRs in reverse
chronological order, at the midpoint of each eighth. Select the owner with
the most Rust edits per PR, breaking ties alphabetically. This deliberately
stresses the largest direct change in each PR. It overrepresents small PRs
and does not estimate how often all packages could narrow.

The [probe](historical_probe.rs) passes committed package files to
`snapshot::analyze` at depth three. It deduplicates reached tests across
changes. Inventory counts are static test placements, including conditional
or unplaced entries. Generated cases may be absent. The inventory and
reached counts cannot stand in for executed tests.

| PR size | Finished | Declaration changes | Reached / inventory | Any empty change | Any uncertain change | Snapshot limits or errors | No flags |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1–3 | 8/8 | 18 | 69 / 24,860 | 2 | 3 | 2 | 4 |
| 4–15 | 8/8 | 311 | 748 / 23,614 | 6 | 6 | 3 | 0 |
| 16+ | 4/8 | 4,866 | 2,826 / 5,719 | 4 | 4 | 1 | 0 |

The first two numeric totals after “Finished” sum over completed snapshots.
The final four columns count completed probes. Flags overlap. All 20
completed probes reached at least one test. Twelve had individual changes
that reached none, and **16 of 20** had at least one flag. The other four
(PRs #116, #89, #77 and #55) changed Rust paths exclusively under
`tests/`. No flags does not prove completeness. The largest-owner probes
for #163, #146, #127 and #109 timed out. Their results remain unknown.

For example, PR #152 changed two Rust paths in `darkmatter/lib`. Tree
Hugger reached 32 of 10,489 inventory entries. Two of four change records
reached no test, and one had uncertain callers. Using only the 32 would
silently drop unresolved work. In PR #138, the `worktree/lib` probe reached
757 of 852 entries, with 1,716 of 3,240 change records reaching no test.
Even a long list can leave many changes unexplained.

## Decision for the planner

Keep shipped-code proposals advisory. Record gaps per change and package,
including depth limits and unobserved tests. For the next replay, sample
small edits inside broad PRs and compare the union of required work with
the same resolved plan after independent inputs and fallbacks. Link the
results to observed failures and runner timings. This spike compares
historical source snapshots locally. It cannot determine skipped binaries,
CI cells, missed failures or runner savings without that additional evidence.

## Reproduce

From `ci-planner/`, run the [sampler](historical_sample.py) without an
argument for the census and sample list. To repeat the symbol analysis,
use an existing local Rust-enabled Tree Hugger library and matching Rust
compiler. This run used the December 27 debug artifact
`libtree_hugger-e735cad6400e70df.rlib` and Rust 1.98.1. The artifact suffix
varies by build.

```sh
spikes=fixes/2026-12-27-better-test-reduction/spikes
python3 "$spikes/historical_sample.py"
deps=../target/debug/deps
probe_dir=$(mktemp -d)
rustc --edition 2024 -L dependency="$deps" \
  --extern tree_hugger="$deps/libtree_hugger-e735cad6400e70df.rlib" \
  "$spikes/historical_probe.rs" -o "$probe_dir/probe"
python3 "$spikes/historical_sample.py" "$probe_dir/probe"
```

The sampler reads regular Git blobs under the selected manifest directory
at each revision. It does not build historical code. A 30-second limit per
probe bounds this experiment. Timeouts can vary by machine and load and do
not measure the planner's own budget. Raw rows report declaration changes
(`symbols`), change records with zero tests (`empty`), change records with
uncertainty (`uncertain`), and snapshot limits plus errors (`limits`).
