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
    - |-
      Phase 4 changed the topic's "Staging declarations" transaction so that a
      damaged stored unit can be recovered. As published, restaging used
      `INSERT … ON CONFLICT DO NOTHING` for facts and reused an existing file
      version with its instances, so a corrupted fact or instance row survived
      every recapture and "a foreground request can recapture it" was not
      true. Now, when an analysis has no fact marker, its fact rows are
      deleted before restaging, and a repair capture of a version a read
      reported damaged deletes and restages that version's instances (their
      delete trigger withdraws the markers of every capture that listed it).
      Alternatives: `ON CONFLICT DO UPDATE` for facts (fixes facts, not
      instances), or a new file-version row per repair (needs a generation
      in the version's unique key and doubles rows). Reversing it means
      editing that fence and its prose, and `layout2.rs::Writer::stage`.
    - |-
      Phase 4 changed the topic's suggestion lookup from inner joins to
      `LEFT JOIN`s. `public_suggestion.instance_id` has no declared foreign
      key (by design), so an inner join silently dropped a suggestion whose
      instance is gone; the reader now sees the row with `NULL` path columns
      and reports it as damaged. The plan only gains `LEFT-JOIN` markers.
      Alternatives: declare the foreign key with an index (cost on every
      deletion chunk), or compare the row count with the marker on every
      read. Reversing it means restoring the fence and its plan text.
    - |-
      A malformed `Cargo.toml` (invalid TOML) makes today's package
      discovery refuse the whole capture with a located error
      (`Cargo.toml (line 1 column 9)`), so no capture is staged or
      published; only a manifest that parses but cannot be resolved
      (`edition.workspace = true` with no workspace) becomes a typed
      `resolver_config` limit. The plan asked for "a malformed or denied
      input … through result coverage"; the trial records the refusal as the
      outcome rather than changing the decoder. The alternative is a
      degraded capture of an unparsable package with a `resolver_config`
      limit and declarations only, which changes discovery in
      `package/scope` and needs its own spec.
    - |-
      The topic promises that unknown selector members are reported "in
      written order", but this workspace's `serde_json` has no
      `preserve_order`, so object keys arrive sorted and the trial reports
      the first unknown member in key order. The production validator needs
      `preserve_order` (a workspace-wide feature switch) or its own raw-map
      parse; the alternative is to change the topic to "in key order".
    - |-
      Phase 5: the plan's Phase 5 and its rule 16 say the search-loop and
      runnable-test specs "remain required" and must land before the link
      projection. Both had already landed in this tree (commits 835c0e1d1 and
      7d041830f, both ancestors of HEAD, with clean reviews). I recorded them
      as delivered contracts that later stages must keep, not as work to
      schedule. Stage 1 of the delivery order therefore holds only the
      cache-eviction fix and the per-language feature tiers. The alternative
      was to schedule a second pass, for example porting the set-based reader
      onto layout-2 tables as its own step. The delivery order folds that into
      stage 2 instead. If the reviewer wants a separate step, only the
      delivery-order text in the log changes.
    - |-
      Phase 5 removed the trial, as the plan's last task asks. The Rust
      harness and the example are deleted, and the five production files
      the trial had changed are restored to their pre-trial content. The
      Phase 3 drafts and the three Phase 5 wave notes are deleted too. The
      Phase 4 layout-2 and selector cells had never been committed, so I
      kept them as trial/phase4-harness.patch, made against d22045a44, to
      keep the recorded DDL checks reproducible. The pinned inputs, fixture
      record and measurements stay as evidence. Alternatives: delete the
      patch too (Phase 4's cells are then lost for good), or keep the
      harness compiled until production stage 2, so the topic's SQL stays
      under test but about 5,000 lines of hidden trial code ship in the
      library meanwhile. Reversing the removal means restoring the files
      from d22045a44 and applying the patch, as the log's Phase 5 section
      shows.
source_files_during_phase_3: []
docs_updated_during_phase_3:
    - tree-hugger/docs/cache-design.md
docs_created_during_phase_3:
    - tree-hugger/docs/cache-design/symbol-index.md
    - tree-hugger/features/2026-12-06-symbol-index/trial/storage.md
    - tree-hugger/features/2026-12-06-symbol-index/trial/interfaces.md
skills_files_updated_during_phase_3: []
source_files_during_phase_4:
    - tree-hugger/lib/src/symbol_index_trial/mod.rs
    - tree-hugger/lib/src/symbol_index_trial/layout2.rs
    - tree-hugger/lib/src/symbol_index_trial/layout2_tests.rs
    - tree-hugger/lib/src/symbol_index_trial/selector.rs
    - tree-hugger/lib/src/symbol_index_trial/selector_tests.rs
docs_updated_during_phase_4:
    - tree-hugger/docs/cache-design/symbol-index.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4: []
source_files_during_phase_5:
    - tree-hugger/lib/src/lib.rs
    - tree-hugger/lib/src/package/references/mod.rs
    - tree-hugger/lib/src/package/references/resolver.rs
    - tree-hugger/lib/src/package/references/rust.rs
    - tree-hugger/lib/src/package/references/search.rs
    - tree-hugger/lib/src/symbol_index_trial/mod.rs
    - tree-hugger/lib/src/symbol_index_trial/pin.rs
    - tree-hugger/lib/src/symbol_index_trial/fixtures.rs
    - tree-hugger/lib/src/symbol_index_trial/expected.rs
    - tree-hugger/lib/src/symbol_index_trial/observe.rs
    - tree-hugger/lib/src/symbol_index_trial/tests.rs
    - tree-hugger/lib/src/symbol_index_trial/model.rs
    - tree-hugger/lib/src/symbol_index_trial/index.rs
    - tree-hugger/lib/src/symbol_index_trial/measure.rs
    - tree-hugger/lib/src/symbol_index_trial/index_tests.rs
    - tree-hugger/lib/src/symbol_index_trial/layout2.rs
    - tree-hugger/lib/src/symbol_index_trial/layout2_tests.rs
    - tree-hugger/lib/src/symbol_index_trial/selector.rs
    - tree-hugger/lib/src/symbol_index_trial/selector_tests.rs
    - tree-hugger/lib/examples/symbol_index_trial.rs
docs_updated_during_phase_5:
    - tree-hugger/features/2026-12-06-symbol-index/implementation-log.md
    - tree-hugger/features/2026-12-06-symbol-index/trial/storage.md
    - tree-hugger/features/2026-12-06-symbol-index/trial/interfaces.md
docs_created_during_phase_5:
    - tree-hugger/features/2026-12-06-symbol-index/trial/phase4-harness.patch
skills_files_updated_during_phase_5: []
source-code:
    - tree-hugger/lib/src/lib.rs
    - tree-hugger/lib/src/package/references/mod.rs
    - tree-hugger/lib/src/package/references/resolver.rs
    - tree-hugger/lib/src/package/references/rust.rs
    - tree-hugger/lib/src/package/references/search.rs
    - tree-hugger/lib/src/symbol_index_trial/mod.rs
    - tree-hugger/lib/src/symbol_index_trial/pin.rs
    - tree-hugger/lib/src/symbol_index_trial/fixtures.rs
    - tree-hugger/lib/src/symbol_index_trial/expected.rs
    - tree-hugger/lib/src/symbol_index_trial/observe.rs
    - tree-hugger/lib/src/symbol_index_trial/tests.rs
    - tree-hugger/lib/src/symbol_index_trial/model.rs
    - tree-hugger/lib/src/symbol_index_trial/index.rs
    - tree-hugger/lib/src/symbol_index_trial/measure.rs
    - tree-hugger/lib/src/symbol_index_trial/index_tests.rs
    - tree-hugger/lib/src/symbol_index_trial/layout2.rs
    - tree-hugger/lib/src/symbol_index_trial/layout2_tests.rs
    - tree-hugger/lib/src/symbol_index_trial/selector.rs
    - tree-hugger/lib/src/symbol_index_trial/selector_tests.rs
    - tree-hugger/lib/examples/symbol_index_trial.rs
documentation:
    - tree-hugger/features/2026-12-06-symbol-index/spikes.md
    - tree-hugger/features/2026-12-06-symbol-index/trial/inputs.md
    - tree-hugger/features/2026-12-06-symbol-index/trial/fixtures.md
    - tree-hugger/features/2026-12-06-symbol-index/trial/packages.tsv
    - tree-hugger/features/2026-12-06-symbol-index/trial/measurements/size.json
    - tree-hugger/features/2026-12-06-symbol-index/trial/measurements/upkeep.json
    - tree-hugger/features/2026-12-06-symbol-index/trial/measurements/upkeep-equivalence.json
    - tree-hugger/features/2026-12-06-symbol-index/trial/measurements/suggestions.json
    - tree-hugger/features/2026-12-06-symbol-index/trial/measurements/size-estimate.txt
    - tree-hugger/docs/cache-design.md
    - tree-hugger/docs/cache-design/symbol-index.md
    - tree-hugger/features/2026-12-06-symbol-index/trial/phase4-harness.patch
    - tree-hugger/features/2026-12-06-symbol-index/implementation-log.md
completed-phase: 5
implemented: true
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
   `capture_other_database`, an evicted or absent one `capture_not_retained`.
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

**Review correction (2026-12-17).** Item 2 previously said a retired
capture produces `capture_not_retained`. Retirement keeps the capture
readable until maintenance removes it. The review executed the topic's
claim and declaration-publication SQL twice, then its named-capture
coverage witness against the first capture: it returned `retired` with
its `complete` declaration marker still present. An evicted or absent
capture, rather than a merely retired one, produces that limitation.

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

## Phase 4

### What was built

Phase 4 executes the published design instead of re-describing it. Two new
hidden trial modules and their tests live beside the Phase 2 harness in
`tree-hugger/lib/src/symbol_index_trial/`:

- `layout2.rs` reads the `sql` fences of
  `tree-hugger/docs/cache-design/symbol-index.md` at compile time
  (`include_str!`) and runs them as written, binding every named parameter
  by name (an unbound `:name` is an error, never a default). It covers the
  creation outline, the inherited and index blocks, the migration, claiming,
  staging, advisory batches, publication (package and area), candidate
  retention, observed changes, touches, clear and the deletion fence, plus
  the coverage-witness, exact-name, glob, public-name, suggestion and
  candidate lookups. Only what the topic gives in prose (public-name staging,
  typed limits, candidate rows, per-table deletion, orphan versions) is
  written in Rust. A fence that moves, splits or changes its statement count
  fails the trial.
- `selector.rs` is the shared selector validator of the topic's "Invalid
  selectors" section (`from_value(value, surface, in_checkout)`), with typed,
  located refusals (`field`, `element`, reason token, `found`/`expected`,
  `glob_error`).
- `layout2_tests.rs` (23 tests) and `selector_tests.rs` (5 tests).

Layout-1 databases in these tests are written by the shipped
`SymbolCache` over the Phase 1 control fixtures, so the upgrade and the
byte-for-byte schema check run against real layout-1 files.

### Requirement-to-test mapping

Exercise published schema:

| Requirement | Test (`symbol_index_trial::layout2_tests::…`) |
| --- | --- |
| Integrated DDL on a fresh private bundled database (124 objects, auto-vacuum 2, integrity, `STRICT`) | `a_fresh_database_gets_the_published_layout2_schema` |
| Inherited block equals the shipped layout-1 schema minus its mapping | `the_inherited_block_is_the_shipped_layout1_schema_without_its_mapping` |
| Migration keeps sections, name rows, projections, `last_used`, `meta`; marker changes atomically (a failure after the first `CREATE` rolls back to a verified layout 1) | `the_upgrade_keeps_layout1_rows_and_changes_the_marker_atomically` |
| Legacy writer falls back uncached; legacy `clear` and `dump` refuse; updated dump reads both layouts read-only; rollback creates an independent verified layout 1 | `legacy_tools_leave_layout2_alone_and_rollback_starts_an_independent_layout1` |
| An open legacy reader (idle, then in a read transaction) makes the upgrade busy with the file byte-identical | `an_open_legacy_reader_makes_the_upgrade_busy_and_changes_nothing` |
| Foreign identity, unknown layout, damaged layout-1 and layout-2 schema, truncated file: refused, no write | `foreign_unknown_damaged_and_truncated_databases_are_refused_untouched` |
| Indexed/uncached parity for literals, globs, flags, kinds, aliases, both relation directions and ownerless evidence, against the written expectations | `stored_and_uncached_selections_agree_for_the_{rust,ownerless,python}_control` |
| Rename, deletion, newly eligible file, span shift; unchanged file keeps its version; retired head readable by ID | `recaptures_follow_renames_deletions_new_files_and_span_shifts` |
| Two checkout paths for identical bytes share analyses and facts | `two_checkouts_of_identical_bytes_share_analyses_and_facts` |
| Manifest and opaque syntax changes invalidate relation answers; declarations stay available; link coverage independent | `manifest_and_opaque_syntax_changes_invalidate_relations_but_not_declarations` |
| A query plan per access path | `every_lookup_uses_its_published_plan` (19 published plans compared line by line) |
| Zero source work and zero writes in stored reads; readers never create or upgrade | `stored_reads_do_no_source_work_and_write_nothing` |
| Old worker vs newer capture vs clear vs retry on independent connections | `an_overtaken_worker_cannot_attach_or_publish` |
| Rows and markers publish together; a failed publication keeps the earlier view | `rows_and_markers_publish_together_and_a_failed_publication_keeps_the_earlier_view` |
| An area read never certifies a missing package | `an_area_read_never_certifies_a_missing_package` |
| Verified empty last-use update, never backwards | `a_verified_empty_answer_updates_last_use_and_never_backwards` |
| Idle and pressure deletion, shared analysis reuse, analysis eviction withdraws only dependent markers | `idle_and_pressure_deletion_keep_what_others_still_use` |
| Locked read gives an immediate advisory miss | `a_locked_database_gives_an_immediate_advisory_miss` |

Verify input shapes:

| Requirement | Test |
| --- | --- |
| SQLite loader: control, absent database (pending, not created), absent marker (pending), zero-row complete (verified empty), unknown profile and revision (pending), valid `NULL` flag and portable path, unknown kind code, missing fact row, foreign path tag, obsolete fact revision, malformed span, one vs every row malformed, missing instance (row count), dangling suggestion endpoint, duplicate row and wrong storage class at the schema boundary, damaged-schema refusal, absent analysis version (unknown facts), absent owner (ownerless evidence), no repair on read, recovery by an independent foreground repair | `layout2_tests::the_loader_refuses_or_withholds_each_stored_shape` (plus the truncated and absent cells above) |
| Selector: string patterns, Booleans, kind enums, relation string-or-array, object members per surface, omitted vs `[]` | `selector_tests::{string_patterns_are_checked_by_one_parser, booleans_take_only_true_and_false, kinds_are_arrays_of_known_tokens, relation_selectors_take_a_string_or_an_array, objects_are_closed_per_surface}` |
| Every kind token has a stored code | `layout2_tests::every_kind_token_has_a_stored_code` |
| Resolver configuration boundary: valid manifest observed, malformed manifest refused with its location, unresolvable manifest a typed limit keeping relation answers partial, missing manifest an observed absence whose creation suppresses the in-flight publication, every configuration input recorded | `layout2_tests::manifest_observations_gate_relation_answers` |

Damage cells are made with one edit each on a copy of one valid populated
database; edits that would fire an invalidation trigger put the withdrawn
markers back afterwards (`damage()`), as a damaged file or a writer bug
would leave them.

### Findings and design corrections

1. **Recovery could not repair a damaged unit.** Restaging used
   `INSERT … ON CONFLICT DO NOTHING` for facts and reused an existing
   `file_version` with its instances, so a damaged fact row or instance
   survived every recapture. The topic's "Staging declarations" fence now
   deletes an analysis's fact rows before restaging them when its marker
   is absent, and a repair capture deletes and restages the instances of a
   version a read reported damaged. The recovery cell proves it.
2. **A dangling suggestion was dropped silently.** The published suggestion
   lookup inner-joined `symbol_instance` and `file_version`; with no
   declared foreign key, a suggestion whose instance is gone vanished. It is
   now a `LEFT JOIN` (plan lines gain `LEFT-JOIN`), and the reader reports
   the row as damaged.
3. **Plans hold on the bundled SQLite.** All 19 published plans, measured
   through Python's SQLite 3.46.1, are identical on the bundled 3.45.0; the
   topic says so now. The 124-object count holds there too.
4. **A malformed `Cargo.toml` stops package discovery.** `capture_live`
   refuses it with a located error (`Cargo.toml (line 1 column 9)`), so no
   capture is staged and nothing is published. Only a manifest that parses
   but cannot be resolved (`edition.workspace = true` with no workspace)
   becomes a typed `resolver_config` limit. Recorded for review.
5. **Unknown members cannot be reported in written order** with this
   workspace's `serde_json` (no `preserve_order`); the trial reports the
   first unknown member in key order. A production validator needs
   `preserve_order` or a raw-map parse to keep the topic's promise.

### Trial simplifications (not design decisions)

- The trial's path glob is `glob_match`, where `*` crosses `/`; the topic
  specifies Biscuit File's rules. The fixtures' paths are flat, so no answer
  depends on the difference.
- The layout-2 writer inserts a minimal `analysis` row for an analysis the
  database lacks, standing in for the updated writer's own layout-1 write
  (the shipped writer refuses layout 2). Recaptures key their files with a
  side layout-1 cache so keys match what the shipped writer computes.
- Deletion runs one transaction per chunk table rather than 4,096-row
  chunks; chunk timing was measured in Phase 3 on the `darkmatter/lib`
  sample.
- The CLI wiring cells (positive query, invalid glob, conflicting scopes)
  belong to the production CLI stage, as the plan states; no `hug index`
  command exists yet.
- Performance samples were not rerun.

### Audit for silent defaults

`rg -n 'unwrap_or_default\(\)|\.ok\(\)|filter_map|serde\(default\)|unwrap_or\('`
over `layout2.rs` and `selector.rs` found, and this phase fixed: a stored
path falling back to an empty string, an `authored_struct` `NULL` read as
`false`, coverage-limit reasons dropped by `filter_map`, and a candidate's
coverage read as an empty string. They are now located damage or an
unusable candidate. The remaining hits are text scanning of the topic,
a guarded hex decode, `usize::try_from(code).ok()` feeding the explicit
unknown-code refusal, and set membership filters over decoded IDs.

### Gates and test brackets (Linux)

- **Bracket 1** (changed symbols): `hug blast-radius --base HEAD` in
  `tree-hugger/lib` lists only added declarations, all in the new
  `layout2.rs` and `selector.rs`, whose dependents are those modules and
  the new tests. Ran
  `just test-slice 'test(/symbol_index_trial::selector_tests::/) | test(/symbol_index_trial::layout2_tests::/)'`:
  28 passed (also rerun after the lint fixes: 28 passed).
- **Bracket 2** (package in full): `just test --no-fail-fast` in
  `tree-hugger`: 7,427 tests, 7,427 passed, none at or above 5 s.
  `just lint`: clean after fixing five clippy findings in `layout2.rs`
  (type aliases, a `let`-and-return, a loop that never looped).
  `just check-tier-coverage tree-hugger`: no stranded tests.
- **Bracket 3** (dependents): skipped. The signature check
  (`--exported --exclude-tests --no-dependents --class signature`) reports
  no changes; the added/removed check lists only additions inside the
  hidden `symbol_index_trial` module, which no other package references
  (`rg symbol_index_trial` outside `tree-hugger/` finds nothing), and no
  existing test needed a new expected value.
- The scope calculator (`affected_scope.py` over the working tree) selects
  `tree-hugger` and, for any Rust source change, `test-toolkit`'s
  `archive-path-guard` lint companion. Ran it with the resolved plan
  (`affected_scope.py --resolved-plan --plan-out`, then
  `companion_suites.py --suites '["archive-path-guard"]'`): 5 files checked,
  0 violations, both guard tests passed.

### Cross-OS check

Needed: this phase adds `#[cfg(windows)]` / `#[cfg(not(windows))]` path-key
encoding and tests that create, copy, truncate and lock database files.
`just cross-check tree-hugger --os <os>` ran concurrently on each rig, full
package, `--no-fail-fast`:

| OS (rig) | Tests run | Failed | At or above 5 s |
| --- | ---: | ---: | ---: |
| native Windows (build-win) | 4,430 | 0 | 15 |
| WSL2 (build-wsl) | 4,436 | 0 | 5 |
| macOS (bolt) | 4,435 | 0 | 0 |

The slowest Phase 4 test on any OS was
`layout2_tests::the_loader_refuses_or_withholds_each_stored_shape` (1.39 s on
Windows). No `os-failing` property was set.

### Slow tests

None on Linux. On the rigs, every slow test is in suites this phase did not
touch, and no attempt was made on them in this phase (they are unrelated
to the trial modules, and each would need iteration on the rig itself):

- Windows, in the package run (not measured alone):
  `resolution_rust::cargo_target_integration_tests` 11.8 s,
  `cargo_target_examples` 11.7 s, `cargo_target_benchmarks` 11.7 s,
  `inline_path_reads_outer_and_inner_attributes_as_rust_syntax` 9.6 s,
  `cargo_build_selection_controls_live_and_pinned_module_placement` 8.1 s,
  `cargo_target_binaries` 6.9 s,
  `impl_availability_follows_module_gates_to_their_descendants` 6.2 s,
  `cargo_target_duplicate_authored_names_are_checked_after_path_inference`
  5.5 s; `resolution_swift::swift_nested_go_cargo_node_and_python_packages_are_outside_both_inventories`
  8.4 s, `swift_layout_labels_limit_proof_in_any_spelling_1` 5.7 s;
  `resolution_damaged_alternatives::a_named_route_around_damage_and_a_competing_export_keep_their_results`
  8.0 s, `a_recovered_wildcard_branch_proves_no_dangling_use` 7.8 s,
  `a_redirect_to_a_recovered_module_proves_no_dangling_use` 5.6 s,
  `recovered_python_and_rust_glob_branches_prove_no_dangling_use` 5.5 s;
  `resolution_go::go_invalid_workspace_disables_resolution` 5.4 s.
- WSL2, in the package run:
  `symbols_cache::a_damaged_section_or_coverage_is_a_miss_and_is_replaced`
  6.3 s, `symbols_relations::generic_boundary::csharp::fits_selected_owner`
  6.2 s, `…::csharp::fits_selective` 6.0 s,
  `symbols_cache::oversized_owner_warm_hits::csharp` 5.7 s,
  `symbols_relations::generic_boundary::csharp::overflows_complete` 5.0 s.

### Skills

No skill change: the layout and the validator are still planned, and
nothing a caller or a repository agent can use has shipped.

### State at the end of Phase 4

Both Phase 4 tasks are checked. The topic's SQL is now executed by the
trial; the two corrections and the four review items are listed above and
in `decisions-for-review`.

## Phase 5

Phase 5 records the order in which later work turns this design into production code. It changes no behavior. Three non-interactive subagents wrote the wave notes at the same time, each in its own scratch file. I checked each note's main claims against `git` and the tree before folding it in here:

- `trial/maintenance-overlap.md`: `2026-12-06-cache-eviction`
- `trial/search-overlap.md`: `2026-12-06-blast-radius-search-loops`
- `trial/test-overlap.md`: `2026-12-04-runnable-test-dependents`

The plan's last task removes the trial drafts, so the three notes were deleted after they were integrated. The summaries below are their record. The code locations they cite (`path:line`) describe the tree at `d22045a44`.

### Where the three related specs stand (checked 2026-12-17)

| Spec | State in this tree | Evidence |
| --- | --- | --- |
| `2026-12-06-cache-eviction` | **Not built.** All of its work remains | spec `implemented: false`, every plan task unchecked, no implementation log; `hug cache` has no `prune` (`cli/src/cache_command.rs:20`); layout-1 collection is reachable only through `Store::reconcile_scope`, which no production code calls |
| `2026-12-06-blast-radius-search-loops` | **Landed** | `835c0e1d1` is an ancestor of `HEAD`; spec and plan `implemented: true`. `reader.rs::lookup`/`match_names` are set-based (key batch 128, name batch 768); `search.rs::FileEvidence::{build,matches}` group evidence per file; `collect_sites` runs only for seeds a group reached |
| `2026-12-04-runnable-test-dependents` | **Landed** | `7d041830f`, then `6286734b6`/`beb2c5e79`, all after `835c0e1d1`; `test_walk.rs`, `rust/placement.rs` and `blast_radius/tests_report.rs` exist; versions are 5.4 / `"72"` / 4, the values its plan set |

The plan's rule 16 and its Phase 5 wording describe the tree from before 2026-12-16: one probe per name, `collect_sites` once per seed, no test walk, versions 5.3 / 71 / 3. The Phase 2 log already noted this. In this phase, "remains required" for the two landed specs means their contracts are **kept**: no later stage may break them, but no work is left to schedule for them. See decision item 1 of this phase.

### Maintenance overlap (summary of the note)

- **The cache-eviction fix ships first, on layout 1, exactly as specified:**
  - request finish through `SymbolCache` and its `Drop`;
  - a typed `StoreError::Busy` (today `schema.rs::classify` maps BUSY to `Unavailable("database is locked")`);
  - the no-create, zero-timeout exclusive locking sequence;
  - a claim serial in `meta`;
  - age collection (30 idle days, a completed pass due again after 24 h, a one-hour lease) and LRU down to the occupied-page target (2,000,000,000 bytes, measured as `page_size × (page_count − freelist_count)`, with WAL reported separately);
  - incremental reclaim, with `auto_vacuum=INCREMENTAL` on new databases;
  - `hug cache prune`, and an exclusive `clear` that can report its compaction as deferred.

  The design topic's "Shared rules" and "Touching at request finish" are written against these mechanisms, so this fix is a **prerequisite** of layout 2, not just an overlap.
- **Layout 2 then replaces two things**, per the December 13 ruling:
  - the layout-1 mapping protection: the `file` anti-join in `writer.rs::collect`, removed together with the `file` and `package` tables, `begin_scope`, `reconcile_scope` and `RootState`;
  - the cache-eviction ruling's lasting promise that old and new writers share one file without migration. After the upgrade an old binary fails `check_identity`, runs uncached, and never modifies the file.
- **Layout-1 maintenance stays in the code** after layout 2 ships, because `prune` and `clear` maintain whichever layout they find and never upgrade. A file whose upgrade keeps finding the database busy stays on layout 1.
- **Shared helpers, written while landing the eviction fix** (planned names):
  - exclusive and eligibility opens with exact-schema verification in `store/schema.rs`; the layout-2 upgrade reuses the same sequence;
  - a request-use tracker and a monotonic `TouchSet` write job, whose touch write takes `max(existing, now)`. Today `writer.rs::touch` and the publish upsert overwrite `last_used`, so a late touch can move it backwards;
  - claim acquire, check and release;
  - `occupied_bytes`, `reclaim`, `checkpoint_truncate` and `compact`;
  - one `run_pass` whose selector is a `match` on the layout.
- **Explicit outcomes preserved:**
  - automatic work defers silently when busy;
  - `prune` exits 1 when busy, leaving data unchanged; it is safe to retry, and a retry compacts even when nothing is left to delete;
  - `clear` keeps reporting success when compaction is deferred after its delete commits.
- **Two defects in the current code, both fixed by the eviction fix:**
  - `schema::CLEAR` deletes every row of `meta`, including the maintenance rows both designs keep;
  - `stored_name_matches` never touches or protects the keys behind a trusted answer.

### Search overlap (summary of the note)

- **Both optimizations have landed and must be kept.** The set-based name reader and the grouped per-file evidence path are in the tree, with one eligibility rule for stored and analyzed files (`LanguageSeeds::eligible`). The fix measured 291.5 s → 99.6 s on `darkmatter/lib --depth 2`, with byte-equal reports.
- **There is no link projection to land before.** `spikes.md` stores no link kind; all four kinds are answered on demand. On-demand `depends_on` and `dependants` must go through `search_level` and `FileEvidence`, using the same eligibility rule. A later stored-link build, if a kind ever becomes eligible, must use that same path, so stored and on-demand evidence cannot differ. There is to be no second evidence walker.
- **Compatibility held by today's code**, which no stage may bypass:
  - `None` from `stored_name_matches`/`indexed_name_matches` means "analyze this file", which is the fallback for an unavailable or damaged index;
  - aliases are matched through `FileEvidence::origins` and the seeds' aliases;
  - loader candidates (`require`, dynamic `import()`, computed members) stay eligible;
  - same-file tiers: `own_file` gives `Tier::Established`;
  - `base` is threaded through `FileCx` for pinned-base lookups;
  - `hug refs`/`hug blast-radius` keep byte-equal reports and exit status.
- **Trial changes to `package/references` from Phase 2 (`65ac550a4`):** `search_level_in` with its `only` filter, the `trial_*` hooks, the `resolve_written_path` extraction with its wider `TYPE | VALUE | MACRO` lookup, and a doc comment that the extraction had left on the wrong function. This phase reverted all of them; see [Removing the trial](#removing-the-trial).

### Test overlap (summary of the note)

- **The runnable-test work has landed on the grouped live resolver**, in the order this plan asks for. Its contracts now live in these places:
  - **Shortest-path witnesses:** `test_walk.rs::walk`, called at `package/references/mod.rs:381` after the ordinary report is final, through `settle_level`/`select`.
  - **Changed tests at distance zero:** `test_walk.rs::start` → `TestSelection::ChangedTest`.
  - **Ownerless and uncertain fallback:** `test_walk.rs::fallback` → `FileFallback`, together with the `ownerless_sites_without_tests` counter and the `--include name-only-test-paths` opt-in.
  - **Pinned-base dangling evidence:** `Dependent::dangling`.
  - **Cargo placement and selectors:** `rust/placement.rs::{rust_test_placements,nextest_filter}` over targets from `rust/crates.rs::build`.
  - **The report:** `blast_radius/mod.rs::blast_radius` with `tests_report.rs`.
- **Revision rebase.** The runnable-test plan's bumps (5.3/71/3 → 5.4/"72"/4) are the values now present, so nothing is left to rebase. Any later stage that changes record contents or the section wire format bumps from **5.4 / "72" / 4**. Its stale-entry fixtures in `cli/tests/symbols/cache_upgrade.rs` must use those values as the immediate predecessor. A stage that only adds layout-2 tables changes the layout revision and none of the three.
- **Stored links come later, as site proof only.** A later integration, separate from this feature, may let `deepen` and `test_walk::walk` take *sites* from stored links once links publish and have been shown equal to live search. They must keep the `owner_key` identities and the site order. Name-only leads, ownerless sites, `FileFallback` and `dangling` stay live. A runnable selector always needs a test record, a captured Cargo target and a module route; a stored dependency link alone never produces one.

### Delivery order

This is the order in which later code work ships the symbol index. Each stage is a separate feature or fix spec, written when its turn comes. The numbered acceptance cases in the spec's "Delivery and acceptance" govern the matching stages.

```mermaid
flowchart TD
    S1["1. Grouped resolver ✔, runnable tests ✔,<br/>layout-1 maintenance (cache-eviction), per-language feature tiers"]
    S2["2. Layout-2 upgrade, checkout inventory, refresh,<br/>eviction accounting, query scope, name parity, Core/Extended profiles"]
    S3["3. hug index name/public view, Rust public routes,<br/>Darkmatter functions and events, DMLS suggestion worker"]
    S4["4. Remaining predicates, depends_on / dependants,<br/>on-demand relations with the Rust body guard"]
    S5["5. Proven Rust cross-package routes<br/>in the blast-radius consumer"]
    S1 --> S2 --> S3 --> S4 --> S5
```

1. **Land the grouped resolver and the layout-1 maintenance contracts.**
   - The grouped resolver (search-loops) and runnable-test dependents on it have **already landed** (see the table above). They are kept, not rebuilt.
   - The remaining work in this stage is `2026-12-06-cache-eviction` as specified, with the shared helpers from the maintenance note, plus the per-language Cargo feature tiers in Tree Hugger. Today every grammar dependency is unconditional; the stage defines the Core set (ruling 10 of `2026-12-04-blast-radius`) and Extended. Darkmatter must not link Tree Hugger until the tiers exist.
2. **Ship layout 2 and the checkout inventory:**
   - the layout-2 upgrade under exclusive access, with the dual-layout read-only probe for `cache dump`;
   - the checkout-local declaration inventory and the refresh contracts (claim, staging, publication, observed-change invalidation);
   - eviction accounting in the four-tier order: idle captures and idle analyses; then candidate results and links; then cold declaration captures; then LRU analyses under pressure;
   - shared query scope, and exact-name parity with source resolution;
   - versioned index projections, and database validation with Core and Extended clients sharing one cache file while each profile keeps its own proof boundary.

   Phase 4 open items that belong here:
   - A malformed `Cargo.toml` refuses package discovery outright, so a capture of that package records a refusal, never a partial inventory.
   - The selector validator's "unknown members in written order" needs `serde_json`'s `preserve_order` or a custom map visitor. The Phase 4 `decisions-for-review` item on `preserve_order` states the choice.
3. **Ship the user-facing name surface:**
   - `hug index query` with the name and `--public` views, and `hug index refresh`;
   - Rust public-route proof from library entry points;
   - `get_symbols`, `find_symbol` and `get_public_symbols` with their typed `expression/symbol-index/*` events;
   - the DMLS suggestion worker.

   Verify:
   - cold first use, stale-but-permitted suggestions, and passive editor requests that never execute or discover;
   - the effectful fallback, with typed incompleteness when an admitted capture cannot verify a result.

   The CLI wiring cells Phase 4 left open are owed here: one positive `hug index query`, an invalid glob, and conflicting scope flags, each asserting the location in the rendered output and that no work launched. Claudine's registered suggestion schema (`try(get_public_symbols(), [])`) is wired in its own downstream stage once the Darkmatter functions exist.
4. **Ship the remaining declaration predicates and both relation fields:**
   - `--kind`, `--commented`, `--docblocked`, `depends_on` and `dependants`;
   - the measured Rust policy: no stored links; retained candidate results with the file-only body guard for `call`, `usage` and `implements`; `extends` always re-resolved;
   - on-demand fallback through the grouped search path.

   Unsupported facts are reported as documented language capability and coverage. `hug refs` and `hug blast-radius` keep their reports, confidence and exit status on unchanged current and historical inputs.
5. **Deliver proven Rust cross-package routes in the downstream blast-radius consumer.**
   - Proof comes from the captured package inputs: manifest identity, renamed dependency names, Cargo target placement and public re-export chains.
   - Pinned-base lookup is preserved.
   - Unresolved and name-only evidence stays typed coverage.
   - Rendezvous is outside all five stages.

### Production checks per stage

Every stage puts its checks in package-owned L1 targets and calls public in-process APIs. Each test uses a small private fixture and a test-owned `TREE_HUGGER_DB` that is never the developer's shared file. Iteration uses `just test-slice`; each changed area's gate is `just test` plus `just lint`.

| Stage | Areas changed | Required tiers and checks | Docs and skills to update |
| --- | --- | --- | --- |
| 1 | tree-hugger | L1 maintenance cases from the cache-eviction plan (locking, busy, claim, age/LRU, reclaim, prune/clear CLI); `just test-l2` for styled `hug cache` output through focus-safe harness backends; feature-tier build checks | `tree-hugger/docs/cache-design/`, `docs/cli.md`, README overview, `tree-hugger` repo skill, `tree-hugger/docs/dependencies.md` for the feature tiers |
| 2 | tree-hugger | L1 upgrade, refusal, rollback, staging, eviction and parity cases, reusing the Phase 4 layout-2 cells; native path keys and path ordering verified on Linux, macOS, native Windows and WSL2 through the existing CI environments and `just cross-check` | `docs/cache-design/symbol-index.md`: remove **planned** markers for what ships; `entry-format.md` layout section |
| 3 | tree-hugger, darkmatter (lib, cli, dmls), claudine | Darkmatter and DMLS coverage for passive no-effects, permission isolation, stale observers, file/manifest/listing/missing-dependency events and registered lifecycle guards; `just user-event-catalog --write`; Tree Hugger `just test-l2` for `hug index` plain output | Tree Hugger and Darkmatter `docs/`; `use-darkmatter` and `use-dmls` caller skills, then `just publish-skills` in `darkmatter`; `use-claudine` and `just publish-skills` in `claudine` for its stage; `darkmatter/docs/dependencies.md` |
| 4 | tree-hugger | L1 relation parity (indexed against uncached) for both directions, body-guard admit/refuse cases, `refs`/`blast-radius` report and exit parity | symbol-index topic, `docs/cli.md`, `tree-hugger` repo skill |
| 5 | tree-hugger | L1 cross-package route cases with renamed dependencies and pinned bases | blast-radius docs |

Tree Hugger has no caller skills or `publish-skills` recipe today, so only its repo skill is updated. Each stage runs the suites through their recipes and keeps their existing environment policy. Windows and WSL2 are proven by the nightly and by `just cross-check`, never by an ad hoc environment.

### Close design evidence

**Migration and rollback** (design topic, "Upgrading from layout 1"):

- The first updated *writer* that opens a layout-1 file upgrades it in one `BEGIN EXCLUSIVE` transaction, after the exact layout-1 schema and `integrity_check` pass. The upgrade drops `file` and `package`, creates the index block, writes the identity row, sets `user_version = 2`, and commits.
- Readers never upgrade. A busy database, a damaged schema, or any error during the upgrade leaves a verified layout 1 untouched, and that request runs uncached. Foreign and unknown files are refused and never opened for writing.
- `analysis`, `section`, the five name indexes, `meta` and every `last_used` survive the upgrade (Phase 4 checked row counts, bytes and the `last_used` sum).
- Old binaries fail `check_identity` on layout 2 and fall back to uncached work. `dump` is read-only on both layouts. `clear` and `prune` never upgrade.
- Rollback means pointing `TREE_HUGGER_DB` at a fresh path so old tools create layout 1 there. There is no downgrade migration.
- The published plans and the 124-object schema hold on the bundled SQLite 3.45.0.

**Retained relationship kinds and proof limits:**

- No link kind is stored. `call`, `usage`, `implements` and `extends` resolve on demand, because the shared edge resolution took 222–230 s, far over the 30 s rebuild bar.
- Retained candidate results may be revalidated by the Rust file-only body guard for `call`, `usage` and `implements`, whose file-only and full results were equal. `extends` had no sampled site, so its equivalence is unproven and any edit in its package discards the retained answer.
- What counts as proof:
  - only `Tier::Established` and `Tier::Resolved` evidence;
  - a declaration match requires an owner, and ownerless sites stay as evidence only;
  - proof is package-local, and cross-package routes belong to stage 5;
  - name-only, ambiguous, macro and unsupported evidence stays in live reporting or typed coverage.

**Measured trade-offs** (`spikes.md`, one Linux host, pinned commit `763bfc21b`):

| Question | Measured | Decision |
| --- | --- | --- |
| Occupied peak | 1,632 MB with declarations only, 1,924 MB with links, against the 2,000,000,000-byte target | Store declarations only |
| Body-only edit | file-only 17.3 s against ≥ 180 s full (234 s unbudgeted) | Keep the Rust body guard for retained results |
| Stored suggestion read | median 6.6 ms, zero source work | Keep the public-name index and bounded projection |
| First useful names | 484 ms (first 32-file batch of `claudine/lib`) | Keep root-first, 32-file scheduling |

**Corrections to the prior plan, as this plan recorded them** (the specs themselves are unchanged):

- **Identity.** The public ID is the existing `SymbolId` from `stable_symbol_key`, not a new path-keyed ID. Database identity is the checkout-scoped native file key plus `Locator`, because `stable_key_path` is lossy where `PathKey` is not.
- **Documentation metric.** `docblocked` comes from `MetricsFacet::has_docs`, which stays unknown for Lua, Perl, Bash and Zsh. `commented` is a separate fact, with ordinary-comment attachment starting in Rust and Python and unknown elsewhere. The `analysis/mod.rs` doc projection does not count as ordinary-comment evidence.
- **Foreground CLI.** `hug index query` is synchronous: on a miss it captures and resolves itself. `hug index refresh` only prewarms. No detached process or persistent observer is assumed.
- **Related work.** The prior plan assumed that the search-loop and runnable-test changes had shipped; this plan's rule 16 said all three related specs remained delivery work. By 2026-12-17 two of them **have** shipped (`835c0e1d1`, `7d041830f`), and only cache-eviction remains. The delivery order above reflects the tree as it is.

**Contracts carried forward, without editing their specifications:**

- **Cache eviction:** the policy figures, explicit prune/clear outcomes, busy behavior, deletion only under exclusive access, and WAL reported separately. Layout 2 replaces only the mapping protection and the old/new writer promise.
- **Search loops:** the set-based reader, grouped per-file evidence and a single eligibility rule; fallback when the index is unavailable; aliases, loader candidates, same-file tiers and base lookups; report and exit parity.
- **Runnable tests:** extraction, traversal with shortest-path witnesses, distance-zero changed tests, ownerless and uncertain fallback, pinned-base dangling evidence, selectors only from Cargo placement, and report version 2.

### Traceability: filters

The topic defines each query filter at four points: the validator that checks its input shape, the proof behind a match, the lookup that reads it, and the coverage reported when proof is missing. The stage column says which delivery stage ships it.

| Filter | Input shape (validator) | Proof of a match | Lookup (topic section) | Coverage when unproven | Stage |
| --- | --- | --- | --- | --- | --- |
| name, `path#name` | glob string or `{ name }`; empty component, absolute path, `.`/`..`, lookup prefix and reserved `#` are refused with field and reason ("Invalid selectors") | a declaration instance of an admitted, published capture | "Exact name", "Name glob" | `pending` (no marker), `partial` (limits such as unreadable files), `unavailable` (busy or damaged) | 2, 3 |
| scope (`--package`, `--area`, `--checkout`) | mutually exclusive; a conflict exits 2 with no work launched; no context gives a verified empty scope | scope head and coverage marker of the capture | "When an answer is trusted", "Coverage witness" | as above; an obsolete marker is untrusted | 2 |
| `kinds` | array of kind tokens; unknown token refused | `SymbolKindV2`, plus the `struct` predicate from the authored keyword | "Kinds and flags" | none needed beyond scope coverage | 4 |
| `public` | Boolean; `false` refused in the first release | Rust public route from library roots, with the re-export chain | "Public query and suggestions" | route limits: glob, `cfg`, restricted and block-scoped re-exports, `#[path]`, unsupported languages | 3 |
| `commented`, `docblocked` | Boolean | `MetricsFacet::has_docs`; attachment rules for ordinary comments | "Kinds and flags" | a null fact matches neither value and is reported as unknown for that language | 4 |
| `depends_on`, `dependants` | selector or list of selectors, each checked by the same validator | `Established`/`Resolved` evidence with an owner, through the grouped search | "Relationships: both directions of the reference join", "Candidate results" | name-only, ambiguous, macro and unsupported evidence are typed limits; cross-package is a limit until stage 5 | 4, 5 |

### Traceability: runtime outcomes

Each row of the `spikes.md` decision table maps to one delivery action:

| Measured outcome (decision row) | Delivery action |
| --- | --- |
| File-only upkeep equal and cheaper for `call`, `usage`, `implements` (1) | Stage 4 ships the Rust body guard for retained candidate results of those kinds |
| `extends` comparison incomplete (2) | Stage 4 discards a retained `extends` answer on any edit in its package; the editor worker rebuilds it in the background |
| No kind rebuilds within 30 s (3, 4) | Stage 4 answers every relation on demand; the link tables stay dormant |
| Declarations fit the 2,000,000,000-byte target (5, 7) | Stage 2 stores declarations and applies the four-tier eviction order |
| Stored suggestion median 6.6 ms (8) | Stage 3 keeps the public-name index and the bounded projection, capped at 5,000 |
| First useful names in 484 ms (10) | Stage 3 keeps root-first, 32-file batches with early advisory publication |
| Rows 6, 9 and 11 did not occur | No action |

### Recorded evidence and how to reproduce it

- **Fixtures.** The control fixtures and their expected answers are recorded in [trial/fixtures.md](./trial/fixtures.md). The pinned inputs and denominators are in [trial/inputs.md](./trial/inputs.md) and `trial/packages.tsv`.
- **Measurements.** The raw reports are in `trial/measurements/`, and [spikes.md](./spikes.md) gives the commands and outcomes.
- **DDL checks.** The Phase 4 section of this log lists each check. The topic's `sql` fences are the checked statements.
- **Reproducing.**
  - The Phase 1 and 2 harness is in history: `d22045a44` is the last commit that contains it.
  - The Phase 4 cells (layout 2 and the selector validator) were never committed. They are kept as `trial/phase4-harness.patch`, made against `d22045a44`. I applied it to a clean extract of that commit and every file matched byte for byte.
  - To rerun, restore the harness from any later tree, then run the `spikes.md` commands as recorded:

    ```sh
    git checkout d22045a44 -- tree-hugger/lib/src/lib.rs tree-hugger/lib/src/package/references \
      tree-hugger/lib/src/symbol_index_trial tree-hugger/lib/examples/symbol_index_trial.rs
    git apply tree-hugger/features/2026-12-06-symbol-index/trial/phase4-harness.patch
    cd tree-hugger && just test-slice 'test(/symbol_index_trial::/)'
    ```

    The second `git checkout` restores the production files to their pre-trial state afterwards:

    ```sh
    git checkout HEAD -- tree-hugger/lib/src/lib.rs tree-hugger/lib/src/package/references
    ```

    The layout-2 cells read the topic through `include_str!`, so they test whichever topic text is checked out.

### Removing the trial

The plan's final task removes the trial code, databases and drafts once the evidence is recorded. This phase:

- **Reverted** `tree-hugger/lib/src/lib.rs` and `package/references/{mod,resolver,rust,search}.rs` to their content before the trial (`b782b83ac^`). These files now match the reviewed production code from before the trial, and `git diff b782b83ac^ -- tree-hugger/lib tree-hugger/cli` is empty.
- **Deleted** `tree-hugger/lib/src/symbol_index_trial/`, including Phase 4's uncommitted `layout2`/`selector` files (kept in the patch), and `tree-hugger/lib/examples/symbol_index_trial.rs`.
- **Deleted the drafts:** `trial/storage.md` and `trial/interfaces.md` (Phase 3; their content is in the design topic) and this phase's three wave notes.
- **Deleted the trial databases** under `/tmp/symbol-index-trial/` and `/tmp/storage-draft-check/`. No trial database was ever under the repository or at the shared `TREE_HUGGER_DB` path.
- **Kept** the plan, this log, `spikes.md`, the design topic and its link from `docs/cache-design.md`, `trial/measurements/`, `trial/inputs.md`, `trial/fixtures.md`, `trial/packages.tsv` and the Phase 4 patch.

At the end of Phase 5, removing the trial left no continuously compiled test of the topic's SQL. The first review's repair subsequently added `lib/tests/l1/symbol_index_design.rs`, which executes the documented SQL against bundled SQLite before production stage 2 ships.

**Correction verified 2026-12-17 (review 2).** The earlier statement that nothing would test the topic's SQL until production stage 2 is no longer true. The `l1` target declares `symbol_index_design`; `just test-slice 'test(/^symbol_index_design::/)'` selected and passed all 17 tests on Linux (longest: 0.067 s), and `just check-tier-coverage tree-hugger` reported zero stranded tests. The production index remains planned.

**Final diff check.** Against `main` (merge base `00c8d9edb`), this feature's files on the branch are now: the spec, the plan, this log, `spikes.md`, the design topic `docs/cache-design/symbol-index.md` and its link in `docs/cache-design.md`, `trial/measurements/`, `trial/{inputs,fixtures}.md`, `trial/packages.tsv`, and `trial/phase4-harness.patch`. No trial code remains under `tree-hugger/lib` or `tree-hugger/cli`. The branch's other Tree Hugger changes belong to `2026-12-04-runnable-test-dependents` and `2026-12-06-blast-radius-search-loops`.

### Verification

**Requirement-to-test mapping.** This phase added no behavior. Its only code change removes the trial and restores the five production files to their reviewed pre-trial content (`git diff b782b83ac^ -- tree-hugger/lib tree-hugger/cli` is empty). The existing suite tests that restored code, so no new test applies. The tests removed with the trial were trial-only (`symbol_index_trial::*`), and the Phase 4 cells are kept in the patch.

**Scope calculator.** I ran `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`. It reported `packages: ["tree-hugger", "test-toolkit"]` and `change_class: package`, so the gates ran. `test-toolkit` is in scope only for its `archive-path-guard` lint companion.

**Brackets:**

- **Bracket 1.** `hug blast-radius --base HEAD --depth 2` in `tree-hugger/lib` listed 504 changes, almost all of them removed trial declarations. It gave no narrower bracket, so I went to bracket 2.
- **Bracket 2.** `just test --no-fail-fast` in `tree-hugger`: 7,376 tests run, 7,376 passed, 0 skipped. None took 5 s or longer, so there are no slow tests to report.
- **Bracket 3: skipped.** The only exported item removed is the `#[doc(hidden)] pub mod symbol_index_trial`. A repository-wide search found no reference to it outside `tree-hugger/lib`. No other exported signature changed, and no public-surface test needed a new expected value.

**Gates:**

- `just lint` in `tree-hugger`: passed.
- `just check-tier-coverage tree-hugger`: 0 stranded tests.
- `test-toolkit`'s `archive-path-guard` (through `scripts/ci/companion_suites.py` with a resolved plan): 2 of 2 passed. The first attempt failed only because my file list handed the planner the deleted paths as changed files. A real diff marks them as deleted, and the rerun over the files that still exist passed.

**OS testing.** No cross-OS check is needed. Across all five phases, the plan's net change to compiled code is nil: the lib and CLI equal their pre-trial content. The trial's path handling (Phases 1, 2 and 4) is gone. The remaining changes are Markdown, JSON, TSV and a patch file that no compiled code reads. CI covers the other OSes as usual.

**Mishap during the phase.** A frontmatter script opened `plan.md` for writing before it failed, and left the file empty. I rebuilt it from `HEAD` plus the exact pre-session text captured at the start of the session, and confirmed with a diff against `HEAD` that only the expected frontmatter and checkbox changes differ. The same reconstruction showed that the plan's last line, which has no trailing newline, had been missing from my first read. That line is the instruction to remove the trial, and this phase then carried it out.
