---
kind: feature
created: 2026-12-25
status: planned
area: ci-planner
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: true
reviewed-by: codex/gpt-6.3-astra
reviewed-on: 2026-12-25
review-iterations: 2
implemented: true
related:
    - 2026-11-06-rust-ci-planner
    - 2026-12-04-blast-radius
    - 2026-12-04-runnable-test-dependents
$schema:
    status: |-
        enum(
            draft-spec,
            finalized-spec,
            planned,
            implemented,
            review-findings,
            human-in-the-loop,
            completed,
            on-hold,
            abandoned
        ) -> an indicator of progress for this specification
    reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
    reviewed-by: string -> the agent and model used in the spec review
    reviewed-on: date -> the date the spec was reviewed
    review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented-by: string -> the agent who implemented the plan
implemented-by: claude/opus
ready: true
human-review: false
---

# Change-aware CI scope

## Why this exists

Changing an assertion in a Rust test should run that test without rebuilding
every package that uses the library. Today `ci-planner` normally treats a
changed `.rs` file or an unregistered `.sh` file as package source. This
selects static analysis (lint), the package's test suites and, on Linux
where applicable, a compile check for examples, benchmarks or unchanged
direct consumers. The planner already tracks files read by tests and files
embedded in products. This change extends that distinction to Rust code.

The branch `fix/schematic-improvements` (`58534ef5a..23bf50dd0`) shows the
cost. It changes test code, justfiles, prompts, specs, and one helper script.
No shipped library or binary changes. A *cell* is one CI requirement identified
by package, environment and gate (the check to perform). Planned as a pull
request after merging onto `feat/fuzz-infra-release`, the example produced
32 cells. Of these, 29 would run and 3 were accepted gaps, where policy
acknowledges a missing capability on a runner.

| What changed | What it selected | Why that is too much |
| --- | --- | --- |
| Tests in `claudine`, `claudine-cli`, `claudine-gen`, `darkmatter` | Every gate of all four, plus compile checks covering 9 dependents | Ordinary library dependencies do not include the library's tests |
| `scripts/sync-recipe.sh` | Every `repo-deps` gate | No test runs or reads that script |
| `tools/test-audit/justfile`, `just/distribution.just` | Every gate of `test-toolkit` and of `repo-deps` | The distribution edits are only comments, groups, and descriptions |

The same branch also changes the *gate-input identity* of every package.
This fingerprint lets a prior result count on a different Git tree when
the inputs to the check match. Today shared Just files contribute lines
outside recipes even when the check never uses them. A `[private]` attribute
on a module and the unused import and colors removed from `just/review.just`
therefore prevent reuse across the edit.

## Decisions

The author agreed to these boundaries on 2026-12-25.

1. Pull requests may merge after running the tests affected by a test-only
   Rust change. After merge, require the full suites of affected packages
   on the environments scheduled for `main`.
2. Shipped code keeps its normal checks. Compare a proposed smaller selection
   with real failures before asking the author to enable it.
3. Plan lint only on Linux and credit a qualifying local pass. On a pull
   request, a pass from another operating system counts when the package
   compiles the same code on both. Linux lint still runs after the merge.
4. A search finds candidates. If it cannot account for a change, widen the
   selection and say why.

## Requirements

The planner first decides which checks the change requires. It then checks
whether an earlier result satisfies each requirement. For example, a
passing run of one test can satisfy a pull request that selected just that
test. It cannot satisfy a later request for the whole suite.

```mermaid
flowchart TD
    A[Changed Rust file] --> B{Proved test-only for this package?}
    B -->|No| C[Keep ordinary checks]
    B -->|Yes| D{Pull request with a complete diff?}
    D -->|No| C
    D -->|Yes| E[Find changed tests and callers of changed helpers]
    E --> F{Can the search account for every change?}
    F -->|Yes| G[Select those tests]
    F -->|No| H[Widen to affected binaries or the package]
    C --> I[Combine with independent requirements]
    G --> I
    H --> I
    I --> J[Apply qualifying results to the single plan]
```

### Classify changes by what compiles them

