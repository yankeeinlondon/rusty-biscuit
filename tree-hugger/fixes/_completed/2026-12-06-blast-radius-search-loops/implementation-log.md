---
spec: tree-hugger/fixes/2026-12-06-blast-radius-search-loops/spec.md
plan: tree-hugger/fixes/2026-12-06-blast-radius-search-loops/plan.md
implemented-by: claude/opus
started-phase: 1
source_files_during_phase_1: []
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
    - tree-hugger
    - tree-hugger-cli
source_files_during_phase_2:
    - tree-hugger/lib/src/analysis/counters.rs
    - tree-hugger/lib/src/cache/store/mod.rs
    - tree-hugger/lib/src/cache/store/reader.rs
    - tree-hugger/lib/src/cache/store/tests.rs
    - tree-hugger/lib/src/cache/symbol_cache.rs
    - tree-hugger/lib/src/package/references/search.rs
    - tree-hugger/lib/src/package/references/search/tests.rs
docs_updated_during_phase_2: []
docs_created_during_phase_2: []
skills_files_updated_during_phase_2: []
source_files_during_phase_3:
    - tree-hugger/lib/src/analysis/counters.rs
    - tree-hugger/lib/src/package/references/search.rs
    - tree-hugger/lib/src/package/references/search/tests.rs
    - tree-hugger/cli/tests/changed/blast_radius.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
decisions-for-review:
    - |-
      The plan described one FileEvidence::build taking the file context and the level's
      seed map. I split it into build (file only: indexes every piece of evidence by
      normalized name) and matches (seed-dependent: which seeds reach which entries).
      Keeping them apart means the "evidence index" work counter can never include seed
      work, so the test that adds 2,000 absent seeds proves the index cost is fixed.
      Alternative: one function, as planned; same behavior, the counters would be
      attributed inside one call. Redoing it is a local refactor of two private methods.
source_files_during_phase_4: []
docs_updated_during_phase_4:
    - tree-hugger/docs/blast-radius.md
    - tree-hugger/docs/cache-design/entry-format.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/tree-hugger/cache.md
    - .claude/skills/tree-hugger/cli-architecture.md
    - .claude/skills/tree-hugger/api-reference.md
source-code:
    - tree-hugger/lib/src/analysis/counters.rs
    - tree-hugger/lib/src/cache/store/mod.rs
    - tree-hugger/lib/src/cache/store/reader.rs
    - tree-hugger/lib/src/cache/store/tests.rs
    - tree-hugger/lib/src/cache/symbol_cache.rs
    - tree-hugger/lib/src/package/references/search.rs
    - tree-hugger/lib/src/package/references/search/tests.rs
    - tree-hugger/cli/tests/changed/blast_radius.rs
documentation:
    - tree-hugger/docs/blast-radius.md
    - tree-hugger/docs/cache-design/entry-format.md
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/tree-hugger/cache.md
    - .claude/skills/tree-hugger/cli-architecture.md
    - .claude/skills/tree-hugger/api-reference.md
completed-phase: 4
implemented: true
---

# Implementation Log for 2026-12-06-blast-radius-search-loops (4 phases)

## Phase 1

Phase 1 changed no tracked file other than the plan and this log. Everything
it produced lives under the ignored evidence directory
`target/blast-radius-search-loops-evidence/` (session root
`/home/build/wt/rusty-biscuit/feat-fix-sequence`, abbreviated `$E` below).

### Evidence directory layout

| Path | Contents |
| --- | --- |
| `$E/bin/hug-before` | predecessor release binary (sha256 `7a4e3e81…f1f3`) |
| `$E/bin/hug` | stable invocation path; a copy of `hug-before` in Phase 1, replaced with `hug-after` in Phase 4 |
| `$E/snapshot/` | standalone frozen Git fixture (the workload) |
| `$E/capture/` | captured index, listings, diffs, status, `summary.json`, per-path `observations.json` |
| `$E/db/hug.db` | the report database (WAL); now warm |
| `$E/db/primed-backup.db` | SQLite backup taken after the priming run; restore this for Phase 4 |
| `$E/reports/prime/`, `$E/reports/warm-before/` | seven reports: `.stdout`, `.stderr`, `.status`, plus `run.json` |
| `$E/sample/repo`, `$E/sample/out/before/` | small CLI loader fixture and its 12 raw outputs |
| `$E/scripts/` | `freeze_workload.py`, `run_reports.py`, `sample.py` (rerunnable; they refuse to overwrite) |
| `$E/logs/` | `build.log`, `build-info.txt`, `phase1-just-test.log` |

### Build Baseline

