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
source_files_during_phase_2:
    - tree-hugger/lib/src/package/references/mod.rs
    - tree-hugger/lib/src/package/references/resolver.rs
    - tree-hugger/lib/src/package/references/rust.rs
    - tree-hugger/lib/src/package/references/search.rs
    - tree-hugger/lib/src/symbol_index_trial/mod.rs
    - tree-hugger/lib/src/symbol_index_trial/model.rs
    - tree-hugger/lib/src/symbol_index_trial/index.rs
    - tree-hugger/lib/src/symbol_index_trial/measure.rs
    - tree-hugger/lib/src/symbol_index_trial/index_tests.rs
    - tree-hugger/lib/src/symbol_index_trial/expected.rs
    - tree-hugger/lib/examples/symbol_index_trial.rs
docs_updated_during_phase_2: []
docs_created_during_phase_2:
    - tree-hugger/features/2026-12-06-symbol-index/spikes.md
    - tree-hugger/features/2026-12-06-symbol-index/trial/measurements/size.json
    - tree-hugger/features/2026-12-06-symbol-index/trial/measurements/upkeep.json
    - tree-hugger/features/2026-12-06-symbol-index/trial/measurements/upkeep-equivalence.json
    - tree-hugger/features/2026-12-06-symbol-index/trial/measurements/suggestions.json
    - tree-hugger/features/2026-12-06-symbol-index/trial/measurements/size-estimate.txt