Extend the [input scanner in ci-planner](ci-planner/lib/src/inputs/scan.rs).
Use the request's base and head snapshots, each with its own Cargo manifests,
target roots, features and module paths. For each changed Rust file, trace
every containing target through `mod`, `#[path]`, `include!`, `include_str!` and
`include_bytes!`. Include targets outside the file's package. Keep tracking
non-Rust inputs such as embedded images.

Classify each consuming package separately. A file is **test-only** for that
package if every route on every side where it exists goes through a test
target or an item that requires `cfg(test)`. An entire file containing both
production code and inline tests counts as **shipped** even for an edit to
one assertion. Treat build scripts, procedural macros, examples, benchmarks
and other non-test routes conservatively as shipped. A condition such as
`cfg(any(test, unix))` admits a non-test build.

Use the [existing change inventory](docs/cicd/test-inputs.md) to examine
additions at the head, deletions at the base and both names of a rename.
Keep the union of affected owners. A change from shipped to test-only still
affects the shipped build. Never manufacture a cell for a removed target or
package. Use the existing full selection for surviving affected packages
when a route disappears and its effects cannot be placed. Missing snapshots,
unresolved paths, generated code or an incomplete parse cannot justify
dropping work or excluding a file from an identity. If ownership is unknown,
retain ordinary source selection and widen to cover possible consumers.

| Example in this repository | Consequence |
| --- | --- |
| `biscuit-terminal/cli/tests/fixtures/tiny.png` | The [image command in biscuit-terminal-cli](biscuit-terminal/cli/src/commands/image.rs) embeds the image. It selects shipped work. |
| `claudine/lib/src/composition/schema/tests.rs` | The [schema module in claudine](claudine/lib/src/composition/schema/mod.rs) loads it only under `#[cfg(test)]`. |
| `biscuit-terminal/lib/tests/l1/parity_helpers.rs` | The [parity tests in biscuit-visualized](biscuit-visualized/src/tests/l1/mermaid_parity.rs) also compile this file through `#[path]`. Select both packages and retain the input in both. |

This extends discovery of compiled files. Runtime reads of another package's
source still require `source-inputs`. Keep the existing document, transclusion,
fixture and internal prompt rules. A change under an excluded prompt directory
selects nothing. A Rust target proved disabled in **every** CI configuration,
such as a binary requiring `prompt-tests`, creates no test requirement of its
own. Check independent lint, guard and reader requirements as usual.

### Select tests for a pull request

Only narrow the work caused by test-only Rust files in a complete pull
request diff. A partial list of paths cannot establish that no shipped
code changed. Apply the ordinary event schedule, including the `ci:all-os`
override. Keep Linux lint. This
change alone requires no compile check of downstream packages. A shipped
change in the same package, a full run or another requirement for the full
suite always wins. An unrelated package can still narrow.

Use the [Tree Hugger package analysis](tree-hugger/docs/blast-radius.md)
through the Rust library with depth three, as in the measurements. Supply
the planner's snapshots to the library so a checkout, ignore settings or
an untracked file cannot change a shared result. Include changed tests
directly and follow references from changed helpers to runnable tests.
Analyze each consuming package, including shared modules outside its
directory. If the library cannot search a shared module in that context,
widen for that consumer.

Apply the following rules **per change and per target** before combining
results. Finding a test for one change cannot hide an unresolved second
change.

| Available information | Work to plan |
| --- | --- |
| Every test can be located in a head binary and tier | Select those tests by binary and qualified test name. Include all cases of a parameterized test. |
| All possible binaries are known, but any search was limited, skipped, recovered from a parse error, matched by name alone, found no test, or left a test unplaced | Run each affected binary in every eligible tier it may contribute to. Apply this rule to file-level edits, moves and deleted tests too. |
| The possible binaries cannot be bounded, or a removed binary has no reliable head mapping | Restore ordinary package selection, including its normal compile checks. |

The normal fast tier is L1. Add integration (L2) or browser tests only where
the selection reaches them or widening requires them. Use each tier's
actual feature set, target requirements and test-name rules. If conditional
compilation makes membership uncertain, widen before dispatch. Keep explicit
capability gaps, approved skips and their expiry rules. The post-merge
schedule excludes macOS, so resolve uncertainty there on the pull request.

### Combine and execute one plan

