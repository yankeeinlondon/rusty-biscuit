# Symbol index trial measurements

Measured outcomes of the Phase 2 trial for the symbol index design: what was
run, on which inputs, what it cost, and which rows of the plan's decision table
those numbers select. This is a snapshot of 2026-12-16; it records evidence for
the Phase 3 layout decisions and is not maintained afterward.

The raw reports are kept beside this file in
[trial/measurements/](./trial/measurements/) (`size.json`, `upkeep.json`,
`upkeep-equivalence.json`, `suggestions.json`, `size-estimate.txt`). The pinned
inputs and denominators are in [trial/inputs.md](./trial/inputs.md).

## Outcome at a glance

| Question | Measured | Decision |
| --- | --- | --- |
| Is Rust file-only upkeep equivalent and cheaper? | Equal graphs for every kind; 17.3 s file-only against ≥ 180 s (234 s unbudgeted) full | Enable the Rust file-only body guard for `call`, `usage`, `implements`; `extends` had no sampled site |
| Does any link kind rebuild in 30 s? | No: the shared edge resolution alone took 222–230 s | Every Rust link kind resolves on demand |
| Does the occupied peak fit 2,000,000,000 bytes? | Estimated peak 1,924 MB with links, 1,632 MB with declarations only | Fits; declarations are stored, links stay on demand |
| Is a stored suggestion read under 200 ms? | Median 6.6 ms, zero source work | Keep the public-name index and bounded projection |
| Do useful names appear in 2 s? | 484 ms (first 32-file batch of `claudine/lib`) | Keep root-first, 32-file scheduling |

## How the samples were run

### Profile

| Item | Value |
| --- | --- |
| Commit | `763bfc21ba323cce60177ffb780bdf89fc77991d`, read from Git objects (never the working tree) |
| Host | Debian GNU/Linux 13, kernel 7.0.14-32-pve, AMD EPYC 9175F (16 logical cores), 128 GB |
| Load | 1-minute load average 3.5–6.5 from unrelated processes during the runs |
| Build | `cargo build --locked --release -p tree-hugger --example symbol_index_trial`, one binary for all three samples |
| Versions | `SchemaVersion::CURRENT` 5.4, `EXTRACTOR_REVISION` `"72"`, `SECTION_WIRE_VERSION` 4 |
| Databases | Fresh private files under `/tmp/symbol-index-trial/`; `TREE_HUGGER_DB` pointed at an unused path there, which was never created |
| Timing | Monotonic elapsed time per phase plus `work_counters` (source reads, parses, captures, occurrence resolutions, search seeds) |

### Commands

The three samples ran sequentially from the repository root on the same
binary:

```sh
REV=763bfc21ba323cce60177ffb780bdf89fc77991d
T=/tmp/symbol-index-trial
X=target/release/examples/symbol_index_trial
TREE_HUGGER_DB=$T/upkeep/unused-shared.db $X upkeep "$PWD" $REV darkmatter/lib $T/upkeep $T/upkeep/report.json
TREE_HUGGER_DB=$T/size/unused-shared.db $X size "$PWD" $REV darkmatter/lib $T/size/private.db $T/size/report.json
TREE_HUGGER_DB=$T/suggestions/unused-shared.db $X suggestions "$PWD" $REV $T/suggestions/private.db \
  $T/suggestions/report.json claudine/lib claudine/catalog-types claudine/cli claudine/contract claudine/gen \
  --residual claudine
```

