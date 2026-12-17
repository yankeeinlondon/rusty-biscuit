---
spec: tree-hugger/features/2026-12-06-symbol-index/spec.md
plan: tree-hugger/features/2026-12-06-symbol-index/plan.md
implemented-by: claude/opus
started-phase: 1
source_files_during_phase_1:
    - tree-hugger/lib/src/lib.rs
    - tree-hugger/lib/src/symbol_index_trial/mod.rs
    - tree-hugger/lib/src/symbol_index_trial/pin.rs
    - tree-hugger/lib/src/symbol_index_trial/fixtures.rs
    - tree-hugger/lib/src/symbol_index_trial/expected.rs
    - tree-hugger/lib/src/symbol_index_trial/observe.rs
    - tree-hugger/lib/src/symbol_index_trial/tests.rs
    - tree-hugger/lib/examples/symbol_index_trial.rs
docs_updated_during_phase_1: []
docs_created_during_phase_1:
    - tree-hugger/features/2026-12-06-symbol-index/trial/inputs.md
    - tree-hugger/features/2026-12-06-symbol-index/trial/fixtures.md
    - tree-hugger/features/2026-12-06-symbol-index/trial/packages.tsv
skills_files_updated_during_phase_1: []
packages:
    - tree-hugger
decisions-for-review:
    - |-
      The trial harness was started in Phase 1, not Phase 2. The plan puts the
      harness in Phase 2 as a single file, `tree-hugger/lib/src/symbol_index_trial.rs`.
      Pinning the inputs (preflight, base tree, ignore and boundary rules) and
      checking the fixture answers both need crate-internal Rust code, so Phase 1
      created the hidden module as a directory, `tree-hugger/lib/src/symbol_index_trial/`
      (pin, fixtures, expected, observe, tests), and an example with `pin` and
      `fixtures` subcommands. Phase 2 adds its index and timing code beside them.
      The alternative was shell or Python scripts over `git ls-tree` plus hand-written
      expectations. Those would have been quicker to write, but they would not have
      reused the scanner's own ignore and boundary code, and nothing would check the
      expectations against what the code actually does. To undo this, move the files
      into a single file, or delete `pin.rs` and recompute the counts some other way.
      All of it is disposable and is removed in Phase 5.
    - |-
      Some suggestion rules were filled in where the plan leaves them open. (1) A
      public route spelling that includes its module path, such as
      `shapes::Measure::size`, counts as an extra qualified name, so the shared
      selector can match it. (2) The "simple spelling" of a member that lives inside
      a type, such as `size`, matches nothing, because a name pattern matches the
      in-file qualified name (`Measure::size`). A member therefore goes straight to
      its exposed qualified name. (3) Public modules, traits, enum variants, and
      trait methods are suggested in the second group, after functions, structs, and
      enums. (4) A field and a trait-impl method that share the name `Plain::size`
      are both left out, because even `src/shapes.rs#Plain::size` matches both. The
      alternatives were to suggest only functions, structs, and enums, or to let a
      path-qualified spelling pick between members by kind. Either choice changes
      only the `suggestions` list in `expected.rs` and the matching test.
    - |-
      A name glob uses the existing `glob_match`, where `*` also matches `::`. As a
      result, `src/*.rs#run*` also selects the locals `run::input`, `run::total`,
      and `run_text::input`. Plan rule 4 names `glob_match`, and the expectation
      follows it. The alternative is a `*` that stops at `::` boundaries, which
      authors may find easier to predict. It would have to be decided before the
      selector ships, and it would change one selection in `expected.rs`.
    - |-
      Inserting a blank line above a declaration (the span-shift variant) is
      expected to trigger a full package rebuild, not the file-only fast path. Plan
      rule 10 admits only edits confined to ordinary function bodies on the first
      fast path, and this edit falls outside any body. The alternative is to also
      accept whitespace-only or comment-only edits outside bodies when no locator
      changes. That would give more single-file refreshes, at the cost of one more
      equivalence proof in Phase 2. Only the `upkeep` value of that variant would
      change.
    - |-
      Sniff's package table is used exactly as reported, and it includes fixture
      workspaces such as `scripts/ci/fixtures/feature-attribution` and their member
      crates. These count as packages, so their sources are eligible: the scanner's
      default `**/fixtures/**` exclusion is measured from the scope root, which here
      is inside the fixture tree. Nested crates under them that Sniff does not list
      (the `vendor/*` crates) are flagged as unseen inputs. The alternative was to
      drop packages under excluded globs from the trial's denominators. That would
      lower the checkout's eligible count slightly and change only the size
      estimate's denominators in Phase 2.
