---
kind: plan
name: blast-radius-search-loops
spec: spec.md
total-phases: 4
created: 2026-12-06
status: planned
phase: 5
agent: codex/gpt-6.2-sol
yolo: true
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

# Bound the work of blast-radius searches

## Summary and Definition of Done

Batch the cache lookup for each search level and group each eligible file's evidence by name. The same package reference search serves `hug blast-radius` and incoming `hug refs`. It must keep deciding which sites bind to which declarations using the existing resolver and coverage rules. [Functional specification](./spec.md)

- A level with compatible files sends one request for its distinct analysis keys and requested names. The reader checks both indexes and finds their matching names in one snapshot. A trusted empty answer can skip occurrence analysis. An unknown answer gives the existing full-analysis path a chance to repair the indexes.
- The search judges candidate coverage in inventory order before resolving sites. It walks each eligible file's evidence collections a fixed number of times per level and visits a seed only for evidence the file can offer it. Each evidence entry is visited once per matching seed, in the original processing order.
- The CLI and library tests prove parity across output and cache modes, worker counts, recovery and dangling-use cases, and depth. Raw output for the seven frozen large-change reports matches the pre-change binary byte for byte. Deterministic counters demonstrate that extra absent seed names add only bounded SQL batches and no evidence work on the fixed Rust fixture. The implementation log records one warm timing pair for `darkmatter/lib` and the workload used.

## Phase 1 — Preserve the baseline

### Necessary Rules