- Source HEAD `d3cca328d4a28b247878a949246a05b22748eb9e`. The worktree had
  117 uncommitted entries from earlier work, but none in `hug`'s path
  dependency closure (tree-hugger, tree-hugger-cli, biscuit-file,
  biscuit-hash, biscuit-terminal, renderable, sniff), so the binary is HEAD's
  source.
- Toolchain rustc 1.98.1 (48a229cea 2026-09-01), cargo 1.98.1.
- Command: `cargo build --locked --release -p tree-hugger-cli --bin hug`
  (target dir from `cargo metadata`: `<session root>/target`), 54 s. Built
  before any production edit.

### Freeze Workload

- Fixture: `$E/snapshot`, detached HEAD `d3cca328d4a28b247878a949246a05b22748eb9e`,
  base `ae1fd0feadd47269fc548b62c76e23d27cfe8b41`. Private copy of the
  948 MB object database, the worktree's active index, `info/exclude`
  (no shared index exists; `core.splitIndex` unset).
- Copied the union of `ls-files --cached --others --exclude-standard -z` and
  both `ls-tree -r --name-only -z` listings: 22,851 paths (22,726 index
  entries, 11 nonignored untracked, 114 absent tracked paths preserved as
  absent, 255 symlinks). Bytes, modes and symlink targets verified per path;
  staged diff, worktree diff, untracked list and porcelain status (117
  entries) are identical between source and fixture.
- Workload counts: 2,618 tracked paths differ from the base in the working
  tree (1,487 Rust), plus 11 untracked (2 Rust). This is larger than the
  spec's 1,459 / 799 and planning's 1,488 / 825 because HEAD advanced since
  (2,496 committed differences base→HEAD).
- The index copy was byte-identical; the first verification `git status`
  then refreshed its stat data even with `GIT_OPTIONAL_LOCKS=0` (entries
  unchanged, only ctime/mtime fields). The pristine index is kept at
  `$E/capture/index` (sha256 `fdc48354…3975`) and restored into the fixture;
  `run_reports.py` compares the fixture index to it before and after every
  report and restores it if needed (no events in either report run).

### Capture Reports

- Command, from `$E/snapshot/<pkg>`:
  `$E/bin/hug blast-radius --base ae1fd0feadd47269fc548b62c76e23d27cfe8b41 --depth 2 --json`
  with `RAYON_NUM_THREADS=4 NO_COLOR=1 TREE_HUGGER_DB=$E/db/hug.db`, packages
  in the plan's order. Runner: `python3 -I $E/scripts/run_reports.py $E <label> $E/db/hug.db [--time darkmatter/lib]`
  (it refuses an existing label, so Phase 4 uses a new one such as `warm-after`).
- Priming run (fresh database) → `$E/reports/prime/`. Then, with no `hug`
  process alive, `sqlite3.Connection.backup` (Python; the host has no
  `sqlite3` CLI) wrote `$E/db/primed-backup.db` (integrity `ok`, WAL mode).
  To restore: with no reader open, copy it over `$E/db/hug.db` and delete
  `hug.db-wal` and `hug.db-shm`.
- Warm baseline → `$E/reports/warm-before/`. Every stdout, stderr and status
  is byte-identical to the priming run.

| Package | Status | Changes | Files searched | Dependents | Prime (s) | Warm (s) |
|---|---|---|---|---|---|---|
| `darkmatter/lib` | 0 | 6,394 | 1,178 | 53,777 | 344.0 | **291.5** (timed sample) |
| `claudine/cli` | 1 | 4,060 | 793 | 10,014 | 85.1 | 39.1 |
| `claudine/lib` | 0 | 2,809 | 851 | 19,743 | 104.3 | 69.6 |
| `darkmatter/dmls` | 0 | 2,090 | 255 | 10,767 | 38.1 | 20.1 |
| `darkmatter/cli` | 0 | 1,347 | 245 | 3,505 | 18.1 | 7.3 |
| `simplified-schema/lib` | 0 | 959 | 201 | 8,211 | 23.9 | 12.5 |
| `renderable` | 0 | 4 | 85 | 36 | — | 0.6 |

- `claudine/cli` exits 1 by design: its base version of
  `claudine/cli/src/commands/compose/loop_run.rs` has a syntax error
  (`base_unanalyzable`), which the docs' exit-status rules make a run
  failure; the report is still complete. The final comparison must see the
  same status.
- Timing: one `time.monotonic()` sample around the warm `darkmatter/lib`
  process, 291.47 s; host load average 4.59 at start of the warm run and
  2.81 right after the sample; none of this session's builds or tests ran
  during it (other sessions on the host may have).
- Checksums of every warm-before stdout, stderr and status file are in
  `$E/reports/warm-before/SHA256SUMS` (`sha256sum -c` from that directory).