The [selection logic in ci-planner](ci-planner/lib/src/selection/scope.rs)
combines all reasons before applying evidence. Keep one cell per package,
environment and gate. Combine the selected tests without duplicates. A
whole binary covers its named tests and a full tier covers all filters in
that tier. Preserve companion checks (extra commands attached to a gate),
the archive-path scan, independent compile requirements and checks of
unchanged consumers. Reconcile dependent compilation after combining all
reasons. A checks-only cell cannot stand in for compilation.

For example, changing a test helper and a document read by a different
test in the same package gives Linux L1 both tests. macOS L1 gets the
helper selection. An eligible L1 cell selected solely by the existing
test-input rules retains the option to prove its Linux selection on another
host, including for declared `source-inputs`.

Record why a filter exists (`test-input` or `test-code`) alongside the exact
`test_filter`. A mixed selection uses `test-code`. Record affected packages
and omitted tiers even if an entire tier disappears and no filtered row
remains. Keep reasons for dropped work separate from executable cells.

- Extend the current L1-only filter contract through L2 and browser cells,
  requirement rows, dispatch, local execution, hosted runs, archive runs,
  expected-test listings, completion, reporting and evidence verification.
  Each runner takes its own cell from the resolved plan.
- Sort and deduplicate selectors, escape names for nextest and intersect
  their union with the normal tier expression in **one** nextest `-E`.
  Multiple `-E` arguments would broaden the run. Use the same build, features
  and filter when listing and running. Keep filter variables out of child
  processes. Widen before dispatch if the expression cannot be transported
  within existing plan or runner limits.
- A narrowed listing must match every requested test, family or binary.
  Fail for a missing member even when others match. Use `--no-tests=fail`
  and require completion for every expected result and attached check.
  A runner cannot silently substitute a different selection.

### Keep partial results separate from full coverage

A filtered test-code result proves only the same package, environment,
tier, selection kind, exact Git tree and exact filter, with the usual
build and execution checks. WSL2 still requires a verified relocated
archive. Bind the selection kind in the evidence key and proof so identical
filter text cannot grant cross-host credit. Preserve the stricter rules for
maintenance checks. Old filtered records cannot prove test-code cells.

A partial result cannot satisfy a full tier, substitute for a compile
check, certify a full suite after merge or prove release readiness. Preserve
failure and conflict handling. Full, release, recovery and post-merge plans
never use the new Rust narrowing. Existing non-source reader rules continue
to apply. A full requirement may reuse qualifying **full** evidence.

| How CI stores results | How to preserve coverage after merge |
| --- | --- |
| Git notes (`notes`) | A successful pull request can currently excuse all Linux work on an identical tree and base. Bind the sorted list of packages whose Rust tests or Linux lint were reduced to the verified run receipt. Give that list and its digest to the planner. Restore their ordinary Linux requirements before crediting the rest of the run. |
| Evidence bucket (`r2`) | Compare each scheduled environment with its own last certified coverage, including work carried forward after a missed run. Recompute ordinary requirements from that comparison. Neither promotion nor inherited coverage may turn a partial pass into a full one. |
| Reuse suspended (`paused`) | Calculate the required work without crediting or publishing results. |

> **Reader's note.** The [current whole-run receipt](scripts/ci/reuse_validation.py)
> identifies the tree, base and head. It cannot describe an omitted browser
> suite. Derive the list from the original selection before applying evidence,
> including packages that lost a tier without retaining a filter. Version the
> receipt and bind it to the successful run and attempt. Verify it before
> granting any Linux omission. An absent, old, inconsistent or unverifiable
> list means ordinary Linux recovery. An authenticated empty list preserves
> the current shortcut. This avoids rerunning unrelated packages on every
> successful narrow pull request.

A restored Linux requirement must reach scheduling, builds, dispatch and
coverage auditing. Linux cannot simultaneously be marked wholly proved.
Retain the existing tree, base, prior-run and superseded-run checks.
Windows and WSL2 keep their own schedules. No push supplies macOS coverage.

### Reuse results when their inputs still match

The [input identity in evidence-client](evidence-client/docs/input-identity.md)
determines whether the files a check reads changed between commits. Read
committed Git objects for each revision. Keep the full package and dependency
list in the plan. Record the refinements separately so they cannot change Cargo build
keys, dependency discovery or the list of native prerequisites.