1. **Use the shared incoming search boundary.** Change `tree-hugger/lib/src/package/references/search.rs::search_level` and its helpers. `package/references/mod.rs::package_references_with_base_ids` calls it for direct results and `deepen` calls it for each additional level. `lib/src/blast_radius/mod.rs::blast_radius` uses the former and `cli/src/refs.rs` enters through `package_references`. Keep seed slots, base-side handling, breadth-first expansion, site settlement, and final ordering. The outgoing path goes through `package_targets` and `search::file_targets`; keep that path and the resolver interfaces intact. `cli/src/main.rs::run_blast_radius` already routes `--count` and `--no-dependents` to `DependentSearch::Skip`. No CLI production edit or caller-skill publication is needed. The area has no `docs/use-skills/`.
2. **Use the available frozen workload.** The exact measured input is unavailable in the worktree. The spec describes 1,459 changed files and 799 Rust files. Planning found 1,488 tracked differences against `ae1fd0fea`, including 825 Rust paths, plus 19 nonignored untracked paths at the observation. Pin the base to `ae1fd0feadd47269fc548b62c76e23d27cfe8b41` and capture the worktree available at the start of implementation. Record its actual counts and pinned HEAD separately. The spec's profile settles the optimization target. The single same-host warm timing pair is acceptance evidence with no speed threshold. It requires no preliminary spike or additional measurements.
3. **Send one reader job and return one answer per source.** Keep `SymbolCache::indexed_name_matches(&[&SourceFile], &[String]) -> Vec<Option<Vec<String>>>` in `cache/symbol_cache.rs`. Replace the two production calls in `stored_name_matches` with `Store::lookup_reference_names(&[AnalysisKey], &[String]) -> Result<Vec<(AnalysisKey, NameMatch)>, StoreError>` in `cache/store/mod.rs`. Keep single-projection store helpers for the existing tests, using the same reader lookup with a `LookupProjections::One(Projection)` mode. The reference method uses `LookupProjections::References`. Deduplicate keys before sending `ReadJob::Lookup` and restore store answers to the input key order. In `stored_name_matches`, map the returned values through the original `Option<AnalysisKey>` sequence, including duplicate source slots and key failures. Normalize only at the search and projection boundaries. Sort and deduplicate the union in each known database answer. `SymbolCache::analysis_key` and `cache/sections.rs::projections` already define content identity and stored names. File paths and attribution stay with `InventoryFile` and `UseSite`.
4. **Check trust before matching rows.** In `cache/store/reader.rs`, reuse `marker_trusted` and the transaction already owned by `serve`. Read the stored generation once per distinct key and check revision, generation, and actual row count for the requested projections. An absent analysis or an untrusted required projection yields `Unknown` for that key. A SQL or transaction error yields an error for the whole request, handled by `stored_name_matches` through `note_unavailable` and `indexed_name_matches` through its per-source fallback. Empty keys produce no job. An empty request for names still checks trust and issues no matching statement. `SymbolCache::query` and `repair_indexes` remain the repair path. Keep the schema, projection revision, extraction revision, and stored bytes compatible.
5. **Batch actual indexed rows.** Use key batches of 128 and name batches of 768, at most 896 binds per statement. For each projection and trusted key/name batch, execute `SELECT analysis_key, name FROM {table} INDEXED BY {table}_key WHERE analysis_key IN (…) AND +name IN (…)` with BLOB keys and TEXT names. Use `prepare_cached` and keep table and index names derived from the internal projection. The `+name` expression keeps name membership a filter over rows for requested keys. `cache/store/schema.rs` defines the key indexes. A planning `EXPLAIN QUERY PLAN` against that DDL found searches constrained by `analysis_key` for used, imported, and declared names. Recheck the access pattern against bundled SQLite in the store test, without pinning the whole plan description. The query reads rows belonging to requested keys and avoids enumerating absent key/name combinations.
6. **Use the inventory language to look up normalized names.** In `search.rs`, build a private `LevelNames` once per level. For each distinct inventory language, keep a `LanguageSeeds` entry only when `related` finds compatible seeds. Key that map by `ProgrammingLanguage` using `HashMap`, since the enum derives `Hash` and has no `Ord`. Keep all compatible seed positions in input order and map each normalized spelling to per-position declared and exposed flags. Merge both flags when spellings normalize to the same key. Keep a deduplicated set of the authored spellings for loader text checks. The SQL name list is the union of the nonempty language maps' normalized names plus `require` when a compatible JS or TS file is present. The `related` and `name_identity::key` calls preserve the existing language families and raw Rust identifier normalization. `level_seed` still supplies re-export spellings. Return shaped empty results before cache access for zero seeds and zero compatible files.
7. **Apply one eligibility rule before judging coverage.** Use the file's own `LanguageSeeds` map to test its matched names. Use one helper for both stored names and freshly analyzed occurrence and imported names, with `imported_name` as used by `cache/sections.rs::projections`. Collect eligibility facts from the normalized names and apply the existing `require` / `ecma::writes_dynamic_import` predicate and a substring check against the authored spellings. A match to `require` is a loader signal on JS and TS, regardless of seed names. The existing `search_level` candidate loop first reports failed full analyses, then applies eligibility, then records recovery and excludes a recovered candidate. Keep that sequence and complete it in inventory order before the evidence loop starts. Retain `Side::analyze_full` and its memoization and Rayon use. When trusted results and the loader rule prune every file in the pre-analysis pass, skip full analysis. The evidence loop runs only for eligible, clean files.
8. **Index by ordinal and resolve in the old order.** In `search.rs`, add private `FileEvidence` and `SeedEvidence` at the `FileCx` / `collect_sites` boundary. Have `FileEvidence::build` take `&FileCx` and `&LanguageSeeds`, and give `collect_sites` the shared evidence index and the matched `&SeedEvidence` alongside the existing inputs. Build a file-local name map with separate groups of authored impl indices, declared relation entries, ordinary occurrence indices, and field occurrence indices. Use ordinal order from the original collection. Assign relation ordinals in non-member/member order, `Extends` then `Implements` per record, retaining the Rust `Implements` skip and the `terminal_name` spelling. Obtain `impl_clauses` and `module_locals` once per eligible file. Build local alias origins from aliased imports and named module locals. Keep a separate set of normalized module-bound local names for the `occurrence_tier` check. A computed module local has no named origin and contributes an alias match to every compatible seed for that local's non-field evidence. Apply alias origins only to the seed's declared/exposed names, without following alias chains. `collect_sites` currently makes all of these distinctions. In particular, a field matches only the declared name and a computed module local still needs the same resolver proof.
9. **Drive matching from the file's populated groups.** For each evidence name, merge direct, exposed, and local-alias flags by seed position before dispatching its non-field evidence. Dispatch fields only to positions carrying the declared flag. Use a sparse `BTreeMap<usize, SeedEvidence>` to process only populated seeds in input order. Merge entries selected through multiple spellings before dispatch, and sort each seed's four lists by ordinal so hash iteration cannot affect precedence. Preserve both alias flags for a matched entry and pass them to `collect_sites`, which uses them differently for impl clauses, relations, and ordinary occurrences. Preserve the original impl-terminal suppression, relation qualifier suppression, and per-seed `seen` map keyed by start byte. Replace a previous site only with a stronger tier and keep its original slot. Equal tiers keep the first site. `RawSite::owner_seed` feeds `deepen`, so order and ownership are part of parity. Keep the groups local to the file loop and release them before the next file.
10. **Keep access to occurrences of other names.** `analysis/occurrences.rs::occurrence_order` sorts by span start first and `search.rs::written_occurrence` already uses `partition_point`. Keep that same full occurrence slice for relation and impl context. For `qualifies_another`, seek to the first start at or after the tested occurrence's start and stop after `end_byte.saturating_add(4)`, preserving the different-span and qualified-name-prefix predicates. Keep `qualifies_proven_clause` on the current seed's proven terminal spans. Resolver and owner-attribution work for matched evidence stays in place. The spec targets repeated candidate/evidence collection walks, and its sampling identifies resolver work separately.
11. **Count work at the loop boundaries.** Extend `analysis/counters.rs::WorkCounters`, `since` and `work_counters` with `name_match_queries`, `name_lookup_keys_checked`, `package_evidence_index_entries`, and `package_evidence_match_entries`. Increment queries per executed set-based name statement and keys once per distinct lookup key whose trust is evaluated. Leave analysis-read trust work outside these lookup counters. Count entries examined during evidence construction and matching, including rejected inputs, alias-origin probes, and visits to populated evidence groups and their entries. Include the entries visited in bounded occurrence context checks. Use local totals and publish them in batches rather than doing an atomic update per item. Keep seed-map construction outside the evidence counters because it must grow with the request. Use nextest process isolation and a dedicated database in each counter test, as in `lib/tests/l1/cache_index_repair.rs` and `blast_radius_reads.rs`.
12. **Use existing test and implementation boundaries.** Add hermetic L1 coverage to existing library and CLI targets, with private level tests in `package/references/search/tests.rs`. Reuse the CLI's `Repo` and `run_hug_env` in `cli/tests/changed/main.rs`. Use `just test-slice` from `tree-hugger/` on focused iterations, one slice per host at a time, and `just test --no-fail-fast` and `just lint` for the assembled change. `tree-hugger/justfile` covers both packages. This fix queries existing database rows and groups existing analysis. It adds no configuration or file-format loader, so the input robustness matrix does not apply. All waves run in the session worktree, with independent files assigned to subagents whose briefs state that the whole session tree is non-interactive. The phase coordinator owns the plan checkboxes and the implementation log.