- Small CLI fixture: `$E/sample/repo` holds the sources of
  `annotated_and_defaulted_required_member_aliases_in_both_reports` plus
  `computed.js`, committed on `main`, then `api.js` edited `return 1` →
  `return 2`. `python3 -I $E/scripts/sample.py $E run <label>` runs
  `blast-radius --depth 2` with `--json`, `--jsonl`, `--plain` and
  `--json refs read`, each cold (fresh database), warm, and `--no-cache`;
  baseline outputs are in `$E/sample/out/before/`. All three runs of each
  mode are byte-identical. The predecessor reports: `keyed.js` and
  `typed.ts` resolved via `parse`; `computed.js` `pick` name_only
  `unsupported_form`; `fallback.js` `parse` name_only `unsupported_form`;
  `lazy.js` `parse` name_only `dynamic_import`, which confirms the planning
  probe.

### Gates

- Scope calculator over the whole uncommitted tree
  (`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`):
  `packages` = claudine, claudine-cli, darkmatter, darkmatter-cli,
  darkmatter-lsp, simplified-schema, test-toolkit; `change_class` =
  `package`. Those packages come from the 117 uncommitted entries that
  predate this session, not from this phase. This phase's own files (plan,
  log) alone give `packages: []`, `change_class: documentation`. Because the
  full-tree output is non-empty, the gates were run for the tree-hugger area.

- `just test --no-fail-fast` (tree-hugger): 7,218 tests run, 7,218 passed,
  0 skipped; tree-hugger 4,238 and tree-hugger-cli 2,980; no test at or above
  5 s. `just lint` (tree-hugger): exit 0. Logs in `$E/logs/phase1-just-*.log`.

### Test scope and OS

- No production code or test changed in this phase, so there is no
  requirement-to-test mapping and no new targeted test; the phase's
  "behavior" is the frozen evidence itself, checked by the byte-identity of
  the prime and warm runs and of the sample's cold, warm and `--no-cache`
  runs.
- Bracket 1 (`hug blast-radius` over changed symbols) has no changed
  symbols; bracket 2 is the full tree-hugger run above; bracket 3 was
  skipped because no exported signature, type or output changed (no source
  edit at all).
- Cross-OS check: not needed. The phase adds no `#[cfg]` or OS-specific
  code and changes no path handling, file-system access or process spawning
  in any package; it was left to the final phase.

## Phase 2

Phase 2 batched candidate selection. All work was done directly by the
coordinator (no subagents): the three tasks touch a small, tightly coupled
set of files and the store API had to exist before the search used it.

### What changed

- **Work counters** (`analysis/counters.rs`): `name_match_queries`,
  `name_lookup_keys_checked`, `package_evidence_index_entries` and
  `package_evidence_match_entries`, with snapshot and `since` plumbing. The
  two evidence counters have their increment functions but no caller yet;
  Phase 3's evidence index publishes to them (they carry
  `#[allow(dead_code)]` until then). Existing counters are unchanged.
- **One reader job per lookup** (`cache/store/{mod,reader}.rs`):
  `Store::lookup_reference_names` sends one `ReadJob::Lookup` in
  `LookupProjections::References` mode (use-name and import-name indexes).
  The single-index helpers (`lookup_used_names`, `lookup_imported_names`,
  `lookup_declared_names`) use the same job in `LookupProjections::One` and
  now serve only the store's tests. `Store::lookup` deduplicates keys before
  sending, then answers in input order, repeating a duplicate key's answer.
- **Trust before matching** (`reader.rs::lookup`): for each distinct key
  the stored generation is read once and every required projection's marker
  is checked with the existing `marker_trusted` (revision, generation, row
  count), inside the transaction `serve` already owns, so trust and rows come
  from one snapshot. An absent analysis or any untrusted projection gives
  `Unknown`; a SQL error fails the whole request as before. An empty name
  list still decides trust and runs no matching statement.
- **Set-based matching** (`reader.rs::match_names`): per projection, per
  batch of at most 128 trusted keys and 768 names (896 binds),
  `SELECT analysis_key, name FROM {table} INDEXED BY {table}_key WHERE
  analysis_key IN (…) AND +name IN (…)` with `prepare_cached`. Matches are
  collected per key in a `BTreeSet`, so each known answer is the sorted,
  distinct union of both indexes.
- **`SymbolCache::stored_name_matches`** makes the one reference call and
  maps answers back through the original `Option<AnalysisKey>` sequence
  (sources without a key consume no answer; duplicate sources keep their own
  slot). Failure handling (`note_unavailable`, per-source fallback in
  `indexed_name_matches`, `name_index_fallbacks`) is unchanged.
