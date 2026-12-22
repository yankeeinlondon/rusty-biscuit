---
kind: feature
created: 2026-12-04
status: finalized-spec
area: tree-hugger
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: true
reviewed-by: codex/gpt-6.1-sol
reviewed-on: 2026-12-04
review-iterations: 4
implemented: true
depends-on:
    - 2026-12-06-blast-radius-search-loops
related:
    - 2026-12-04-blast-radius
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

# Blast radius: report the tests a change reaches, as runnable names

## Why this exists

`hug blast-radius` lists the declarations a change touched and what depends
on them. An agent wants the next step: which tests to run. The report
narrows the tests today, but a caller cannot turn it into a test run without
re-deriving facts tree-hugger already holds.

The change joins three capabilities: recognize test entry points, follow
references back to them, and place their names in Cargo test targets. It
is the first piece of `2026-12-04-blast-radius`, the Claudine command that
will consume it. This specification changes tree-hugger only; it does not
implement that consumer or change CI scheduling.

## What a run shows today

Measured on 2026-12-04 in `darkmatter/lib`, against the commit before the
final phase of `2026-11-30-log-entries` closed (129 files changed), with
`--depth 2`:

| Measure | Result |
|---|---|
| Changed declarations | 412 (216 modified, 165 added, 12 removed, 19 file-level) |
| Exported signature changes outside test code | 2 |
| Exported additions and removals outside test code | 15 |
| Dependent references | 4,619, from 1,828 distinct owners in 279 files |
| Owners in test code (judged by path) | about 1,200, of roughly 7,100 tests in the package |
| References with no owning declaration | 458 |
| Time, `--count` only | 5 s |
| Time, with dependents | 48 s first run, 29 s second run (1,117 files searched) |

The report narrows the tests, but it cannot be turned into a test run
without work a caller should not have to do:

1. **A dependent is not marked as a test.** Its owner carries an ID, a name,
   a qualified name, and a kind. A full record has `visibility.is_test`, but
   that means "test-only code": a fixture helper and a test both have it.
2. **Many dependents cannot be run.** Owners such as
   `reported_codes::report_for` and `Fixture::view` are helpers; the tests
   that call them are what matters. A tenth of the references have no owner
   at all.
3. **The name is not one nextest accepts.** The report gives
   `reported_codes::report_for` in `darkmatter/lib/tests/l1/findings.rs`.
   Nextest needs the package, target kind, binary name, and path from the
   crate root:
   `findings::reported_codes::pending_section_target` in binary `l1` of
   package `darkmatter`.

## What changes

1. **Recognize test entry points.** Distinguish a function that declares a
   test from helpers that merely live in test-only code.
2. **Report reached tests separately from ordinary dependents.** Keep the
   helper declarations and their evidence, and add a per-change test list
   that callers can use without reconstructing the walk.
3. **Give each placed test a nextest selector.** Include the Cargo package,
   target kind and name, and the test's module path. Keep tests whose
   placement cannot be proved, with a reason and no invented selector.

Here, **runnable** means a source declaration recognized as a test entry
point. It does not promise that a particular build includes it. Tree Hugger
does not compile, expand macros, evaluate features, or execute nextest.
The consumer compares selectors with its nextest listing using the same
features, target selection, and platform as its intended run. A selector
matching nothing is an unresolved selection to report, not a passing test.

The report is a way to find candidate tests, not proof that other tests
cannot fail. Reference resolution already has documented limits; dynamic
calls, generated tests, unreadable sources, and the depth bound can hide
tests. The consumer chooses when to widen to a target or package run.

## Recognizing test declarations

The library package `tree-hugger` already uses
[`VisibilityFacet`](tree-hugger/lib/src/shared/schema_v2/facets.rs) for
test-only and other declaration flags. Add `visibility.is_runnable_test`
beside `visibility.is_test`, and copy both onto
[`DependentOwner`](tree-hugger/lib/src/package/references/mod.rs), the
declaration that owns a dependent's reference. The old `is_test` meaning
and the existing `--tests-only` and `--exclude-tests` selectors stay as
they are. A helper in `#[cfg(test)] mod tests` is still test-only, but is
not a test entry point.

For this Rust-only feature, recognize module-level free functions marked
with `#[test]`, `#[tokio::test]`, `#[rstest]`, or `#[rstest::rstest]`,
with or without arguments (`#[tokio::test(flavor = "multi_thread")]`).
Recognize these literal attributes inside `cfg_attr` too, without claiming
its condition is enabled. A nested function, method, `#[rstest::fixture]`,
`#[serial_test::serial]`, or tracing attribute alone is not an entry point.
Do not treat an arbitrary attribute ending in `::test` as a supported test
macro. Attribute aliases and other test generators are outside this first
version; the docs must enumerate the recognized spellings.