### Wave 1

- [x] **Build Baseline**
  - Build the predecessor `hug` from the starting source with `cargo build --locked --release -p tree-hugger-cli --bin hug`. Resolve Cargo's target directory with metadata and copy the binary to `target/blast-radius-search-loops-evidence/bin/hug-before` under the session root. Save the source HEAD, toolchain and build command. This build runs before any production edits.

- [x] **Freeze Workload**
  - Under `target/blast-radius-search-loops-evidence/snapshot`, initialize a standalone Git fixture with detached HEAD pinned to the starting HEAD. Use a private copy of the source repository's object database, its active index from `git rev-parse --git-path index`, any shared index it references, and the repository's `info/exclude`. Copy paths from the union of the NUL-delimited `git ls-files --cached --others --exclude-standard -z` listing and the pinned base and HEAD tree listings from `git ls-tree -r --name-only -z`. Copy actual bytes, modes and symlinks, preserving absent tracked paths and staged content. Use `GIT_OPTIONAL_LOCKS=0` for source observations. This report fixture keeps the session's branch, index, and working-tree bytes intact.
  - Verify the copied index byte for byte and verify copied path bytes, symlink targets and modes against the captured source listing. Compare the staged diff and nonignored untracked list and retain the selected untracked names. Record the expanded base commit, HEAD, tracked and untracked counts, and stable fixture path in `implementation-log.md`. Keep the inputs fixed through Phase 4, with cache and output files outside the snapshot.

### Baseline checkpoint

- [x] **Capture Reports**
  - Copy the predecessor to the stable invocation path `target/blast-radius-search-loops-evidence/bin/hug`. From the corresponding snapshot directories, run `hug blast-radius --base <pinned-base> --depth 2 --json` for `darkmatter/lib`, `claudine/cli`, `claudine/lib`, `darkmatter/dmls`, `darkmatter/cli`, `simplified-schema/lib`, and `renderable`, in that order. Set `RAYON_NUM_THREADS=4`, `NO_COLOR=1` and a dedicated absolute `TREE_HUGGER_DB` path. Save statuses, stdout and stderr separately. First run the seven commands to prime the database. With all `hug` processes exited, take a SQLite backup of the primed database. Run the seven commands again for the warm baseline, measuring elapsed wall time for `darkmatter/lib` once with a monotonic clock and without another build or test running. Preserve the primed backup for the final run.
  - Capture a small CLI baseline in a single scratch Git fixture built from the sources in `cli/tests/changed/blast_radius.rs::annotated_and_defaulted_required_member_aliases_in_both_reports`, plus `computed.js` with `const key = process.argv[2];`, `const pick = require("./api")[key]; // read`, and `function computed() { return pick(); }`. Use the existing edit changing `return 1` to `return 2`. Run the predecessor on that fixture for `blast-radius --depth 2` with `--json`, `--jsonl`, and `--plain`, and `--json refs read`. Keep the fixture and raw outputs under the evidence directory. Use a fresh database for each mode's cold run, then rerun warm and with `--no-cache`. The planning probe confirmed that a literal require resolves `parse`, a dynamic callback limits `parse` with `dynamic_import`, and a computed member limits `pick` with `unsupported_form`.
  - Record the seven output locations, the sample command, cache settings, and workload and timing in `implementation-log.md`. The baseline binaries, fixture bytes and raw output persist under the evidence directory for the later sessions. Keep generated material out of the tracked change.