- **Level names** (`package/references/search.rs`): `LevelNames` is built
  once per level from the inventory's distinct languages; a
  `LanguageSeeds` entry exists only for a language with a compatible seed
  (`related`). It holds the compatible positions in input order, a map from
  each normalized spelling (`name_identity::key` for the file's language) to
  `(position, NameRoles { declared, exposed })` with flags merged when
  spellings normalize together, and the deduplicated authored spellings. The
  request is the union of the maps' keys plus `require` when an ECMAScript
  language is present. `LanguageSeeds::eligible` is the one candidate rule
  for stored and freshly analyzed names: a name in the file's own language
  map, or the existing loader rule (`require` match or
  `ecma::writes_dynamic_import`, plus the substring check on the authored
  spellings). The old `mentions` / `loader_mentions` helpers are gone.
  `search_level` returns its shaped empty result before any cache access for
  zero seeds or zero compatible files, skips `analyze_full` when everything
  was pruned, keeps the coverage pass order (failed analysis → eligibility →
  recovery), and its evidence loop now walks `file_seeds.positions` instead
  of the full seed list. `collect_sites` is untouched.

### Requirement-to-test mapping

| Behavior | Test |
|---|---|
| Combined request across both batch limits (130 trusted + 1 empty key = 2 key batches; 773 distinct names = 2 name batches), duplicate keys, repeated names, several rows for one name, hits in each projection, reverse input order, trusted empty answer, missing import marker, unrelated key holding a requested name, absent key; answers in input order with sorted distinct unions; one trust check per distinct key (133); exactly `2 × 2 × 2 = 8` statements; zero statements for no names; no job for no keys | `cache::store::tests::a_reference_lookup_matches_both_indexes_in_bounded_batches` (new) |
| Single-index lookups still work through the shared job (the damaged key's intact use-name index is still trusted alone) | same test, plus existing `name_lookups_trust_only_an_intact_projection` and `a_repair_rebuilds_the_untrusted_projections_of_the_read_generation_only` |
| Both production statements search the key index with bundled SQLite (`SEARCH {table} USING … INDEX {table}_key (analysis_key=?)`, no `SCAN`) | `cache::store::tests::the_name_matching_statements_search_by_analysis_key` (new) |
| Per-language seed map: TS seed reaches a JS file, Python file gets no entry, raw `r#type` and exposed `type` merge on one key with both flags, a same-named seed keeps its own position, union request plus `require` only with an ECMAScript file, empty for no compatible file | `package::references::search::tests::level_names_map_each_file_language_to_its_compatible_seeds` (new) |
| Eligibility by the file's own language map (a Rust-only name in the union does not admit a JS file), trusted empty prunes, loader with/without seed spelling, dynamic `import()` with no indexed name, loader rule inapplicable to Rust | `package::references::search::tests::a_file_is_eligible_by_its_own_languages_names_or_the_loader_rule` (new) |
| Damage matrix (missing, row-invalidated, stale revision/generation, miscounted markers) still repairs and returns identical results; warm pruning has zero fallbacks | existing `cache_index_repair::*` |
| Read sets: skipped/pruned paths load no occurrences; cold/warm occurrence loads per depth unchanged | existing `resolution_damaged_alternatives::*` (`WARM_LOADS`) |

The `search_level`-level counter tests (zero deltas for no seeds and for no
compatible files, the trusted-empty level, and the 16 / 2,000 absent-seed
bounds) need fresh `Side`s over a warmed fixture and are planned in Phase 3's
**Prove Work Bounds**; they were not written here. This fix adds no
configuration or file-format loader, so the input robustness matrix does not
apply.

### Verification

- Candidate checkpoint: `just test-slice 'test(/^package::references::search::tests::/) | test(/^cache::store::tests::/) | test(/^cache_index_repair::/) | test(/^resolution_damaged_alternatives::/)'`
  → 64 run, 64 passed.
- Bracket 1: `hug blast-radius --base HEAD --depth 2` from `tree-hugger/lib`
  listed 66 changes and 595 dependents across 287 files, because
  `search_level` feeds every package reference search; it could not be
  narrowed under 200 tests, so the run went to bracket 2.
- Bracket 2: `just test --no-fail-fast` (tree-hugger area): 7,222 run,
  7,222 passed, 0 skipped (Phase 1 had 7,218; +4 new tests); no test at or
  above 5 s. `just lint`: exit 0.
- Bracket 3: skipped. `hug blast-radius --base HEAD --exported
  --exclude-tests --no-dependents --class signature` reported no changes;
  `--change added --change removed` reported only crate-private items
  (counter functions, `LookupProjections`, batch constants,
  `match_names_sql`). The public `WorkCounters` struct gained four fields;
  the only package depending on `tree-hugger` is the area's own
  `tree-hugger-cli` (covered by bracket 2), which reads named fields and
  prints none of the new ones. No existing test needed a new expected value.
- Cross-OS check: not needed. No `#[cfg]` or OS-specific code, and no change
  to path handling, file-system access or process spawning (the store change
  is SQL inside the existing reader thread). Left to the final phase.
- Slow tests: none.
- Scope calculator (`git status --porcelain --untracked-files=all | awk
  '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`, after every
  edit): `packages` = `tree-hugger`, `test-toolkit`; `change_class` =
  `package`. The worktree was clean at the start of this phase, so these
  come from this phase's changes. `test-toolkit` is selected only for its
  `archive-path-guard` lint companion (a changed suite input: the new
  `search/tests.rs`); `just archive-path-guard` in `tools/test-toolkit`
  passed (2 of 2). The tree-hugger gates are listed above.

## Phase 3

### Index File Evidence (search.rs)

- `search_level`'s evidence loop now builds a private `FileEvidence` once per
  eligible, clean file (`FileEvidence::build(&FileCx)`) and asks it for the
  seeds it reaches (`FileEvidence::matches(&LanguageSeeds, &mut visited) ->
  BTreeMap<position, SeedEvidence>`). The plan described one `build` taking
  both `&FileCx` and `&LanguageSeeds`; indexing (file-only) and matching
  (seed-dependent) are two methods so the index counter cannot pick up seed
  work. Nothing else depends on that shape.
- `FileEvidence` holds: the resolver's `impl_clauses` (fetched once per
  file), flat relation entries in the original order (non-member then member
  records, `Extends` then `Implements`, Rust `Implements` skipped, spanless
  targets rejected at build since the old loop skipped them after matching),
  `groups: HashMap<normalized name, {impls, relations, occurrences, fields}>`
  of ordinals, alias `origins` (local → original names, from aliased imports
  and named module locals), `computed` module locals (alias of every
  compatible seed) and the `module_bound` set for `occurrence_tier`.
- `matches` walks only the file's populated groups. Per group it merges, by
  seed position, the direct declared/exposed roles from the language's
  seed map, an alias flag per origin probe (no chain following), and the
  computed-local alias; it then dispatches non-field evidence to every
  reached position and field evidence only to positions carrying the
  declared flag. Each seed's lists are sorted by ordinal, so hash order
  never affects precedence. `collect_sites` takes the `FileEvidence` and the
  seed's `SeedEvidence` and keeps every rule of the old body
  (`key == seed_key` → `reach.declared`, `by_exposed` → `reach.exposed`,
  `by_alias` → `reach.alias`, `module_bound.contains(key)` → `reach.bound`),
  the per-seed `seen` map, the impl-terminal and proven-clause suppression,
  and the impl → relation → occurrence → field order.
- `qualifies_another` now seeks with `partition_point` to the first
  occurrence starting at or after the tested one and stops after
  `end_byte.saturating_add(4)`; the predicates are unchanged (it relies on
  `occurrence_order`'s start-first sort, as `written_occurrence` already did).
- Counters: `package_evidence_index_entries` counts imports, module locals,
  impl clauses, relation targets (rejected included) and occurrences examined
  by `build`; `package_evidence_match_entries` counts group probes,
  alias-origin probes, dispatched entries and occurrences read by
  `written_occurrence` and `qualifies_another`. Both are summed locally and
  published once per level. The `#[allow(dead_code)]` markers on their
  publishers in `counters.rs` were removed.
- First parity check (existing tests only, before new tests): the plan's
  checkpoint filter ran 54 tests, 54 passed.

### Prove Work Bounds (search/tests.rs, subagent)

Added to `package::references::search::tests` (each runs in its own nextest
process with its own temp crate and database):

- `absent_seeds_add_no_work_beyond_name_batches`: `api.rs` + two callers with
  identical bytes (`use crate::api::parse as p; … p()`), primed with the full
  query; fresh `Side` per case, snapshot after `Side::build`. Control seed is
  built from the modeled record through `level_seed`. Observed deltas:

  | Case | occurrence loads | name statements | key checks | evidence index | evidence match |
  | --- | --- | --- | --- | --- | --- |
  | control | 2 | 2 | 3 | 4 | 6 |
  | control + 16 absent | 2 | 2 | 3 | 4 | 6 |
  | control + 2,000 absent | 2 | 6 | 3 | 4 | 6 |

  Every absent slot is empty; the control's ordered `(path, span, tier,
  owner)` sites are identical in all three cases, reach both callers and are
  `Resolved`; no name-index fallback.
- `a_level_without_compatible_seeds_does_no_lookup_work`: empty seed slice and
  a Python seed against the Rust crate give zero key checks, name statements
  and occurrence loads.
- `a_trusted_empty_answer_skips_occurrence_analysis`: one absent Rust seed →
  key checks = distinct Rust analyses (3 for 4 files; the identical callers
  share a key), 2 name statements, 0 occurrence loads, 0 evidence entries.
- `one_occurrence_is_offered_once_with_every_reach`: declared `r#type`,
  exposed `type`, `use crate::api::r#type as r#type;` and `r#type()`; the
  call's ordinal is offered once to the seed with `Reach { declared, exposed,
  alias }` all true.
- The plan's cross-language `LevelNames` case (TypeScript seed, JavaScript
  file, Rust-only name) was already asserted by Phase 2's
  `a_file_is_eligible_by_its_own_languages_names_or_the_loader_rule`; not
  duplicated.

### Extend Loader Parity (cli/tests/changed/blast_radius.rs, subagent)

- `annotated_and_defaulted_required_member_aliases_in_both_reports` gains
  `computed.js` (the Phase 1 sample's three lines). It now runs
  `blast-radius --depth 2` in `--json`, `--jsonl` and `--plain`, and
  `--json refs read`, each with `--no-cache` and then cold and warm against
  the test database (12 `hug` runs, 0.45 s), and asserts cached output equals
  uncached byte for byte in every mode and that `--no-cache` created no
  database.
- Asserts `computed.js` is name-only with `pick` limited by
  `unsupported_form`, `lazy.js` stays limited by `dynamic_import`, and
  `typed.ts` (renamed require) and `keyed.js` (literal computed key) stay
  resolved; refs lists `api.js`, `keyed.js`, `typed.ts`. These match the
  predecessor's captured behavior on the Phase 1 sample.
- Through `SymbolCache::key(&SourceFile::read(..))` and
  `cache::testing::query_i64`, every loading file (`typed.ts`,
  `fallback.js`, `keyed.js`, `lazy.js`, `computed.js`) has a trusted
  projection marker for the used and imported projections and no `read` row
  in either: all five reach the search only through the loader rule,
  including the two that resolve (CommonJS destructuring has no import
  record).

### Requirement → test mapping

| Behavior | Test |
| --- | --- |
| Extra absent seeds add only name batches, no evidence work | `search::tests::absent_seeds_add_no_work_beyond_name_batches` |
| No seeds / no compatible files do no lookup work | `search::tests::a_level_without_compatible_seeds_does_no_lookup_work` |
| Trusted empty answer skips occurrence analysis and evidence | `search::tests::a_trusted_empty_answer_skips_occurrence_analysis` |
| Spellings normalizing to one key offer one entry once with merged flags | `search::tests::one_occurrence_is_offered_once_with_every_reach` |
| Public binding through an exposed name; distinct seed ownership | `resolution_rust::an_aliasing_reexport_is_searched_by_its_exposed_name`, `blast_radius::same_named_rust_types_reach_their_own_users_at_depth_two` (existing) |
| Shared site with distinct occurrence roles | `blast_radius::a_relation_and_an_occurrence_at_one_site_are_one_piece_of_evidence`, `refs::a_shorthand_initializer_is_also_a_use_of_its_local` (existing) |
| Loader rule, computed member, cache-mode parity | `blast_radius::annotated_and_defaulted_required_member_aliases_in_both_reports` (extended) |
| Site order, owners, deeper dependents, clauses, fields | the checkpoint filter below (existing tests) |

The input robustness matrix does not apply (no file-format or configuration
reader changed).

### Verification

- Evidence checkpoint (`Verify Site Order`): the plan's filter ran 58 tests,
  58 passed. Raw report bytes for the seven frozen reports and the Phase 1
  small sample are compared in Phase 4's final checkpoint, as the plan
  schedules; the CLI test above already compares cached and uncached bytes
  for all four modes.
- Bracket 1: the checkpoint filter (changed symbols' dependents in
  `search.rs` are all reached through `search_level`, which those tests
  exercise) plus the new tests: 58/58.
- Bracket 2: `just test --no-fail-fast` in `tree-hugger/`: tree-hugger 4,246
  and tree-hugger-cli 2,980 tests, 0 failed, 0 at or above 5 s. `just lint`
  clean. `just check-tier-coverage tree-hugger`: 0 stranded.
- Bracket 3 skipped: Phase 3 changed no exported signature or type
  (`hug blast-radius --base HEAD --exported --exclude-tests --no-dependents
  --class signature` reports no changes; `--change added --change removed`
  lists only crate-private items from Phase 2), and no existing public-surface
  test needed a new expected value.
- Cross-OS: not needed in this phase. No `#[cfg]` or OS-specific code, path
  handling, file-system access or process spawning changed in production
  code; left to the final phase.