Ordinary tests use an exact name. An `rstest` declaration uses a family
selector: the source name itself or descendants separated by `::`, because
case and value expansion can introduce several runtime names. For example,
`checks::parses` selects `checks::parses` and
`checks::parses::case_1`, but never `checks::parses_more`. A nonparameterized
`rstest` therefore still matches its single test. Do not invent case names.
Ignored tests remain candidates; whether to run them belongs to the consumer.

The new flag follows the existing Flags capability: uncomputed flags are
cleared on projection, and blast-radius requests the capability rather
than interpreting an uncomputed `false` as evidence. Other languages have
no newly inferred runnable-test flag in this feature.

## Finding the tests a change reaches

Use the existing captured package sources and reference resolver. A path
means a chain of source references, not proof of runtime execution. A use
through a function value can matter as much as a direct call.

- **Depth and identity.** A direct reference is distance 1; each reference
  to a helper adds one. `--depth N` bounds the entire path, with the
  existing default of 1. Identity includes the source declaration and its
  compatible Cargo module placement, so shared files cannot join unrelated
  target-specific paths. If the resolver cannot distinguish placements,
  withhold proof and record that limitation rather than inventing a route.
  Stop cycles and reuse searches for shared helpers; do not rescan the
  package separately for every changed declaration.
- **Several paths.** For one changed declaration, report each test
  placement once, using its shortest reference path when one exists.
  Among equally short reference paths, prefer the strongest weakest tier.
  Use a file fallback only when no reference path selects that placement.
  Keep a deterministic witness path with source locations explaining the
  result; enumerating every path is unnecessary. The same test may appear
  under several changed declarations, and the consumer can deduplicate its
  eventual run.
- **Changed tests.** An added or modified runnable test selects itself at
  distance 0, even with no callers. This is a `changed_test` selection, not
  a fabricated reference edge. A removed test never becomes a runnable
  current-side selection. Surviving references to a removed declaration
  continue using the existing pinned-base evidence, then follow current
  helpers to current tests; retain the evidence that the initial use is
  dangling.
