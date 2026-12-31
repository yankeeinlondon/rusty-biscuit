# Testing Tree Hugger

Fixture layout, cache-test rules, goldens and the real-terminal (L2)
harness for `tree-hugger` and `tree-hugger-cli`. Run `just test` and
`just test-l2` from `tree-hugger/`.

## Rules for query and extraction changes

When modifying queries or symbol extraction:

1. Every language with type constructs must have type distinction tests
2. All typed languages need `types.*` fixture files
3. Bug fixes require regression tests
4. Kind, visibility and static expectations live against the per-language
   fixtures in `lib/tests/fixtures/symbols/<query_name>.<ext>` (one primary
   file per language, plus JS/TS script, CommonJS and module-by-extension
   extras), read through `lib/tests/l1/symbols_fixtures.rs`;
   `symbols_coverage` fails when a language has no primary fixture or a
   fixture stops parsing cleanly
5. Run `just test` in `tree-hugger/` to verify (the library package is
   `tree-hugger`, not `tree-hugger-lib`)
6. CLI rendering checks over those fixtures live in the `cli/tests/symbols/`
   binary: `Scratch` (in its `main.rs`) copies fixtures (`include_str!`) into a
   scratch Git repo and runs `hug` with isolated `HOME`/config,
   `TMPDIR`/`TMP`/`TEMP`, and `TREE_HUGGER_DB` pointed at a database inside
   the scratch directory. `hug` will not scan files under the repo's own
   `fixtures/` directories, so CLI checks always need that copy. The cache
   rules for these suites are in [Cache tests](#cache-tests). The cache tests
   probe through `hug --json-full` (the complete index), since `--json`
   reports only the
   command's records. `Scratch` pins `RAYON_NUM_THREADS=2` so concurrent
   test processes do not each start a worker per core (tests that compare
   thread counts set it explicitly); `Scratch::process` gives a raw
   `std::process::Command` for pipe tests. `--verbose`'s stats line is how a
   CLI test proves work counts (`parsed N files, … 0 diagnostics runs`)
7. `lib/tests/fixtures/symbols/multi/` is a 16-language tree (one file per
   language, some under `nested/`, `Widget` declared in two files) for
   multi-file, ordering, parallel and golden tests;
   `symbols_coverage::multi_tree_has_one_clean_file_per_language` guards it.
   `golden::plain_symbols_over_multi_match_the_golden` (CLI `symbols` binary)
   pins `hug --plain symbols` over it against
   `cli/tests/fixtures/golden/symbols.plain`, and
   `golden::json_symbols_over_multi_match_the_golden` pins `--json symbols`
   against `symbols.json` (keys sorted, `root_dir` and every 64-hex record ID
   normalized, since IDs hash the absolute path); regenerate with
   `HUG_UPDATE_GOLDEN=1` only for a deliberate output change. The four export
   goldens reject raw ESC, C1 CSI/OSC and CR before comparison and normalize
   only changing file-URL roots, preserving whitespace. The export stability
   test compares worker counts, cache states and terminal widths.
   `declarations::export_write_tests::exports_do_no_extra_analysis_beyond_equivalent_listings`
   compares process-wide work counters for every command and export against
   the equivalent listing; containment is allowed for outlines and recorded
   ownership (ctags and classes), with no references, diagnostics, semantic
   pass or complexity walks. `order.rs`
   builds its oracle from the JSON records (add a root `Cargo.toml` to a
   scratch tree, or every manifest-less directory is its own package and the
   listing splits). Grammar limits
   found while writing fixtures: C# rejects an attribute between modifiers,
   and tree-sitter-zsh rejects a function body brace on the line after the
   header
8. `lib/tests/fixtures/symbols/test_files/` holds one file per test-file
   name rule (Go `*_test.go`, Python `test_*.py`/`*_test.py`/`conftest.py`,
   JS/TS `*.test.*`/`*.spec.*`, Rust under a package `tests/`), listed in
   `symbols_fixtures::TEST_FILE_FIXTURES` and guarded by
   `symbols_coverage::every_test_file_rule_has_a_clean_fixture`. The Rust
   one is a test in place only because it sits under this crate's `tests/`;
   assert a non-test reading from a scratch-package copy.
   Every report matrix is filled (`symbols_scope`, `symbols_qualified_names`,
   `symbols_containment`, `symbols_async`, `symbols_flags`, `symbols_metrics`,
   `symbols_kind_coverage`, `symbols_selection_filters`) and
   `symbols_coverage::every_language_has_one_row_in_each_report_matrix`
   requires one row per language in each

## Blast-radius test discovery tests

- **Library facts** go through the public `blast_radius` API on scratch
  Cargo packages: `lib/tests/l1/blast_radius_tests.rs` (selection kinds,
  depth, tiers, witnesses, the `TestDiscoveryCoverage` counters, skipped
  versus searched-empty) and `blast_radius_test_placements.rs` (Cargo
  targets, module names, unplaced reasons, file fallback). Reuse their
  `pub(crate)` helpers (`run`, `tests`, `line`, `witness`, `limits`)
  instead of inventing new fixtures. Ordinary dependents must stay
  identical with and without `include_name_only_test_paths`; assert it when
  a walk change could touch them.
- **Selectors are checked against nextest itself, offline.**
  `tests/l1/runnable_nextest.rs` and `rust/placement/tests.rs` compile each
  filter with `nextest-filtering`'s `Filterset::parse` over a small `guppy`
  package graph and match it against every row of the frozen
  `lib/tests/fixtures/runnable_nextest/listing.json`; no L1 run builds that
  package. Refresh the listing only when the fixture package changes: one
  bounded run, in a temporary copy, of the command recorded in its
  `invocation` field, normalized to the existing row shape.
- **CLI output**: `cli/tests/changed/blast_radius.rs` (listing, JSON and
  JSON Lines per-entry equivalence, include modes, count and exit status) and
  the L2 `check_blast_radius_tests` in `cli/tests/level2_declarations.rs`
  (the styled `Tests` block and its unplaced row) on all three backends.
- **Work bounds**: `WorkCounters::package_search_seeds` proves a helper that
  several changes reach is searched once per level
  (`lib/tests/l1/blast_radius_reads.rs`).

## Cache tests

The behavior these tests pin is in
`tree-hugger/docs/cache-design.md` and its pages; the implementation map is
[cache.md](./cache.md).

- **Isolate the database.** A library test opens
  `SymbolCache::open(dir.path().join("cache.db"))` on a `TempDir`
  (`symbols_cache::cache_in`), never `SymbolCache::configured()`. Every
  `hug` invocation (`Scratch` in `cli/tests/symbols/main.rs`,
  `cli/tests/changed/main.rs`, `cli.rs`, `command_feedback.rs`,
  `lint_severity_agreement.rs`, `level2_*.rs`) must set `TREE_HUGGER_DB`
  to a test-owned path: `TMPDIR`/`HOME` no longer locate the cache, and an
  unset variable means the developer's `~/.tree-hugger.db`. Use one database
  per test unless the test is about sharing (two scratch checkouts on one
  database prove content-addressed reuse with each checkout's own paths and
  IDs).
- **Damage stored data through `tree_hugger::cache::testing`**, never by
  hand-built SQL against the layout: `read_entry`/`write_entry` (one flat
  JSON value of the only analysis: `covered_kinds`, `completed_capabilities`,
  `diagnostics_fingerprint`, `records` in analysis order with locals at their
  slots, each carrying its `docs`, the `doc` of its `kind_data` slots and
  its `metrics` from the Docs and Metrics sections (written back, with
  fresh identity digests, by `write_entry`),
  `imports`/`exports`/`reexports`/`import_inventory`, and
  `occurrences`/`reference_coverage`, `diagnostics` or `comparison` only when
  that section exists), `read_entry_at`/`write_entry_at` for several analyses,
  `read_analysis`/`write_analysis` per section, and
  `raw_section`/`set_raw_section`, `section_bytes`/`set_section_bytes`,
  `coverage_bytes`/`set_coverage_bytes`, `execute`, `query_i64` below the
  value level. `write_*` re-frames validly, so an edit reaches the semantic
  checks; use the raw helpers to test checksums, lengths, wire versions and
  generations. A value that does not deserialize into the stored type panics
  in the helper: the positional stored form has no "absent key", "`null`" or
  "duplicate key" shapes, so test undecodable data with `set_section_bytes`
  instead. Links in these values are locators, never IDs.
- **Assert the lookup**, not only equal output: a warm run must be
  `CacheLookup::Hit` (library) or `1 hits … parsed 0 files` (CLI
  `--verbose`); a damaged one a `Miss` with the expected `CacheMiss` text,
  then a hit on the next run (the miss replaced it).
- **Revision bumps.** Bumping `EXTRACTOR_REVISION` changes every analysis
  key, so a stale-revision test stores an analysis under the key the old
  revision computes (build it from the public `FingerprintInputs`, changing
  only the implementation version, after asserting the same formula
  reproduces `SymbolCache::key` for the current revision) and checks it is
  never served (`OldKey::ComputedSchema` when the revision also wrote
  another schema). Revision 63 (every name-path base's `source_span` is its
  terminal name; `revision_sixty_three_stores_and_serves_the_terminal_base_span`
  and CLI `cache_upgrade::entry_from_extractor_revision_sixty_two_…`) is
  followed by revision 64. Competing Rust conditional bindings now become
  name-only, which `entry_from_extractor_revision_sixty_three_is_not_served_after_conditional_fallbacks_are_visible`
  verifies against a stale scoped call. Revision 65 keeps a qualified
  Rust occurrence limited when a specialized impl's applicability is
  unknown. See `entry_from_extractor_revision_sixty_four_is_not_served_after_specialized_impls_lose_lexical_proof`.
  Revision 66 records contextual Rust macro argument usages and qualified
  macro paths. See `entry_from_extractor_revision_sixty_five_is_not_served_after_macro_paths_capture_contextual_names`.
  Revision 68 limits proof where macro arguments can introduce their own
  bindings. See `entry_from_extractor_revision_sixty_seven_is_not_served_after_macro_arguments_lose_false_lexical_proof`.
  Revision 70 leaves qualified Rust member uses outside their declaration's
  feature gate open to package lookup instead of storing a scoped target.
  See `entry_from_extractor_revision_sixty_nine_is_not_served_for_a_qualified_call_outside_its_impl_gate`.
  Two branches each used revision 72, for different repairs, so revision 73
  replaced it: one keeps the root marker of a Rust forward (`pub use ::x;`)
  and drops comments from import paths, the other (schema 5.4, section wire
  version 4) adds the positional `is_runnable_test` flag. An entry of
  revision 71, or of either revision 72, must miss and be refilled; see the
  `entry_from_extractor_revision_seventy_one_…` and `…_seventy_two_…` tests.
  Revision 62 added the parse fact
  `parsed_with_recovery`.
- **Store-level behavior** (identity refusals leave files byte-identical,
  generations, merge outcomes, projection markers, batches, busy timeout,
  `clear`/`probe`, collection with an injected clock) is unit-tested in
  `lib/src/cache/store/tests.rs` with `Store::open_unshared` /
  `open_with_clock`, which act like a second process.
- Old JSON cache files must stay byte-identical through scans and `hug cache`
  maintenance; nothing reads them.
- The re-export report's matrix lives in `cache_robustness`: shared tables
  (`reexport_columns`, `limited_reexport_columns` and the three
  `*_reexport_inconsistencies` case lists) with one generated `#[test]` per
  row (`matrix_row_tests!`), so nextest schedules the rows; never fan a table
  out over threads or loop it in one test (L1 5 s budget). Add a row to the
  table and a line to its `matrix_row_tests!` list together:
  `every_reexport_matrix_row_has_a_generated_test` fails otherwise.
  Public-surface equivalence (direct = complete index = selective = cache
  cold/hit/narrowed/widened for all 16 fixtures; extraction reads no
  forwarding target; one shared definitions pass; widening extracts once, a
  hit extracts nothing) is `tests/l1/reexports_equivalence.rs`; the consumers
  are in `tests/l1/reexports_consumers.rs`. Behavior docs:
  `docs/reexports.md`.

## Real-terminal (L2) tests

The CLI's real-terminal tests are behind the internal `terminal-tests`
feature: `level2_god_files` (the `god-files` report) and
`level2_declarations` (the `functions`/`types`/`symbols`/`classes` renderer
over `cli/tests/fixtures/declarations/`, run without `CLICOLOR_FORCE` so `hug`
detects the pane's TTY; the styling scenarios pin `COLUMNS=10000`, while
`check_wrapping`/`check_table` assert `hug`'s own wrapping at the pane width
(`Pane::cols`) and at an injected `COLUMNS`; `check_outline`, `check_stats`,
`check_signature_modes` and `check_classes_table` compare `--tree`, `--stats`,
`--signatures full|none` and `classes --format table` row for row and need an
80-column pane). `check_stats` checks complete overall/Unassigned sections
for the mixed-language fixture and complete sections for a temporary named
workspace at both ordinary width and `COLUMNS=20`. It pins duplicate names
at distinct paths, bold literal Unicode/markup/control text, zero counters,
Unassigned last, and absence of an unselected catalog package.
Every styled view a feature adds needs a check here, called
from all three backend entry points. Ordinary local L1 omits their harness and
targets;
`just test-l2` and CI enable them. A new `level2_*` target needs a `[[test]]`
entry with `required-features = ["terminal-tests"]`. Both targets read panes
through `cli/tests/support/terminal_report.rs` (`#[path]`-included): every
command runs between unique `printf`-printed begin/end markers, the capture
is the pane's whole history (tmux `capture-pane -S - -J`, WezTerm
`capture_scrollback`, Kitty `--extent=all`), and `Report::scope` keeps only
the rows strictly between the markers, failing on a missing, repeated or
reversed marker. A shared pane keeps earlier reports, other tests and a
colored prompt, so never assert on a whole capture. Style checks name one
uniquely matching row and read the cell's effective SGR state replayed from
the capture's start (tmux re-emits only changed attributes, across rows),
not the escapes next to the text; WezTerm's split soft wraps are rejoined
only for whole-line checks (`has_logical_row`, which measures rows without
trailing spaces: WezTerm pads a wrapped line's last piece to the pane width).
The helpers are
L1-tested on synthetic captures in the `symbols` binary (`terminal_scope`).

## Test speed checks

Treat a test at or above 5 s on the development host as a failure; measure
isolated cases and the full tier run (`just test` or `just test-l2`).
Aim below 2.5 s in isolation.
`cache_robustness` schedules persisted/evidence/member columns through
`matrix_row_tests!`, language/edit pairs for identity, geometry and summaries
through `language_edit_tests!`, and one written-path row per language.
`every_cache_matrix_row_has_a_generated_test` compares these generated lists
with their source tables. Keep both in sync, and let nextest schedule the
cases rather than creating a thread per row. Reference-report matrices,
export formats and query compilation are scheduled separately too. The
commented-import cache tests schedule each base row together with its
Scala comment-insertion variants, with a guard over `for_each_import_row`.
The generic u16 boundary test requests only function declarations so its
65,536 parameters do not trigger unrelated complete-index passes.

The generic-owner boundary matrix separates large selected-owner declarations
(`fits_selected_owner`) from small complete-index ownership
(`complete_owner_shadowing`); `overflows_complete` still proves the complete
index rejects the oversized selected owner. C++ uses unnamed middle template
parameters, with `ReviewBase` first and `Last` at the boundary; guard both
the count of named parameters and `Last`'s position. Oversized Rust impl
queries and pipe command variants are separate scheduled cases too.

`cache_lexical` schedules each lexical corpus source with one test per consumer
(JSON/text imports and symbols, JSON/text refs in each direction). Its
registration guard requires all ten consumers of every source; adding a
consumer must update the named consumer macro and `REPORT_COUNT` together.
Other generic-boundary filler names are compact, unique four-character
identifiers through the tested range; their count and positions remain unchanged.

The library's test-only `tests/support/language_cases.rs` is compiled into
both its unit and L1 integration binaries. It stamps exhaustive fixture and
query audits by language and guards registration against `ProgrammingLanguage::all`.
Its per-language corpus floors preserve the original aggregate non-vacuity
thresholds after splitting those audits. Declaration-fact groups now isolate
primary matrix languages and bound shared owner/path groups by language to 20 sources.
Changed-path ownership tests schedule each command independently, and file-type
replacement tests schedule each direction/command pair, preserving all output,
cache, selector, and Git-state checks. Ownership is decided before the output
mode, so each fixture walks every report mode for its first selector
(`assert_rejected`) and checks its other selectors with one `--json` run
(`assert_rejected_once`). `changed::index_corruption` checks each damaged
index prefix in-process through `ChangedCheckout::preflight` for both bases
plus one `hug` run, and walks the command, base and mode matrix once per
command and checkout kind at `MATRIX_LENGTH`.

On Windows the cache's SQLite file work dominates stored-data tests
(`TMPDIR` on a disk-backed filesystem reproduces it on Linux; `/tmp` is
often tmpfs and hides it). `cache::testing::write_analysis` writes in one
transaction for that reason. `symbols_cache_lexical` runs at most
`GROUP_SIZE` corpus cases per test (`lexical_inventory_groups_cover_every_case`
guards the stamped groups), and `symbols_cache_imports` stamps one
statement-boundary test per single-producer case, guarded by
`stored_imports_statement_boundaries_cover_every_single_producer_case`. The
CLI `refs` cold/warm provenance rows, `reports` filter and deferred-kind
selections, and `grouping_reports` `--stats` conflicts per command are
stamped the same way, each with a guard over its table. Rust/C# ownership-boundary fixtures reuse
one filler name while retaining all 65,536/65,537 positions; only `ReviewBase`
participates in their binding assertions.

The workspace Cargo test profile optimizes the `tree-sitter` dependency
at level 2 and Tree Hugger library/test targets at level 1. Debug assertions
and overflow checks stay enabled. Cold query
compilation is repeated per nextest process, so use the canonical `just test`
recipe to measure the actual test profile. C# boundary owner queries select
Class and Interface, retaining the full generic list without serializing a Type
record for every parameter; complete-index wiring is covered by the small
owner case. The giant lists still exercise all 65,536/65,537 positions.

`level2_declarations` stamps nine view checks through `declaration_view_tests!`
on each backend. The adapters retain `require_level!` and `shared_or_spawn`
with background visibility; package stats are independent of ordinary stats.
Add a view to the one macro so all backends receive the same check.

Terminal link assertions use `terminal_report::has_hyperlink` so Kitty's SGR
re-emission between the OSC 8 destination and label does not reject a correct
link. L1 counterexamples pin wrong destinations, wrong labels, and text outside
the link. Style assertions still replay SGR independently. Private Kitty text
runs use normal unfocused windows; hidden instances can delay capability replies
and leave them in the next shell command (see the OS skill's macOS notes).
