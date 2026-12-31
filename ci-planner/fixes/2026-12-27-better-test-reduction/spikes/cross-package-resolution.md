# Spike 5 — Cross-package resolution

**Prioritize trait and operator resolution.** Extending the search from three
steps to eight found one additional downstream test. It left six callers
unreported even though the analyzer returned a resolved test, no search gaps
and no coverage warnings for the affected symbols. A nonempty result is
insufficient evidence for narrowing shipped code.

## Controlled experiment

Two separate Rust crates model a provider and its downstream consumer. Each
of 17 consumer tests ran in its own process. Provider functions emitted
distinct markers on entry. The comparison asks which tests actually executed
each of seven functions. One test touched none of them. The markers recorded
16 function–test pairs, out of 119 possible pairs across seven independent
changes. The control below removes two tests.

For each provider body, the [driver](cross_observe.py) adds a side-effect-free
binding in a temporary checkout. The [probe](cross_probe.rs) calls
[`repository_facts`](../../../../tree-hugger/docs/repository-facts.md) with
Sniff's catalog and caching disabled. The observed tests ran on the baseline.
Only the static comparison gets the binding. This measures test discovery,
not whether a change breaks a test.

| Changed provider function | Observed downstream tests | Found at depth 3 | Found at depth 8 | What the search reported |
|---|---:|---:|---:|---|
| `direct` | 1 | 1 | 1 | Direct call resolved |
| `inner::original` | 2 | 2 | 2 | Public reexport and downstream import alias resolved |
| `private_value` | 1 | 1 | 1 | Resolved through a public wrapper at distance two |
| `deep` | 2 | 1 | 2 | Depth limit flagged at three. A four-step chain resolves at eight |
| `Score::value` | 5 | 1 | 1 | Qualified call resolved. No gap flagged |
| `Score::eq` | 3 | 1 | 1 | Qualified call resolved. No gap flagged |
| `Score::partial_cmp` | 2 | 0 | 0 | One helper identified only by name and left unsearched |

The six silent misses involved a generic trait bound, a trait object, a
method call, `<Score as Value>::value`, the `==` operator and an explicit
`.eq()` call. Two more misses for `>` and `.partial_cmp()` occurred on a
change with a reported gap. Flags apply to the changed function as a whole.
They do not diagnose every omitted caller.

| Depth | Matches | Extra | Flagged misses | Silent misses | Pairs retained by fallback | Misses after fallback | Pairs retained with trait guard | Misses with guard |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 3 | 7/16 | 0 | 3 | 6 | 40/119 | 6 | 72/119 | 0 |
| 8 | 8/16 | 0 | 2 | 6 | 25/119 | 6 | 57/119 | 0 |

The simulated fallback keeps every downstream test for an empty selection,
a nonzero search gap, a coverage limitation or a name-only test witness.
The additional guard widens every edit to a trait implementation in this
fixture. Both are hypothetical policies. The current CI planner keeps
production analysis advisory. The two-commit `snapshot::analyze` API still
operates within one package. These measurements apply to the repository
analysis API that Phase 2 proposes to reuse.

## Control — adding a passing test can remove other tests from the selection

Remove only the two tests that spell calls as `provider::Score::value` and
`provider::Score::eq`. Both methods now return **empty** results without
warnings. The same six callers execute, and the empty-selection fallback
protects all six. At depth three this control retains 64 of 105 pairs and
at depth eight it retains 51. Restoring the qualified tests changes both
results to **nonempty** with proof `Resolved`. The fallback stops protecting
the six callers. Resolution of one reference says nothing about completeness
of the rest.

Preserve this paired case as a regression check. Record whether dynamic,
generic and operator dispatch have been accounted for independently of
which callers were found. Until then, widen the affected consumer routes for
trait implementation changes. Retry deeper searches selectively when a depth
limit is reported. Increasing depth alone cannot address the silent misses.

## Reproduce

From the spike directory, run with Python 3, Git, the repository's Rust
toolchain and compatible local builds of Tree Hugger and Sniff.

```sh
python3 cross_observe.py
python3 cross_observe.py --without-qualified
```

The driver uses a disposable standalone repository with a synthetic Git
baseline. It prints per-symbol diagnostics and aggregate totals. The run used
rustc 1.98.1 and the same local Tree Hugger library as spike 3. The defaults
name those debug artifacts. Set `TREE_HUGGER_RLIB` and `SNIFF_RLIB` to paths
for matching builds if the filenames differ. The two libraries must share
the same Sniff build. The Rust fixture has no external dependencies.

This deliberately small example separates call forms and contains only
one dependency edge. It cannot estimate repository-wide savings, detect
all dispatch patterns, or establish that the proposed guard is sufficient
for production. Marker hits prove execution on these inputs. They do not
prove that every selected test would detect a regression.