skills_files_updated_during_phase_2: []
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
    - |-
      The trial needed crate-internal hooks in production modules of
      `package/references` (all `pub(crate)`/`#[doc(hidden)]`, removed with the
      trial): `search_level_in` (the level search restricted to some candidate
      files, which `search_level` now calls with no restriction),
      `trial_references_grouped`, `trial_build_model`, `trial_resolve_paths`, and
      `PackageResolver::trial_resolve_written`. For the last, the body of the Rust
      resolver's `resolve_impl_path` moved into `resolve_written_path`, which takes a
      namespace mask; `resolve_impl_path` passes `TYPE` and behaves as before. The
      alternative was to copy the search and resolver code into the trial module,
      which would have measured a copy rather than the shipped code.
    - |-
      The link measurement searches each file's file-local declarations against
      that file only, and every other declaration against all files (plan rule 7).
      Searching all 176,262 declarations of `darkmatter/lib` against every file did
      not finish within the 300 s size budget. The cost of the change is that
      name-only leads in other files pointing at a file-local declaration are no
      longer produced; proven links are unchanged, and the fixture test that
      counted those leads now counts 3 instead of 11. The alternative was to
      measure the unrestricted search, which records only a deadline.
    - |-
      Name-only sites are counted, not listed, in the measured refreshes. Listing
      them produced 5,979,170 rows in `darkmatter/lib` and swamped the timing. The
      samples were rerun after this change; the separate 600 s equivalence run was
      made before it, and its proven links (the compared quantity) do not depend on
      name-only collection. Rerunning it would cost about 8 minutes.
    - |-
      The upkeep budget of 180 s is counted from the end of the shared control
      setup (a full refresh of the unedited capture, 232 s), with a separate 300 s
      setup allowance, and the file-only path runs before the full rebuild. Counting
      from process start would have spent the whole budget on setup and produced no
      comparison at all. Because the budgeted full rebuild still did not finish,
      equivalence and the full-rebuild time come from one extra run with
      `--budget 600` on the same edit. The alternative was to record the comparison
      as incomplete, which would have selected background package rebuilds for
      every kind instead of the file-only guard.
    - |-
      The `rust_ownerless` control's expected suggestions in `expected.rs` changed
      from none to Kid, Local, Pick, run, Shape, inner, inner::Kid::area,
      inner::Kid::make, inner::Kid::x and user. Phase 1 left the list empty because
      nothing computed suggestions; the trial's public-route prover finds these
      public names from `src/lib.rs`. This is an expectation change, so it is a
      design decision: the alternative is to treat ownerless fixtures as having no
      public surface, which nothing in the spec asks for.
    - |-
      The trial's public-route prover follows only named, unrestricted,
      unconditional file-level `pub use` re-exports and public file modules
      (`x.rs` or `x/mod.rs`). Glob, `cfg`-gated, `pub(crate)`/`pub(in …)` and
      block-scoped re-exports are left unfollowed (258 in `claudine/lib`), `#[path]`
      modules are a route limit, trait-impl methods are reached through their public
      type, and a first-use batch proves only routes whose files are already in the
      batch. Following more forms would raise the public-name count, not the
      measured cost, which the stored read median (6.6 ms against 200 ms) leaves
      ample room for.
    - |-
      A partial publication (a first-use batch) keeps its staging and moves the
      scope's head only when no complete head exists; a complete publication
      supersedes earlier captures, and cleanup keeps any declaration capture still
      referenced by a live link capture. The alternative, letting a partial batch
      replace a complete head, would briefly shrink suggestions after every edit.
    - |-
      The body guard's opaque-body check is textual: a body containing `!` (a macro
      call) or `#` (an attribute) is refused, along with any nested non-parameter
      declaration or `UnexpandedMacro` region. This also refuses `!=` and
      negations, so it is narrower than plan rule 10 needs. The alternative is a
      syntax-tree check for macro invocations and attributes, which Phase 3 should
      specify for the shipped guard.
    - |-
      The repository size estimate scales declaration facts by distinct analyses
      and instances by paths using `darkmatter/lib`'s Rust averages for every
      language, because only one Python file was sampled. Link bytes are estimated
      for Rust only, as the plan requires. Public names scale per package (0.9 MB);
      scaling per path instead gives 5.7 MB, which does not change the outcome. The
      peak with links uses a full copy of the sample's links as a lower bound,
      because the size sample's link restage hit the deadline.
    - |-
      `extends` had no site in `darkmatter/lib`, so its file-only comparison was
      equal only vacuously. It is treated as incomplete (decision table row 2: its
      package rebuilds in the background), while `call`, `usage` and `implements`
      get the file-only guard. Because no link kind is persisted (every full rebuild
      took over 200 s), the guard applies to refreshing on-demand link results, not
      stored rows. The alternative was to enable `extends` too on the strength of
      the fixture tests, which do exercise it.
    - |-
      The symbol index layout keeps the two link tables (reference sites and
      their route steps) with corrected indexes, although measurements chose to
      store no link kind. Nothing writes them today. A relationship answer
      worked out on demand is kept instead as a "candidate result": at most 64
      per checkout, least recently used removed first, and at most 4,096 rows
      each (the plan gives no per-result cap; a larger answer is returned but
      not kept). The alternative is to leave the link tables out and add them in
      a later layout 3 if a link kind ever qualifies, which keeps layout 2
      smaller but needs another coordinated upgrade. Reversing it removes two
      tables, their indexes and their triggers from the topic's DDL.
    - |-
      The declaration fact table has no secondary indexes, and rows recorded per
      capture have no declared foreign keys to the shared instance and file
      version rows. The plan asks for indexes on the fact table by name,
      qualification and kind/flags. Name and kind lookups go through
      scope-first indexes on the instance table, and flags are read through
      the fact table's primary key. Measured on the sample, this halves
      declaration storage, to about 1,213 MB for the whole repository instead
      of 1,630 MB. The foreign keys were removed because SQLite scanned every
      child table for each deleted instance. Their checks move to deletion
      order, to join checks in readers, and to `cache dump`. The alternatives
      are a partial flags index or copying the flags onto the instance row,
      and declared foreign keys with child indexes, which cost space and
      deletion time.
    - |-
      The schema adds six tables beyond the plan's list: `index_identity` (the
      database UUID and capture-ID allocator, kept across clear),
      `capability_profile`, `scope_head`, `capture_file`, `symbol_fact_marker`
      and `coverage_limit`. Lookups pin their plans with `INDEXED BY`, because
      the measured queries picked weak indexes even with composite ones
      available. The alternative to the pins is seeding fixed `sqlite_stat1`
      statistics. The upgrade runs a full `integrity_check` and needs every
      other connection closed, because an idle connection already blocked the
      exclusive lock. The cheaper alternative is `quick_check`.
    - |-
      Only `refresh_symbol_index` captures inputs. A `Current` query must be
      handed the capture that the refresh returned. Without it, the query
      fails with `CaptureRequired`, so `query_symbols` never reads sources.
      Editor suggestions are a projection of the same query request
      (`PublicSuggestions { cap }`), not a separate function. The
      alternatives are a query that captures by itself on a miss, or a
      dedicated suggestions call. Either one changes the entry-point
      signatures in the topic and nothing else.
    - |-
      These selector and CLI rules are not settled by the plan:
      - the CLI uses a verified empty scope when the launch directory is in no
        package or area, rather than the whole checkout
      - `--package PATH` picks the deepest package that contains PATH
      - `kinds` accepts only an array
      - a `\` in a path glob is refused
      - the validator reports only the first invalid field
      - structs keep the record kind `type`, and `struct` is a predicate only
      - `public: false` is refused in the first release
      - `--at` conflicts with the scope flags
      - `hug index query` gets `--no-cache`
      - a new Darkmatter `ReadKind::Scope` registers the three functions,
        because the registry refuses an input-reading function that has no
        path argument
      Each choice changes only its own rule in the topic. The full lists, with
      alternatives, are at the end of `trial/storage.md` and
      `trial/interfaces.md`.
    - |-
      The two drafts spelled limitation reasons differently. The stored
      `CHECK` lists now use the same snake_case tokens as the library's
      `LimitationReason` (`unreadable_file`, `unexpanded_macro`,
      `resolver_config`, `name_only_evidence`, …). `unsupported-construct`
      was dropped in favor of `resolution_limit`/`region_limit` with detail.
      The alternative is separate storage codes mapped at read time, which
      costs a mapping table and a decoder case per token.
message-to-agent: |-
  Phase 3 is complete. The integrated, planned design topic is
  `tree-hugger/docs/cache-design/symbol-index.md`; Phase 4 exercises its DDL,
  migration and lookups. The storage section ("Storage: cache layout 2") holds
  the fresh layout-2 DDL in three `sql` fences under "Fresh layout-2 schema":
  the first is only a commented outline of the creation transaction, while the
  other two (the inherited layout-1 block and the index block) execute as is.
  The migration SQL is under "Upgrading from layout 1".

  The drafts it came from are `trial/storage.md` and `trial/interfaces.md`.
  The storage draft's checks ran in `/tmp/storage-draft-check/` against a copy
  of the Phase 2 `darkmatter/lib` database; that directory is scratch and may
  be gone. The interfaces draft's "Phase 4 validation draft" section maps the
  "Verify input shapes" cells to the shared query validator, the stored read
  and the CLI.

  Design facts Phase 4 should not rediscover:
  - the upgrade's exclusive lock fails while any other connection is open,
    even an idle one, so close every connection before the busy-upgrade check
  - lookups pin plans with `INDEXED BY`
  - per-capture rows have no declared foreign keys to shared rows
  - `symbol_fact` has no secondary index
  - limitation tokens are the snake_case `LimitationReason` names

  The trial's textual body guard (refuses any `!` or `#`) is narrower than the
  topic, which now specifies a syntax-tree macro and attribute check; the
  fixture harness still uses the textual one.

  Versions unchanged: `SchemaVersion::CURRENT` 5.4, `EXTRACTOR_REVISION` "72",
  `SECTION_WIRE_VERSION` 4. Phase 2's source changes are still uncommitted in
  the working tree.
