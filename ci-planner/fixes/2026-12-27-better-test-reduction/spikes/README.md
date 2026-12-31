# What the five spikes mean for test reduction

**Proceed with formatting detection and per-package impact reporting.
Keep production test selection advisory.** The experiments found room for
more precise analysis and concrete cases where skipping tests would be unsafe.
They do not establish a percentage reduction in CI time.

## Decisions for the implementation plan

| Question | Finding | Recommendation |
|---|---|---|
| Can identical formatter output authorize reuse? | [Formatting](formatting-equivalence.md) found three pairs with identical canonical output and different runtime values. | Use explicit Rust syntax rules. Check raw text and location consumers independently for both scheduling and evidence. |
| Is it worth analyzing small changes when PRs are large? | [History](historical-blast-radius.md) found a small package change inside 57 of 63 large PRs. | Evaluate each package independently and widen only where the uncertainty applies. Preserve cross-package edges. |
| Should we raise the default search depth from three to eight? | [Per-test coverage](symbol-test-completeness.md) found twice as many observed relationships at eight steps, yet the fallback still retained 119 of 127 possible pairs. | Keep three for now. Measure which uncertainty causes force a wider selection before spending more time on deeper searches. |

### Formatting

The two simple parser comparisons each recognized 25 of 221 rewritten
files as equivalent. Another 85 differed only in commas in the flattened
token comparison. This makes optional separators a promising first rule,
provided it distinguishes ordinary lists from tuples and macro inputs.
A user-defined `vec!` changed its output when a comma disappeared.

Keep the four executable controls as paired tests of the plan and evidence
identity. A successful normalization must never suppress a check whose
observable input changed. Report unsupported rewrites separately so the
remaining cost of a formatting pass is visible.

### Historical scope

Of 120 merges, only 17 changed one to three Rust paths across the whole PR.
Counting each affected manifest directory once per PR instead, 376 of 780
observations had that size. Of those 376, 156 touched only paths under
`tests/`. Some already benefit from test-only selection. The remaining 220
are a useful sampling frame for production analysis, subject to verifying
that shipped code actually changed. Manifest paths approximate ownership
and exclude downstream packages with no edits.

The separate symbol probe targeted the largest changed owner in 24 PRs.
Four exceeded the local 30-second limit. All 20 completed searches found
tests, yet 16 left at least one gap. All four without flags touched Rust
only under `tests/`. A nonempty test list is a poor criterion for narrowing.
The next replay should also sample small edits within large PRs.

### Coverage

For each of 26 possible single-function edits, the probe asked which
tests in its isolated module executed that function. Across four modules
this produced 127 possible function/test pairs. LLVM observed 92. At depth
three, the raw search found 37 of those 92. Widening uncertain or empty
results retained all 92 and omitted just eight of the 127 possible pairs.
Those eight are hypothetical avoided executions across separate edits.
They cannot be interpreted as eight unique tests or a workspace savings rate.

The next comparison should join each candidate with the reason it widened
and the eventual test selection. Track failures outside the proposal,
unobserved tests, and elapsed time independently. Include full package
builds and downstream integration tests before proposing enforcement.
These local experiments did not exercise that boundary.

## Follow-up decisions

### Spike 4 — Reuse normalized syntax across pushes

The [identity experiment](identity-performance.md) supports persistent
reuse for repeated local pushes. With 2,125 Rust paths, starting empty
took 5.38 seconds. A fresh process primed only with the oldest revision
processed the unseen head in 0.34 seconds. Only 49 paths missed the cache.
An independent repeat took 7.03 seconds cold and 0.62 seconds with the
oldest revision cached. It also parsed just 49 files. Both runs produced
identical results across cache modes within each run. These measurements
cover the isolated prototype. A fresh runner still pays the initial cost.

Share a per-process map first. Test persistent reuse against the
[current L1 baseline](baseline-v2.md) before choosing storage. Cache
only the file-local digest by Git blob and normalization version. Decide
whether each consumer requires raw bytes on each evaluation. Missing,
incompatible or damaged entries must lead to recomputation. Verify that
disabling caching yields identical decisions.

### Spike 5 — Require stronger evidence for trait implementations

The [downstream fixture](cross-package-resolution.md) found six observed
relationships that the search missed **without reporting a gap**, even
though it found other valid calls to the same methods. This differs from
the four isolated modules in spike 3. Increasing depth from three to eight
recovered a deeper call chain and left all six silent misses in place.

For the advisory proposal, widen affected consumers of a changed trait
implementation until the analyzer can account for implicit operators,
generic calls and dynamic dispatch. Keep explicit matches for explanation.
Test the case where a qualified call is found alongside unresolved calls.
In the fixture, this additional fallback retained every observed relationship.
It remains unproven across arbitrary packages.

The [two extracted consumer checks](downstream-examples.md) also failed
after a body-only edit compiled successfully. Trace behavioral consumers
even when an exported signature stays the same.

## Reproduction

Each linked report describes its inputs and commands. The probes operate
on pinned Git data, temporary copies and local Rust libraries. The historical
sample and the coverage experiment answer different questions. Multiplying
their percentages would give a misleading estimate of savings.