- **Uncertain references.** Keep the existing rule for ordinary dependents:
  only `established` and `resolved` edges are followed. A directly reached
  test with `name_only` evidence is reported as a candidate. By default the
  test search follows proven edges only. `--include name-only-test-paths`
  also follows `name_only` references through helpers, for the test list
  alone (see [the ruling](#ruling-uncertain-references-through-helpers)).
- **No declaration owner.** First associate a closure or anonymous region
  with its enclosing callable, when the captured syntax proves one, for
  this test search only. A closure inside one test then selects that test;
  a closure inside a helper continues through that helper's users. Preserve
  ordinary dependent ownership and evidence as reported today. A remaining
  ownerless `use` site does not trigger a test fallback, though its import
  evidence remains available in the ordinary report. Other ownerless sites
  conservatively select every recognized test in the same file and
  compatible target placement. Mark these as `file_fallback`, not as proven
  references from every test. This expansion uses the site's distance; it
  is not an extra reference edge.

The fallback may find no tests in a shared helper file. Report that
ownerless impact as a coverage limitation, so a consumer can widen the run;
an empty test array alone must not imply that nothing needs testing.
Likewise, identify when the depth bound leaves unexpanded helpers. Preserve
existing unreadable-source, recovered-parse, and configuration limits.

This feature adds tests for selected **symbol** changes. File-level changes
(for example an edited import outside a declaration) do not acquire a
reference walk here. Report that test discovery is unavailable for such an
entry. Formatting-only entries and modes that skip dependents also skip
test discovery. None of these states is a searched, empty test result.

## Placing names in Cargo targets

The library package `tree-hugger` builds module trees in
[`rust/crates.rs`](tree-hugger/lib/src/package/references/rust/crates.rs).
Reuse that model instead of inferring names from file paths. It already
selects explicit and conventional roots, but it does **not** yet retain all
the target metadata this feature needs.

Extend the shared Cargo manifest model in
[`CargoTarget`](tree-hugger/lib/src/package/manifest.rs) and the selected
roots to retain each target's kind, name, root source, `test`, `harness`,
`required-features`, and library `proc-macro` setting. Apply Cargo's defaults
for omitted settings. Wrong field types follow the existing strict manifest
error contract. Preserve distinct targets even when they use the same root
file; the current generic target-root identity is insufficient for that.
Build scripts are never test targets. A custom `harness = false` target
cannot receive a libtest name selector; retain its candidate with the
`unsupported_harness` reason. Expose default test enablement and required
features without deciding which build flags the consumer should use. See
the [Cargo target contract](https://doc.rust-lang.org/cargo/reference/cargo-targets.html).

For every reached test, retain each compatible module placement:

- The runtime name comes from declared module names from the crate root,
  not directories or the source file's stem. A literal unconditional
  `#[path]` changes the loaded file, not that module's name. Shared source
  can yield several names, even within one target.
- Respect explicit target paths, automatic-discovery switches such as
  `autotests = false`, custom library names, and Cargo's hyphen-to-underscore
  normalization where it applies. Unit tests in a library and binary with
  the same name remain distinct by target kind. Supported kinds follow
  nextest: `lib`, `proc-macro`, `bin`, `test`, `example`, and `bench`.
- Feature or platform gating alone does not erase a syntactically definite
  module path. It remains a candidate to reconcile against a build.
  Conditional `#[path]`, competing placements, macro-generated modules,
  and graph expansion limits must not supply a guessed exact name. Keep
  known placements and record any unresolved placement separately.
- A test no crate root reaches is `unplaced`. Include its file, declaration,
  and a typed reason such as `no_crate_root`, `conditional_module_path`, or
  `incomplete_module_graph`. A declaration in a directory scope without a
  Cargo package is retained with `no_cargo_package`. No filter is emitted
  for an unresolved placement.

A placed ordinary test produces, for example:

```text
package(=darkmatter) & kind(test) & binary(=l1) & test(=findings::reported_codes::pending_section_target)
```

An `rstest` family uses the same package, kind, and binary restrictions,
with a boundary-aware test matcher, for example
`test(/^checks::parses($|::)/)`. Use explicit exact matchers for package
and binary names and escape both filter syntax and regular expressions.
Return structured names alongside the expression; the expression is data,
not a shell command. These rules follow the
[nextest filter reference](https://nexte.st/docs/filtersets/reference/).

## Report and cache contracts

Add `tests` alongside the existing `dependents` for each symbol change.
`tests: null` means discovery did not run, while `tests: []` means it ran
and found no candidates within its stated coverage. Each test entry carries:

| Field | Meaning |
|---|---|
| `file`, `owner`, `span` | Current test source and declaration identity |
| `selection` | `reference_path`, `changed_test`, or `file_fallback` |
| `distance`, `tier` | Shortest reference distance and weakest tier; tier is null for self-selection and file fallback |
| `evidence` | A deterministic witness, including an ownerless site or dangling origin when applicable |
| `placement` | `placed` or `unplaced`, with typed reasons for unresolved placement |
| `package`, `target` | Package name and target kind, name, root, and test settings; absent facts are null |
| `test_name`, `name_match`, `filter` | Crate-relative name, `exact` or `prefix` family matching, and nextest expression; unresolved names and filters are null |

When precise and fallback paths select the same placement, prefer the
precise selection; self-selection takes priority over both. Preserve
coverage limitations even when another path yields a selector. Order tests
by distance, selection, tier, file, declaration position, target kind and
name, then runtime name, with a documented fixed order for enums and nulls.

Expose typed test-discovery coverage beside each change: whether it ran,
the requested depth, whether uncertain paths were followed, the number of
`name_only` helper sites left unfollowed, unexpanded helpers at the depth
boundary, and ownerless impacts without a local test.
These are report limits, not a claim of complete runtime coverage or new
fatal errors. Preserve existing exit statuses. A consumer must read this
coverage as well as the selectors before treating an empty result as useful.

The listing, `--json`, and `--jsonl` carry the new facts, including unplaced
tests and limitations. JSON Lines retains its self-contained per-change
envelope. `--count` still counts changes and never performs test discovery;
`--no-dependents` skips it too. Existing change selectors still select
changed declarations, not which tests the report may discover.

Bump the blast-radius report version from 1 to 2 for the added output
contract, and advance the symbol schema's minor version for the new flag.
Update all serialized owners, schema examples, and affected consumers
together. Bump the extractor revision and update the positional stored
record format and wire version as required; old analyses must not supply
a false runnable-test flag.

Only source-derived facts belong in the persistent per-file cache. Cargo
target placement, runtime names assembled from module routes, and reached
test paths are reconstructed from the captured package on each invocation.
Keep cache projection, cold, warm, and disabled results equivalent. Reuse
the invocation's captured source and manifest bytes; do not invoke Cargo
or reread files to place each test. The existing timing sample already
establishes the cost of the search: no separate performance spike or
persistent reference-cache project is required for this feature.

Implementation updates `tree-hugger/docs/blast-radius.md`,
`tree-hugger/docs/cli.md`, `tree-hugger/docs/library.md`, and
`tree-hugger/docs/symbol-records.md`, plus the relevant repo skill pages and
any affected caller skills. Document recognized macros, depth behavior,
fallbacks, selector reconciliation, and coverage limits with examples.

## Other languages

Decided by the author on 2026-12-04, in `2026-12-04-blast-radius`: this
change is Rust only, and every language tree-hugger supports follows.
JavaScript, TypeScript, and Python come immediately after, then Lua, PHP,
and Go, then the rest.

So nothing added here may assume Rust in its shape:

- `visibility.is_runnable_test` means "a test entry point" in any language.
  Only its recognition rules are Rust's.
- A test's placement names the **runner** that runs it. The `package`,
  `target`, `test_name`, `name_match`, and `filter` facts above are the
  Cargo and nextest placement, carried under that runner's name, so a
  pytest or a JavaScript runner placement is added beside it and not
  squeezed into Cargo's fields.
- The reference walk, the selection kinds, distance, tier, evidence, and
  the coverage limits are language-neutral and are written that way.
- A reached test in a language with no placement support yet is reported as
  `unplaced` with the reason `unsupported_language`, never dropped.

## Tests

- Fast library fixtures cover test markers versus helpers and decorators,
  exact versus `rstest` family names, conditional markers, ignored tests,
  and nested functions that are not runnable.
- A helper reached by two tests yields both tests. Cover depth 1 versus 2,
  cycles, duplicate references, equally short paths of different strengths,
  shared helpers, a changed test at distance 0, and a removed declaration
  with a surviving test. For an uncertain helper, cover the default (no
  test, one unfollowed site counted) and `--include name-only-test-paths`
  (the test at tier `name_only`), and that ordinary dependents are the same
  in both.
- Cover a closure inside a test, a closure inside a helper, an ownerless
  import, a genuine file fallback, and a shared helper file with no tests.
  Assert that fallback selection never claims a proven test-reference path.
- Placement fixtures cover a library test module, a binary unit test,
  an integration binary whose `main.rs` declares modules, custom names and
  paths, automatic discovery disabled, two targets sharing a root, one
  shared file mounted under different module names, and an unreachable
  file. Include conditional paths, test-disabled and feature-gated targets,
  `harness = false`, and a library and binary with the same name. Assert
  that incompatible module routes never become a proven cross-target path.
- Check the package, target kind, binary name, and ordinary or family
  selector against a frozen nextest JSON listing from a small fixture
  package. Establish that listing with one bounded maintainer
  `cargo nextest list` run; do not compile a nested Cargo package in every
  L1 test. Include a nonparameterized `rstest`, expanded cases, a similarly
  prefixed neighboring test, and raw identifiers. Exercise selector
  escaping through the consumer's parser or nextest filter parser.
- Compare library, JSON, JSON Lines, and listing facts, skipped versus empty
  discovery, deterministic ordering, and unchanged count and exit behavior.
  Verify cold, warm, disabled, narrowed, and widened cache results, an actual
  warm hit, and refusal to reuse the previous extractor revision. CLI tests
  use a scratch repository and their own `TREE_HUGGER_DB`.
- Follow the monorepo test toolkit and canonical recipes: `just test` and
  `just lint` from `tree-hugger/`; add styled-view coverage to the existing
  terminal suite and run `just test-l2` with background visibility. New
  terminal tests must never take focus. Fixtures and assertions must work
  on macOS, Linux, native Windows, and WSL2; report paths retain the existing
  checkout-relative `/` form.

## Non-goals

- References from other packages. The search stays inside one package.
- Storing resolved references. The second run above still took 29 s with
  every file's analysis cached, so this is the next performance question,
  but it does not block correct output.
- Languages other than Rust, in this change. See "Other languages" for
  what this change must leave room for.
- Building or running tests, evaluating build configurations, arbitrary
  macro expansion, custom harness protocols, or proving test completeness.
- Selecting tests for file-level changes or changing CI scope and gates.

## Ruling: uncertain references through helpers

Decided by the author on 2026-12-04.

Today a reference known only by its name is reported at distance 1 and is
never followed further. An unresolved `parse()` in `helper`, followed by a
proven call to `helper` in `checks::valid`, could produce a candidate test
at distance 2. Following such names recovers useful tests, but a common
name can connect many unrelated helpers.

**The test search follows uncertain paths only when asked.**

- By default only proven edges are followed. The example produces no test,
  and the change's test-discovery coverage counts one `name_only` helper
  site left unfollowed, so a consumer knows when to widen.
- `--include name-only-test-paths` follows `name_only` references through
  helpers, bounded by `--depth`. The example then produces `checks::valid`
  with tier `name_only` and distance 2. Every later edge on such a path
  keeps the path's tier at `name_only`.
- Ordinary dependents keep their proven-only walk under either setting.
- The existing `--include name-only` controls ordinary row presentation
  only; its five-file listing threshold never truncates test discovery or
  changes the reached set.

Rejected: always following uncertain paths (large searches and unrelated
tests in default runs), and never following them (a consumer must widen to
the package whenever an uncertain helper exists).