message-to-agent: |-
  Phase 1 already created the trial harness as a hidden directory module,
  `tree-hugger/lib/src/symbol_index_trial/` (`mod.rs`, `pin.rs`, `fixtures.rs`,
  `expected.rs`, `observe.rs`, `tests.rs`), exposed as
  `#[doc(hidden)] pub mod symbol_index_trial` in `lib.rs`, plus
  `tree-hugger/lib/examples/symbol_index_trial.rs` with `pin` and `fixtures`
  subcommands. Add the Phase 2 index, refresh and timing code there (for
  example a new `harness.rs` and more example subcommands); do not create the
  single file `symbol_index_trial.rs` that the plan names, because it would
  clash with the directory module.

  Pinned inputs are in `tree-hugger/features/2026-12-06-symbol-index/trial/inputs.md`:
  commit 763bfc21ba323cce60177ffb780bdf89fc77991d; darkmatter/lib has 1,178
  eligible sources (1,177 Rust), the claudine area has 1,770 (claudine/lib 851),
  and the checkout has 7,156 (6,539 Rust, 617 other). Use these as the size
  estimate's denominators.

  Every control fixture's expected answers are data in `expected.rs`
  (rendered in `trial/fixtures.md`). `observe::observe(root)` returns today's
  declarations, proven links, name-only leads and limited regions in the same
  shape. Compare the trial index's two graph directions against it, and against
  `expected::rust(variant)` for each variant. Its tests must stay green: a change
  to an expectation is a design change and belongs in `decisions-for-review`.

  The plan's version numbers are stale: `SchemaVersion::CURRENT` is 5.4,
  `EXTRACTOR_REVISION` is "72", and `SECTION_WIRE_VERSION` is 4. Also,
  `test_walk.rs`, `rust/placement.rs` and `blast_radius/tests_report.rs` now
  exist.

  The working tree holds uncommitted edits from another session's
  2026-12-04-runnable-test-dependents work (`tree-hugger/lib/src/package/references/*`,
  `blast_radius/tests_report.rs`, `tests/l1/resolution_rust.rs`, cli files, and
  docs). Leave them alone. Pin measurements to the commit, never to disk.

  Build once with `cargo build --locked --release -p tree-hugger --example
  symbol_index_trial` from the repository root, and always set
  `TREE_HUGGER_DB` to a path under `/tmp/symbol-index-trial/`.
---

# Implementation Log for 2026-12-06-symbol-index (5 phases)

## Phase 1

Phase 1 establishes the trial contract: the pinned inputs every measurement
reads, and the control fixtures whose answers are written down before any
timing. No production behavior changed.

### What was built