**Dependency tests.** Start with the current package in full, its build
dependencies including development dependencies, and the existing global
inputs. Only subtract individual dependency files proved test-only and
unused by this cell. Keep all other inputs, including manifests, lockfiles,
build scripts, declared reads, embeds, shared modules and any file also
covered by a required path. Add external compiled inputs even if outside
the dependency directories. A file with both production and test items
stays in full. Apply this policy consistently to all gates.

The plan records sorted, repository-relative exclusions per consuming
package and any additional required paths. Never subtract a directory or
trust an exclusion copied from a different commit. For reuse across trees,
verify the classification and effective inputs independently at each commit
under the same policy. A newly discovered non-test route, changed target
root or generated input must be accounted for even when the file's own
bytes did not change. If the proof is incomplete, keep the broader inputs.
If required objects cannot be read, deny equivalence. Do not accept a
producer's fingerprint alone.

**Shared Just recipes.** Use one interpretation of the entries in
[the gate input policy](scripts/ci/gate-input-policy.json) for comparison
and identity. Starting at each gate's entry recipes, resolve imports,
modules, aliases, dependencies, nested Just invocations and variables
transitively in their actual scopes. Preserve order where it affects binding.
Include settings, exported values, parameters and defaults, commands,
execution attributes and unknown attributes. Include variables that can
affect execution even without a direct reference.

Ignore descriptive comments, groups, documentation, private visibility and
unused definitions only when they cannot affect the invocation. Preserve
literal script content, including shebangs and data beginning with `#`.
If a dynamic invocation, parse failure or ambiguous override prevents a
complete comparison, retain the whole potentially relevant input or deny
reuse. Never execute a recipe or evaluate shell substitutions to decide
scope. A test that reads a Just file as text still depends on the bytes it
reads, including comments.

**Rollout.** Land the new identity before switching to `r2`. Version the
algorithm in the shared policy, use `biscuit-hash` for Rust digests and
require byte-for-byte agreement between the [Python notes reader](scripts/ci/local_evidence.py)
and the Rust evidence client on the same committed inputs. Treat old
fingerprints as incomparable. Exact-tree evidence remains subject to its
own proof rules. Do not erase old records or change the evidence authority
as part of this feature. If activation has already occurred, deploy compatible
readers first and refuse cross-version equivalence during the transition.

### Credit local lint

Only `ubuntu-latest` has a scheduled lint cell. A developer can run lint on
another machine. Whether it satisfies that cell depends on the verified
execution and the active evidence rules.

> **Reader's note.** The [pre-push hook in repo-deps](scripts/ci-push/evidence.rs)
> already records local commands. The [public proof validator in evidence-client](evidence-client/lib/src/recording/public_proof.rs)
> admits the local capture identity and rejects a submission claiming to be
> hosted CI. The hosted-only descriptions in [the qualification guide](evidence-client/docs/qualification.md)
> and [the evidence guide](docs/cicd/evidence.md) are stale. Reuse the existing
> command record and correct both when implementing this change.

- Credit an eligible Linux pass through normal command verification. Match
  the package, inputs, target, toolchain, Clippy invocation, Cargo features,
  target kinds, `dev` profile, configuration and `-D warnings` flags. Verify
  completion and required tools. Keep failures and conflicts authoritative.
- The Git-note test receipt has no lint proof. If `notes` is still in use
  when lint credit ships, carry the existing command proof in a versioned
  receipt and validate it before accepting credit. A legacy receipt leaves
  Linux lint scheduled. Never infer a lint pass from tests or a local exit
  code alone. Under `paused` grant no credit. Under `r2` use the central
  activation decision and the existing verified command path.
- Ordinary companion suites need their own qualifying results. The
  repository-wide archive-path guard and maintenance syntax checks always
  execute when scheduled. A local Clippy pass cannot suppress them.
- Record the actual execution environment and explain rejected credit.

#### A pass from another operating system

A developer on a Mac already runs Clippy before a push. For a portable
package, a pull request should not repeat it on Linux. This is a deliberate
exception to the rule that evidence counts only for the environment it ran
in, limited to lint on pull requests.