## Phase 2 — Batch candidate selection

- [x] **Add Work Counters**
  - Add the four counters and their snapshot and delta plumbing per Rule 11 before the parallel tasks use them. Keep the existing load and fallback counts and their meaning.

### Wave 2

- [x] **Batch Cache Reads**
  - Own `cache/store/{mod,reader,tests}.rs` and `cache/symbol_cache.rs`. Add the combined store request and set-based SQL, with a distinct key's complete trust decision and the matching statements in one `ReadJob::serve` transaction. Preserve source order and existing diagnostics and repair behavior. Reuse the single-projection tests through the shared implementation.
  - In `cache/store/tests.rs`, check a request spanning both batch boundaries with duplicate keys, repeated requested names, multiple rows for a name, and hits in each projection. Include a key returned in reverse input order, a trusted empty answer, an analysis missing one required marker and an unrelated key holding a requested name. Assert key order, sorted distinct names, and the exact one-per-distinct-key trust count. Assert `2 × ceil(trusted keys / 128) × ceil(distinct names / 768)` match statements for the reference request and zero name statements for an empty name set. Check the key-constrained access pattern on both production projection statements with bundled SQLite.

- [x] **Map Level Names**
  - Own `search.rs` through the candidate coverage pass. Build `LevelNames` from unique inventory languages, retain per-position flags and authored spellings, then zip the matching answers back to the ordered relevant files. Share the eligibility helper across cached and analyzed names. Build occurrence/import name facts in one pass each and avoid walking the seed list inside the file loop. Retain `Side` coverage updates and the existing full-analysis call. Keep `collect_sites` as the reference behavior for Phase 3.

### Candidate checkpoint

- [x] **Verify Candidate Bounds**
  - From `tree-hugger/`, run `just test-slice 'test(/^cache::store::tests::/) | test(/^cache_index_repair::/) | test(/^resolution_damaged_alternatives::/)'`. Confirm the existing damage matrix for missing, row-invalidated, stale revision/generation, and miscounted markers still repairs and returns identical results. Confirm the existing search read-set checks still avoid occurrence loads in skipped or pruned paths.

## Phase 3 — Group evidence without changing proof

### Wave 3

- [x] **Index File Evidence**
  - Own `search.rs` after the Phase 2 merge. Build and dispatch `FileEvidence` once per eligible file and feed the four ordered matched lists into `collect_sites`. Keep `FileCx`, `settle_lookup`, `impl_owner`, and attribution and suppression behavior. Apply the bounded full-occurrence lookup and aggregate the work counters along the actual traversal paths. Wire `#[cfg(test)] mod tests` to `search/tests.rs`.

- [x] **Prove Work Bounds**
  - Own `package/references/search/tests.rs` and focused library assertions. Use a crate with `src/lib.rs` declaring an API module and two caller modules with identical source bytes. Put a real call behind a renamed import in each caller and prime the inventory's sources with the full query. In one isolated nextest process, call `search_level` on fresh `Side`s sharing that warm database. Use the real changed declaration as the control seed, then add 16 absent Rust seed names and then 2,000 absent names. Construct the added `LevelSeed`s directly with `Target::named` and no aliases. Assert each extra slot is empty, the control has identical ordered sites on both caller paths, and occurrence loads, key checks, evidence-index entries and evidence-match entries are equal across the three cases. The first two cases execute two match statements for a single key batch. The last executes six, covering three name batches. Assert positive evidence counts in the control.
  - In the same test module, assert zero lookup-key, name-query and occurrence-load deltas for no seeds and for no compatible files. In the trusted-empty case, expect one key check per distinct warmed Rust analysis, two name statements, and zero occurrence loads and evidence entries. Use separate snapshots after priming and `Side::build` to measure the level itself. Exercise `LevelNames` with a TypeScript seed and JavaScript file language, and assert a Rust-only name in the union does not make that JavaScript file eligible.
  - Exercise a seed whose declared and exposed spellings normalize to the same key and whose imported spelling also identifies that key. Use direct `LevelSeed` inputs with declared `r#type` and exposed `type`, and an import `use crate::api::r#type as r#type;`. Assert the ordinary `r#type()` evidence ordinal is offered once with all three flags. Reuse `resolution_rust::an_aliasing_reexport_is_searched_by_its_exposed_name` and the CLI's `same_named_rust_types_reach_their_own_users_at_depth_two` for public binding and distinct seed ownership. Reuse `blast_radius::a_relation_and_an_occurrence_at_one_site_are_one_piece_of_evidence` and `refs::a_shorthand_initializer_is_also_a_use_of_its_local` for a shared site with distinct occurrence roles.

