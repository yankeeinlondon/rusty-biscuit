# How change-aware scope reduces CI testing

On December 27, 2026, the recorded pull request replay for
`2026-12-25-change-aware-scope` went from **29 executing cells to 21, a 27.6%
reduction**. Several remaining cells also ran substantially less work. For
example, `claudine-gen` went from both L1 and L2 suites on Linux and macOS to
one L1 test on each system, plus Linux lint.

This is the baseline at completion of that spec. It describes one replay.
We have yet to measure the effect on runner minutes, PR completion time, or
total cost across PRs and their subsequent merges.

## What the replay saved

The example came from `fix/schematic-improvements` (`58534ef5a..23bf50dd0`).
It changed tests, Just recipes, documentation, prompts, and a maintenance
script. No shipped library or binary changed. A cell is one requirement for
a package, environment, and gate. Multiple cells can share a CI job.

| Requirement | Before | After | Reduction |
|---|---:|---:|---:|
| All required cells | 32 | 21 | 34.4% |
| Executing cells | 29 | 21 | 27.6% |
| L1 | 16 | 13 | 18.8% |
| L2 | 4 | 2 | 50% |
| Browser | 1 | 0 | 100% |
| Compile checks | 2 | 0 | 100% |
| Lint | 6 | 6 | 0% |
| Accepted gaps | 3 | 0 | 100% |

The three accepted gaps represented unavailable runner capabilities and
already consumed no execution time. Of the eight executing cells removed,
one disappeared because a recipe test moved from `biscuit-icon-cli` to an
already selected `test-toolkit` cell. The two compile checks had covered
nine dependent packages.

The surviving cells show why cell counts alone miss some of the savings.

| Package and gate | Previous work | Work after the change |
|---|---|---|
| `claudine` L1 | Entire tier | Unit-test and `l1` binaries |
| `claudine-gen` L1 | Entire tier | One test on each OS |
| `darkmatter` L1 | Entire tier | The `l1` binary |
| `claudine-cli` L1 and L2 | Both tiers | Both tiers because every test includes the changed helper |
| `repo-deps` L1 | Entire tier | Five test units |
| `test-toolkit` L1 | Entire tier | 32 test units |
| `repo-deps` lint | Clippy and companion suites | Shell syntax check only |
| `test-toolkit` lint | Clippy and archive guard | Archive guard only |

