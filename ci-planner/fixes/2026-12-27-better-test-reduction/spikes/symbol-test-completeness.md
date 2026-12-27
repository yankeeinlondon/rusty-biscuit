# Spike 3 — Can symbol matching find the tests that actually run a function?

**Keep production selection advisory.** At the planner's depth of three,
Tree Hugger found 37 of 92 observed function–test pairs. Every miss came
with an uncertainty flag. Treating every uncertain or empty selection as a
request for the entire module recovered all observed pairs but saved only
eight of 127 possible test executions (6.3%) in this small sample.

## Results

Each row combines 26 independent changes, one function body at a time.
One pair means one test for one changed function. A test that executed two
functions counts in both experiments. The 21 tests themselves ran once each.

| Reference depth | Selected pairs | Observed pairs found | Recall | Extra pairs | Precision | Selected with fallback | Remaining misses |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | 23 | 23/92 | 25.0% | 0 | 100% | 119/127 | 0 |
| 3 | 37 | 37/92 | 40.2% | 0 | 100% | 119/127 | 0 |
| 8 | 79 | 74/92 | 80.4% | 5 | 93.7% | 119/127 | 0 |

Precision and recall compare the raw predictions with observed execution.
The fallback columns simulate a conservative policy for these isolated
modules. They do not measure a CI plan or predict runner time.

- In [Claudine's version parser](../../../../claudine/lib/src/signals/version.rs),
  LLVM recorded four tests executing `Ord::cmp`. At depth three, only
  `missing_segments_compare_as_zero` was selected. It calls `.cmp()`
  explicitly. Comparisons such as `>` and `<` in other tests also reached
  the function. Tree Hugger reported `NameOnly`, `UnfollowedNameOnlyHelper`
  and `UncertainCaller`. A nonempty selection alone would have missed three
  callers.
- In [the shell scanner](../../../../evidence-client/lib/src/git_inputs/just/shell.rs),
  `scan_contexts` reached one of four observed tests at depth three with
  `UnexpandedHelper`. At depth eight the analysis recovered more paths but
  also selected tests for branches they did not exercise. For example, two
  tests selected for `names_just` never entered it in this run.
- The eight saved executions came from two functions. Claudine's
  `estimate_system_prompt_tokens` reached two of five tests, and
  `admits` reached two of seven. No other function in this sample reduced
  the fallback total.

Focus first on trait dispatch and the reason each unresolved helper stops
the search. Increasing the global depth alone recovered more runtime edges
without saving further work under this fallback. Retain per-change reasons
and distinguish an unexplained miss from a flagged partial result.

## How the comparison worked

At revision `5dccc3d796`, four self-contained Rust modules had inline tests
and could compile independently using only the standard library.

| Source under the package's `lib/src` | Functions | Tests |
|---|---:|---:|
| Claudine `render/prompt/tokens.rs` | 2 | 5 |
| Claudine `signals/version.rs` | 6 | 7 |
| Darkmatter `style/warning.rs` | 3 | 5 |
| Evidence client `git_inputs/just/shell.rs` | 15 | 4 |

The [driver](observe_coverage.py) reads each file from Git into a temporary
library as `mod sample`. It compiles that library with Rust coverage
instrumentation and starts each exact test in its own process. LLVM exports
function counts for each profile. A positive count at the production
function's declaration line establishes an observed pair. Each sampled
function starts on its own line. The driver checks that each test passed.

For each production function the driver inserts `let _probe = 1;` in the
synthetic base body and leaves the head identical to the profiled source.
The [probe](coverage_probe.rs) calls Tree Hugger's `snapshot::analyze` on
these two in-memory views. The driver verifies the returned declaration
and checks that every selected name exists in the runtime listing.

## Reproduce

Run from `ci-planner/` with Python 3, Git, the pinned Rust toolchain,
its LLVM tools and a compatible debug Tree Hugger library built with Rust
support. The experiment used rustc 1.98.1 on Apple silicon and the existing
`libtree_hugger-1608a32dcda29c28.rlib`. The driver defaults to the newest
local debug build. Set `TREE_HUGGER_RLIB` to the path of the desired library
if multiple builds exist. A fresh build can change the predictions.

```sh
python3 fixes/2026-12-27-better-test-reduction/spikes/observe_coverage.py > /tmp/symbol-test-pairs.tsv
```

The TSV lists missed and additional test names per change. The driver writes
the library path and totals for each depth to standard error.

## Limits

This is a purposive sample of small modules. It drops other package code,
integration tests, downstream callers and feature combinations. Modules
with many functions relative to tests carry more weight. The artificial
edits exercise body discovery, not failures, signature changes or deletion.
Execution shows that a test entered a function on these inputs. It cannot
prove what a changed function would affect on other inputs, or that an
unexecuted branch is safe to omit. Zero silent misses here is insufficient
evidence to promote a rule. Validate larger package graphs and real failures
before changing required coverage.