- A hidden, disposable harness module `tree_hugger::symbol_index_trial`
  (`#[doc(hidden)] pub mod` in `tree-hugger/lib/src/lib.rs`), so Phase 2 can
  extend it in place:
    - `pin.rs` pins one commit (`ChangedCheckout::preflight` with
      `ChangedBase::Reference(<hash>)` and `StatusPolicy::Symbols`, then one
      `BaseTree::open`) and classifies every tree entry from metadata alone
      by owning scope (deepest Sniff package, else deepest area, else the
      checkout residual) into eligible, unsupported, ignored, nested
      boundary, symlink and inaccessible. Ignore decisions reuse
      `SourceSelection::admits_deleted` with `HistoricalIgnores` over the
      pinned tree; boundaries follow `PackageInventory::capture_base`
      (manifest names, `.git`, submodules). Sample packages are captured from
      their pinned blobs with `PackageInventory::capture_base`, and their
      captured count is checked against the metadata count. Nested packages
      no Sniff row names, holding sources the scanner would otherwise admit,
      are reported as excluded inputs (coverage limits).
    - `fixtures.rs` holds the control fixtures (Rust control, the proven
      ownerless control copied from
      `resolution_rust_self_types.rs::r6_f1_rust_cross_file_impl_type_hidden_by_inner_glob_leaves_site_ownerless`,
      and the Python comment fixture) and the seven one-edit Rust variants
      plus the second-checkout copy.
    - `expected.rs` writes each fixture's expected declarations, proven
      links (site, owner, target, evidence kind, tier, route), name-only
      leads (the candidates), limited coverage regions, aliases, ranked
      public suggestions, selections, upkeep decision and ID expectations.
    - `observe.rs` reports what today's extractor and `package_references`
      produce for a generated fixture, in the expectation's shape; Phase 2's
      graph validation and Phase 4's indexed/uncached parity reuse it.
- `tree-hugger/lib/examples/symbol_index_trial.rs` with `pin` and `fixtures`
  subcommands; it never writes to the checkout and never opens a cache
  database.
