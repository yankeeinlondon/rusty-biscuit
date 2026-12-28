---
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
kind: fix
created: 2026-12-27
status: planned
area: ci-planner
reviewed: true
reviewed-by: claude/opus
reviewed-on: 2026-12-27
review-iterations: 0
needs-rulings: false
related:
    - 2026-12-25-change-aware-scope
    - 2026-12-04-blast-radius
    - 2026-12-04-runnable-test-dependents
---

# Reduce testing by identifying which Rust symbols changed

A developer runs `cargo fmt --all` on a clean branch. If the resulting diff
changes only formatting, the report can list the files it reformatted.
The change adds **zero** symbols, consumers, tests, lint or compile checks
to the plan and invalidates no otherwise eligible evidence. If the developer
also fixes one function, the impact must match that of the fix alone.

A source edit counts as formatting only where it has no observable effect
on the input. For example, a test that reads the file as text still runs.
If a program embeds the text, the program's shipped data has changed.

Phases 1 and 2 exclude formatting and extend symbol analysis across packages.
Phase 3 measures whether that analysis could safely narrow tests of shipped
code. It leaves those tests required. Phase 4 is planned follow-up work so
prompt authors can use the same findings. This spec is complete after Phase 3.

## Terms

| Term | Meaning |
|---|---|
| Plan | The one list of work `ci-planner` produces for a change: lint, compile checks and tests, per package and system |
| Evidence | A stored passing result that lets CI skip work already done |
| Gate-input identity | A fingerprint of modeled inputs used to check whether evidence qualifies ([details](../../../evidence-client/docs/input-identity.md)) |
| Shipped code | Code that a library or program contains, as opposed to code only its tests compile |
| Narrowing | Running some of a package's tests rather than all of them |
| L1, L2 | The fast in-process tests, and the tests that drive a real terminal |

## Starting point