- Scope calculator (`git status … | xargs python3 scripts/ci/affected_scope.py`):
  `packages: [tree-hugger, tree-hugger-cli, test-toolkit]`,
  `change_class: package` (the uncommitted tree still holds Phase 2's changes
  too), so the gates were run.
- No skipped or pre-existing failures; no slow tests.

## Phase 4

`$E` = `target/blast-radius-search-loops-evidence` under the session root.

### Update Search Docs

- `tree-hugger/docs/blast-radius.md` › `Cache`: one database question per
  search level for all files and names, from one snapshot; *known* answers
  (a file with no searched name is skipped without analyzing its uses, and a
  level where every file is skipped analyzes none) versus *unknown* answers
  (the full-analysis path: a stored analysis is read and repairs a damaged
  index on the way, else the file is analyzed and stored); extra names add
  no per-file work; the loader exception with the existing
  `const { read: parse } = require("./api")` example (indexes hold `require`
  and `parse`, never `read`).
- `tree-hugger/docs/cache-design/entry-format.md` › `Name indexes`: who looks
  the indexes up (blast radius and incoming refs), one-snapshot reads,
  completeness first (generation once per analysis, both markers, row
  count; unknown rows never matched), combined sorted names, set-based
  batches, an empty name request still checks trust, repair happens on the
  ordinary analysis path, a database error makes every file unknown.