source_files_during_phase_3: []
docs_updated_during_phase_3:
    - tree-hugger/docs/cache-design.md
docs_created_during_phase_3:
    - tree-hugger/docs/cache-design/symbol-index.md
    - tree-hugger/features/2026-12-06-symbol-index/trial/storage.md
    - tree-hugger/features/2026-12-06-symbol-index/trial/interfaces.md
skills_files_updated_during_phase_3: []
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

## Phase 2

### Trial harness (task 1)

Added to the hidden module `tree-hugger/lib/src/symbol_index_trial/`:

- `model.rs`: analysis of a captured inventory through a private layout-1
  cache (`SymbolCache` at the private path), the declaration projection
  (locator, `struct` predicate from the keyword, `docblocked` from
  `MetricsFacet::has_docs`, `commented` with Rust/Python leading-comment
  attachment and unknown elsewhere), direct proven links in both directions
  (the incoming search with every declaration as a seed, or the same search
  restricted to one file for a file-only rebuild), the Rust body guard, the
  file-only update, and the Rust public-route prover and ranked suggestions.
- `index.rs`: the first-pass trial DDL beside the layout-1 tables (checkout,
  scope, capture, capture input, file version, capture membership, shared
  symbol facts, symbol instances, public names and route steps, a bounded
  suggestion projection, reference sites and route steps, coverage markers),
  claim-token staging in 32-file and 4,096-row transactions, guarded head
  publication, cleanup, and the stored query paths.