- [x] **Extend Loader Parity**
  - Own `cli/tests/changed/blast_radius.rs`. Extend `annotated_and_defaulted_required_member_aliases_in_both_reports` with the Phase 1 computed file. Assert the computed `pick` is limited by `unsupported_form`, the dynamic callback `parse` stays limited by `dynamic_import`, and the literal computed key and ordinary renamed require remain resolved. Against the test-owned cache, use `SourceFile`, `SymbolCache::key`, and `cache::testing` to show the loader-fallback files lack `read` in both projections. Check matching bytes for the cached and uncached JSON, JSON Lines and plain blast-radius modes and incoming refs JSON. Keep scope small and reuse the test's existing runners and fixture.

### Evidence checkpoint

- [x] **Verify Site Order**
  - Run `just test-slice 'test(/^package::references::search::tests::/) | test(/^blast_depth::/) | test(/^resolution_recovered_scope::/) | test(/^resolution_relation_clauses::/) | test(/^resolution_rust::an_aliasing_reexport_is_searched_by_its_exposed_name$/) | test(/^blast_radius::(annotated_and_defaulted_required_member_aliases_in_both_reports|same_named_rust_types_reach_their_own_users_at_depth_two|a_relation_and_an_occurrence_at_one_site_are_one_piece_of_evidence|resolved_dangling_and_deeper_dependents_are_listed_and_in_json|rust_impl_trait_spellings_are_distinct_in_every_blast_radius_projection)$/) | test(/^refs::(a_rust_fields_same_file_uses_are_resolved_beside_other_files|a_shorthand_initializer_is_also_a_use_of_its_local|rust_impl_incoming_refs_keeps_written_trait_for_each_same_file_span)$/)'`. Check the raw report evidence has the same winning site, owner, and deeper dependents. Log the deterministic work deltas.

## Phase 4 — Verify and document

### Wave 4

- [x] **Update Search Docs**
  - In `tree-hugger/docs/blast-radius.md` under `Cache`, explain the batched per-level lookup, a trusted empty file that skips occurrence analysis, and the loader exception using the existing require example. Explain the full-analysis and repair paths for unknown answers.
  - In `tree-hugger/docs/cache-design/entry-format.md` under `Name indexes`, describe the shared snapshot, completeness checks, combined names, and repair behavior. Update `.claude/skills/tree-hugger/cache.md` at the projection and lookup descriptions and `.claude/skills/tree-hugger/SKILL.md` at the architecture summary. Explain the per-file evidence groups and coverage pass for repo maintainers. Base the docs on code behavior and keep the fix spec as the historical record.

- [x] **Run Area Checks**
  - Run `just test --no-fail-fast` and `just lint` from `tree-hugger/`. Verify the existing tests for worker count and cache modes, incoming refs, fallback notices and exit status, depth, removed declarations, clauses and fields. Fix unintended behavior changes within Tree Hugger and rerun the affected slice and final area checks after corrections. No terminal or browser tests are needed for this search-only fix.

### Final checkpoint

- [x] **Compare Frozen Reports**
  - After the area checks finish, rebuild the release binary with the Phase 1 command. Save it at `bin/hug-after`, then install it at the same stable invocation path used for `hug-before`. Restore the Phase 1 SQLite backup to the same database path with the reader closed and confirm the fixture index and bytes are the captured ones. Run the seven warm JSON commands again in the same order with the same settings, capturing one `darkmatter/lib` elapsed sample. Compare each report's stdout to the baseline with `cmp` and confirm equal statuses and stderr. Also run the candidate on the Phase 1 small fixture at the same path and compare all four saved modes. Investigate any mismatches and fix the implementation using the evidence and coverage rules before repeating affected verification.
  - In `implementation-log.md`, give the frozen base and HEAD, seven package names, workload and sample command, before and after times, report comparison results, count deltas, and area check results. Record the replacement workload and any observed difference from the profile's workload. Mark all completed tasks and finish with the verified change ready for review.