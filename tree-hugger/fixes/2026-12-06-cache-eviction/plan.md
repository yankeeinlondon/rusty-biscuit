---
kind: plan
name: cache-eviction
spec: ./spec.md
total-phases: 4
created: 2026-12-06
status: planned
phase: 1
agent: codex/gpt-6.2-sol
yolo: true
---

# Implement symbol cache eviction and disk reclamation

## Summary and Definition of Done

Tree Hugger finishes each cache-enabled request that reached the database by recording its use and
giving the library an opportunity to maintain the shared SQLite file. Automatic maintenance protects the
request's keys, gives idle analyses priority, works toward a decimal 2 GB occupied-page target, and
reclaims a bounded number of free pages. Every destructive operation uses SQLite access that excludes an
already open cache connection, including one from an older binary. Layout 1 remains interoperable.

The fix is done when a library-only request can trigger maintenance through explicit finish and through
drop, a reusable handle can start a fresh request, and every cached CLI report retains its output and
status through finalization. Prune and clear verify the file, contend safely, and compact in place with
the specified success and failure behavior. Tests prove age boundaries and scheduling, pressure and
protection, cross-process exclusion and claim expiry, generation safety, retry after interruption,
physical shrinkage, and equivalent results after eviction. The CLI reference, cache docs, overviews, and
repository skill describe the shipped behavior, and the Tree Hugger area's L1 and lint checks pass.

## Phase 1 — Establish safe SQLite access

### Necessary Rules

1. **Finish one caller-owned request at a time.** Expose
   `SymbolCache::finish_request(&mut self) -> Result<(), MaintenanceError>`. The mutable borrow ends the
   live query borrows while `query` and `query_retaining` keep their shared-borrow signatures for Rayon.
   Take the lazy store out of its `OnceLock` and drop the request's `Store` before maintenance. The last
   `Inner` drop closes and joins both workers. A different live handle sharing that `Inner` keeps its
   connections open and causes maintenance to defer. Explicit finish consumes the request state even on
   error and an idle repeat is a no-op. Drop uses the same method and discards the result. Keep
   fingerprint memoization and query overrides across requests. Reset `unavailable_reason` at finish,
   after callers have read it. Pin the absolute operational database spelling on the first successful
   open and reuse it on subsequent requests. Make `Store::open` use and return that absolute spelling,
   leaving its canonical-parent registry key rule intact. `symbol_cache.rs::SymbolCache` already has a
   lazy `OnceLock`, and `store/mod.rs::Inner::drop` already joins the workers.
   `database.rs::configured_db_path` already resolves normal CLI paths absolutely. A library caller can
   pass a relative OS path to `SymbolCache::open`. Finalization uses the file the store actually
   opened.

2. **Use the handle as the request boundary.** Neither `blast_radius/mod.rs::blast_radius`,
   `change/compare.rs::run`, nor `package/references/search.rs::Side::build` or `search_level` finishes
   a borrowed cache. The same `CachePolicy::Use` runs comparison, seed analysis, and dependent search,
   and finishing any inner operation would release protection early. A direct library caller finishes
   after the outer operation or lets a request-owned handle drop. Claudine has no current manifest
   dependency or Rust caller to edit. Its shared-cache feature specifies the future library use in
   `2026-12-04-blast-radius`. The only current dependent manifest is `tree-hugger/cli/Cargo.toml`.

3. **Track database use and protection separately from pending touches.** In `symbol_cache.rs`, mark a
   request used when it submits a real read through a successfully opened store. Stored misses and
   unknown index answers can therefore give maintenance a chance. Key and fingerprint work, an unopened
   or refused store, and a name lookup with no usable keys do not schedule maintenance. A served hit in
   `query_retaining` records use after any required repair returns. `publish` protects both `Written`
   and `KeptStored`, whose SQL already records last use. `stored_name_matches` protects and touches only
   a final trusted union of the use and import lookups, including `Some(vec![])`. Record each distinct
   key in a request-local `BTreeSet<AnalysisKey>` and deduplicate pending touches per batch. Keep the
   existing 256-key threshold. Requeue failed early touches and suspend early flushing for that request.
   At finish, drain and flush those and remaining touches in chunks of 256. A failed final flush
   bypasses maintenance. Return non-busy flush errors at stage `Touch` and quietly defer on typed busy.
   In `store/writer.rs::touch` and the replacement branch of `publish`, write
   `MAX(existing last_used, new last_used)`. `KeptStored` already calls `touch`. Preserve all existing
   query and index trust behavior, including the combined-reader change in
   `2026-12-06-blast-radius-search-loops`. The durable use signal belongs at `SymbolCache`'s final
   trusted-answer boundary in both reader implementations.