- `measure.rs`: the refresh pipeline with phase timings and the three
  measurements; `examples/symbol_index_trial.rs` gained `size`, `upkeep` and
  `suggestions` subcommands with a deadline watchdog.
- `index_tests.rs`: every control fixture's expected declarations, stored
  links, aliases, suggestions, stored suggestions (admission before the cap)
  and selections through the stored query paths; the outgoing direction
  (per-file targets) against the stored incoming search; the body guard on
  every variant, with the file-only refresh equal to a full rebuild
  (links, tiers, routes, site and endpoint spans, package and region
  limitations); opaque/structural body edits refused; shared analyses across
  two checkout paths; superseded claims refused and cleanup.

Crate-internal hooks the trial needs (all `pub(crate)`/`#[doc(hidden)]`,
removed with the trial): `search::search_level_in` (the level search
restricted to given candidate files; `search_level` delegates with `None`),
`references::{trial_references_grouped, trial_build_model,
trial_resolve_paths, trial_targets_many (test only)}`, `search::trial_resolve_paths`, and
`PackageResolver::trial_resolve_written`, which the Rust resolver answers
through `resolve_written_path` (the former body of `resolve_impl_path`,
now parameterized by namespace mask; `resolve_impl_path` passes `TYPE` and
is unchanged).

Re-export use paths are not reference occurrences, so `file_targets` cannot
resolve a `pub use` target; that is why the written-path lookup hook exists.

`just test-slice 'test(/^symbol_index_trial::/)'`: 23 passed.

### Measurements (tasks 2–5)

Results, commands, estimates and the decision table outcome are in
[spikes.md](./spikes.md); the raw reports are kept in
`trial/measurements/`. In short:

- **Size** (`darkmatter/lib`, deadline reached at 300 s during the link
  restage): layout 1 134.2 MB, with the trial index 313.5 MB, staged
  declaration edit peak +2.2 MB with the original snapshot still readable.
  Repository estimate 1,877 MB steady, peak 1,924 MB with links (lower bound)
  and 1,632 MB with declarations only.
- **Upkeep** (`darkmatter/lib`, 180 s): file-only refresh 17.3 s; the full
  rebuild passed the deadline. A separate 600 s run finished it in 234.3 s
  and found the normalized graphs equal for every kind.
- **Suggestions** (`claudine`, 90 s): empty advisory 0.1 ms, first useful names
  484 ms, full declaration publication 11.6 s, stored read median 6.6 ms with
  zero source work.
- **Decision**: store declarations, public names and the bounded suggestion
  projection; resolve every Rust link kind on demand (the shared edge
  resolution takes 222–230 s); enable the Rust file-only body guard for `call`,
  `usage`, `implements`; `extends` (no sampled site) rebuilds its package.

Harness changes made while measuring, all recorded under
`decisions-for-review`: the link search runs each file's local declarations
against that file only (`trial_references_grouped` replaced
`trial_references_from`); name-only sites are counted, not listed; the
upkeep deadline is counted from the end of the shared control setup.
The DDL in `symbol_index_trial/index.rs` needed type aliases (`StoredLink`,
`SiteRow`, `InstanceFlags`, `TrialFileQueries`) to satisfy clippy.

### Phase 3 inputs from the measurements

- The link-direction queries chose weak index prefixes
  (`trial_reference_site_owner` with `owner > ?`, `trial_reference_site_target`
  on `capture_id` alone). If links are ever stored, specify composite
  covering indexes `(capture_id, target, owner)` and
  `(capture_id, owner, target)` or run `ANALYZE`. The glob-prefix query does
  not use the qualified-name index as a range.
- Declaration facts carry two secondary indexes (name 27.2 MB, flags 25.8 MB
  in the sample) that together outweigh the fact table (31.6 MB); they
  dominate the 514.7 MB repository estimate for facts.
- The trial's file-only publication rewrote the whole link set into a new
  capture (1.9 s for 435,208 sites); it is irrelevant while links are not
  stored.


### Requirement-to-test mapping

