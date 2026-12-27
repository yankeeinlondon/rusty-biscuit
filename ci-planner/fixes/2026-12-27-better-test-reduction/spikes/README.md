# What the three spikes mean for test reduction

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

## Reproduction

Each linked report describes its inputs and commands. The probes operate
on pinned Git data, temporary copies and local Rust libraries. The historical
sample and the coverage experiment answer different questions. Multiplying
their percentages would give a misleading estimate of savings.