The [implementation log](../../features/2026-12-25-change-aware-scope/implementation-log.md#L1593)
records the comparison. The [replay fixture](../../tests/fixtures/example/case.json)
lists the expected cells. Run `just example-replay` from `ci-planner/` to
compare the current checkout with that fixture.

## How the planner reduces work

### Select tests that use changed Rust code

For a complete PR diff, the planner checks how each changed Rust file was
compiled before and after the edit. A file qualifies when every known route
compiles it exclusively for tests and the planner can establish ownership.
It combines the selections for each edit and each affected package.

| Change | PR test selection |
|---|---|
| One assertion in a dedicated test file | That test |
| A helper called by three tests | All three tests if the search can account for every use |
| One parameterized test case | The test and all generated cases |
| An L2-only test | Relevant L2 tests |
| A shared helper used by every test | Every affected test |
| An import, deleted test, or ambiguous helper use | Whole affected binary when known, widening to a tier or package when necessary |
| Inline tests in a file that also ships, such as `src/lib.rs` | Ordinary package scope |
| Unknown file ownership | Ordinary scope for the affected package |

The search follows helper calls up to three steps. Macros, conditional tests,
and references in attributes can force a wider selection. A filter that
matches no tests fails the cell. If the search times out or a commit cannot
be read, the PR returns to ordinary scope.

For example, editing one standalone `darkmatter` L1 assertion can require
just Linux Clippy and that one test on Linux and macOS. The planner can
omit browser testing and compile checks for examples, benchmarks, and
unchanged dependents because those targets never compile the edited test.

Omitting a tier can also avoid runner setup, browser or terminal provisioning,
archive transfers, and building test executables. Selecting one test within
a surviving binary may still require compiling the entire binary.

### Match Just recipes and scripts to the checks they affect

Comments, groups, and help text can change without invalidating shared
recipe behavior. Changes to a command, execution attribute, or variable
used by a recipe affect its consumers. Changing the shared `_test` command
can still invalidate test evidence across the workspace. Tests that inspect
a whole file retain their own input tracking.

The maintenance registry assigns specific checks to individual scripts.
Changing only `scripts/sync-recipe.sh` requires `bash -n scripts/sync-recipe.sh`
on Linux. Unregistered scripts retain ordinary handling.

### Preserve evidence across pushes

A package's test edits no longer invalidate results for consumers that
never compile those tests. Descriptive changes in shared Just files also
leave unrelated gate inputs unchanged. A developer who fixes one assertion
after a broad validation run can keep eligible results for unaffected work.

A complete matching local Linux lint pass can satisfy PR lint. At spec
completion, macOS and Windows passes could also qualify where the planner
established equivalent compilation inputs. The December 26 portability
audit found 10 of 86 packages eligible on macOS (11.6%) and 9 of 86 on
Windows (10.5%). A platform condition in `biscuit-file` was the first
obstacle for 25 more packages on macOS. Additional obstacles may remain.

## What the merge still owes

Rust test-code narrowing applies to PRs. The planner records narrowed and
omitted requirements in `reductions` and identifies packages with reduced
Linux work in `reduced_packages`. A filtered pass proves only the selection
that ran. It cannot certify a full suite or supply full release evidence.

| Environment | Pull request | Push to `main` |
|---|---|---|
| Linux | Narrow where eligible | Restore ordinary scope for reduced packages |
| macOS | Narrow where eligible | No post-merge run |
| Windows | Deferred | Ordinary applicable scope |
| WSL2 | Deferred | Ordinary applicable scope |

Repeated PR pushes can save work on every iteration before Linux restores
coverage at merge. On macOS, a failure outside the selected tests may remain
undetected until the next ordinary run for that package. Windows and WSL2
receive no direct reduction from PR test-code selection.

See [how test code is selected](../../../docs/cicd/test-inputs.md#when-only-test-code-changed)
and [what the merge still owes](../../../docs/cicd/test-inputs.md#what-the-merge-still-owes).

## Where the benefits stop

Dedicated regression tests, isolated L2 fixes, descriptive Just edits, and
registered maintenance scripts offer the clearest savings. Shared helper
changes depend on how many tests use them. Production changes, changes to
shared test behavior, and explicit full runs retain broad validation.

- **Production code.** The planner reports a proposed smaller selection
  without changing required execution. In one 153-file example the analysis
  took about 23 seconds and proposed the whole L1 tier for all five packages.
  The scope job took longer with no potential test savings in that example.
- **Generated code and macros.** At spec completion, `ci-planner`, `playa`,
  `renderable`, `schematic-gen`, and `git-wt-cli` could not narrow because
  the planner could not establish what their shipped code compiled.
- **Repeated lint.** When the planner refuses local cross-platform lint,
  Linux can run lint on both the PR and the identical merged tree.

The [completion summary](../../features/2026-12-25-change-aware-scope/summary.md)
records these limits and the follow-up opportunities.

## Recommended next steps

1. Replay a representative sample of historical PRs through both planners
   locally. Include repeated pushes and the eventual merge. Separate
   test-only changes, infrastructure changes, and production changes.
2. Investigate the shared `biscuit-file` condition and measure how many
   additional packages can safely reuse local lint.
3. Determine when a hosted Linux lint pass can cover an identical merge
   without losing any required validation.
4. Examine the generated code and macros that prevent the five affected
   packages from narrowing.
5. Register more maintenance scripts where dedicated checks cover their
   behavior.
6. Move frequently edited inline tests into dedicated files where doing so
   preserves access to the code under test and improves selection.
7. Measure how often production-code proposals would omit real work and
   validate their coverage before using them to skip tests.

For each replay, count executing cells, selected binaries and tests,
dependent compile checks, preserved evidence, and work restored at merge.
Use existing hosted run records to measure runner minutes by OS, PR elapsed
time, and planning overhead where available. Report modeled savings
separately from measured timings. The key question is how much work the
entire PR and merge cycle avoids after paying for selection and restored
coverage.