| Requirement | Evidence |
| --- | --- |
| Trial index answers every control fixture (declarations, both link directions, aliases, suggestions, admission before the cap, selections) | `symbol_index_trial::index_tests` per-variant tests and `every_rust_variant_has_an_index_test` |
| Body guard admits only the body edit; file-only refresh equals a rebuild | `body_guard_admits_only_the_body_edit_and_its_refresh_equals_a_rebuild`, `body_guard_refuses_opaque_and_structural_body_edits` |
| Shared analyses across checkouts; superseded claims and cleanup | `a_second_checkout_shares_analyses_and_facts`, `a_superseded_claim_cannot_publish_and_cleanup_keeps_the_live_snapshot` |
| Measured size, upkeep, suggestions and decision table | `spikes.md`, raw reports in `trial/measurements/` |

### Verification

- `just lint` (tree-hugger): clean after adding type aliases for four
  clippy `type_complexity` findings, one `single_match` and one
  `map_identity`.
- Bracket 1: `hug blast-radius --base HEAD --exported --exclude-tests
  --no-dependents --class signature` reports no signature change; the
  added/removed run lists only crate-visible hooks in `package/references` and
  items of the `#[doc(hidden)]` trial module.
- Bracket 2: `just test --no-fail-fast` in `tree-hugger`: 7,399 tests, 7,399
  passed (tree-hugger 4,408, tree-hugger-cli 2,991), none at or above 5 s.
- Bracket 3 skipped: nothing outside `tree-hugger/lib` names
  `symbol_index_trial`, and the only exported additions are under that hidden
  module, so `tree-hugger-cli`'s behavior cannot change (its suite ran in
  bracket 2 anyway).
- `just check-tier-coverage tree-hugger`: no stranded tier.
- `affected_scope.py` over the changed files: `tree-hugger` (source) and
  `test-toolkit` (lint only, a suite input).

### Cross-OS check

Left to the final phase. This phase adds no `#[cfg]`, path comparison, or
process handling; the trial reads Git objects and writes private SQLite files
by native path, and the measurements are Linux-only by design (one pinned
host). The trial is removed in Phase 5.

## Phase 3

### Wave 1: the two drafts

Two foreground subagents drafted concurrently, each in its own scratch file:

- [trial/storage.md](./trial/storage.md) (storage schema): fresh layout-2
  DDL, the layout-1 → layout-2 migration, staging and publication
  transactions, locks, deletion and recovery, the maintenance charge, and SQL
  lookups with their `EXPLAIN QUERY PLAN` output. Every DDL block, the
  migration, the transaction sketches and the lookups were executed against
  SQLite 3.46.1 in `/tmp/storage-draft-check/` (scratch, outside the repo),
  using a copy of the Phase 2 populated `darkmatter/lib` database. Findings
  that changed the design:
    - with no secondary index on `symbol_fact` (name and kind lookups go
      through scope-first `symbol_instance` indexes; flags through the fact's
      primary key), declarations fall from 133.7 MB to 65.1 MB on the sample;
      the repository steady-state estimate becomes about 1,213 MB, against the
      1,630 MB the Phase 2 layout implied
    - both link directions need composite covering indexes *and* `INDEXED BY`:
      without the hint SQLite still chose the weak prefixes Phase 2 saw
      (17.7 ms and 20.4 ms, against 0.42 ms and 0.12 ms with it)
    - declared foreign keys from per-capture rows to shared instance and file
      version rows made SQLite scan every child table per deleted instance, so
      they were removed; integrity rests on deletion order, join checks in
      readers and a `cache dump` check
    - the upgrade's exclusive lock was refused even by an idle open
      connection, so long-running providers must release handles first
- [trial/interfaces.md](./trial/interfaces.md) (consumer interfaces): Rust
  signatures for the query and refresh entries, the selector grammar and
  validator, relation evidence, the CLI, the host adapter and editor flow, the
  Darkmatter functions and error codes, Mermaid diagrams, and the Phase 4
  validation draft. It found these departures of the code from the plan's
  references, recorded in the topic as the real locations:
    - `SymbolId` is in `shared/schema_v2/types.rs`, not `mod.rs`
    - Biscuit File's `glob/parse.rs::compile` and `escape` are `pub(crate)`,
      so production needs a public captured-path matcher
    - the trial's `escape_glob` writes `\*`, which Biscuit File never reads
      as an escape; production uses `GlobReference::escape` (`[*]`)
    - `slot_reads` is in DMLS (`darkmatter/dmls/src/slot_jobs.rs`)
    - `collect_sites`, `attribute` and `owned_by` are private
    - Darkmatter's registry refuses an input-reading function without a read
      that names a path argument; none of the three functions takes one, so
      registration needs a new read kind (`ReadKind::Scope`)
    - `test_walk.rs` and `rust/placement.rs` now exist, although plan rule 16
      says they do not