- `.claude/skills/tree-hugger/cache.md`: new **Reference-name lookup**
  bullet (call chain, dedup and order restoration, per-key trust, batch
  sizes and SQL shape, empty-request rules, error handling, counters); the
  projection bullet and the "Planned, unwired" bullet now name
  `lookup_reference_names` as the wired lookup and the single-projection
  lookups as test-only.
- `.claude/skills/tree-hugger/SKILL.md` › Architecture in brief: a
  **Package reference search** bullet (`LevelNames`, one lookup per level,
  coverage pass in inventory order with `LanguageSeeds::eligible`,
  `FileEvidence` per eligible clean file, seeds dispatched in ordinal order).
- Drift found and fixed while checking the skill:
  `.claude/skills/tree-hugger/cli-architecture.md` named a `loader_mentions`
  helper that no longer exists (the loader rule now lives in
  `LanguageSeeds::eligible`); the paragraph now describes the per-level
  lookup, the shared eligibility rule, the coverage pass and the new
  counters. `.claude/skills/tree-hugger/api-reference.md` › Work Counters
  lacked the four counters added in Phase 2; they are listed and described.
- Behavior only, no counts, in the docs (as the Phase 3 handoff asked).

### Run Area Checks

- `just test --no-fail-fast` (tree-hugger, at the start of the phase; no
  source changed afterwards): 7,226 run, 7,226 passed, 0 skipped;
  tree-hugger 4,246, tree-hugger-cli 2,980; **no test at or above 5 s**.
  Log: `$E/logs/phase4-just-test.log`.