The equivalence comparison came from one extra run with a longer budget,
because the budgeted full rebuild did not finish (see
[Link upkeep](#link-upkeep)):

```sh
TREE_HUGGER_DB=$T/upkeep-equivalence/unused-shared.db $X upkeep --budget 600 "$PWD" $REV darkmatter/lib \
  $T/upkeep-equivalence $T/upkeep-equivalence/report.json
```

A sample that reaches its deadline writes what it has completed with
`deadline_reached` and `deadline_after_ms`, and exits 3. Earlier runs made
while the harness was still changing were discarded.

### Input selection

| Sample | Scope | Eligible sources |
| --- | --- | --- |
| Size | `darkmatter/lib` | 1,178 (1,177 Rust, 1 Python); 1,175 distinct analysis keys |
| Upkeep | `darkmatter/lib` | same as size |
| Suggestions | the `claudine` area | 1,770: `claudine/lib` 851, `claudine/cli` 793, `claudine/gen` 62, `claudine/catalog-types` 15, `claudine/contract` 11, residual area files 39 |
| Repository estimate | whole checkout | 7,156 (6,539 Rust, 617 other) |

The upkeep edit was chosen by the plan's rule (first ordinary Rust callable in
path and span order with a parsed body, no nested declarations, no opaque
macro or attribute input, and a standalone single-digit literal):
`benches/compose_schema_transclusion.rs`, line 99, in
`bench_compose_schema_transclusion`, `1` → `2`. The size sample's staged edit
appended one comment to the same file.

## Occupied pages

`darkmatter/lib`, 300 s budget. The deadline was reached during the link
restage of the staged edit; every earlier step completed.

| Step | Time |
| --- | --- |
| Capture | 0.51 s |
| File cache (layout 1) | 12.7 s |
| Analysis from the cache | 1.06 s |
| Model | 0.71 s |
| Public routes | 0.88 s |
| Declaration publication | 4.1 s |
| Edge resolution with model | 221.9 s |
| Link publication | 9.0 s |
| Staging the edited file's declarations | 3.08 s |

Counts: 176,262 declarations (129,071 of them local to their file), 435,208
links with no unbound endpoint, 8,250 public names, 5,000 suggestions.

| Evidence kind | Sites | Route steps |
| --- | --- | --- |
| `call` | 60,537 | 28,149 |
| `usage` | 374,463 | 108,263 |
| `implements` | 208 | 255 |
| `extends` | 0 | 0 |

### Bytes in the sample

All figures are occupied `dbstat` pages after a checkpoint (page size 4,096;
the free list stayed empty, so the main file length equals occupied bytes).

| State | Occupied bytes | WAL before checkpoint |
| --- | --- | --- |
| Layout 1 only | 134,184,960 | 16,393,512 |
| With the trial index | 313,544,704 | 15,293,472 |
| Peak with the staged declaration edit, original snapshot still readable | 315,711,488 (+2,166,784) | 27,727,632 |
| After publication and cleanup | not reached (deadline) | |

Attribution by component, with the ratio of occupied bytes to encoded row
payload:

| Component | Occupied bytes | Payload bytes |
| --- | --- | --- |
| Layout 1 | 133,517,312 | 110,417,453 |
| Declaration facts (per analysis): table 31.6 MB, name index 27.2 MB, flags index 25.8 MB | 84,733,952 | 66,028,920 |
| Declaration instances (per path) | 48,918,528 | 42,097,532 |
| Per-file rows (capture membership, file versions) | 1,028,096 | 879,295 |
| Public names, route steps, suggestions | 946,176 | 782,009 |
| Rust links: sites 21.8 MB, three site indexes 19.8 MB, route steps 2.9 MB | 44,421,120 | 34,501,025 |
| Fixed (checkout, scope, capture, coverage) | 53,248 | 21,361 |

Links occupy 1.282 bytes per payload byte. The staged edit wrote 1,178 capture
membership rows and 16 facts and instances in 37 transactions.

### Repository estimate

Per-analysis components scale by distinct analyses (7,156 × 1,175 / 1,178),
per-path and per-file components by eligible paths, links by eligible Rust
paths (6,539 / 1,177 sampled Rust sites per path), each kind's link bytes by
the 1.282 ratio. Other-language declarations are scaled with the Rust average
per path; their links are unavailable and are not estimated.

| Component | Estimate |
| --- | --- |
| Layout 1 | 811.1 MB |
| Declaration facts | 514.7 MB |
| Declaration instances | 297.2 MB |
| Per-file rows | 6.2 MB |
| Public names | 0.9 MB (about 5.7 MB if scaled per path instead of per package) |
| Rust links: `call` 35.4 MB, `usage` 211.2 MB, `implements` 0.1 MB, `extends` 0 | 246.8 MB |
| Fixed | 0.1 MB |
| **Steady state** | **1,877 MB** (1,630 MB without links) |
| Staged declaration edit cost (sample) | 2.2 MB |
| Link restage cost (lower bound: a full copy of the sample's links) | 44.4 MB |
| **Peak with links** | **1,924 MB** |
| **Peak with declarations only** | **1,632 MB** |

The peak with links rests on a lower bound, because the link restage did not
finish; the declarations-only peak is complete.

## Link upkeep

`darkmatter/lib`, 180 s budget, paired from equal cache state and captured
bytes. The deadline counts from the end of the shared control setup (a full
refresh of the unedited capture, 232.5 s, of which 223.9 s was edge
resolution), and the file-only path ran first.

| Phase | File-only | Full rebuild (600 s run) |
| --- | --- | --- |
| Capture | 0.77 s | 0.58 s |
| Analysis | 1.18 s | 1.18 s |
| Body guard | 0.1 ms | — |
| Model | 1.18 s | 1.19 s |
| Edge resolution with model | 12.29 s | 229.3 s |
| Publication | 1.88 s | 2.09 s |
| **Total** | **17.3 s** | **≥ 180 s budgeted; 234.3 s unbudgeted** |

The file-only refresh searched with the edited file's 47,203 seeds and found 36
outgoing links (`call` 4 sites with 4 route steps, `usage` 32 sites with 5).
It still read all 1,178 base sources and loaded package occurrences once to
build the model, and its publication rewrote the full 435,208-site set into a
new capture. The trial charges both runs the same shared model.

Edge resolution is one shared search for all kinds, so no kind has a separable
marginal cost: each kind is charged the whole shared search, as the plan
requires.

### Equivalence

From the 600 s run, which uses the same edit and binary:

| Check | Result |
| --- | --- |
| Normalized graph (endpoints, tiers, routes, site and endpoint spans) | equal |
| Per kind (`call`, `usage`, `implements`, `extends`) | equal |
| Ownerless sites (control / full / file-only) | 57,606 / 57,606 / 57,606 |
| Incoming links to the edited file (full / file-only) | 25 / 25 |
| Coverage limits (configuration, inaccessible, limited files) | none in either |

The 600 s run listed name-only sites (5,979,170); the final harness counts them
instead, which changes no proven link. The fixture-level proof (every Rust
control variant, with alias, impl, manifest and opaque macro edits refused) is
in `index_tests.rs`.

## Editor suggestions

The `claudine` area from an empty private database, 90 s budget; completed in
about 12 s.

| Step | Time |
| --- | --- |
| Empty advisory response (pending, no names) | 0.1 ms |
| First useful permitted names (batch 0 of `claudine/lib`, 74 names) | 484 ms |
| `claudine/lib` published (27 batches, re-export resolution 815 ms) | 6.36 s |
| Full declaration publication, all scopes | 11.64 s |

| Scope | Files | Declarations | Public names | Suggestions | Route limits | Unfollowed re-exports |
| --- | --- | --- | --- | --- | --- | --- |
| `claudine/lib` | 851 | 92,819 | 6,521 | 5,000 (cap) | 80 | 258 |
| `claudine/catalog-types` | 15 | 561 | 129 | 129 | 1 | 0 |
| `claudine/cli` (no library) | 793 | 79,006 | 0 | 0 | 0 | 0 |
| `claudine/contract` | 11 | 558 | 5 | 5 | 0 | 0 |
| `claudine/gen` | 62 | 5,038 | 564 | 481 | 16 | 0 |
| residual `claudine` | 39 | 2,780 | 0 | 0 | 0 | 0 |

Batches 0–4 publish the 74 names the library root proves directly; later
batches add the modules they prove, reaching the 5,000 cap at batch 23.

### Stored reads

Five warm reads of `claudine/lib` suggestions through a fresh read-only
connection each time, with a fixed admitted policy: 7.5, 6.6, 6.8, 6.6, 6.6 ms
(median **6.6 ms**), 5,000 rows returned, zero source reads, parses,
captures, or occurrence resolutions.

### Lookup plans

| Query | SQLite plan |
| --- | --- |
| Suggestions | `trial_suggestion` primary key on `capture_id`, then rowid lookups of instance and file version |
| Exact name | `trial_symbol_instance_qualified (qualified_name=?)`, then covering `trial_capture_file_version` |
| Flags | rowid lookups, then the fact primary key |
| Glob prefix | capture primary key, then the instance unique autoindex on `file_version_id`; the qualified-name index is not used as a range |
| Alias | `trial_public_name` primary key `(capture_id, spelling)` |
| Depends on | `trial_reference_site_owner (capture_id=? AND owner_instance_id>?)` |
| Dependants | `trial_reference_site_target (capture_id=?)` only; the target column is not used |

For Phase 3: the two link directions need composite covering indexes,
`(capture_id, target, owner)` and `(capture_id, owner, target)`, or the planner
needs `ANALYZE` statistics, because without them SQLite chose the weaker index
prefixes above. The glob query needs a range form over the qualified-name
index. This only matters if links are stored, which these measurements do not
select.

## Decision table, in order

1. **Equivalent and cheaper file-only upkeep.** `call`, `usage` and
   `implements` produced equal full and file-only results, and file-only cost
   17.3 s against at least 180 s: enable the Rust file-only body guard for
   these kinds. `extends` was equal only vacuously (no Rust site in the
   sample), so its comparison is incomplete.
2. **Incomplete comparison.** `extends` rebuilds its affected package in the
   background.
3. **Full rebuild within 30 s.** No kind qualifies: the shared edge resolution
   took 222–230 s across four measured refreshes.
4. **Rebuild over 30 s.** All four Rust link kinds resolve on demand from the
   captured inputs, keeping unsupported and opaque constructs as coverage
   limits.
5. **Peak fits 2,000,000,000 bytes.** Declarations alone peak at 1,632 MB and
   fit. No link kind is eligible, so there is nothing further to keep.
6. **Peak exceeds the target.** Does not apply.
7. **Capacity evidence incomplete.** The link restage peak is a lower bound;
   this row selects the same result as rows 4 and 5: persist declarations and
   represent links on demand.
8. **Stored median within 200 ms.** 6.6 ms: keep the measured public-name
   index and the bounded suggestion projection.
9. **Stored median over 200 ms.** Does not apply.
10. **First useful names within 2 s.** 484 ms: retain root-first scheduling in
    32-file batches with publication at the first proved batch.
11. **First useful names over 2 s.** Does not apply.

**Chosen persistence:** declaration facts, declaration instances, public names
and the bounded suggestion projection are stored. No link kind is persisted;
`call`, `usage`, `implements` and `extends` resolve on demand.
