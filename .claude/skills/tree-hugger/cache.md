# Persistent Symbol Cache

`cache::SymbolCache` (`cache/symbol_cache.rs`) is the only cache `hug` uses
(`--no-cache` skips it). It is backed by one SQLite database. The behavior
contract, with diagrams, is in
[`docs/cache-design.md`](../../../tree-hugger/docs/cache-design.md) and its
pages ([key and layout](../../../tree-hugger/docs/cache-design/entry-format.md),
[lookup](../../../tree-hugger/docs/cache-design/lookup.md),
[damaged data](../../../tree-hugger/docs/cache-design/robustness.md)); this
file is the implementation map and the invariants.

## Module layout (`lib/src/cache/`)

| Module | Owns |
|---|---|
| `mod.rs` | `CacheError` (`Path`, `Store`, `Encode`, `Contended`), `PassFingerprint`, `canonical_digest`; the legacy in-memory types (`InProcessCache`, `InMemorySymbolCache`, `SymbolSnapshot`, `AnalyzerFingerprint`, `FileCacheKey`), which no CLI path uses |
| `symbol_cache.rs` | `SymbolCache` (`open`, `configured`, `key`, `with_query_text`, `query`, `query_retaining`, `unavailable_reason`), `FingerprintInputs`, `CacheLookup`, `CacheMiss`, the analysis key, `sections_for`, `read_stored`/`decode_stored`/`assemble` (every read-side consistency check), `publish` (the 3-attempt merge loop) |
| `database.rs` (public) | `configured_db_path`, `clear`/`Cleared`, `dump`/`CacheDump`/`DumpError`, `DATABASE_VARIABLE` (`TREE_HUGGER_DB`), `DATABASE_FILE_NAME` (`.tree-hugger.db`); what `hug cache` calls |
| `sections.rs` | one analysis ↔ its sections: `implied_sections`, `encode_sections`, `decode_section`, `merge_records` (local slots), `projections` (name index rows) |
| `storage/mod.rs` | `Frame` (postcard → zstd 3 → length + BLAKE3 of compressed bytes), `SECTION_WIRE_VERSION` (4), `MAX_SECTION_BYTES` (512 MiB), `Locator`, `LinkTable` (write: ID → locator), `Binding` (read: locator → stable key/ID at the reading path), `EncodeError`/`DecodeError` |
| `storage/records.rs` | positional stored mirrors of `SymbolRecord` and its facets (without docs and metrics), `StoredRecordFacet<T>` (the Docs and Metrics sections: item and local entry lists, each with an `identities_digest` over kind, in-file qualified name and ordinal), `StoredRecordDocs` (`docs` plus `SymbolKindData::doc_slots` in order), `StoredValue` (tagged tree for JSON extension values), `StoredDiagnostics` |
| `storage/evidence.rs` | `StoredImports` (imports, exports, re-export report, import inventory), `StoredReferenceEvidence` (occurrences with `path_start_byte`/`import_start_byte`, coverage) |
| `storage/comparison.rs` | `StoredComparison` (positional `ComparisonFacts`, ranges as pairs, `COMPARISON_REVISION` checked on decode), `decode` (source-free checks), `validate` (ranges within the source; declarations of the covered kinds/read scopes match the records by kind, scope and locator, in order) |
| `storage/input_reads.rs` | `StoredInputReads` (positional `InputReadFact`s, `INPUT_READS_REVISION` checked on decode; source-free checks: canonical anchor-relative path, directory reads only on root joins, embeds only beside the file or manifest, owner name before the read, source order); `assemble` adds span `is_region` checks and refuses a non-empty list outside Rust |
| `store/mod.rs` | `Store` (one per canonical path per process, via a `Weak` registry), `AnalysisKey`, `Coverage` + `CoverageOrder` + its strict `decode`, `SectionKind` (codes 1–9), `WriteBundle`/`WriteOutcome`, `ReadAnalysis`, `StoreError`, `probe`, `clear`, constants (`APPLICATION_ID` `0x48554731`, `LAYOUT_VERSION` 1, `BUSY_TIMEOUT` 250 ms, `BATCH_LIMIT` 64, idle/collection intervals), `PathKey`, scope/collection/name-lookup API |
| `store/schema.rs` | layout-1 DDL, projection triggers, identity check (`connect_verified`), initialization, WAL requirement, `classify` (SQLite error → `StoreError`) |
| `store/reader.rs`, `store/writer.rs` | the reader thread (batched read transactions, owned row bytes) and the writer thread (batched `BEGIN IMMEDIATE`, one savepoint per job; publish/touch/scope/collect) |
| `store/tests.rs` | store unit tests (identity refusals, generations, merge outcomes, projection markers, batches, busy timeout, clear/probe, collection) |
| `stored_evidence.rs`, `stored_reexports.rs` | `validate_imports` + `import_inventory`, `validate_evidence` (`StoredEvidence`), `validate_reexports` |
| `testing.rs` (`#[doc(hidden)] pub`) | test access to stored data; see [testing.md](./testing.md#cache-tests) |

## Invariants

- **Content-addressed key.** `analysis_key` = `canonical_digest` of
  `"analysis"`, the BLAKE3 hex of the source bytes, the language, the forced
  language or `detected`, the records fingerprint digest, and
  `module-extension`/`no-module-extension` (`.mjs/.cjs/.mts/.cts`). The path
  is **not** an input: nothing scan-root-, checkout- or path-dependent may
  enter the key or a section. The records `PassFingerprint` is schema,
  `<crate>+rev.<EXTRACTOR_REVISION>`, grammar identity read from the
  `Language`, grammar ID, and the effective `locals`/`imports`/`references`
  text. Kinds and capabilities are not key inputs; they are the coverage.
- **Bump `EXTRACTOR_REVISION`** (`lib/src/file/mod.rs`, now `72`) with any
  change to extracted records; that is the only way a stored analysis of
  unchanged bytes stops matching. Old analyses are simply never addressed
  again (no migration, no refusal path to maintain).
- **Path-free sections.** Stored types drop `id`, `source.file_path`,
  `identity.stable_key`, `schema_version`, `language`, `provenance`; every
  link is a `Locator { kind, qualified_name, ordinal }`. `LinkTable::new`
  takes the result's records **and** the unselected-kind records
  (`SourceFile::analyze_keeping_unselected`), because a kind-narrowed result
  still links to them; a link to a non-declaration ID abandons the write
  (`CacheError::Encode`). `Binding` rebuilds keys/IDs for the reading path and
  records every locator it rebound (`Stored::links`) so a widened analysis can
  be re-encoded.
- **Coverage lives in the analysis row**, postcard-encoded `StoredCoverage`.
  `Coverage::decode` refuses anything `encode` never writes (trailing bytes,
  unsorted/repeated lists, empty kind list, capabilities not closed under
  prerequisites, a diagnostics fingerprint without `Diagnostics` or the
  reverse, capabilities without `Documentation` and `Imports`, which every
  run computes and `bundle` always records). `SymbolQueryResult::finish`
  strips docs/doc slots without `Documentation` and imports/exports without
  `Imports`, on the cached and uncached paths alike. Postcard writes enum variants by index, so reordering
  `SymbolKindV2`, `Capability`, `SymbolScope` or any stored enum changes
  stored meaning: bump `SECTION_WIRE_VERSION` (section types) or
  `LAYOUT_VERSION` (coverage, schema).
- **Sections follow coverage.** Items (which also carries the file's parse
  fact, `parsed_with_recovery`, for every coverage), Locals, Imports, Docs (code 7) always
  (computed-empty is a row with an empty list); Metrics (code 8) iff
  `Metrics`; Occurrences iff `Occurrences`; Diagnostics iff `Diagnostics`;
  Comparison (code 6) iff `Comparison`; InputReads (code 9) iff
  `InputReads` (`encode_sections` refuses facts or metrics without the
  capability and the reverse).
  `decode_stored` refuses a section the coverage does not imply and a
  requested implied one that is missing; the reader returns only rows of the
  analysis's current `generation`. `sections_for` is the read set: Items;
  Locals when `may_select_scope(Local)` or references; Imports, Docs and
  Metrics only when the query requires `Imports`, `Documentation` or
  `Metrics`; Occurrences for references, Diagnostics for diagnostics,
  Comparison for comparison (so `hug functions --count` decodes Items
  alone). `assemble` applies a Docs/Metrics list only to records whose
  identity digest it carries (locals' lists are decoded, and their digest
  checked, only when the Locals were read). A new section kind needs a
  code, `implied_sections`, `sections_for`, encode/decode, `testing`
  naming and a dump arm.
- **Read-side checks** (`assemble`): local slots; kinds; flags
  (`is_test`, `is_runnable_test`, `is_deprecated`) only under
  their capability (metrics are structural: their section exists iff
  `Metrics` and holds one `Some` per record); Docs/Metrics entry counts,
  identity digests and doc-slot counts; when Imports were read, re-export
  report iff `Reexports`, no `reexported` marker without it, and
  `validate_imports` (empty in C/C++/Lua/Perl/Bash/Zsh, inventory witness,
  capture order, name/statement geometry); `validate_reexports`;
  `validate_evidence`, run only when the Locals were read too (full
  records), against `StoredEvidence::covered_kinds`; `comparison::validate`
  whenever the Comparison section was read (locals compared only when read).
  Bump `COMPARISON_REVISION` with any change to how `change::facts` computes
  a fact: the analysis key does not cover fact code. A diagnostics
  fingerprint mismatch is "not computed", never a miss. Failures are
  `CacheMiss::{Malformed, Mismatched, Inconsistent}`; never serve empty.
  A section column of the wrong SQLite type is read through `get_ref` and
  left out like a missing row (`store/reader.rs`), never a read error that
  would make the database unavailable on every run.
- **Reference evidence checks** (`stored_evidence.rs`): spans against the
  source (bytes, char boundaries, one-based line/byte column),
  confidence/ID/candidate consistency, generated-ID form
  (`is_generated_id`), every target, candidate, owner and summary ID against
  a retained record of the written name (an absent record is accepted only
  when the analysis omits a kind it could have; owners and `referenced_by`
  only for an omitted Function/Method/Constructor), a `Scoped` no-ID target's
  name written elsewhere (`unbound_names_have_a_binding`), canonical order,
  owners against coverage regions and the innermost region
  (`innermost_owners`), a retained callable's own region iff it has a
  `body_span`, written paths (`written_path`) agreeing with the
  storage-only `path_start_byte`, `import_span` agreeing with
  `import_start_byte`, a `field_use` whose receiver is the source at its
  `receiver_span` (Rust/Go/C/C++, `Usage`, not `Scoped`, path iff read/write;
  outside Rust its name-only candidates are exactly the member fields of the
  name), candidate order (`Resolver::candidate_key`), summaries
  in first-occurrence order without repeats, edges both ways, and the whole
  `semantics` facet recomputed by `analysis::semantic_facets`. A test that
  renames a record or forges a qualified name must update evidence refs and
  summaries too (`cache_upgrade::rename_record`/`set_qualified_name`), and
  can only rename a record no occurrence writes.
- **Writes merge inside the transaction** (`writer::publish`): absent, or the
  `replaces_invalid` generation the reader found damaged, or undecodable
  stored coverage → write generation+1; `StoredCovers` → `KeptStored` (and a
  touch); `WrittenCovers` → replace; `Incomparable` → `NeedsUnion`, and
  `SymbolCache::publish` re-analyzes the union from the retained source, up to
  `WRITE_ATTEMPTS` (3), then `CacheError::Contended(3)`. The caller's result
  is always its own in-memory result. Sections and name projections are
  written in the same transaction; a query selecting no kind writes nothing.
- **Projections**: `declared_name`, `import_name`, `export_name`,
  `impl_member`, `used_name` (only with occurrences), names normalized by
  `analysis::name_identity::key`. Each has a `projection` marker (revision
  `PROJECTION_REVISION`, generation, cardinality, BLAKE3 digest of a
  canonical row encoding). Triggers delete the marker on any row
  insert/update/delete, so the writer must insert the marker **after** the
  rows; a lookup answers `NameMatch::Unknown` for any missing,
  stale or mismatched marker. `import_name` holds the *original* name of a
  renamed import (`package::references::imported_name`), so blast radius
  can follow aliases; changing what a projection holds means raising
  `PROJECTION_REVISION` (`cache/store/schema.rs`), which makes every older
  marker read as `Unknown` until it is repaired.
- **Projection repair.** `reader::marker_trusted` is the one trust rule
  (marker present, `PROJECTION_REVISION`, analysis generation, row count),
  shared by `lookup` and `read_analysis`, which lists the implied
  projections it refuses in `ReadAnalysis::untrusted_projections` (the
  use-name one only under `Occurrences`; a computed-empty projection with
  its marker is trusted). On a `Hit` with any listed,
  `SymbolCache::repair_indexes` re-reads every implied section at that
  generation, computes `sections::projections`, and sends
  `WriteJob::RepairProjections` (`store::ProjectionRepair`), which rewrites
  only those projections (`writer::write_projection`, shared with
  `replace_projections`) when the stored generation is unchanged, else
  `RepairOutcome::Superseded`. An unreadable implied section makes it
  reanalyze the stored coverage once and publish with `replaces_invalid`.
  The served hit never depends on the repair, and a failed repair write is
  ignored. Counted by `work_counters().index_rebuilds`; package-search
  candidates the indexes could not answer by `name_index_fallbacks`
  (`SymbolCache::indexed_name_matches`). Tests: `lib/tests/l1/cache_index_repair.rs`
  (5 projections × 5 damage states), `store/tests.rs`
  `a_repair_rebuilds_the_untrusted_projections_of_the_read_generation_only`.
- **Reference-name lookup.** The package search sends one
  `ReadJob::Lookup` per level: `SymbolCache::indexed_name_matches(sources,
  names)` → `stored_name_matches` → `Store::lookup_reference_names`
  (`LookupProjections::References` = `used_name` + `import_name`). `Store::lookup`
  deduplicates keys and maps the answers back to input order (duplicates
  repeat; a source whose `analysis_key` fails consumes no answer and is
  `None`). In `reader::lookup`, inside `serve`'s one transaction, each
  distinct key reads its generation once and must pass `marker_trusted` for
  *every* requested projection, else `Unknown` (rows never matched). Trusted
  keys are matched by `match_names` in `LOOKUP_KEY_BATCH` (128) ×
  `LOOKUP_NAME_BATCH` (768) chunks, ≤ 896 binds, `SELECT analysis_key, name
  FROM {table} INDEXED BY {table}_key WHERE analysis_key IN (…) AND +name IN
  (…)` (`+name` keeps the name a row filter; `store/tests.rs` checks the plan
  is key-constrained). `Known` is the sorted, distinct union across
  projections. Empty `names` → trust only, no match statement; empty keys →
  no job. A SQL error fails the whole request (`note_unavailable`, every
  source `None`). The single-projection `lookup_used_names` /
  `lookup_imported_names` / `lookup_declared_names` go through the same
  reader code (`LookupProjections::One`) and serve only the store tests.
  Counters: `name_lookup_keys_checked` (one per distinct key per request),
  `name_match_queries` (one per executed match statement), both incremented
  in `reader::lookup`.
- **Database identity before change.** `connect_verified` checks
  `application_id` and `user_version` before WAL or any write; a foreign,
  unknown-layout, corrupt or locked file is a `StoreError` and stays
  byte-identical. An absent/zero-length file is initialized in an
  `IMMEDIATE` transaction that rechecks identity (concurrent first open).
  `SymbolCache::store` opens lazily; a failed open makes every query a
  `Miss(Unavailable)` analyzed in memory with no write, and the first
  reason is kept in `SymbolCache::unavailable` (`unavailable_reason()`;
  set by `query_retaining` and `stored_name_matches`). The CLI prints
  `cache: uncached fallback: <reason>` once per run
  (`CacheStats::reported_unavailable` in `cli/src/scan.rs`;
  `record_unreported_fallback` adds a `--changed` comparison's own
  lookups; `run_blast_radius` reads `unavailable_reason()` directly), and
  `main.rs::symbol_cache` prints the same prefix when
  `SymbolCache::configured` has no path.
- **Threads.** `Store::open` keys a process-wide `Weak<Inner>` registry by
  canonical parent + file name, so every `SymbolCache` on one path shares one
  reader and one writer thread. Reads and writes are batched up to
  `BATCH_LIMIT`; decoding, validation and encoding run on the caller's
  thread. Hits are touched in batches of 256 (`TOUCH_BATCH`, flushed on
  drop); a failed touch is ignored.
- **Maintenance.** `configured_db_path` never opens anything; `clear` runs
  `schema::CLEAR` in one transaction and never unlinks (absent = `Absent`);
  `dump` uses `store::probe` (read-only connection, no create, no touch, no
  parse). Old JSON cache files under `<temp>/tree-hugger/cache/` are never
  read, changed or deleted.
- **Scope inventories** (`cache/inventory.rs`, layout 1's `package`/`file`):
  `SymbolCache::{begin_scope, publish_scope, stored_scope}` over a
  `ScopeName { root, selector }`. `begin_scope` only reads the generation
  (no row, no database created), so `package.last_used` means "last published
  or confirmed unchanged". `writer.rs::publish_scope` is all-or-nothing in one
  savepoint: `Superseded` (generation moved), `Unchanged` (same mapping, only
  `last_used` moves), `Incomplete` (an unstored key), else replace and
  generation + 1; generation 0 reads as unpublished. `reader.rs::read_scope`
  takes mapping and `Items` sections in one read transaction;
  `inventory.rs` decodes without source text through
  `symbol_cache.rs::{decode_sections, checked_records}` (shared with
  `decode_stored`), and a damaged or uncovered file is `UnusableFile`, never
  an empty list. A selected scope's key is tag `2` + length-prefixed root key
  + selector; `scope_root` decodes it, so collection can see a missing root.
  Darkmatter's `blast_radius/symbols.rs` is the only publisher; `hug` has
  none.
- **Collection** (`collect_if_due`: 24 h claim, 1 h lease, 30-day idle roots
  and unreferenced analyses) runs after a `Published` or `Unchanged`
  publication, its errors ignored.
- The single-projection lookups exist for `store/tests.rs`
  (`#[cfg_attr(not(test), allow(dead_code))]`). `lookup_reference_names`
  serves the package search through `SymbolCache::indexed_name_matches`.
- **Only source facts are stored.** A record's `is_runnable_test` Boolean
  (positional, next to `is_test` in `StoredVisibility`) is stored; the Rust
  test marker kind, Cargo target placement, runtime test names, nextest
  filters and reached-test paths are rebuilt per invocation from the
  captured package (`rust/placement.rs`, `test_walk.rs`) and never enter a
  section, so cold, warm and disabled runs give the same test lists.
- Query text is injectable for tests (`SymbolCache::with_query_text`).
  Assert `CacheLookup::Hit` (not just equal output) in any warm-run test: an
  undecodable analysis still produces equal output.

## Cached import consistency

`StoredImports` holds the imports exactly as produced, plus
`import_inventory`, a BLAKE3 witness of the complete grammar-produced import
list (nullable metadata, exact name/statement geometry, order) computed by
the writer before projection. `validate_imports` checks it before every
capability, rejecting missing grouped members, invented roles, and changed
boundaries or metadata; there is no approximate source lexer. Keep the
independent geometry/provenance checks alongside the witness; it is
consistency evidence, not authentication against coordinated edits of every
witness. The `symbols_cache_imports` L1 corpus restores a tool-written
analysis per edit, asserts independent public facts and actual later hits,
and has a registration guard for all producer/geometry partitions. The
shared `tests/fixtures/scoped_import_lexical.rs` corpus feeds library
`symbols_cache_lexical` and CLI `cache_lexical`; `just test lexical_inventory`
checks every supported language, all regex contexts and comment/raw
delimiters, six cache stages, deleted/invented imports and JSON/text
reference directions. Keep the live-target corpus and consumer registration
guards complete.