- `just lint` (tree-hugger, after the docs edits): exit 0.
  Log: `$E/logs/phase4-just-lint.log`.
- The scope calculator (below) maps the four `.claude/skills/tree-hugger/`
  files to a darkmatter L1 cell: darkmatter's guards scan the whole
  `.claude/skills` tree. Ran from `darkmatter/`:
  `just test-slice 'test(/^shipped_schema_corpus::/) | test(/^current_root_migration_guard::/)'`
  → 35 run, 35 passed. Log: `$E/logs/phase4-darkmatter-slice.log`.

### Compare Frozen Reports

- Rebuilt with the Phase 1 command at HEAD `4899d56d7`
  (`cargo build --locked --release -p tree-hugger-cli --bin hug`, clean
  tree except this phase's docs): `$E/bin/hug-after`
  (sha256 `06bfa93c…92ef`), copied to the stable path `$E/bin/hug`.
  `hug-before` is `7a4e3e81…f1f3` (source HEAD `d3cca328d`).
- Restore: no `hug` process alive; `primed-backup.db` (its WAL is empty,
  integrity `ok`) copied over `$E/db/hug.db`, `hug.db-wal`/`-shm` deleted,
  `cmp` equal. Fixture: `$E/snapshot/.git/index` equals `$E/capture/index`;
  new `$E/scripts/verify_snapshot.py` compared all 22,851 captured paths
  (bytes, modes, symlink targets, absent paths) with
  `capture/observations.json`: 0 mismatches.
- Frozen workload (unchanged from Phase 1): base
  `ae1fd0feadd47269fc548b62c76e23d27cfe8b41`, fixture HEAD
  `d3cca328d4a28b247878a949246a05b22748eb9e`, 22,726 tracked paths in the
  index, 11 nonignored untracked, 2,618 tracked differences from the base
  (1,487 Rust) plus 2 untracked Rust files. This replaces the profile's
  workload (1,459 changed files, 799 Rust), which was not available; the
  frozen tree is about 1.8 times larger by Rust paths.
- Command, from `$E/snapshot/<pkg>`:
  `$E/bin/hug blast-radius --base ae1fd0feadd47269fc548b62c76e23d27cfe8b41 --depth 2 --json`,
  `RAYON_NUM_THREADS=4 NO_COLOR=1 TREE_HUGGER_DB=$E/db/hug.db`, the seven
  packages in the plan's order; runner
  `python3 -I $E/scripts/run_reports.py $E warm-after $E/db/hug.db --time darkmatter/lib`.
  Output: `$E/reports/warm-after/`.

| Package | Status before/after | stdout | stderr | Warm before (s) | Warm after (s) |
|---|---|---|---|---|---|
| `darkmatter/lib` | 0 / 0 | identical (57,639,638 B) | identical (empty) | **291.47** | **99.57** (timed sample) |
| `claudine/cli` | 1 / 1 | identical | identical | 39.1 | 13.1 |
| `claudine/lib` | 0 / 0 | identical | identical | 69.6 | 19.6 |
| `darkmatter/dmls` | 0 / 0 | identical | identical | 20.1 | 7.5 |
| `darkmatter/cli` | 0 / 0 | identical | identical | 7.3 | 2.7 |
| `simplified-schema/lib` | 0 / 0 | identical | identical | 12.5 | 5.5 |
| `renderable` | 0 / 0 | identical | identical | 0.6 | 0.6 |

- All 21 stdout/stderr/status files `cmp`-equal to `warm-before`;
  `warm-before/SHA256SUMS` still verifies. No index events.
- Timing pair (one monotonic sample each, same host, same restored primed
  database): `darkmatter/lib` 291.47 s → 99.57 s (about 2.9 times faster).
  Load average at the start of the after-run was 9.69 (other sessions on
  the host; none of this session's builds or tests ran during it), 4.21
  right after the sample; the before-run started at 4.59. The after-run
  was therefore measured under more load, not less. Non-timed packages
  drop 2.3–3.6 times, except `renderable` (0.6 s both times).
- Small CLI fixture (`$E/sample/repo`, unchanged: only `api.js` modified),
  `python3 -I $E/scripts/sample.py $E run after` → `$E/sample/out/after/`:
  all 36 files (4 modes × cold/warm/`--no-cache` × stdout/stderr/status)
  `cmp`-equal to `$E/sample/out/before/`; every status 0.
- Count deltas (deterministic, from the Phase 3 tests in
  `package/references/search/tests.rs`; not re-measured here): on the
  two-caller Rust fixture the control, +16 absent seeds and +2,000 absent
  seeds each give occurrence loads 2, key checks 3, evidence index entries
  4, evidence match entries 6; name-match statements 2, 2, 6 (one, one and
  three name batches × two projections). Trusted empty: key checks 3,
  statements 2, all else 0.

### Test scope and OS

- Requirement-to-test mapping: this phase changed docs and skills only; the
  behavior it checks is the byte-identity of the seven frozen reports and
  the 36 sample outputs above, plus the Phase 2/3 targeted tests that ran
  inside the full area run.
- Bracket 1: no changed symbols (no source edit), so it is empty. Bracket 2:
  the full tree-hugger run above. Bracket 3: skipped. No exported
  signature, type or output changed this phase. Across the plan the CLI is
  the only dependent of the `tree-hugger` library, and it is inside the
  area run. The darkmatter skill-corpus slice is the scope calculator's
  test-input cell, not a dependent bracket.
- Scope calculator after all edits (plan, log and spec frontmatter
  included):
  `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`
  → `packages: ["darkmatter"]`, `change_class: package`, caused only by the
  `.claude/skills/tree-hugger/*.md` files (each docs page alone gives
  `[]`, `documentation`). The gates were therefore run, not skipped.
- Cross-OS check, judged over all four phases: not needed. No phase changed
  path handling, file-system access, process spawning or terminal output.
  No phase added `#[cfg]` or OS-specific code. Report text is byte-identical
  before and after, and the blast radius is two packages (tree-hugger,
  tree-hugger-cli). CI covers the other OSes.
- Slow tests: none (0 at or above 5 s in the area run).

### State

All plan tasks are checked. Implementation complete, ready for review.

### Review record correction — 2026-12-16

The Phase 1 evidence-layout table still described the stable `bin/hug` as
currently a copy of `hug-before`. Phase 4 replaced it with `hug-after`.
Review verified this by comparing the complete file bytes with Python:
`bin/hug` equals `bin/hug-after` and differs from `bin/hug-before`.
The table now distinguishes the Phase 1 and final states. Review also
rechecked all 21 large-report and 36 small-fixture stdout/stderr/status
file pairs; every before/after pair is byte-identical.