- Trial records in the feature's `trial/` directory (disposable, removed in
  Phase 5 with the code): `inputs.md` (revision, host, counts, excluded
  inputs, reproduction), `fixtures.md` (rendered from `expected.json`), and
  `packages.tsv` (Sniff's package table at the pinned commit).

### Pinned inputs (details in `trial/inputs.md`)

- Commit `763bfc21ba323cce60177ffb780bdf89fc77991d`; preflight pinned the
  same base. 22,755 tree entries; the pin runs in about 1.2–1.6 s (release).
- Host via Sniff: Debian 13 on kernel 7.0.14-32-pve, native, AMD EPYC 9175F
  (16 logical cores), 128 GB.
- Whole checkout: 7,156 eligible (6,539 Rust, 617 other), 13,383
  unsupported, 497 ignored, 1,464 nested-boundary, 255 symlinks (none
  source-named), 0 inaccessible, no submodules.
- `darkmatter/lib`: 1,178 eligible (1,177 Rust, 1 Python), 70 ignored (its
  `tests/fixtures/` sources), 9 in nested fixture packages. Its blob capture
  read 1,178 sources (25,580,012 bytes), no inaccessible, equal to the
  metadata count. `claudine/lib` likewise: 851 = 851, 15,165,169 bytes.
- `claudine` area (child area `claudine/rendezvous` excluded): 1,770
  eligible (1,747 Rust), of which `claudine/lib` 851, `claudine/cli` 793,
  `claudine/gen` 62, `claudine/catalog-types` 15, `claudine/contract` 11 and
  38 at area level.
- The plan's planning counts (1,225 / 1,751 / 1,744) were pre-ignore; the
  admitted counts above replace them for the trial.
- The working tree held uncommitted edits of the in-flight
  `2026-12-04-runnable-test-dependents` work when this was recorded. Every
  count reads the pinned commit, never disk, so those edits are outside the
  trial; this phase did not touch those files.

### Control fixtures (details in `trial/fixtures.md`)

- Observed today, and written as expectations:
    - `run → alpha::parse` (`Call`, `Resolved`, route `Import caller.rs:1`)
      and `run_text → alpha::parse` through `crate::parse_text`
      (`Reexport lib.rs:8`). Re-export statements are route steps, not
      sites.
    - `impl Measure for Plain` is `Implements` owned by `Plain`; the self
      type `Plain` in the impl header is an ownerless `Usage`.
    - The item macro's body yields 11 name-only leads and an
      `UnexpandedMacro` file-level limit; `input.len()` gives
      `IndirectDispatch` on both `parse` functions.
    - The ownerless control's `Implements Shape` site is `Resolved`, routed
      through the block glob (`user.rs:6`), and ownerless.
    - Python files report `UnsupportedLanguage` reference coverage; the
      fixture is used for `commented`/`docblocked`, where `has_docs` is true
      only for the docstring.
- Variant effects observed: span shift moves `alpha::parse` from line 2 to 3
  with every `SymbolId` unchanged; the alias retarget moves only the
  `run_text` link to `beta::parse`; the trait change swaps the `Implements`
  target; the body edit, macro input and edition change leave every observed
  fact equal (their differences are upkeep decisions, written in the
  expectations); the same bytes at a second checkout path produce equal
  declarations and spans but disjoint IDs, because the ID is derived from the
  file's path.

### Plan facts that have moved since it was written

Recorded, not acted on (later phases should use the tree as it is):

- `SchemaVersion::CURRENT` is 5.4 (plan: 5.3), `EXTRACTOR_REVISION` is "72"
  (plan: 71), and `SECTION_WIRE_VERSION` is 4 (plan: 3).
- `package/references/test_walk.rs`, `rust/placement.rs` and
  `blast_radius/tests_report.rs` now exist: the runnable-test-dependents and
  blast-radius search-loop work has landed (commits `7d041830f`,
  `51ff969ac`, `6286734b6`, and the search-loops Phase 4 close
  `1da4e05b5`). Phase 5's overlap notes must start from those.

### Requirement-to-test mapping

| Requirement | Test (all in `tree_hugger::symbol_index_trial::tests`, L1) |
| --- | --- |
| Pin by `ChangedBase::Reference` + `StatusPolicy::Symbols`, one base tree; classification by deepest owner; all six classes; sample capture equals metadata; flagged excluded inputs; fixture-tree nested packages not flagged | `pin_classifies_a_pinned_tree_by_deepest_owner` |
| An unknown revision is refused, nothing classified | `pin_refuses_a_revision_the_repository_does_not_hold` |
| Rust control and every variant: declarations, proven links, leads, limits | `rust_variants_match_todays_declarations_links_and_coverage` |
| Ownerless and Python controls | `ownerless_and_python_controls_match_todays_declarations_links_and_coverage` |
| Each variant is one edit, naming its file | `every_variant_differs_from_the_control_by_one_edit` |
| Span shift keeps IDs; second checkout keeps declarations, changes IDs | `span_shift_keeps_ids_and_a_second_checkout_changes_only_ids` |
| Selections (name, path-qualified, aliases, kinds/struct, docblocked, commented, depends_on, dependants, verified empty) consistent with the observed graph | `selections_follow_from_the_observed_graph` |
| Suggestions identify one target each, in the ranked order | `suggestions_identify_one_target_in_ranked_order` |

Fidelity: F2 in-process at the crate's public (hidden) API over real files
and a real Git repository built with `git2` in a temp dir; no process
spawns. The production CLI is untouched, so no CLI wiring test applies. The
Input Robustness Matrix does not apply: no file format or configuration
reader was added (the example's argument and Sniff JSON parsing is trial
tooling, not a shipped loader).

### Verification

Scope calculator over the whole working tree (which also holds the other
in-flight feature's edits): `packages: [tree-hugger, tree-hugger-cli,
test-toolkit, darkmatter]`, `change_class: package`; over this phase's
files alone: `packages: [tree-hugger, test-toolkit]`. The gates were
therefore run.

- **Bracket 1 (changed symbols):** every changed declaration is new and
  sits in the trial module; `hug blast-radius --base HEAD` reports no
  in-package dependents of it outside the module. The bracket is the
  module's 8 tests: `just test-slice 'test(/^symbol_index_trial::/)'`, 8/8
  passed (0.13 s).
- **Bracket 2 (the package):** `just test --no-fail-fast` in `tree-hugger`
  (the area's recipe runs `tree-hugger` and `tree-hugger-cli`): 7,384 run,
  7,384 passed, none at or above 5 s. `just lint` (clippy `--all-targets -D
  warnings`, so the example and tests too): clean.
- **Bracket 3 (dependents): skipped.** No existing exported signature
  changed (`--class signature` lists only `ScopedContext`, an edit of the
  other in-flight work, not this phase's). The one exported addition is the
  `#[doc(hidden)]` module `symbol_index_trial`, and no file outside
  `tree-hugger/lib` names it (`grep -rl symbol_index_trial --include='*.rs'`),
  so no dependent test can use the changed seam. No existing public-surface
  test needed a new expected value.

### Cross-OS check

It applied: the new trial code does path handling (joining and splitting
checkout-relative paths, stripping roots) and filesystem access (it writes
fixtures and reads a Git tree), and its tests run in CI on every OS.
`just cross-check tree-hugger --os <os>`, run concurrently, whole package:

| OS (rig) | Run | Failed | Slow (≥ 5 s) |
| --- | --- | --- | --- |
| Linux (this host, `just test`) | 7,384 (both area packages) | 0 | 0 |
| Windows (build-win) | 4,387 | 0 | 12 |
| WSL2 (build-wsl, nextest archive) | 4,393 | 0 | 2 |
| macOS (bolt) | 4,392 | 0 | 0 |

The trial's own tests ran in well under a second on every OS.

### Slow tests (pre-existing, not this phase's)

All are under 5 s when run alone on the same rig (`just cross-check
tree-hugger --os <os> <names…>`), so they are slow only when they compete
with the whole package for the rig's CPUs:

| Test | OS | Package run | Alone |
| --- | --- | --- | --- |
| `resolution_rust::cargo_build_selection_controls_live_and_pinned_module_placement` | Windows | 12.3 s | 3.1 s |
| `resolution_rust::cargo_target_binaries` | Windows | 12.0 s | 3.1 s |
| `resolution_rust::cargo_target_examples` | Windows | 11.7 s | 3.3 s |
| `resolution_damaged_alternatives::a_named_route_around_damage_and_a_competing_export_keep_their_results` | Windows | 9.4 s | 4.1 s |
| `resolution_rust::inline_path_selects_the_authored_directory_at_each_nesting_level` | Windows | 7.9 s | 1.9 s |
| `resolution_rust::cargo_target_duplicate_authored_names_are_checked_after_path_inference` | Windows | 7.9 s | 2.0 s |
| `resolution_rust::cargo_target_benchmarks` | Windows | 7.3 s | 3.2 s |
| `resolution_rust::cargo_target_integration_tests` | Windows | 6.9 s | 3.0 s |
| `resolution_go::go_invalid_workspace_disables_resolution` | Windows | 6.8 s | 2.3 s |
| `resolution_rust::cargo_build_invalid_or_unsupported_pinned_selection_cannot_prove_dangling` | Windows | 6.6 s | 1.6 s |
| `resolution_rust::impl_availability_follows_module_gates_to_their_descendants` | Windows | 5.8 s | 1.7 s |
| `resolution_damaged_alternatives::a_redirect_to_a_recovered_module_proves_no_dangling_use` | Windows | 5.1 s | 1.4 s |
| `symbols_relations::generic_boundary::csharp::fits_selective` | WSL2 | 6.5 s | 1.9 s |
| `symbols_relations::generic_boundary::csharp::fits_selected_owner` | WSL2 | 6.5 s | 1.9 s |

No speed attempt was made on them. This phase changed none of the code
they exercise. Nine are in `tree-hugger/lib/tests/l1/resolution_rust.rs`,
which currently holds another session's uncommitted
`2026-12-04-runnable-test-dependents` edits, so changing it here would
collide with that work. All pass on Linux and macOS under 5 s.

### Handoff

Phase 2 builds the index and timing code into the same hidden module (see
`message-to-agent`). The trial's temporary files are under
`/tmp/symbol-index-trial/` (`pin.json`, `fixtures/`) and are regenerated by
the commands in `trial/inputs.md` and `trial/fixtures.md`.