4. **Use exclusive SQLite pager access for every destructive batch.** Open a fresh no-create, read-write
   maintenance connection with a zero busy timeout. Set and read back `PRAGMA locking_mode=EXCLUSIVE`
   before the first read that can open WAL, verify the application ID and layout, and acquire a
   `BEGIN EXCLUSIVE` transaction. Keep the resulting exclusive pager access until that connection
   closes. In WAL mode, `BEGIN EXCLUSIVE` alone has the same reader compatibility as `BEGIN IMMEDIATE`.
   `store/schema.rs::connect_verified` currently reads identity before callers can choose a mode, so it
   cannot itself supply the exclusive connection. Split raw open, identity check, and session
   configuration and reuse them. Use a separate zero-timeout, read-only connection and a deferred
   transaction for automatic eligibility, then close it before acquiring exclusive access. For
   maintenance connections disable close-time checkpoints via rusqlite's
   `DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE`. Disable WAL auto-checkpoints on the maintenance writer
   too, keeping checkpoint attempts explicit. Preserve the ordinary store's 250 ms timeout and the
   current probe connection path. Map SQLite `BUSY` and `LOCKED` to `StoreError::Busy` in the shared
   classifier so a final touch can also distinguish contention. Preserve the ordinary display text
   `database unavailable: database is locked` and render the typed cause as `database is busy` in
   maintenance errors. A zero-timeout probe on a temporary WAL database using bundled SQLite 3.45.0
   confirmed that the first identity read in exclusive mode reports busy while a normal connection stays
   open, even after its read ends, and an exclusive holder blocks a new connection's first read after
   commit. Tree Hugger verifies identity before yielding an ordinary connection capable of reading a
   generation. [SQLite exclusive WAL access](https://www.sqlite.org/wal.html#noshm)

5. **Keep layout 1 and initialize incremental auto-vacuum before the first write transaction.** In
   `store/schema.rs::initialize`, prepare and immediately drop the unstepped statement
   `PRAGMA auto_vacuum=INCREMENTAL` on the new connection before `BEGIN IMMEDIATE`. Keep the identity
   and emptiness recheck inside the existing transaction. Bundled `libsqlite3-sys 0.28.0`'s
   `PragTyp_AUTO_VACUUM` sets the creation flags at statement preparation and writes the existing
   database cookie only when the statement is stepped. This avoids a durable setting change to a file
   another opener won the race to create. A disposable probe using bundled SQLite 3.45.0 reopened the
   prepare-only database in mode 2. Setting the pragma after `BEGIN IMMEDIATE` reopened in mode 0, even
   ahead of the first table. Leave `APPLICATION_ID`, `LAYOUT_VERSION`, the schema objects, keys, section
   and projection encodings, and extractor revisions intact. Existing files keep their mode until
   explicit compaction.

6. **Retire the old collector and preserve dormant inventory.** Remove `Store::collect_if_due`,
   `root_state`, `RootState`, `CollectionReport`, the collection field of
   `ReconcileOutcome::Reconciled`, and `writer.rs`'s `ClaimCollection`, `Collect`, `ListedRoot`, and old
   claim and collect functions. Keep `begin_scope`, `reconcile_scope`, and their generation tests,
   without a collection call. Only `reconcile_scope` and `store/tests.rs` call the old collector. Keep
   the existing `file` anti-join for both age and size, without touching roots or maps in automatic
   maintenance or prune. The `section` table, name tables, and markers have cascading analysis foreign
   keys in `schema.rs::TABLES`. A `file.analysis_key` reference prevents deletion. Clear explicitly
   deletes inventory as it does today. Keep `IDLE_SECONDS`, `COLLECTION_INTERVAL_SECONDS` and
   `COLLECTION_LEASE_SECONDS` in the new maintenance module and move the reusable meta access there.

7. **Persist one claim and verify ownership under the write lock.** In `store/maintenance.rs`, reuse
   `meta.last_collection` as the last completed automatic age timestamp and `meta.collection_claim` as
   claim time. Add `meta.maintenance_claim_serial`, a checked, increasing integer that remains after
   release. A claim is the serial and timestamp together. Claim under exclusive access after rechecking
   eligibility and the one-hour lease. Record the acquisition clock separately from the pass-start
   cutoff. A legacy timestamp without a serial reserves the cache until its lease expires, then the
   first new owner starts at serial 1. Check token ownership inside every destructive transaction and
   before age completion. An automatic owner also checks expiry at each reacquisition and stops at
   expiry. A manual owner keeps exclusive access, so expiry cannot let a competitor take its claim
   mid-rebuild. Release compares both values, including when removing the pass's own expired claim. Use
   elapsed comparisons with saturation so a backward clock does not expire a claim or advance the daily
   schedule. On every recoverable stop attempt one zero-timeout compare-and-release. Contention
   leaves the lease to expire. An active owner or SQLite busy is silent for automatic work and yields a busy
   error for a manual command. An interrupted pass preserves committed batches. `writer.rs::claim`
   currently stores only a timestamp and `collect` never proves ownership. The serial closes the
   stale-owner gap without a schema migration.

8. **Apply age, then occupied-size LRU, with fixed transaction limits.** Use a fixed cutoff from pass
   start with inclusive `last_used <= start.saturating_sub(idle_seconds)`. Set automatic age due at 24
   hours from completion and write completion only in an exclusive transaction that proves no eligible
   age rows remain. Manual prune always starts with age and neither manual command modifies the daily
   timestamp. For size use checked `u64` SQLite page accounting
   `page_size * (page_count - freelist_count)` in the same transaction as selection and deletion. The
   target is 2,000,000,000 bytes inclusive. Select keys by `ORDER BY last_used, key` with the
   `file_analysis` anti-join and exclude the request's protected keys in Rust while consuming only keys
   from the indexed cursor. Finalize the cursor before deleting the selected keys in that transaction.
   There is no revision filter. Age uses at most 32 analyses per batch. Size uses at most 32 and checks
   occupied bytes before each deletion, stopping at the first row that meets the target. The automatic
   pass has eight deletion batches total across both rules and closes the exclusive connection after
   each batch to yield to ordinary work. Verify age exhaustion in the last age transaction even when it
   used its full deletion allotment. A depleted deletion budget does not consume the reclamation budget.
   An automatic age pass can be complete while pressure remains. An above-target database with only
   protected or mapped keys stops without deleting them and is eligible at a later request. Publication
   never measures size. `schema.rs::TABLES` already has `analysis_last_used` and a `WITHOUT ROWID`
   analysis primary key, so the existing index orders equal timestamps by key. The budget limits
   deletion transactions and the number of analyses deleted. Scanning index keys and cascades for a
   single large analysis still cost I/O.
   [SQLite page accounting](https://www.sqlite.org/pragma.html#pragma_freelist_count)

9. **Make page reclamation independent.** Under exclusive access, an automatic pass may run four
   incremental-vacuum batches of at most 64 freelist pages each, consuming every result row from
   `PRAGMA incremental_vacuum(64)` inside a checked transaction and closing that connection after
   commit. Give it one explicit zero-timeout `PRAGMA wal_checkpoint(TRUNCATE)` attempt under a freshly
   acquired exclusive connection, separate from row deletion. Reclaim existing freelist pages only in
   incremental mode. A file explicitly put in FULL auto-vacuum mode by another tool is manual-only until
   explicit compaction sets incremental mode. SQLite FULL can itself reclaim the whole freelist during a
   delete commit, beyond the automatic budget. Eligibility considers free pages in mode 2 and,
   separately, a main file longer than its current logical `page_count * page_size` in WAL mode. The
   latter means prior shrinkage still needs checkpointing even with a zero freelist. It never enters the
   size calculation. Verify eligibility and the claim in a transaction, commit that check while
   retaining exclusive access, then run the checkpoint outside the transaction. Inspect SQLite's result
   row and treat a busy result as deferral. Rollback-journal compaction needs no WAL checkpoint. A
   successful WAL checkpoint moves committed shrinkage into the main file. The budgets bound vacuum
   work. One SQLite checkpoint can still write a backlog of committed WAL frames. No production
   automatic path runs `VACUUM`. The SQLite VM emits one result row per incremental step and finalizes
   when drained, and the scratch probe observed main-file length change only after a checkpoint.
   [SQLite incremental vacuum](https://www.sqlite.org/pragma.html#pragma_incremental_vacuum)
   [SQLite checkpointing](https://www.sqlite.org/wal.html#checkpointing)

10. **Keep manual operations exclusive across their full work.** Add
    `cache::database::prune(path: &Path, idle_days: IdleDays) -> Result<PruneReport, MaintenanceError>`
    and change `clear(path: &Path) -> Result<Cleared, MaintenanceError>`. Both use the supplied path.
    `cache_command.rs::run` resolves it with the existing `configured_db_path`. Missing or zero-length
    input succeeds without opening or creating anything. Prune returns three zeroes in that case. A
    recognized SQLite file with zero analysis rows still takes the compaction path, so a retry can
    shrink it. Make the first identity check on the read-only no-create connection to avoid opening
    a foreign file for recovery or writes. Close it and verify the header again, then check the exact
    layout-1 schema and SQLite structural integrity under exclusive access before claiming or
    mutating. Generate the expected ordered non-internal
    `sqlite_schema` tuples from `schema_sql()` in memory and compare type, name, table name and SQL. Git
    history shows no layout-1 DDL variation, and in-place VACUUM preserves those definitions. Use
    `PRAGMA integrity_check` for manual verification. Query paths continue to validate and repair
    payloads. Treat wrong schema with matching header as a damaged layout and report it at verification.
    Prune uses the same deletion batches without an automatic pass cap and keeps one exclusive
    connection through claim, all batches, rebuild and checkpoint. Clear creates its claim in the same
    transaction as `schema::CLEAR`, so a failed delete rolls back the claim and all deletions. Preserve
    maintenance rows in `meta` through clear and compact after commit. Clear returns `Cleared::Absent`,
    `Cleared::Cleared`, or `Cleared::CompactionDeferred(MaintenanceError)`. The deferred outcome
    covers post-commit compaction or claim-release failure. Remove the old internal `ClearOutcome` and update its
    store tests. Existing CLI callers in `symbols/main.rs::clear_cache` and
    `symbols/cache_lookup.rs::refusing_writes` only unwrap success and need no signature adaptation.
    Rebuild on the same connection with `PRAGMA auto_vacuum=INCREMENTAL` then in-place `VACUUM` outside
    any transaction, verify mode 2, and complete the WAL checkpoint before release and success. WAL
    supports changing auto-vacuum in place without changing journal mode. Never unlink the database.
    Measure prune's physical bytes under exclusive access before the first mutation and after
    compaction. Clear and prune keep the one-hour claim through compaction and release it afterward.
    [SQLite VACUUM](https://www.sqlite.org/lang_vacuum.html)

11. **Expose typed maintenance results and stable CLI text.** Export
    `cache::{MaintenanceError, MaintenanceStage}` from a private `cache/maintenance.rs`. The error
    carries public `stage: MaintenanceStage`, `analyses_removed: usize` and `source: StoreError`. Use
    stages `Inspect`, `Verify`, `Touch`, `Claim`, `Delete`, `Reclaim`, `Compact`, `Checkpoint`, and
    `Release`. Use `StoreError::Busy` on the maintenance route, including an active claim, and preserve
    existing classifications for other failures. The display names the stage and reports the committed
    deletion count, including zero. A batch increments the count after commit only. Preserve a primary
    failure when release also fails. Use
    `database::PruneReport { analyses_removed: usize, before_bytes: u64, after_bytes: u64 }` and
    `database::IdleDays` with `Default` of 30, checked `TryFrom<u64>` and `FromStr` returning
    `InvalidIdleDays`. Parse as an unsigned decimal Rust integer, accepting leading zeroes and a leading
    plus. Use checked multiplication by 86,400 and convert to signed seconds. The largest accepted day
    count is 106,751,991,167,300. Omission defaults to 30 and zero makes every timestamp through pass
    start idle. Clap rejects negative, empty, fractional, nonnumeric and overflowing values with exit 2
    before database access. Prune success prints one plain line,
    `Removed N analyses. Database size: B bytes before, A bytes after.` Operational failures use the
    existing located, neutralized stderr formatter with exit 1 and no summary. Clear is silent on
    success and emits `cache clear: PATH: compaction deferred: ERROR` on verbose stderr after a
    successful delete with a maintenance error. Existing `cache_command.rs::print` and `fail` already
    own injected stream handling for plain cache commands.

12. **Route cached CLI outcomes through one finish point.** In `cli/src/main.rs`, make `run`,
    `run_refs`, and `run_blast_radius` return `Result<i32, TreeHuggerError>`. Only the top-level `main`
    exits on a returned nonzero status. Preserve pre-cache clap and completions exits. Move the ordinary
    cached scan body after `Analyzer::new` into one result-producing scope, including
    changed-declaration comparison, declarations, imports, and lint. Replace the changed comparison's
    `Option::map` plus `unwrap_or_else` with a match and return status 1 on failure, preserving the
    existing message. Finish after that scope on both result variants.
    Finish `run_refs` after `refs::run` returns and `run_blast_radius` after the report error or
    write/status path. Use `Analyzer::cache_mut` for the analyzer-owned cache and a shared
    `finish_cache(Option<&mut SymbolCache>, bool)` in `main.rs`. Keep fallback diagnostics before
    finish, and emit at most one neutralized `cache: maintenance: ERROR` line on verbose stderr. The
    result of finalization never changes report stdout, broken-pipe handling, or status. `--no-cache`
    has no handle. Cache subcommands dispatch before scan discovery. Path stays unopened and dump keeps
    `database::dump -> store::probe` plus its existing key-only handle.

13. **Apply input robustness at the new SQLite read boundary.** Invalid maintenance input produces a
    located error before eviction, reclamation or success output. The newly read `meta` values share one
    exact nonnegative SQLite integer validator. Exceptions are absent `last_collection` (age due),
    absent `collection_claim` (unowned), and absent `maintenance_claim_serial` (counter starts at zero,
    with the legacy timestamp case in Rule 7). Reject negative integers, SQLite TEXT including empty
    text, nonintegral REAL, BLOB, and explicit NULL. Layout 1 enforces NOT NULL and primary-key
    uniqueness. An altered layout permitting nulls or duplicate keys is rejected during manual
    verification. Values that cannot produce the next serial return a claim error before any writes. One
    loader owns header and schema recognition, integrity, and malformed SQLite, so use a populated real
    SQLite cache as the control and one edit per failure. Test through public `database::prune` and the
    public finish result where it reads the affected state. Paths and dump keep their existing loader
    contracts. CLI argument parsing has its own lightweight test set and no configuration reader is
    added.

14. **Use deterministic evidence instead of a performance spike.** The spec's 5,660 recent analyses
    already establish why age alone is insufficient. The technical lock, checkpoint and initialization
    questions were settled by tracing bundled SQLite and using disposable databases during planning.
    Validate counts and progress with controlled clocks, limits and synchronized lock transitions, with
    no host timing threshold for due work. Use Tree Hugger's bundled SQLite and the existing
    dependencies, one hermetic L1 suite and unchanged CI scope. The changes affect no styled view and
    need no L2 fixture.

- [ ] **Define Maintenance Types**
  - Add the shared error and stage types and typed busy reason from Rules 4 and 11. Preserve normal
    timeout and error text. Update the existing timeout test to assert the typed busy variant and the
    same display text. Add the internal maintenance module path in `cache/store/mod.rs`.

### Wave 1

- [ ] **Prepare SQLite Access**
  - Own `store/schema.rs`. Implement the read-only eligibility and exclusive maintenance connection
    setup, manual verification helper, and first-transaction initialization from Rules 4, 5 and 10. Keep
    `store::probe` on the existing read-only path. Use rusqlite's existing API for connection flags and
    pragma execution.
  - Add SQLite setup coverage in a `schema` test module. Reopen new and zero-length cases and assert
    mode 2. Open an old mode-0 file and verify its mode stays 0 through a normal store open. Exercise
    the initialize branch after a competing connection has initialized the file, verifying that it
    preserves the winner's layout and auto-vacuum mode. Test idle normal WAL connections and the
    exclusive holder after commit on distinct connections.

- [ ] **Retire Scope Collection**
  - Own `store/mod.rs`, `store/writer.rs`, and existing `store/tests.rs` after the type task. Remove the
    dormant destructive route and its root-existence test, preserving reconciliation generation and
    mapping checks. Move the old clear implementation out of `store/mod.rs` in Phase 2 after its
    replacement exists.
  - Make publication and touch monotonic. Test written, kept, and replacement paths plus a cache touch
    at a controlled earlier clock time. Retain the `Store::open_with_clock` and `open_unshared` fixtures
    and expose the active store clock and path crate-internally for Phase 2. Make `Store::open` use
    and retain the absolute operational path from Rule 1.

### SQLite checkpoint

- [ ] **Verify SQLite Setup**
  - From `tree-hugger/`, run `just test-slice 'test(/^cache::store::(schema::|tests::)/)'`. Confirm
    fresh mode 2, unchanged mode 0 for legacy ordinary opens, rollback-clock monotonicity, exclusive
    pager behavior, and dormant reconciliation.

## Phase 2 — Implement library maintenance

### Wave 2

- [ ] **Implement Maintenance Passes**
  - Own `cache/database.rs`, `store/maintenance.rs` and its tests, `store/schema.rs::CLEAR`, and the
    remaining old-clear code and tests in `store/{mod,tests}.rs`. Export the manual APIs and implement
    the crate-internal
    `store::maintenance::automatic(path: &Path, clock: &Clock, protected: &BTreeSet<AnalysisKey>) -> Result<(), MaintenanceError>`.
    Define `AutomaticLimits` in `store/maintenance.rs` with `target_bytes`, `analyses_per_batch`,
    `delete_batches`, `pages_per_reclaim`, and `reclaim_batches` from Rules 8–9. Expose a
    crate-internal `automatic_with_limits(path, clock, protected, limits)` during tests and use the same
    runner with the default limits in production. Add test-only callbacks after preflight, before
    claim acquisition, after claim and delete commits and connection closes, and before checkpoint
    acquisition and compaction. The store tests use them for synchronization and failure injection.
    Busy and normal deferral return `Ok(())` from the automatic entry point.
  - Implement claim, ordered candidate deletion, eligibility, reclaim and compaction in Rules 6–11.
    Recheck under each new exclusive connection and release it between automatic batches. Add in-process
    tests for one-day scheduling and inclusive cutoff, dependent rows and mapped entries, pressure
    within a day, tie order, exact size stopping, the budget and later completion, current and legacy
    modes, FULL mode deferral and explicit conversion, old-extractor keys, lease equality and stale
    ownership, clear's atomic rollback, compaction failure after committed deletes and retry with zero
    deletions. Cover
    ordinary page reuse on a legacy mode-0 file before explicit compaction. Verify age completion is
    durable independently of pressure or reclamation progress. Use an active normal writer and the
    claim-attempt test hook to prove an up-to-date database under the target with no free pages performs
    no maintenance write.
  - For a synchronized interruption, pause with a test-only hook after the first committed batch and
    close its connection. Start a normal verified connection and hold it through the next zero-timeout
    attempt. Inspect committed rows, age schedule and claim, release the blocker, advance the injected
    clock to lease expiry, then finish in a new pass. Populate pages with fixture payloads and use the
    same boundary before checkpoint to leave shrinkage committed in WAL. Disable close-time
    checkpointing on the blocker in that fixture and assert the main file is still large before
    retrying at lease expiry. Verify physical shrinkage with unchanged remaining analysis keys and no
    extra eviction. Test manual compaction failure after delete at the compact step via the private
    fault hook and check the structured committed count and clear's deferred outcome.
  - Add the public API loader cases from Rule 13 to `lib/tests/l1/cache_maintenance.rs` and register it
    in `lib/tests/l1/main.rs`. Use fresh valid databases as controls. Cover missing and zero-length
    paths, foreign and malformed bytes, wrong version, malformed layout with matching header, schema
    allowing duplicate or null meta, structural corruption with valid identity, a directory that cannot
    be opened as a database, invalid metadata, and unknown extra meta rows preserved. For structural
    corruption, checkpoint the control, then overwrite the analysis root B-tree page's type byte
    with zero using its root page number and SQLite page size. Verify errors include the failing stage
    and leave the file and cached data unchanged. Exercise the complete validator matrix through
    `last_collection`, with one control and invalid value on each of the other two keys. Compare
    with the main file only after connections close.

- [ ] **Finish Cache Requests**
  - Own `cache/symbol_cache.rs` and its request unit tests. Add the Rule 1 API and implement Rules 2–3
    with one request state mutex. Clone the store's resolved path and clock, finalize touches, close the
    request's store, then call the fixed automatic entry point. Group finalization around a private
    callback for the automatic pass so request tests can pass `automatic_with_limits` while using the
    production flush and close logic. Track protection without a touch for writes whose transaction
    already recorded use. Use the same finish entry for drop and explicit finish.
  - Verify an unused handle and key-only work create nothing. Run a cached request in the library unit
    binary and check explicit finish and implicit drop remove old unrelated keys, a second finish has no
    effects, and another request reopens the same database. Seed controlled store clocks and confirm
    positive, trusted-empty and unknown combined name lookups both before and at pressure. The positive
    and trusted-empty answers refresh and keep their keys while unknown answers do neither. Cover more
    than one touch batch and an oversized protected working set using `automatic_with_limits`. Assert a
    later request with different protection works toward the target. Exercise a held shared store and a
    final touch failure, including the separate error surface. After eviction, compare a real cache
    miss's result to the equivalent uncached query and prove the following query hits.

### Store checkpoint

- [ ] **Prove Generation Safety**
  - In `store/maintenance/tests.rs`, use a normal WAL connection and the existing `ProjectionRepair` and
    `WriteBundle::replaces_invalid` paths to pause old-generation work after reading. Show automatic
    maintenance defers and prune and clear report busy while it is outstanding. Run each pending
    operation on its still-open store and prove it can only affect the old row. Close the store,
    evict the old row, and insert different contents under the same key at generation 1. Check that
    the new coverage, sections, names and markers belong to the replacement. The generation-1
    assertion proves the generation reuse that makes a delayed write dangerous.
  - Use the unit test executable's `--exact` entry for a test-only subprocess helper. Give it a private
    database path and a temp-directory rendezvous, with a bounded deadline and kill-and-reap cleanup.
    Synchronize two automatic passes after both have observed work due, park the first immediately after
    it commits and closes its claim transaction, and run the second while that claim is live. Assert the
    second commits no deletion or completion. Let the first finish, then assert one daily completion,
    the expected rows, and a released claim. Use an explicit readiness signal and release signal rather
    than a fixed sleep for ordering. Keep this in L1 and use the repository's `test_toolkit` for the
    test fixture conventions.
  - Run
    `just test-slice 'test(/^cache::(store::maintenance::|symbol_cache::)/) | test(/^cache_maintenance::/) | test(/^cache_index_repair::/)'`
    from `tree-hugger/` and verify the legacy layouts, interruptions, retries, repair paths and new
    public results.

## Phase 3 — Wire the CLI and document the behavior

### Wave 3

- [ ] **Route Report Finalization**
  - Own `tree-hugger/cli/src/{main,scan}.rs`. Convert return paths and wire the single finish point per
    command as in Rule 12. Pass `cli.verbose` into `cache_command::run`. Keep existing output and
    write-failure handling. Preserve fallback reporting before the cache resets per-request state.
  - Account for `run`'s changed-declaration failure, `declarations::run` errors and status, imports and
    lint report status, `run_refs` errors and status, and `run_blast_radius` report failure and write
    status. Confirm no process exit remains reachable with a live cache after any of those calls.

- [ ] **Wire Cache Commands**
  - Own `tree-hugger/cli/src/cache_command.rs`. Add the clap `Prune { idle_days: Option<IdleDays> }`
    variant with `--idle-days` help and dispatch through the public library API. Omitting the option
    uses `IdleDays::default()`. Use existing plain output and neutralized diagnostics. Match deferred
    clear compaction to status 0 and verbose stderr. Existing clap completion paths derive their
    commands from `Cli::command`, so the new subcommand and option surface there directly. Add
    command-definition parse tests for omitted, zero, maximum, and invalid values and a unit test for
    clear's deferred-output branch with injected streams and a constructed maintenance error.

- [ ] **Prove CLI Behavior**
  - Own `cli/tests/symbols/cache_command.rs` and test support in `lib/src/cache/testing.rs`. Reuse
    `Scratch` and its absolute private `TREE_HUGGER_DB` with no terminal. Add a hidden test support
    function `with_open_store<R>(db: &Path, test: impl FnOnce() -> R) -> R` that keeps a verified
    ordinary WAL store alive around subprocess calls. Demonstrate quiet automatic deferral and status 1
    busy prune and clear with unchanged rows while the parent holds that idle normal connection. Release
    it and show both commands succeed on separate fixture copies. Assert path and dump do not advance
    eviction, reclaim pages or update last use. Extend the retired-cache file test to include prune.
  - Run real prune with default age, a seven-day override, and zero days against independent copies
    of a fixture with fresh, 10-day-old, and 40-day-old entries. Pin the exact summary using
    filesystem sizes and an analysis count, verify shrinkage, and cover missing and zero-length inputs.
    Use subprocess cases for one invalid value and for one refused file with a located diagnostic and no
    summary. Exercise the override against a mixed-age fixture with age and size independent in the
    library tests.
  - Exercise a real nonzero `hug --json lint` result from invalid source in a scratch checkout with a
    second stale cached analysis. Set the unrelated row and daily timestamp to zero after priming the
    CLI fixture so the pass is due. Compare stdout and exit status to `--no-cache` and assert the
    cached run removes the stale analysis. Inject a deletion refusal using a test trigger on a known
    layout for an automatic pass. Verify quiet output by default and exactly one maintenance failure
    line with `--verbose`, with the report and status preserved. The library fault test supplies live
    coverage of clear's deferred result.

- [ ] **Update Cache Guidance**
  - Own `tree-hugger/docs/cache-design.md`,
    `tree-hugger/docs/cache-design/{entry-format,robustness}.md`, `tree-hugger/docs/{cli,library}.md`,
    `tree-hugger/{cli,lib}/README.md`, and the affected `.claude/skills/tree-hugger/` cache, CLI, test
    and API guidance. Describe the exact API and output from Phase 2 and this plan. Fix existing claims
    that collection is dormant, clear can run beside an open scan, and every analysis reference
    cascades. Inventory remains marked **planned**.
  - Show a reusable library handle finishing a request, a short Mermaid diagram of finalization,
    `hug cache prune --idle-days 7`, a busy command and retry, and the oversized protected working-set
    example. Cover occupied pages versus main-file length, checkpoint deferral, legacy mode and explicit
    compaction, the free-space requirement for rebuild, and mixed-version clear behavior. Document the
    deliberate limits on automatic work and all three statuses. Keep both READMEs as overviews with
    links to the canonical docs. Tree Hugger has no caller-skill source to publish.

### CLI checkpoint

- [ ] **Verify Command Wiring**
  - From `tree-hugger/`, run `just test-slice 'test(/^cache_command::/) | test(/^cache_lookup::/)'`.
    Check the default and verbose streams independently, including the unchanged nonzero report and path
    and dump behavior.

## Phase 4 — Verify the integrated fix

- [ ] **Run Area Checks**
  - Run `just test --no-fail-fast` and `just lint` from `tree-hugger/` on the assembled change. Use
    `git diff --check`. Review new tests for hermetic paths, lifetime-safe SQLite close and process
    cleanup on all four environments, and for actual execution in the canonical L1 targets. Use no
    OS-specific file lock or terminal harness. Linux supplies local evidence. macOS remains in ordinary
    CI, and native Windows and WSL2 use the existing nightly schedule. Preserve the existing CI dispatch
    and report only the environments actually verified.
  - Verify the implementation diff to `schema_sql` has no layout changes and ordinary publish has no
    page or limit reads. Audit the new loader and validator for implicit defaults, optional null
    conflation, filtered-out values, and discarded parse errors. Confirm the last-use and
    exclusive-access contract through the acceptance cases in Phases 2 and 3. Fix regressions in scope
    and rerun the affected slice and the area check it invalidated. Do not run `cargo fmt`.

- [ ] **Record Review Evidence**
  - Record test commands, actual host evidence, final test and lint outcomes, busy and lease test
    results, and page counts before and after the reclaim and legacy conversion tests in
    `implementation-log.md`. Include the manual exact-layout check and the prepare-before-transaction
    initialization decision for the post-implementation review. Mark completed tasks in this plan. All
    work stays in the session worktree. Phase waves use independent subagent briefs that repeat the
    whole session tree is non-interactive, with one coordinator for the plan and the implementation log.
