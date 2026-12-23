---
spec: 2026-12-04-runnable-test-dependents/spec.md
created: "2026-12-16T21:24:25-08:00"
written-by: claude/opus
---

# Summary: runnable test dependents

## What was built

`hug blast-radius` now tells a caller which Rust tests a change reaches and
how to run them. Each changed symbol carries a `tests` list beside its
`dependents`. Each entry says how the test was selected (`changed_test`,
`reference_path` or `file_fallback`), gives the distance and weakest evidence
tier, and includes a witness path with source locations. When the test's
Cargo placement is known, the entry also has a nextest selector such as
`package(=demo) & kind(lib) & binary(=demo) & test(=tests::plain)`. An
`rstest` test gets a boundary-aware family matcher instead. A test that
cannot be placed is kept as `unplaced` with a typed reason, for example
`unsupported_harness`, `no_crate_root` or `incomplete_module_graph`.

A `test_discovery` block on each change separates "not searched" (`tests:
null`) from "searched, found nothing" (`[]`). It also counts the coverage
limits a consumer must read before trusting an empty list: name-only helpers
left unfollowed, helpers at the depth bound, ownerless sites without a local
test, and unproved placements. `--include name-only-test-paths` follows
uncertain references through helpers, as the author ruled. Symbol records
gain `visibility.is_runnable_test` (schema 5.4, extractor revision 72, wire
version 4). Both test flags now appear on every dependent owner and on `hug
refs --json` owners. The blast-radius report is at version 2.

Packages changed: `tree-hugger` (library: extraction, Cargo manifest loader,
placement, reference search and test walk, report types), `tree-hugger-cli`
(the `hug` listing, JSON and JSON Lines output, `refs` owners). The repository
also changed the root `Cargo.lock` (patch upgrades of `regex`, `regex-syntax`
and `winnow`), `docs/dependencies.md` and the `tree-hugger` repo skill.

## Departures from the spec

The spec itself was followed. Each departure below is from the plan's method,
or is a choice the spec left open. All of them are recorded in the
`decisions-for-review` frontmatter of `implementation-log.md`, and review 1
accepted each one.

- **Package-wide `incomplete_module_graph`.** One item-position macro such as
  `thread_local!` anywhere in a package gives *every* test an extra targetless
  unplaced row. The spec asks for this conservative behavior. On the
  `tree-hugger` package it doubled the `Tests` block: 9,568 of 19,142 rows.
- **The test walk runs after the ordinary search finishes,** sharing a memo,
  instead of the plan's single batched scheduler. Running it last means
  test-only searches can never change the ordinary report. The cost is one
  extra search call per level.
- **Selectors are checked with nextest's `Filterset::parse`**
  (`nextest-filtering`), not the planned `NameMatcher` evaluator, which the
  crate does not export. This added the test-only dependencies `guppy` and
  `nextest-metadata`.
- **Terminal output:** skipped and formatting-only changes print no `Tests`
  block. The plan asked for distinct text; the JSON output keeps the full
  distinction.
- **A non-Rust change reports `status: searched` with `tests: []`,** because
  no other language recognizes tests yet. This is documented, but a consumer
  must not read that empty list as "nothing to test".
- **Ordinary dependents changed.** The repair for review 1 makes same-file
  named imports (`use super::helper;`) visible, so ordinary reports now gain
  dependents that the plan's "ordinary output unchanged" check had treated
  as fixed. The log entry under Phase 5 carries a dated correction.
- Smaller choices: `#[::tokio::test]` (with a leading `::`) is not
  recognized, an unusable manifest maps to `no_cargo_package`, and the
  target's `name` is optional when the package name is missing.

## The review/fix cycle

