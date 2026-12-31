# Spike 4 baseline — Current L1 identity costs

The existing release build of `ci-planner notes-helper` answered 380
package-level L1 requests across five commits in **4.718 seconds**. Repeating
the same requests in that process took **1.770 seconds**. Every answer
contained a proved identity and every repeat matched.

| Commit, newest first | First pass (s) | Repeat (s) |
|---|---:|---:|
| `1c537b5e7f` | 1.651 | 0.360 |
| `5dccc3d796` | 0.771 | 0.365 |
| `b7c7418475` | 0.771 | 0.362 |
| `9e200bfa22` | 0.750 | 0.342 |
| `ec41d718aa` | 0.775 | 0.341 |

In a separate process for just the newest commit, the two passes took
1.600 and 0.348 seconds. The first identity alone took 0.909 seconds on
the initial pass. The operating system's filesystem cache remained in use.

## What the measurement includes

The [driver](baseline_v2.py) selected the workspace once and took the input
paths for the 76 packages with executing L1 cells. It sent one request per
package and revision using those same paths, asking the helper to compute
refinements for the requested commit. This isolates a fixed workload. It
does not reconstruct the work each PR actually required.

Elapsed time includes the helper protocol, route indexing, recipe handling,
Git reads and hashing. It excludes selecting the plan, fetching evidence and
running tests. The current [identity implementation](../../../../evidence-client/lib/src/git_inputs/identity.rs)
caches revision data for up to 32 root trees in the process. Repeated visits
to one tree and sharing unchanged blobs between different trees are separate
opportunities.

The [normalization experiment](identity-performance.md) uses a smaller set
of paths and the simpler path identity API. Compare cache strategies within
that experiment. Subtracting these L1 timings from those path timings would
mix different workloads. Benchmark the integrated gate implementation on
this same request sequence before estimating end-to-end overhead.

## Reproduce

Run from `ci-planner/` with a compatible v2 planner release build. Set
`CI_PLANNER` to its absolute path if it is outside `target/release`.
The measured local binary had SHA-256
`2f6c2281724429842aba344c12f140c3533cf0d9c5de7c6eaad322aaccbec2c5`.
The planner reads the local workspace for the package list. Changes there
can alter the sample. The helper reads the pinned Git objects.

```sh
probe=fixes/2026-12-27-better-test-reduction/spikes/baseline_v2.py
python3 "$probe"
python3 "$probe" $(git rev-list --first-parent --max-count=5 1c537b5e7)
```