[Current state](current-state.md) records the 29 to 21 executing cells in
the original replay. A cell is one check of one package on one system.
That example changed no shipped Rust code. The [current replay fixture](../../tests/fixtures/example/case.json)
records 30 executing cells under the later schedule. Compare selections
under the same policy before attributing any difference to this work.
The [second review](../../features/2026-12-25-change-aware-scope/review-2.md#repeated-measurements)
also reproduced the 153-file production case. Its separate candidate pass
took 18.084 seconds and still proposed full L1 for all five packages.

The replay predates `2026-12-26-test-once`. Treat its merge and lint behavior
as a historical baseline. Extend the existing analysis paths below.

| Exists today | What is missing |
|---|---|
| [`hug blast-radius`](../../../tree-hugger/docs/blast-radius.md) classifies each changed declaration as `signature`, `body`, `docs` or `formatting`, and finds the tests it reaches in one package | Several edits `rustfmt` makes are classified as real changes |
| [Repository facts](../../../tree-hugger/docs/repository-facts.md) follow a change into the tests of dependent packages | They compare the files on disk with a commit. CI needs to compare two commits |
| [`snapshot::analyze`](../../../tree-hugger/docs/blast-radius.md#analyzing-two-committed-revisions) compares two commits and is what the planner calls | It searches one package, and it selects a test when only its formatting changed |
| [CI narrows test-only Rust changes](../../../docs/cicd/test-inputs.md#when-only-test-code-changed) | A formatting edit to a shipped file still selects the whole package |
| The [candidate report](../../../ci-planner/docs/operations.md#candidate-selections) proposes a smaller test list for shipped code and compares it with real failures, without affecting CI | It sees only tests in the changed package |
| Darkmatter's [`blast_radius()` function](../../../darkmatter/docs/topics/blast-radius-report.md) gives prompts a report of changed declarations, tests and documents | It cannot list formatting edits |

## What the local spikes established

The [five experiments](spikes/README.md) guide the design. None measured
end-to-end CI savings.

| Experiment | Observation | Design decision |
|---|---|---|
| [Formatting](spikes/formatting-equivalence.md) | Of 300 sampled files, rustfmt rewrote 221. Simple token and syntax comparisons each recognized 25 of those as equivalent. Formatting both sides recognized all 221, but all three methods missed three observable changes. | Use explicit syntax rules and check consumers independently. Identical formatter output cannot authorize reuse. |
| [Historical changes](spikes/historical-blast-radius.md) | In 120 merges, 376 of 780 package and PR pairs had one to three changed Rust paths. Even among the 63 PRs changing at least 16 Rust paths, 57 contained a small package edit. | Evaluate each package independently, then combine all routes that reach it. |
| [Per-test LLVM coverage](spikes/symbol-test-completeness.md) | Across 26 function edits and 21 tests in four isolated modules, LLVM observed 92 function–test pairs. A three-step search found 37. Eight steps found 74. Every miss carried an uncertainty flag. | Keep depth three. Improve resolution of uncertain callers and measure the selection after fallback. |

The coverage probe simulated running the entire module for every empty or
uncertain result. At both depths it retained 119 of 127 possible pairs,
including all 92 observed pairs. The eight omitted pairs span separate
hypothetical edits. This small sample excludes downstream and integration
tests and cannot establish that a production rule is safe.

The historical census approximated ownership by manifest directory. Of the
376 small changes, 156 touched Rust only under `tests/`, where narrowing
may already apply. A separate probe targeted the largest changed owner in
24 PRs. Four exceeded the experiment's 30-second limit. All 20 completed
searches reached tests, but 16 had gaps. The four without flags changed
Rust only under `tests/`. Finding some tests never establishes completeness.

## Boundary with change-aware scope and stored lists

Build on `2026-12-25-change-aware-scope`. Its planner already discovers
compiled consumers on both revisions, narrows test-only edits, combines
reader and test selectors, and reports proposed tests for shipped changes.
This work adds a formatting decision ahead of that machinery. Keep the
original diff available for independently observable inputs. A meaningful
edit to an inline test in a shipped file still gets ordinary shipped scope.
Cross-package symbol findings for shipped edits remain advisory.

The [stored-list workflow](../../../evidence-client/docs/open-work.md) from
`2026-12-26-test-once` computes the list on the pushing machine. Apply the
new selection rules there. Starting or combining stored lists must preserve
requirements without repeating analysis. Preserve each environment's lint
and test obligations. Do not restore the earlier cross-OS lint credit or
assume that a merge will run tests omitted at selection time.

Use the authority selected by `main` during rollout. A branch-local setting
does not establish which authority is live. Keep storage activation outside
this change. Measure loss of reuse from the identity version change separately
from ongoing savings.

## Who decides what

| Owner | Responsibility |
|---|---|
| `tree-hugger` | Compare source snapshots, classify changes, trace consumers and tests, explain potential effects and gaps. Provide reusable Rust rules through the library and `hug`. |
| `evidence-client` | Compute the gate-input identity, using Tree Hugger's answer to "do these two files mean the same?" |
| `ci-planner` | Supply the comparison and repository scope. Combine findings with file readers, package policy, gates, environments and evidence. Emit the only resolved CI plan. |
| Darkmatter | Expose the shared findings to prompt authors through `blast_radius()`. |
| Claudine | Use that function through prompt composition. |

A rule about which callers a signature change may break belongs in Tree
Hugger. A rule requiring Linux compilation or a particular L2 backend belongs
in the planner. A prompt can use partial findings to guide investigation
even when CI must retain the whole suite. Tree Hugger must remain usable
without this repository's policies or a dependency on the planner.

`evidence-client` gains a dependency on `tree-hugger`, with only the Rust
grammar enabled, as `ci-planner` already has. The alternative, a second Rust
comparison inside `evidence-client`, could disagree with the planner about what
changed.

## Phase 1 — Exclude formatting before following references

### Share a formatting comparison

Tree Hugger computes a deterministic digest of normalized Rust syntax from
the file bytes. For a modified file at the same path and mode, matching
digests establish equivalence under the rules below. They do not establish
that every consumer sees identical inputs. The planner and evidence client
must share both the normalization and the rules for when raw bytes matter.

```mermaid
flowchart TD
    A[Changed Rust file] --> B{Matching normalized digests?}
    B -->|No or unavailable| C[Analyze changed code]
    B -->|Yes| D[Report formatting and omit symbol impact]
    A --> E[Check source readers and observable locations]
    E --> F[Preserve affected inputs and their checks]
    C --> G[Combine requirements]
    D --> G
    F --> G
```

The digest is independent of the base, commit message, command and installed
`rustfmt`. Parse failure or recovery yields no digest. Preserve raw identity
and ordinary scope for unresolved changes. Never discard additions, removals,
renames or mode changes solely because content matches.

Use the same classification for the working tree and for committed diffs. Files
on disk are compared after Git's line-ending conversion, as Tree Hugger does
now, so a Windows checkout with CRLF gives the same result.

### What the digest ignores

`rustfmt` can also change tokens. Start with layout and optional list
separators. Of the 196 rewritten files that both parsers distinguished,
85 differed only in commas in the flattened token comparison. That count
identifies a rule worth testing. It does not make every comma optional.

The table lists cases to support in
ordinary Rust syntax. Apply a rule only in syntax contexts where it preserves
meaning. Keep all other tokens and boundaries, including punctuation
jointness. Macro and attribute restrictions below take precedence.

| Edit | Before | After | When it is ignored |
|---|---|---|---|
| Layout, and any edit to an ordinary comment | `x+1 // add` | `x + 1 // add one` | Always, outside literals and the macro cases below |
| Trailing comma in a list | `f(a, b)` | `f(a, b,)` over several lines | Only for optional separators in recognized lists. Preserve tuple arity and variadic syntax |
| Order of imports | `use b; use a;` | `use a; use b;` | Within one group of plain imports when bindings and attributes are unaffected |
| Order of `mod` lines | `mod b; mod a;` | `mod a; mod b;` | Only when module and macro resolution are known to be order independent. Keep order if this requires facts outside the file |
| Adjacent derives | `#[derive(A)] #[derive(B)]` | `#[derive(A, B)]` | Only for known built-in derives without an observing attribute. Preserve trait order |
| Doubled parentheses | `((x))` | `(x)` | Only in the ordinary syntax shown, subject to the exclusions below |
| Braces around a match arm's single expression | `0 => { "a" }` | `0 => "a",` | When the block holds one expression and no attribute or statement |
| Semicolon after a final `return`, `break` or `continue` | `{ return 1 }` | `{ return 1; }` | Only in the ordinary syntax shown, subject to the exclusions below |
| Default ABI | `extern fn` | `extern "C" fn` | Only in the ordinary syntax shown, subject to the exclusions below |

Each row is one rule with its own test. An edit that no rule covers is a real
change, and the report says which edit it was. If a new `rustfmt` version adds
a rewrite, the cost is extra testing until a rule is added, never a skipped test.

### What the digest keeps

- The text of every string, byte and character literal.
- Documentation comments and `#[doc]`, because documentation tests compile them.
- Every other attribute and its position.
- The order of fields, variants, statements and all other items. Reordering
  enum variants can change comparisons and serialized data.
- Macro definitions and calls, including `stringify!`, can observe token
  structure. A name like `vec!` alone cannot establish which macro runs.
  Preserve input unless a rule proves the rewrite safe for the resolved
  macro. Treat unknown procedural attribute and derive inputs as observable.
- Preserve relevant positions for `line!`, `column!` and other known
  location-sensitive uses. Check column shifts even on the same line.
  If observation cannot be ruled out for an identified use, keep raw identity.

Incidental locations in backtraces and layout-only lint diagnostics are
outside the formatting guarantee. A manual layout edit might therefore
introduce a lint warning that appears only on the next ordinary lint run.
Preserve explicit tests of diagnostic text and source locations.

### Mixed files

Classify each edited region independently, including regions outside
declarations. Keep meaningful edits in mixed files and drop only the formatting
around them. A line shift alone cannot change a symbol's identity. Preserve the
original locations for reporting.

The digest decides whether a file changed. The declaration comparison then
explains how. If the digest differs but no declaration or file-level edit
explains it, keep the ordinary scope for the package and say so. This case is
real: reordering an enum's variants is reported as no change today.

### Files that are read as text

Several packages have tests that scan Rust source, such as Darkmatter's
`path_lookup_guard`. Others embed a source file with `include_str!`. For these,
formatting is a change to a test's input:

- The planner treats a reformatted file as a changed test input and
  [selects the tests that read it](../../../docs/cicd/test-inputs.md#what-a-changed-test-input-schedules).
  Check both snapshots and include mixed edits. A meaningful edit in one
  package must never hide a text reader in another.
- A test that reads a directory reads every file under it. For this search,
  also accept a single top-level directory such as `src`, which the ordinary
  search ignores as too coarse.
- If a file is embedded in shipped code, its text ships, so the ordinary scope
  of the embedding package applies.
- For build scripts or generators that consume the bytes, retain the owning
  build's ordinary scope. If a test reader cannot be narrowed, widen to its
  possible binaries and tiers, then the package if necessary.
- Record unresolved reads and retain scope for plausible consumers. Support
  explicit input declarations for dynamic paths. A failed scan cannot prove
  that a file is unread.

### Evidence

Apply the same rules when computing the gate-input identity.

- For a Rust file, hash its path, mode and normalized digest in place of its Git
  object ID. Keep the object ID for a file without a digest, for a file that a
  consumer of that gate observes as text, embeds or uses by location, and for
  every file that is not Rust. A pass from before the edit then cannot stand in
  for a test that would now read different text. Keep the raw identity for unresolved reads too.
  Include observed inputs even when they live outside the owning package.
- Raise `identity_algorithm` from 2 to 3 in
  `scripts/ci/gate-input-policy.json`, and the first hashed line to
  `gate-input/v3`. Older readers then refuse the new rules and cannot
  mistake one kind of digest for the other.
- Any later change to the digest's rules changes the identity as well, so it
  needs a new `identity_algorithm`. A test with frozen digests must fail when a
  rule or grammar update alters one.
- Keep commit and tree identifiers, provenance, environment and eligibility
  checks intact. Never rewrite a stored result.
- Preserve [selected-test evidence](../../../evidence-client/docs/input-identity.md#selected-tests).
  Eligible filtered runs may match across trees when the filter kind, exact
  filter, package, environment, tier and input identity match. A narrowed L1
  identity also requires `selected_test_reads`. A missing list means unknown,
  while an explicit empty list says no additional paths were found. Preserve
  exact-tree restrictions for ineligible selections, including narrowed
  maintenance-bearing cells. Never substitute a filtered pass for a whole tier.
- Preserve raw inputs for Rust text readers even inside the package closure.
  A selected reader must lose its old pass when the bytes it inspects change.
  An unrelated formatting edit must preserve otherwise eligible reuse.

The identity covers thousands of Rust files per commit, and one evaluation may
read a few dozen commits. Compute each digest once per Git object ID and share
it across commits in the process. Cache only the file-local result. Recheck
how each gate consumes that file. Compare cold and repeated `just test-evidence`
runs on the same revisions and machine. Record wall time, distinct blobs
parsed and cache hits alongside the existing identity baseline.

A formatting report is informational. Existing requirements independent of
the diff still apply. No new CI job is needed to report formatting.

## Phase 2 — Explain changes at declaration level

For Rust, cover functions, methods, structs, enums, traits, implementations,
modules, constants, statics, type aliases and macro definitions. Associate
field, variant and associated-item edits with their enclosing declaration.
Keep unrelated siblings out of the result. Retain file-level changes such as
imports, conditional compilation and module wiring when they affect binding.

For each change, expose the package, qualified symbol, kind, visibility,
base and head locations where present, and all applicable change classes.
Distinguish additions, removals, moves and renames. Use removal plus
addition when correspondence is ambiguous.

Three changes to today's comparison are needed:

- **Two new classes, `visibility` and `attributes`.** Both are part of
  `signature` today, so a reader cannot tell a newly public function from one
  with a new parameter. Take them out of `signature`.
- **Reordered members are a change.** Report reordered fields or variants as a
  `body` edit of the type. Reordering methods in an `impl` stays invisible.
- **A formatting-only edit never selects a test**, including the edited test.
  `snapshot::analyze` selects it today.

These alter published output. Raise `report_schema_version` of
`hug blast-radius` from 2 to 3 and the version of Darkmatter's repository
report from 1 to 2, and update their readers in the same change. No compatibility layer is
needed. Anything that asks "did the interface change?" must keep treating
visibility and attribute edits as it does now. `hug blast-radius --class
signature` returns fewer entries. Say so in the release notes.

### Tracing

Trace from both revisions so deleted references and former consumers remain
visible. Follow callers, reexports, implementations and downstream workspace
consumers within the requested scope. Deduplicate cycles and tests while
retaining the reasons each was reached. Identify runnable tests by package,
target and test name. Distinguish tests removed at head from runnable tests.

Extend `snapshot::analyze` to accept several packages of one workspace, and
follow uses between them with the same code repository facts use. The planner
passes the changed package and the workspace packages that depend on it. Both
sides still come only from the two commits, never from the checkout, ignore
files or a cache. Keep the planner's search depth of three steps. The advisory
candidate search keeps its 120-second limit for the whole change. Report
unfinished packages separately from searches that found no tests.

Prioritize implicit trait calls and helpers the search could not follow.
For example, the coverage probe reached one of four tests invoking
`Ord::cmp` at depth three. It found the explicit call but missed callers
using comparison operators. Resolve those edges when supported by evidence.
Otherwise retain the uncertainty even when an explicit caller was found.

Expose direct changes separately from transitive effects. Return the scope
searched, supporting reference paths and completeness by affected region.
Report unresolved dispatch, macros, missing inputs, unsupported syntax,
unsearched consumers and exhausted budgets. An empty partial result cannot
establish that no tests are affected.

### General impact rules

| Edit | What Tree Hugger should investigate |
|---|---|
| Function or method body | Behavioral callers and their tests, including callers through a public API |
| Signature, visibility, removal or rename | Former and current users, potential compilation failures and behavioral effects |
| Added declaration | New tests and possible changes to name or method resolution |
| Struct field or enum variant, including its order | Construction, matching, layout, derived behavior and serialization |
| Trait or implementation | Implementors, bounds and dispatch sites, including unresolved calls |
| Constant, macro or attribute | Uses, expansions, generated behavior and configuration-dependent consumers |
| Documentation | Doctests and other documentation readers |

Visibility alone never bounds behavioral reach. A private helper behind a
public function can change results in another package. A public function
with an unchanged signature can still break its behavioral contract.

## Phase 3 — Evaluate CI reductions against ordinary runs

Extend the existing candidate report to compare the smaller test lists proposed
for shipped code with what must run. Preserve the ordinary plan and evidence
rules for shipped changes. Phase 1 formatting exclusions apply independently.

For each package, combine all changed symbols and independent file inputs.
Decide lint, compilation, downstream checks and each test tier separately.
Incomplete analysis widens the affected scope even if another edit produced
a precise match. Never drop a requirement because a search found zero tests.
Keep existing test-only narrowing, empty-filter failures and evidence rules.
A reader-only filter remains `test-input`. When it joins a test-code filter
in the same cell, retain `test-code` and union the selectors. Preserve whole
binary and tier precedence, companions, and independent compile obligations.

For each changed declaration, retain its direct matches and the reason
for each widening decision. Show the resulting selection by package and
tier after combining inputs and fallbacks. Keep uncertainty local to the
packages and consumers it can affect. A gap in one package cannot erase
precise findings in an independent package.

The report gains tests found in dependent packages. Raise its version from 1
to 2 and update its reader, `ci-rollup`. Compare against actual test results
by package, target, test and environment. A dependent package can run for an
independent reason. Count observed failures omitted by the proposal as
possible misses. Distinguish failures already named by the search from
those caught only by widening. A possible miss requires review before
attribution to the change. Mark tests without execution evidence as unobserved and
exclude them from both successes and misses.

Replay representative small fixes, broad refactors, formatting-only and mixed
diffs against the same baseline, locally on one machine. Include small
package edits within large PRs. Verify which edits affect shipped code and
separate savings already provided by test-only narrowing. Record tests,
binaries, tiers and compile checks omitted, analysis time, fallback reasons and
failures outside the proposed selection. Use existing run data for elapsed time
and runner minutes. Label estimates and report the sample size. Do not
extrapolate test counts directly to CI cost.

### What skipping tests of shipped code would require

No phase of this spec skips them. A later proposal must document its supported
cases, replay results, missed failures and fallback behavior, and answer the
three questions in
[What a proposal to run fewer tests must show](../../../ci-planner/docs/operations.md#what-a-proposal-to-run-fewer-tests-must-show):
how silent gaps are found, how callers in other packages are counted, and how
macOS failures are covered. That page still assumes a merge reruns the omitted
tests. Correct it: under "test once" the gap now applies to every system.

Keep any rule with an unexplained miss advisory. The author decides on
promotion, including what will catch a test the search missed. A narrowed pass
proves only what ran and never counts toward a release. Preserve `ci-gate`, and
the schedule in which pull requests complete Linux and macOS and merges
complete Windows and WSL2.

## Phase 4 — Planned prompt integration

Extend Darkmatter's existing `blast_radius()` with formatting and dependent
details. Preserve its base and depth options. Keep `ctx.docs_blast_radius` and existing prompts working.
The function provides the structured data originally proposed for
`ctx.blast_radius_symbols` and `ctx.blast_radius_tests`. Dedicated shorthand
properties can remain a separate usability decision.

| A prompt author wants | Where it is |
|---|---|
| Changed symbols and their classes | `report.changes[].declarations` |
| Edited tests, including removed ones | The same, where `test` is true |
| Tests a change reaches, with the path to each | `report.brackets[].candidates` |
| Public API changes | The same declarations, where `interface_changed` is true |
| What was searched, and what was not | `report.coverage` |
| Formatting-only edits | **New:** a `formatting: true` option, which adds them to `changes` |
| Affected symbols that are not tests, with the path to each | **New:** a `dependents` list on each changed declaration |

For example, a review prompt could include the following.

```md
---
report: "{{ blast_radius({base: 'default', formatting: true}) }}"
---

Review {{ as_json(report.changes) }} against the callers listed with each change.
Check which behaviors {{ as_json(report.brackets) }} covers.
Explain any gaps listed in {{ as_json(report.coverage) }}.
```

Resolve at most once per comparison in a composition request. Reuse
the captured repository context and access policy. Distinguish unavailable
analysis from a successful empty result. Preserve the separate meaning of
existing `blast-radius` frontmatter. A prompt author needs no CI configuration.

The report and the planner share Tree Hugger's findings, not their conclusions.
The report compares the files on disk and searches two steps by default. The
planner compares two commits and searches three. Given the same files, scope
and depth, the findings must match.

## Acceptance cases

Verify locally with paired snapshots and existing replay tools.

**Phase 1**

- Compare an unchanged tree with the same tree after `cargo fmt --all`, using
  a fixture with a nonempty diff limited to supported formatting rules.
  Only the informational report and actual revision metadata may differ.
  Verify reuse of eligible evidence as well as the selected work.
- For each normalization rule, pair a positive fixture with a similar edit
  that changes meaning, such as `(x,)` to `(x)`, and show that the second is a real change.
- Format a file containing two functions and edit one body. Compare with
  the body edit alone. Both reach the same symbols, tests and gates.
- Change whitespace inside a string, a doctest, or the arguments of a macro
  outside the standard library. Preserve each observable effect.
- Format a file that a source-scanning test reads. Only that test is selected,
  and a pass recorded before the edit does not satisfy it.
- Combine a meaningful edit with a formatted source read by a different
  package. Preserve both routes. Verify a build script, shipped embed,
  shadowed macro, column shift and unresolved reader each retain coverage.
- Exercise the four [executable controls](spikes/formatting_probe.py) through
  both selection and evidence lookup. Preserve the affected checks for
  `line!`, `column!`, source embedded by `include_str!` and a user-defined
  `vec!` that distinguishes a trailing comma. Reject stale evidence for
  each affected input. Report unsupported formatter rewrites separately.
- Repeat the same filtered selection across a formatting-only revision.
  Prove reuse for an unaffected selection and refusal for a changed raw reader.
  Check both a reader alone and a reader joined to a changed test helper.
- Compute the digest of one file with LF and with CRLF line endings on disk.
  The planner reaches the same result.

**Phase 2**

- Preserve the earlier review fixes. A directly resolved helper call cannot
  hide a use inside an attribute string or format capture. Retain every
  possible tier of a macro-generated test binary when widening.
- Change a private helper reached through a public method in another
  package. Show the downstream test and reference path. Change the public
  signature separately and show the additional compatibility risk.
- Remove a variant and move a method. Preserve former consumers and avoid
  conflating same-named methods on different types.
- Reorder two enum variants. The enum is reported as changed.
- Make a private function public, and add an attribute to another. Each gets
  its own class, and both still count as interface changes where they did before.

**Phase 3**

- Combine a known caller with unresolved trait dispatch or a depth limit.
  Report the known match and the gap. CI retains sufficient ordinary scope.
- Pair an explicit `cmp` call with operator-driven tests. Show which
  tests were reached and which were retained by fallback. Compare against
  observed execution and flag any unaccounted miss.
- Combine an uncertain edit, a dependent that consumes it and an unrelated
  small package edit. Widen the affected routes without widening the
  independent proposal. Preserve its ordinary required plan.
- Compare the library, CLI and planner candidate report for identical
  snapshots, scope and depth. They must agree on findings. When prompt support
  lands, verify the same agreement through Darkmatter and Claudine.
- Show that the plan for a change to shipped code is the same with and without
  the candidate report.

## Documentation to update

- `tree-hugger/docs/blast-radius.md` and
  `tree-hugger/docs/symbol-reports/changed-files.md`: the formatting rules, the
  new classes, and analysis across packages.
- `docs/cicd/test-inputs.md`: formatting-only changes and tests that read source.
- `evidence-client/docs/input-identity.md`: how a Rust file is hashed.
- `docs/cicd/schema-versions.md`: every version raised above.
- `ci-planner/docs/operations.md`: the candidate report and its three questions.
- `darkmatter/docs/topics/blast-radius-report.md` for the report schema and,
  in follow-up work, the prompt options.
- `docs/dependencies.md` and `evidence-client/docs/dependencies.md`: the new
  dependency on `tree-hugger`.

## Follow-up findings and planning decisions

### Phase 1 — Cache normalized Rust inputs

In the [identity experiment](spikes/identity-performance.md), sharing a map
across five revisions reduced 10,626 parses to 2,168. With only the oldest
revision cached on disk, a fresh process parsed 49 of 2,125 paths at the
new head in 0.34 seconds, down from 5.38 seconds cold. Changing whether a
consumer read an unchanged blob as text still changed its identity.

Plan for persistent local reuse alongside in-process caching. Key normalized
digests by blob and normalization version. Recompute on missing, damaged or
incompatible entries. Benchmark the integrated gate calculation, including
reader discovery, against the [current L1 baseline](spikes/baseline-v2.md)
before settling on storage. The prototype measured explicit paths only.

### Phases 2 and 3 — Guard against incomplete trait resolution

The [two-crate experiment](spikes/cross-package-resolution.md) found six
downstream calls that both depths missed without warning. Adding two
qualified calls produced valid matches and defeated the empty-result
fallback. Preserve both versions as a regression case. Widen the advisory
selection for affected consumers of trait implementation changes until
the analysis accounts for implicit operators, generic and dynamic dispatch.
Keep depth three as the default. Increasing depth recovered only a longer
call chain.

The [extracted consumer checks](spikes/downstream-examples.md) both failed
after a body edit that still compiled. Trace downstream behavior even when
the public signature is unchanged. Validate the proposed fallback against
full packages during Phase 3.

### Before enforcement — Replay historical failures

Before proposing enforcement, replay failures attributable to code changes
against the candidate report. Count missed failing tests by environment and
record unavailable evidence separately. If the available runs cannot answer
this question, use controlled local changes that cause known tests to fail
and label those results separately. This evaluation needs the improved
candidate report and does not block planning.