### Integration

A Documenter subagent integrated both drafts into the planned topic
[symbol-index.md](tree-hugger/docs/cache-design/symbol-index.md) (about 3,480
lines) and linked it, marked planned, from
[cache-design.md](tree-hugger/docs/cache-design.md) (detail-page list and
"Related pages"). DDL, SQL, plans and Rust blocks were copied by line range.
Reconciliations between the drafts:

1. Limitation reason tokens: the storage draft's hyphenated `CHECK` lists on
   `coverage_limit.reason` and `candidate_match.reason` now store the API's
   snake_case `LimitationReason` tokens (`inaccessible` → `unreadable_file`,
   `opaque-macro` → `unexpanded_macro`, `configuration` → `resolver_config`,
   `name-only` → `name_only_evidence`; `unsupported-construct` dropped in
   favor of `resolution_limit`/`region_limit` with detail).
2. `CaptureId { database: Uuid, sequence }`, text form
   `{database_uuid}/{sequence}`; another database's ID yields
   `capture_other_database`, a retired one `capture_not_retained`.
3. `Links` refresh work writes no rows; the report computes an `OnDemand`
   marker whose state says whether the on-demand inputs were captured.
4. Candidate results: 64 per checkout, LRU, at most 4,096 rows each; a larger
   answer is returned but not retained.
5. A `Current` read never uses a mismatched capture (it resolves on demand);
   `stale` applies only to advisory and named reads.
6. A damaged unit yields `partial` plus `index_damaged`; a layout-2 schema
   mismatch is `CacheRefused`.
7. A read-time permission filter applies before the cap, so withheld rows
   shrink the list rather than occupy slots.
8. `extends` is never revalidated by the body guard: an edit in its package
   discards a retained answer, a foreground query re-resolves, and the editor
   worker rebuilds it in the background.

My own edits after integration: a "supporting types" block defining
`SymbolIndexCheckout`, `SymbolIndexCapture`, `ObservationWitness`,
`BatchPublished`, `ResolvedScope` and the query builder, which the drafts
named but never defined; and the body guard's macro and attribute test stated
as a syntax-tree check (the Phase 2 trial's textual check also refused `!=`
and negations, which its log asked this phase to settle).

### Checks

- The fresh layout-2 DDL blocks in the published topic, run in an in-memory
  SQLite 3.46.1 database: 124 schema objects, 31 tables; the only failing
  block is the commented outline of the creation transaction, which names the
  blocks rather than repeating them. `application_id` is `1213548337`
  (`0x48554731`), matching `cache/store/mod.rs::APPLICATION_ID`.
- `md validate refs` on the topic (52 references) and on `cache-design.md`
  (21): all ok. The integrator rendered the five Mermaid diagrams with
  `mermaid-cli` without errors.
- The topic names no feature, plan or phase and links nothing under
  `features/`.

### Gates

This phase changed only Markdown, but the working tree still carries the
uncommitted Phase 2 source changes, so the scope calculator selects packages:

```sh
git status --porcelain --untracked-files=all | awk '{print $NF}' \
  | xargs python3 scripts/ci/affected_scope.py
```

reported `packages: ["tree-hugger", "test-toolkit"]`, `change_class:
package`. Gates run:

- `just test --no-fail-fast` in `tree-hugger`: 7,399 tests, 7,399 passed
  (tree-hugger 4,408, tree-hugger-cli 2,991), none at or above 5 s.
- `just lint` in `tree-hugger`: clean.
- `just check-tier-coverage tree-hugger` (root): no stranded tests.
- Test-scope brackets 1 and 3 do not apply: no Rust source changed in this
  phase, so there are no changed symbols and no changed seam; bracket 2 is
  the full run above.

### Cross-OS check

Not needed for this phase: no `#[cfg]`, path handling, file-system access or
process spawning changed (documentation only). Left to the final phase.

### Skills

No skill change: the topic is planned, and nothing a caller or a repository
agent can use has shipped. The `tree-hugger` skill should point at the topic
in the delivery that ships the first `hug index` behavior.