| Review | Reviewer | Findings | Repair |
|---|---|---|---|
| 1 | codex/gpt-6.1-sol | 3 high: (a) a same-file named import (`use super::helper;`) hid both the dependent and its tests, with every limit counter at zero; (b) for a removed declaration, the historical proof was reduced to one package-wide answer, so a shared file mounted in two test targets selected no tests or the wrong target's tests; (c) `hug refs --json` owners lacked the test flags the plan required | All fixed, 53 ledger rows, about 1 h. Repairs: the `tree-hugger` `search.rs::occurrence_tier` file exclusion was removed; current absence and base resolution are now paired per module context (`removed_pairs`, `PlacementIdentity`); a `tree-hugger-cli` `OwnerMeta` was added to `refs`. Cross-OS checks passed on Windows, WSL2 and macOS. |
| 2 | codex/gpt-6.1-sol | 2 high, marked as recurrences of review 1's historical-proof finding: (a) the review 1 repair identified a module route by its file-wide inline-module index, so inserting an unrelated `mod` earlier in the file lost the route; (b) one proven placement raised a site's whole tier, so a feature-gated, uncertain binding in a second target was dropped even under `--include name-only-test-paths` | Both fixed, 37 rows, about 30 min. Routes are now identified by authored module names and file paths. Proven, uncertain and unproved contexts are kept separate per placement through the walk. |
| 3 | codex/gpt-6.1-sol | 1 low: the Rustdoc on `UnplacedReason::UnprovenModuleRoute` (`tree-hugger`) still described the behavior review 2 had replaced | Comment fixed after a sweep of 90 matches in 21 files; 4 min. |
| 4 | codex/gpt-6.1-sol | None | Production ready. 7,376 L1 tests pass; lint and L2 (tmux) pass. |

It took **four reviews**, three of them repair cycles, to reach production
ready. The author did not have to rule on anything: no review had a blocked
finding or a human-review item. The repair sweeps ran about 1.5 hours
in total.

## Lessons learned

### 1. Per-placement facts were collapsed to one value (reviews 1, 2 and 3; most expensive)

**What happened.** The plan's central requirement (rules 12, 13 and 15) is
that every reference fact belongs to a specific Cargo module placement. The
first implementation replaced that requirement in three places with an
aggregate. It used target compatibility when exact pairs were missing, one
package-wide historical answer for removed declarations, and one tier per
source site. It logged the first two choices as "decisions for review" rather
than treating them as gaps. Review 1 caught the aggregates. Its repair then
built cross-snapshot identity from `ModNode.local`, a preorder index that is
valid for one parse only (review 2a). The repair also kept the single-tier
promotion in `tree-hugger`'s `search.rs::site_tests` (review 2b). The second
repair changed behavior but left the old explanation in a Rustdoc comment,
which cost review 3.

**What finally worked.** Three changes:

- Identify routes by authored module names and file chains, with
  written-attribute discriminators for repeated names (`rust/facts.rs`
  `inline_route`/`module_by_route`, `rust/placement.rs`
  `rust_placement_identity`).
- Carry proven, `uncertain` and `route_unresolved` contexts separately on
  `SiteTests` through `test_walk.rs::admissible`.
- Run a generated six-collector matrix (call, usage, field initializer and
  read, impl, relation) in `blast_radius_test_placements.rs`, with each case
  in mixed, uncertain-only and removed variants.

**What would have prevented it.**

- **Write specs and plans this way:** when a rule says "per placement" (or
  "per context"), the plan must name the data type that carries the
  per-placement fact from capture to output. It must also list a **mixed
  fixture** as a required test: one shared file with a proven context, an
  uncertain context, and a removal in only one target. This spec's test list
  covered "incompatible routes never join" but had no mixed or
  removed-in-one-target case. Those are the exact shapes that failed.
- **`prompts/` (the shared implement-plan prompt):** a decision that replaces
  a plan rule with a weaker guarantee is a gap. The implementer either
  implements the rule or stops; such a choice does not go into
  `decisions-for-review`. Review 1 rejected decisions 12, 13, 21 and 22 on
  exactly this ground.
- **Repo skill `.claude/skills/tree-hugger/` (`cli-architecture.md`):** state
  that identity across the base and current snapshots never uses positional
  indices (`ModNode.local`, `module_at(byte)`), only authored routes, as
  ordinary `positions` already does.