- **Record it.** A command record must name a cell in the plan, and no plan
  has a macOS lint cell, so a Mac pass cannot be recorded today. Let the
  record name its native environment without scheduling a lint cell there.
- **Qualify it.** The planner compares the package on the two targets:
  conditional code, target-specific dependencies, features, generated code
  and build scripts. The comparison covers the dependencies whose code the
  package compiles against. Any difference, or anything it cannot evaluate,
  keeps Linux lint scheduled and names the reason. All other requirements
  above still apply, except that the target is the native one.
- **Label it.** The plan and run report show the native environment that
  supplied the pass. Never rewrite the record as a Linux result.
- **Restore it after merge.** The exception never satisfies a push to `main`,
  certification or a release. Under `notes`, include the package in the list
  of reduced work described [above](#keep-partial-results-separate-from-full-coverage),
  so an identical-tree push still runs its Linux lint.

The remaining risk is a warning that only a Linux compile shows although the
source is identical. It appears after the merge and is fixed forward. On
2026-12-25, 143 of 7,231 Rust files mentioned a condition that can separate
Linux from macOS. That count does not say how many packages qualify, so the
implementation log records the number.

### Select Just checks by the behavior they inspect

A Just file can define a command, trigger checks owned by a package, or
supply text to a test. Evaluate each role independently on both snapshots.
A change to a shared command affects reuse for gates that run it. It does
not, by itself, schedule a workspace run.

| Role | Selection rule |
| --- | --- |
| Existing owner trigger | For `just/distribution.just`, compare the registered distribution command and its dependencies. For `tools/test-audit/justfile`, compare the wrappers for the registered typecheck and test commands. Keep the existing owner trigger for relevant edits and for other paths under `tools/test-audit/`. |
| Test that checks specific recipes | Allow a declaration in the reading package's `[package.metadata.ci.tests]` keyed by input path, test binary and qualified test name, listing the recipes it examines. Use the same comparison as for shared recipes, including changes in imported files. |
| Test that reads arbitrary text | Keep selection on any edit, including comments. For example, [the kache policy tests in test-toolkit](tools/test-toolkit/tests/kache_recipe_contracts.rs) look for outdated text. |
| Independent guard or registered check | Keep its existing triggers. In particular, editing `tools/test-toolkit/justfile` still triggers the archive-path guard. |

Narrow a reader only if its assertions are confined to the declared
recipes and ignore the same descriptive changes as the comparison.
A deleted or renamed recipe counts as a change. A stale declaration,
missing test mapping, unknown attribute or failed comparison preserves
the broad trigger. Retain any reads of other files by that test.

Move tests that inspect only Just text into a single small test binary in
the existing `test-toolkit` package. Keep tests that execute commands or
depend on package behavior with their owners. For example, the [install
check in biscuit-icon-cli](biscuit-icon/cli/tests/cli.rs) currently searches
the whole file for `--features image`. Check the actual `cargo install`
command in [the install recipe](biscuit-icon/justfile) before declaring that
dependency. A comment or unrelated recipe containing the flag must not
make the assertion pass. For example, after moving that test the
reading package could declare the following dependency.

```toml
[[package.metadata.ci.tests.just-recipes]]
path = "biscuit-icon/justfile"
binary = "just_recipes"
test = "install_recipe_enables_image_feature"
recipes = ["install"]
```

### Register maintenance scripts explicitly

Register `scripts/sync-recipe.sh` with the [maintenance registry in ci-planner](ci-planner/lib/src/maintenance.rs)
and claim the suite in `repo-deps`. Give it just one Linux lint command,
`bash -n scripts/sync-recipe.sh`, with no cases. A script-only edit then
produces one checks-only cell, with completion but no Cargo build, Clippy
or nextest. Merge the command into existing owner lint if both are needed.
Keep the registry's ownership, bound-input and rename checks. Preserve
independent readers and embeds. An absence of detected readers never
automatically exempts an unregistered script from source selection.

### Observe shipped changes before relying on the search

Keep the ordinary selection for shipped changes. Record the proposed
selection separately in the run report, keyed by the plan and revision.
Include the package, environment, tier, binary, candidate tests, search
limits and the resulting selection after widening. Report unavailable
analysis explicitly. Collect no additional test runs for this comparison.

Compare with observed test results for the same build and selection.
Distinguish failures outside the initial candidates that widening would
catch from failures the proposed run would actually miss. A failure
outside the final selection is a **possible miss**. Only count it as a
confirmed miss after review attributes it to the change. Record the
cause and keep unknowns visible. Missing reports, unsupported targets,
unexecuted tests, builds that failed before tests ran and results without
matching test detail cannot establish a hit or a clean comparison.

This information cannot affect execution, evidence, coverage or the merge
decision. Before proposing source narrowing to the author, explain how to
detect silent gaps (a new function in `simplified-schema` at `5a62dca7d`
reached no test and reported no limit), account for callers in other
packages and cover macOS failures that no post-merge run would see.

## Measurements

`hug blast-radius --depth 3`, optimized build, on the author's Mac, 2026-12-25.
"Reached" counts placed tests. Totals count test attributes in the source, so
they approximate what nextest lists.

| Change | Package | Reached | Total |
| --- | --- | --- | --- |
| `fix/schematic-improvements` | `claudine-gen` | 1 | 169 |
| | `darkmatter` | 28 | 6,914 |
| | `claudine` | 204 | 4,996 |
| | `claudine-cli` | 518 L1 binary, 975 unit, 33 L2 | 5,003 |
| `972fecc93` (source) | `claudine-cli` | 8 | 5,003 |
| `9f9c3e5fa` (source) | `biscuit-terminal` | 37 | 1,078 |
| `ae3ddfae8` (source) | `biscuit-file` | 286 | 859 |
| `5a62dca7d` (source) | `simplified-schema` | 6 | 1,026 |

Each package took 1 to 20 seconds. The repository-wide command had not
finished after 280 seconds in an unoptimized build. The builds differ, so
these numbers give no speed ratio. Use the package library only for affected
Rust owners and consumers. Reuse the target index across cells. Filtering
saves test execution time. Avoiding an entire build requires eliminating
its last consumer.

## Constraints and rollout

- **One plan.** The Rust planner selects all work. Grouping by area,
  overlays of verified evidence and local execution restrictions must never
  recalculate the selection. Continue to derive builds from the final cells.
- **Repeatable selection.** Include the analysis implementation, grammar,
  feature choices, search bounds and policy in the [planning context](ci-planner/docs/plan-reuse.md).
  Extend the [ci-planner build inputs](ci-planner/lib/build.rs) to cover
  linked analysis code that can change a result. Use only the Rust grammar
  (`default-features = false`, `lang-rust`). Order results independently
  of the host and thread schedule.
- **Safe fallback.** Deterministic search limits widen the plan with
  reproducible reasons. On a timeout, unavailable snapshot or local analysis
  failure, run ordinary scope and withhold that selection from shared
  publication. Do not put timing data in canonical output. A dirty preview
  stays local. Preserve existing hard errors for invalid policy or plans.
- **Compatible readers first.** Follow [CI schema versions](docs/cicd/schema-versions.md).
  Move both current plan generations (12 by default and 13 when active)
  together for required changes. Update all Rust and Python validators,
  the frozen contract, reporting, the hook, workflow consumers and any
  affected evidence formats. Change a receipt version only when its own
  contract changes. Update the version history and regenerate the contract
  with `python3 scripts/ci/schema.py`. Check reader support and applicable
  pins on `main` before enabling new writers. Preserve historical reads.
  Reject incompatible evidence and recalculate incompatible selections.
- **Reference cases.** Keep the original Python captures in
  `ci-planner/tests/fixtures/reference/`. Document intentional output changes
  in Rust-owned expectations, separating schema differences from selection
  changes. Compare unaffected outputs byte for byte with `just reference-replay`
  in `ci-planner/`.

## Phases

1. **Classify inputs and update identity.** Deliver the target index and
   shared recipe comparison first so the new identity precedes the switch
   to bucket storage.
2. **Narrow test-only changes.** Enable this only once selection, execution,
   completion, evidence checks and post-merge restoration work together.
3. **Credit local lint.** Verify the existing Linux path first, then add the
   pull-request exception for other systems with its post-merge restoration.
4. **Refine Just triggers and register the script.** Move text checks and
   preserve independent triggers.
5. **Report candidate source selections.** Keep the comparison advisory.

With each phase update the affected topic pages in `ci-planner/docs/`,
`docs/cicd/` and `evidence-client/docs/`, including test inputs, evidence,
qualification and input identity. Keep the `rust-devops` skill and `CLAUDE.md`
in sync with any changed conventions. Phase 3 adds the lint exception to
`CLAUDE.md`'s rule on which environment evidence counts for.

## Acceptance

### Replay the example

Freeze the input changes from `58534ef5a..23bf50dd0` as applied to the
planner's tree. Record the exact base and resulting tree, policy date,
event and exclusions alongside the fixture. Omit the two obsolete Python
planner edits (`scripts/ci/affected_scope.py` and its test) as in the
merged example. Use the normal pull-request schedule with no evidence or
local bans. Compare required, executing and accepted-gap cells separately.

- No `check` cell, `claudine-gen` L2, `darkmatter` browser or `schematic`
  package cell is planned. Keep the independent archive-path guard.
- Each `claudine-gen` L1 filter selects only
  [`agent_errors_check::fleet_clean_action_requires_explicit_clean_status`](claudine/gen/tests/l1/agent_errors_check.rs),
  the test that checks when a clean result may be reported.
- The sync script contributes only the syntax check to `repo-deps`. The help
  change in `tools/test-audit/justfile` and the descriptive distribution
  edits do not trigger full owner suites.
- Compare with the original 29 executing cells. **22 or fewer is the
  estimated target.** Explain any difference from 22 by cell in the
  implementation log. Never weaken a required check to meet the estimate.

### Verify the boundaries

Use the existing local planner, evidence and workflow contract suites.
Exercise these cases with fixtures, without triggering hosted runs.

| Case | Required result |
| --- | --- |
| A mixed-use file, a new target, a deleted test and a rename across packages | Both snapshots count. Shipped work wins. Removed names never become runnable filters. |
| A test helper, an unrelated document reader and a maintenance check share a cell | One cell retains all three obligations. The host restriction follows the test-code selection. |
| Each widening condition, including one unresolved change beside a successful search | The plan explains the affected binaries or full package. A timeout produces no publishable selection. |
| Filtered L1, L2 and browser runs, including a parameterized test and an archive consumer | Listing and execution agree. An empty match, one missing selector or an incomplete report fails. |
| A full cell or a different filter, tree, kind or environment requests partial evidence | Refuse credit. Preserve existing exact-tree cross-host credit for eligible input-only cells. |
| A narrowed pull request merges on the identical base and tree | Restore full Linux requirements, including wholly omitted tiers. Verify empty, missing and inconsistent receipt lists, suspended reuse, and independent post-merge comparisons under bucket storage. |
| An isolated test edit in `darkmatter`, then an edit to `parity_helpers.rs` | The first changes only the owner's identity among `darkmatter` and `darkmatter-lsp`. The second changes `biscuit-visualized` too. |
| A test file becomes shipped, an embedded `tiny.png` changes, or an object is missing | No stale equivalence. The embedded image selects normal shipped work. Both identity readers agree. |
| The example's shared Just edits, then a change to a used variable, execution attribute or command in the shared [`_test` recipe](just/devops.just) | The example leaves shared recipe inputs unchanged. An execution change to the L1 entry recipe changes every test gate's identity under the shared policy. Preserve whole-file readers and package-local inputs independently. |
| A Linux lint pass, mismatched flags, a failed companion and an archive guard | Credit only complete eligible work. Explain refusals. |
| A Mac lint pass for a portable package, then for one with Linux-only code or a dependency that differs by target | On a pull request, credit the first and label its native environment. Refuse the second with a named reason. The push that merges the identical tree runs Linux lint for both. |
| A shipped source edit with a failed test outside the proposed selection | Ordinary cells remain unchanged. The report distinguishes a possible miss from a reviewed cause and from unavailable results. |

## Out of scope

- Using the proposed source selection to skip checks on shipped changes.
- Skipping compilation required by a selected Rust test.
- Analyzing test reachability in languages other than Rust.
- Porting the example branch's research-workflow exclusion from the retired
  Python planner. That belongs to the branch when it is rebased.