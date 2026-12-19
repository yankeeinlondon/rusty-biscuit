# Damaged Stored Analyses

Part of [Tree Hugger's Persistent Symbol Cache](../cache-design.md).

The database is an ordinary file in your home directory, so it can be
damaged by a disk fault or an interrupted copy, edited by another tool,
replaced by an unrelated SQLite file, or left behind by another version of
Tree Hugger. This page lists exactly what is refused and what happens
instead. The short version: **a stored analysis is served only when every
section a query reads is intact, current and consistent with its coverage,
with the other sections and with the file's text; anything else is a miss,
and the file is analyzed again.** A damaged analysis never yields an empty
or partial result.

```console
$ hug --verbose functions src/shapes.rs        # after one byte of a section was flipped
cache: src/shapes.rs: malformed stored analysis: section checksum mismatch
  - public method area(self) -> f64 [in type Square] src/shapes.rs:3:5
  - public function helper() -> u32 src/shapes.rs:5:1
cache: 0 hits, 0 partial hits, 1 misses; parsed 1 files, 1 definition captures, 0 diagnostics runs

$ hug --verbose functions src/shapes.rs        # the miss stored a repaired analysis
  - public method area(self) -> f64 [in type Square] src/shapes.rs:3:5
  - public function helper() -> u32 src/shapes.rs:5:1
cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files, 0 definition captures, 0 diagnostics runs
```

## How a stored analysis is checked

Checks run from the outside in. The database is checked once, when it is
opened; everything else is checked on every read, for the sections that
read loads.

```mermaid
flowchart TD
    O["open the database"] --> I{"a Tree Hugger database<br/>of layout 1, not locked?"}
    I -- no --> UN["Unavailable: every file is<br/>analyzed in memory, nothing written"]
    I -- yes --> R["read the analysis row and<br/>the requested section rows"]
    R --> A{"an analysis stored<br/>for this key?"}
    A -- no --> AB["Absent"]
    A -- yes --> C{"coverage decodes to<br/>a shape a writer makes?"}
    C -- no --> MA["Malformed"]
    C -- yes --> WV{"every section of the<br/>current wire version?"}
    WV -- no --> MI["Mismatched"]
    WV -- yes --> F{"every frame intact and<br/>fully decoded?"}
    F -- no --> MA
    F -- yes --> S{"sections, coverage and source<br/>agree with each other?"}
    S -- no --> IN["Inconsistent"]
    S -- yes --> OK["served"]
    AB & MA & MI & IN --> RC["recompute the file,<br/>store the analysis again"]
```

Each refusal is a `CacheMiss` with its reason, printed under `--verbose`:

| Reason | Printed as | Example |
|---|---|---|
| `Absent` | (counted, not listed) | nothing is stored for these bytes and inputs |
| `Unavailable` | `cache: uncached fallback: …`, once per run | a foreign, unknown-layout, corrupt or locked database |
| `Malformed` | `cache: <path>: malformed stored analysis: …` | a checksum or length mismatch, undecodable bytes, trailing bytes, a coverage of an impossible shape |
| `Mismatched` | `cache: <path>: stored analysis for a different …` | a section of another wire version |
| `Inconsistent` | `cache: <path>: inconsistent stored analysis: …` | a record of a kind the coverage does not claim, a missing section the coverage implies |

The text after the colon names the failure, for example `section checksum
mismatch` or `a section its coverage implies is missing`.
A section row whose columns hold values of the wrong type (for example a
text payload) reads as a missing section and is replaced the same way.

## Refused databases

When the database file itself cannot serve, the whole run falls back to
in-memory analysis (`CacheMiss::Unavailable`). The file is never changed:
identity is checked before any write, and a refused file stays
byte-for-byte as it was.

| The file is | Printed as |
|---|---|
| another application's SQLite database | `not a Tree Hugger database (foreign application id)` |
| a Tree Hugger database of another layout | `unknown Tree Hugger database layout <n>` |
| not a SQLite database | `corrupt database: file is not a database` |
| locked by another connection past the 250 ms busy timeout | `database unavailable: database is locked` |
| unopenable, or unable to use WAL mode | `database unavailable: <reason>` |

`hug cache clear` and `hug cache dump` refuse the same files with exit
status `1`. To start over, point `TREE_HUGGER_DB` at a new path or move the
file aside. An absent or zero-length file is not damage: it is initialized
on first use.

## Coverage

The coverage blob in the analysis row must decode to exactly the shape a
writer produces, or the analysis is `Malformed` (`coverage: …`):

- no bytes after the value;
- kinds either "every kind" or a non-empty list in strictly ascending order
  (an empty list is never read as "every kind");
- capabilities in strictly ascending order and closed under their
  prerequisites (so `declarations` is always present), holding
  `documentation` and `imports`, which every analysis computes;
- a diagnostics fingerprint exactly when `diagnostics` is among the
  capabilities.

A writer that finds an undecodable coverage replaces the analysis whatever
it claimed.

## Section rows and frames

A query reads the section rows of the analysis's current
[generation](./entry-format.md#generations) only. Each row that is read
must:

- carry the current section wire version (`4`), or the analysis is
  `Mismatched("section wire version")`: a section written by another format
  is never decoded, served or widened;
- be a section the coverage implies (`Inconsistent`): a Metrics row
  without the `metrics` capability, an Occurrences row without
  `occurrences`, a Diagnostics row without `diagnostics`, or a Comparison row
  without `comparison`;
- have an intact frame (`Malformed`): the BLAKE3 checksum matches the
  compressed bytes, the recorded length is at most 512 MiB, the decompressed
  bytes have exactly that length, and the value consumes every byte;
- decode to a value an analysis can produce (`Malformed`): an Items section
  holds no local record and a Locals section only locals, a stored map
  repeats no key, a stored number is finite, and a record's qualified name is
  not empty;
- for a Docs or Metrics section, hold one entry per item record and one per
  local record, each list written for those records (`Inconsistent`): every
  list carries a digest of its records' kinds, qualified names and ordinals,
  which must match the records it is applied to, and a Docs entry holds one
  documentation slot per parameter, field or variant of its record;
- for a Comparison section, carry the current comparison revision, keep
  every range ordered with each name span inside its declaration, and give
  each declaration an earlier `parent` (`Malformed`); keep every range inside
  the source and list the covered records' kinds, scopes and locators in
  record order (`Inconsistent`).

A section the coverage implies that is **missing** from the requested set
is `Inconsistent("a section its coverage implies is missing")`. That covers a
deleted row and a row left behind at an older generation. An absent row is
never read as an empty one; computed-empty sections are rows with empty
lists.

The local slots in the Items section (where each local sits among the
records) must be strictly ascending, inside the record count and, when the
Locals section is read, exactly as many as it has records.

## Schema versions and extractor revisions

The schema version and the extractor revision are inputs of the
[records fingerprint](./entry-format.md#the-fingerprint), so an analysis
stored by a different version of Tree Hugger has a different key. It is
never read at all: the lookup is `Absent`, the file is analyzed, and the new
analysis is stored beside the old one. The old row is not migrated or
refused, it is simply no longer addressed. Records are stored without a
schema version of their own and always read back as the current one.

JSON cache files written before the database existed are never opened.

## Records and their coverage

The records must agree with the coverage, or the analysis is
`Inconsistent`:

- a record of a kind the analysis does not cover;
- a `true` `is_test`, `is_runnable_test` or `is_deprecated` in an analysis
  that does not cover `flags`: without the capability those fields mean "not
  computed", so no writer stores such a value. Metrics live in their own
  section, which exists exactly when the analysis covers `metrics` and holds
  one entry, never empty, per record;
- a re-export report without the `reexports` capability, the capability
  without a report, or an import's `reexported` marker set without it;
- diagnostics whose stored fingerprint disagrees with the coverage's.

For example, an analysis covering `["declarations"]` whose `deprecated_api`
record says `"is_deprecated": true` is recomputed, and the output says
`false`.

## Imports and the import inventory

Imports are checked whenever a query reads them: a query that requires
`imports` (and so every re-export, occurrence or reference query). A
declaration listing does not read the Imports section, so damage there is
found by the next query that does:

- the C, C++, Lua, Perl, Bash and Zsh import queries have no captures, so
  any stored import in those languages is refused;
- the stored **import inventory**, a BLAKE3 digest of the complete import
  list the grammar produced (names, aliases, sources, original names, every
  span and their order), must match the stored imports. Losing one grouped
  binding, inventing one at a declaration token, changing a module or
  extending a statement range all disagree with it;
- imports are in capture order without repeats, each name span is a
  non-empty region of the source whose text is the import's name (for Go, the
  last segment of the written path), the symbol carries no ID or source span,
  an alias equals the name, and a statement span is a non-empty region of the
  source around the name.

These checks parse nothing on a warm hit.

## Re-export reports

A stored re-export report must be one an analysis could produce: its state
agrees with the language and with its limits, every span lies inside the
file, entries and limits are in source order, names agree with the form, an
`import_span` names an import, and each import's `reexported` marker agrees
with the entries. Anything else is `Inconsistent` and the report is
recomputed with the rest of the analysis. [Re-exports](../reexports.md)
describes the report itself.

## Reference evidence

The Occurrences section holds the file's
[reference evidence](../references.md): every occurrence and the reference
coverage regions. Besides the public fields, each stored occurrence keeps
two storage-only offsets:

- `path_start_byte`: where the occurrence's written path
  (`target.qualified_name`) starts, or none exactly when it has no path. For
  `other::external();` at the start of a line, the occurrence of `external`
  stores the path `other::external` and the offset of `o`;
- `import_start_byte`: where its selected import (`import_span`) starts, or
  none when it is bound to no import.

Each repeats a fact stored elsewhere, so editing either copy alone is
detected. That is the point: from the source alone, a missing path that was
never written cannot be told apart from a deleted one (Rust macro token
trees, a leading `::` and JavaScript spread all put punctuation before
unqualified names).

When the Locals section is read too (reference queries always read it),
the evidence is checked against the source, itself, the capability claim and
the records. Each of these is `Inconsistent`:

- evidence in an analysis that does not cover `occurrences`, or no coverage
  region in one that does;
- a first region that is not the whole file with no owner;
- a span past the source, off a character boundary or ending before it
  starts, or whose line and column are not those of its byte offsets
  (one-based line, one-based byte column); an empty occurrence span; an
  occurrence outside its owner's region;
- an occurrence whose `target.name` is not the source text at its span;
- an occurrence whose written path is present and is not the source text
  that ends where the occurrence ends and is longer than the name:
  `"Other::h"` stored for a source that writes `Self::h()`, `""`, or the bare
  name, is refused;
- an occurrence whose written path and `path_start_byte` disagree, in every
  language and whether or not the target's record is stored: one is absent
  and the other is not, or the start is not where the path starts;
- a `field_use` outside Rust, Go, C and C++, on a `Call`, `Scoped` or import-bound
  occurrence, or whose `receiver` is not the source text at its
  `receiver_span`, which must end before the field's name; a read or write
  without a written path that starts at the receiver (`p.x`), or an
  initializer or pattern field with one; a field use whose stored
  candidate is not a field, or, in Go, C and C++ (which resolve by name),
  whose candidates are not exactly the file's member fields of its name. Swapping a read for a write (both write
  `p.x`) is not detected;
- an occurrence whose owner and owner span are not one of the coverage
  regions, or not the innermost region around it (regions are syntax
  nodes, so they nest, and a reference belongs to the nearest one);
- an owner, candidate or reference-summary entry whose name and qualified
  name are not its stored record's;
- an ID (occurrence target, candidate, occurrence or region owner,
  `references`/`referenced_by` entry) that names no stored record, unless
  the analysis omits a kind that record could have (see below): an
  every-kind analysis omits nothing, so a well-formed ID that is no
  declaration's is refused anywhere in its evidence;
- an ID anywhere in the evidence or a record that is not a generated
  declaration ID (64 lowercase hex digits);
- a `Scoped` target ID or a candidate ID naming a stored record whose name
  is not the written name (`f` written, `g`'s ID stored);
- `Scoped` with candidates; `NameOnly` with a target ID, no candidates, a
  candidate without an ID, a repeated one or one named other than the
  written name; `Unresolved` with either;
- in a language without binding rules (every language but Rust, TypeScript
  and JavaScript): any `Scoped` occurrence, a region not limited by
  `unsupported_language` (or, in Rust/TS/JS, a region that is), a
  `NameOnly` occurrence missing a stored record of its name, an
  `Unresolved` one while a stored record has its name, and, in an
  every-kind analysis, a candidate that is not a record of its name;
- a `Scoped` occurrence with no target ID whose name is written nowhere
  else in the source: such an occurrence is bound to an import or to a
  binding no record reports (a `for` or `catch` variable, a pattern, a
  named function expression's own name), and each of those writes the name
  at a place that is neither a record's name nor a value occurrence (a
  shorthand pattern field, `let Point { x } = p;`, binds `x` at its field
  use);
- a repeated coverage region (same owner and span, or one owner twice);
  a region owned by a stored record that is not a function, method or
  constructor; a stored callable whose own region does not match its
  `source.body_span`: a callable with a body (an empty one included) has a
  region even when it has no occurrences, and one without a body (a trait
  or interface signature) has none. That region must contain the stored
  `body_span` (it need not equal the declaration span: a C or C++ record
  keeps only its declarator, while its region is the whole definition), so a
  region shrunk to the callable's name is refused;
- occurrences out of their canonical order or repeated (one token holds at
  most a value occurrence and then a field use: a shorthand initializer
  `Point { x }`); coverage out of
  order; reasons that are not ascending and distinct, or present on a
  `Complete` region or missing from a `Limited` one;
- `NameOnly` candidates out of declaration order (each stored candidate
  record's name position, then its ID; candidates whose records the analysis
  omits are not compared, since their positions are unknown);
- a `references`, `referenced_by` or `dependencies` list that repeats an
  edge, or whose edges are not in the order of the first occurrence that
  made each;
- a record's in-file `references` or `referenced_by` edge with no `Scoped`
  occurrence that made it; a `Scoped` occurrence between two stored records
  whose edge is missing; a `dependencies` entry with an ID, missing from
  `references`, or with no `Scoped` occurrence of its name and no ID owned
  by the record; a `references` entry without an ID that is not a
  dependency;
- a `semantics` facet that the stored occurrences, coverage, imports and
  references do not produce (the reader recomputes it the way the semantic
  pass does), or any `semantics` value in an analysis that does not cover
  `semantics`.

A kind-narrowed analysis keeps evidence that names declarations it omits (a
functions-only analysis stores `new C()` with `C`'s ID). An ID naming no
stored record is therefore accepted only where the analysis omits a kind its
record could have, and every ID is always checked for its generated form:

| ID | Accepted without a stored record when |
| --- | --- |
| occurrence target, candidate, `references` entry | the analysis omits any kind |
| occurrence or region owner, `referenced_by` entry | the analysis omits `Function`, `Method` or `Constructor` (an owner is always one) |

### Selected import provenance

An occurrence bound to an import records which one in `import_span` (the
span of the imported name) and `import_start_byte` (its start). Both are
absent for local or uncertain references. A present span must identify the
exact import name and agree with its start, the target name, the confidence
and the absent target ID, and dependency summaries must equal the selected
imports in first-occurrence order. A separate import with the same alias
cannot stand in for the selected one.

## Damaged name indexes

The name indexes (see
[Name indexes](./entry-format.md#name-indexes)) are derived from the
sections, so a damaged index never makes its analysis unusable. What
matters is that it is noticed and rebuilt, rather than skipped on every
run. Each time an analysis is read, the marker of every index its coverage
implies is checked (the use-name index exists only when occurrences are
stored). The marker is not trusted when it:

| State | Example |
|---|---|
| is missing | the `projection` row was deleted |
| was deleted by a row edit | a row was inserted into, changed in or deleted from `import_name`; the trigger removed the marker |
| is of another revision | a database written before the index layout last changed |
| names another generation | the marker was left from an earlier analysis of the same key |
| counts other rows | the marker's row count disagrees with the rows present |

When an analysis with an untrusted index is served as a hit, the result is
served first and is exactly what it would have been. Then:

1. Every section the coverage implies is read and checked again, at the same
   generation, and the untrusted indexes are computed from them.
2. One write replaces each untrusted index's rows and its marker together,
   and only if the analysis is still at that generation. If another run
   replaced the analysis in between, its own write already holds fresh
   indexes, and nothing is changed.
3. If one of those sections is itself damaged, the file is analyzed once for
   the stored coverage and the whole analysis is replaced, as for any
   refused analysis.

```mermaid
flowchart LR
    H[hit served] --> M{every implied<br/>index marker trusted?}
    M -- yes --> D[done]
    M -- no --> R{all implied sections<br/>read and verified?}
    R -- yes --> W["rewrite those indexes and markers,<br/>if the generation is unchanged"]
    R -- no --> A[analyze once, replace the analysis]
```

The run that finds the damage still answers lookups through its fallback:
an index it could not trust is unknown, so the file is analyzed rather than
excluded. The next run trusts the rebuilt index. An index with no rows and
a marker counting none is complete and empty; it is never rebuilt.

## What the checks cannot see

The checks are consistency checks, not authentication. Without parsing they
cannot see an occurrence or an anonymous region removed while nothing derived
from it remains (a call with no in-file target, a field use), a `field_use`
removed from its occurrence, a `Scoped` occurrence
without an ID whose name is written elsewhere for an unrelated reason, or the
order of candidates whose records the analysis omits. An edit that changes
every copy of one fact together (a written path and its `path_start_byte`,
or the imports and their inventory digest) leaves an analysis consistent
with itself, and is served. The key digests the file's bytes, so a stored
analysis is only ever read for the text it was made from.

## What happens to a refused analysis

A miss on a damaged analysis remembers the generation it found unusable, and
its write replaces that generation whatever its coverage claims (unless
another run already replaced it). `hug cache dump` reports the same refusal
instead of printing:

```text
error: cache dump: src/shapes.rs: the stored analysis cannot be read: malformed stored analysis: section checksum mismatch
```

## Damaging data on purpose: the test API

Tests reach the stored form through `tree_hugger::cache::testing`, a hidden
module that exposes the storage layout as it is (it is not a stable API):

- `read_entry` / `write_entry` (and `read_entry_at` / `write_entry_at` for a
  database holding several analyses) give the only stored analysis as one
  flat JSON value (coverage, records in analysis order, imports, evidence
  and diagnostics when present) and store an edited value back with valid
  framing, so an edit reaches the semantic checks rather than the checksum;
- `read_analysis` / `write_analysis` do the same section by section;
- `raw_section` / `set_raw_section`, `section_bytes` / `set_section_bytes`
  and `coverage_bytes` / `set_coverage_bytes` reach below the value level:
  checksums, lengths, wire versions, generations and postcard bytes;
- `analysis_keys`, `only_analysis_key`, `execute` and `query_i64` inspect or
  edit any other row.

Links in these JSON values are [locators](./entry-format.md#path-free-links),
never IDs.

## Where the tests are

| Behavior | Test |
|---|---|
| Every fixture: cold miss, warm complete hit with no parse, equal to uncached | `lib/tests/l1/symbols_cache.rs` `every_fixture_is_a_complete_warm_hit_equal_to_an_uncached_run` |
| A wide analysis narrowed to any request equals the uncached request | `projected_results_equal_uncached_queries`, `projected_results_over_multi_equal_uncached_queries` |
| Widening by capabilities and by kinds | `widening_capabilities_runs_only_the_missing_passes`, `widening_kinds_reextracts_once_for_the_union` |
| Query text, extractor revision, forced language, schema, rules and settings each decide a miss | `each_key_input_and_stored_identity_decides_a_miss` |
| Another section wire version is a miss, never served or widened | `sections_of_another_wire_version_are_misses_never_served_or_widened`, `a_declaration_fact_analysis_of_an_older_wire_version_is_a_miss` |
| Damaged sections and coverage are misses and are replaced; missing, unimplied and contradicting sections report different reasons | `a_damaged_section_or_coverage_is_a_miss_and_is_replaced`, `missing_unimplied_and_contradicting_sections_report_different_reasons` |
| Kind lists, flags and metrics are served only in canonical form and under their capabilities | `covered_kind_lists_are_served_only_in_canonical_form`, `flags_and_metrics_are_served_only_under_their_capabilities` |
| Concurrent writers leave a readable analysis whose coverage matches | `concurrent_writers_leave_a_readable_entry_whose_coverage_matches` |
| Reference evidence checks | `stored_evidence_is_checked_against_what_the_entry_retains`, `stored_evidence_geometry_paths_and_order_are_checked`, `an_occurrence_without_a_stored_path_start_is_refused`, `a_deleted_written_path_is_recomputed_in_complete_narrowed_and_projected_results`, `stored_field_uses_round_trip_and_are_checked_against_the_source` |
| Imports and the inventory witness, in every import-producing language | `lib/tests/l1/symbols_cache_imports.rs`, `lib/tests/l1/symbols_cache_lexical.rs` |
| Predicates and prefixes never reach the stored analysis | `lib/tests/l1/symbols_query_filters.rs` `predicates_and_prefixes_never_reach_the_cache_entry` |
| Every spelling of a file reads one identity and one analysis | `lib/tests/l1/file_identity.rs` |
| A missing, row-edited, old-revision, other-generation or miscounted marker of each of the five name indexes: the warm blast radius equals the uncached one, the index is rebuilt from the stored sections without parsing, and the next run rebuilds nothing and excludes candidates by name; computed-empty indexes are trusted; damaged sections behind an untrusted index cause one reanalysis | `lib/tests/l1/cache_index_repair.rs` |
| A repair rebuilds only the untrusted indexes, and only at the generation it read | `lib/src/cache/store/tests.rs` `a_repair_rebuilds_the_untrusted_projections_of_the_read_generation_only` |
| Foreign, unknown-layout and corrupt files refused untouched; reads of the current generation only; merge outcomes; intact name indexes; batches; the busy timeout; `clear` and the read-only probe | `lib/src/cache/store/tests.rs` |
| A scope inventory is replaced whole or not at all (a concurrent reader, a stale claim, an analysis that is not stored, a failure halfway); collection of missing and idle scopes | `lib/src/cache/store/tests.rs` |
| An inventory's declarations equal a query's; a damaged or too narrow analysis is an unusable file; no database is created by reading | `lib/src/cache/inventory/tests.rs` |
| The CLI over a real database: lookups, damaged data, upgrades, package boundaries | `cli/tests/symbols/cache_*.rs` |

## Related pages

- [Tree Hugger's Persistent Symbol Cache](../cache-design.md): the cache page.
- [Stored Analyses and Their Key](./entry-format.md): what a well-formed
  analysis holds.
- [How a Lookup Is Decided](./lookup.md): what happens to an analysis that is
  served.
- [Scope-Aware References](../references.md): what the reference evidence
  means.