- **`prompts/` (the shared review-repair prompt):** before a repair closes,
  run the comment and doc sweep that CLAUDE.md's authoring discipline
  requires for any behavior change. The review 3 repair did this as a grep
  inventory in four minutes. Done in the review 2 repair, it would have saved
  a full review iteration.

### 2. Known gaps were documented instead of fixed (review 1a and 1c)

**What happened.** The implementer found the same-file import defect during
Phase 5 and documented a workaround. It also chose not to add flags to `hug
refs` owners, even though plan rule 5 named them explicitly. Both shipped to
review as known, recorded gaps.

**What finally worked.** The fixes were small. Removing a file-based
exclusion in `occurrence_tier` (`tree-hugger`) and adding an owner projection
in `cli/src/refs.rs` (`tree-hugger-cli`) were each about an hour's work with
their tests.

**What would have prevented it.**

- **Write plans this way:** map every rule to a named test. Rule 5 had none
  in the plan, so nothing failed when the CLI dropped the flags.
- **`prompts/` (implement-plan):** repeat CLAUDE.md Rule 5 (when the only
  question is whether to fix something, fix it). A defect that changes this
  feature's output is fixed inside the feature, not logged.

### 3. Defects caught before review that belong in earlier gates

These were not findings, but each was caught only in Phase 5:

- **A 17× slowdown** (165 s against 9.8 s on a real 508-change diff). A
  whole-file parent index was built once per placed test. Fixed, with a
  regression counter and a note in `analysis-pipeline.md`.
- **Archive-unsafe fixture paths**
  (`concat!(env!("CARGO_MANIFEST_DIR"), …)`). Phase 2 introduced them; the
  `archive-path-guard` companion suite only caught them in Phase 5.

**Prevention:** the plan should require the real-diff timing check in the
phase that adds per-item work (Phase 2 here). The `rust-testing` skill should
list `archive-path-guard` among the phase gates when a phase adds test
fixture paths.

## Follow-up work

- **Commit the review repairs.** Reviews 1–3 repaired 23 files that are still
  uncommitted on `feat/fix-sequence`. The last commit is the Phase 5 close,
  `763bfc21b`.
- **Reduce `incomplete_module_graph` noise.** Today the package-wide flag
  doubles the test list of any package that contains an item-position macro.
  Scope it to the crate or module that holds the macro call. This needs new
  graph state in `tree-hugger`'s `rust/crates.rs`; the decision point is
  `placement.rs::unresolved_contexts`.
- **Make limited-route reasons finer.** Today an unresolved route applies to
  every test in its file, and every `possible` node is reported as
  `conditional_module_path`. A reason field on `ModNode` would fix both.
- **Performance.** Possible improvements are a single batched scheduler for
  the ordinary and test frontiers, and reuse of a changed declaration's
  first-level search when it is reached again as a helper. The larger item
  is a persistent resolved-reference cache: the spec's 29-second warm run is
  still unaddressed and was a spec non-goal.
- **Owner recovery.** `search.rs::test_owner` does not check for an
  intervening item, such as an `impl` nested in a function, between a closure
  and its enclosing callable. No harmful case was reproduced.
- **Recognizer edges.** Consider accepting `#[::tokio::test]`, and
  `crate-type` on examples.
- **Evidence gaps.**
  - The Kitty L2 rendering has not run anywhere yet. CI's `tree-hugger-cli`
    L2 policy covers it.
  - Windows slow tests run at 5–8 s under contention (1.3–2.2 s alone). They
    are mostly older resolution and ownership groups. No tuning was
    attempted.
  - The WSL2 slow tests sit 0.05–0.5 s over the threshold and were not
    measured alone.
- **The next languages and the consumer.** JavaScript, TypeScript and Python
  test recognition come next, per the spec. After that comes the Claudine
  consumer feature `2026-12-04-blast-radius`, which must reconcile selectors
  against a real `cargo nextest list` and read `test_discovery` before it
  trusts an empty list.
