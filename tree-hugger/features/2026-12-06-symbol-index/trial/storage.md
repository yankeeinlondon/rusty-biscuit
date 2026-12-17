# Symbol index storage: cache layout 2 (scratch draft)

> **Scratch draft for integration.** Phase 3 storage draft of 2026-12-16 for
> the symbol index trial. A later step merges it with `interfaces.md` into
> `tree-hugger/docs/cache-design/symbol-index.md`. Nobody could be asked
> questions while it was written, so every assumption is recorded in
> [Choices a reviewer might reverse](#choices-a-reviewer-might-reverse). All
> DDL, migration SQL, transaction sketches and lookup plans below were
> executed against SQLite 3.46.1 (Python's `sqlite3`; the bundled
> `libsqlite3-sys 0.28.0` ships 3.45.0) in `/tmp/storage-draft-check/`, on a
> copy of the trial's populated `darkmatter/lib` database. See
> [How this draft was checked](#how-this-draft-was-checked).

## What this page covers

Layout 2 is the second version of the Tree Hugger database file. It keeps
every stored analysis, section, name index and last-use time of layout 1
unchanged, drops the two dormant mapping tables (`package`, `file`), and
adds the tables of the symbol index: which checkouts, scopes and files a
capture saw, the declarations they hold, the names a package exposes, the
editor's suggestion list, retained on-demand relationship answers, and the
coverage markers that say when an answer can be trusted.

This page gives, in order:

1. what is stored, and what is deliberately not stored;
2. the complete DDL of a fresh layout-2 database;
3. the upgrade from layout 1 and every refusal and failure case;
4. the write transactions (claim, staging, publication, candidate results,
   touches);
5. locking, recovery, eviction and deletion;
6. the size charge of every table and index;
7. the lookup queries with their measured SQLite plans, and the rules that
   keep an empty answer from being trusted when it should not be.

The query and refresh API that reads and writes these tables (`query_symbols`,
`refresh_symbol_index`, `SymbolIndexQuery`, `SymbolIndexView`, coverage and
freshness values) is specified separately in the interfaces draft. This page
names those types only where a table serves them.

## At a glance

```mermaid
flowchart TB
    subgraph L1["Kept from layout 1 (unchanged)"]
        analysis --> section
        analysis --> names["five name indexes + projection markers"]
    end
    subgraph Inventory["What a capture saw"]
        checkout --> scope --> scope_head
        scope --> capture
        capture --> capture_input
        capture --> capture_file --> file_version
        capture --> capture_scope
    end
    subgraph Declarations["Declarations"]
        file_version --> symbol_instance
        analysis --> symbol_fact
        analysis --> symbol_fact_marker
        symbol_instance -. "same locator" .- symbol_fact
    end
    subgraph Public["Public interface"]
        capture --> public_name --> public_route_step
        capture --> public_suggestion
    end
    subgraph Relations["Relationships"]
        candidate_result --> candidate_match
        reference_site --> reference_route_step
    end
    capture --> index_coverage
    capture --> coverage_limit
    file_version -. "analysis_key" .-> analysis
```

| Question | Where the answer lives |
| --- | --- |
| Which declarations match `parse` or `Config*` in a package? | `symbol_instance` (per path) joined to `symbol_fact` (per content) through `capture_file` |
| Which are undocumented structs? | `symbol_instance.kind`, then `symbol_fact.authored_struct`, `docblocked`, `commented` |
| What can a caller name from the package's public entry points? | `public_name`, with its proof in `public_route_step` |
| What should the editor suggest? | `public_suggestion`, at most 5,000 ranked rows per capture |
| Which declarations use `parse`? | resolved on demand; a retained answer is a `candidate_result` with its `candidate_match` rows |
| Can this answer be trusted, and is an empty one real? | `index_coverage` for the capture and family, plus `coverage_limit` |

## Persistence policy as measured

The trial measured four questions (see `spikes.md` beside the trial
directory). Its decision table selects this policy, which the schema
implements:

| Stored | Not stored |
| --- | --- |
| Declaration facts per analysis (`symbol_fact`) | No link kind: `call`, `usage`, `implements` and `extends` all resolve on demand, because the shared edge resolution took 222–230 s against the 30 s rebuild bar |
| Declaration instances per path (`symbol_instance`) | |
| Public names and their routes | |
| The bounded 5,000-name suggestion projection (stored median read 6.6 ms in the trial) | |
| Up to 64 retained on-demand relationship answers per checkout (`candidate_result`) | |

**The link tables stay in layout 2 but no writer fills them.**
`reference_site` and `reference_route_step` are created with the corrected
composite indexes, so a link kind that later qualifies for storage (for
example after the edge resolution gets faster) needs a writer change and no
layout change. Under the measured policy nothing inserts into them and they
occupy one empty page each. A reader that finds no published `links` head
treats relationships as not stored, never as empty.

**Relationship answers are retained, not links.** When a query with
`depends_on` or `dependants` is resolved on demand from captured inputs, its
answer can be kept as one `candidate_result` row and up to 4,096
`candidate_match` rows, keyed by the checkout, the normalized query digest
and the digest of the observed input versions it was resolved from. Each
retained result remembers which evidence families it resolved, their
resolver revision, the capability profile, and the support digest of rule 10
(the fingerprint of every binding input outside eligible callable bodies).
At most 64 results are kept per checkout, removed least recently used first.

**What the Rust file-only body guard governs now.** With no stored links,
the guard (rule 10, enabled for `call`, `usage` and `implements`) decides
whether a retained candidate result can be **revalidated** after a
one-file edit instead of being re-resolved from scratch:

- The new observation differs from the retained result's `input_digest` only
  in one Rust file, the `support_digest` is unchanged, and the body guard
  admits the edit: the refresh recomputes that file's outgoing evidence,
  rebinds incoming rows only after equivalent binding evidence and locator
  identity prove the rebind, and stores the result as a new
  `candidate_result` under the new input digest. The old row ages out by LRU.
- The guard refuses (membership, configuration, file-level syntax,
  declaration or opaque body change), or the result includes the `extends`
  family: the answer is re-resolved on demand, and an `extends` answer is
  rebuilt for its whole package in the background, because the trial had no
  `extends` site to compare.
- If a link kind is persisted later, the same guard decides whether a staged
  link capture may restage only the edited file's sites
  (`reference_site_source` serves that delete).

## Conventions

These rules apply to every table below.

- **Header.** `PRAGMA application_id = 0x48554731` (`HUG1`, unchanged) and
  `PRAGMA user_version = 2`. A layout-1 binary already refuses `2` in
  `store/schema.rs::check_identity` before any write, clear or dump.
- **Strict tables.** Every new table is `STRICT`, so a value of the wrong
  storage class is rejected on write and cannot be read back silently
  coerced. The inherited layout-1 tables keep their exact text, because the
  upgrade and every destructive command verify the layout-1 schema text
  byte for byte.
- **Fixed-width binary values.** Analysis keys, version keys, digests,
  observation tokens and placements are 32-byte BLOBs; the database UUID,
  checkout namespaces and claim tokens are 16-byte BLOBs; each has a
  `CHECK (length(x) = …)`. `analysis_key` is a BLOB as in layout 1 (the
  trial stored 64-character hex text). `symbol_id` stores the 32 bytes of
  the BLAKE3 digest behind `SymbolId` (64 hex characters in memory).
- **Paths.** Every path column holds a `PathKey`: tag byte `0x00` then the
  native Unix bytes, or tag `0x01` then UTF-16LE code units on Windows. The
  `CHECK` accepts only those tags. Paths inside a checkout are stored
  relative to the checkout root; `capture_input.anchor` marks the few inputs
  outside it (for example a global ignore file), stored absolute. A key
  written on the other platform family decodes to "no path" and is treated
  as a damaged row. `file_version.portable` holds the lossless `/` spelling
  from `file/naming.rs::lossless_portable_relative`, or `NULL` when none
  exists; `display` always holds a human spelling. Comparison and matching
  use the native key; a path with a `NULL` portable spelling never appears in
  a suggestion.
- **Enumerations.** Small tables store readable text checked against a
  closed list. Large tables store integer codes: `kind` is the registered
  stored code of `SymbolKindV2`, `evidence_kind` of `EvidenceKind`, route
  `kind` of `RouteKind`, `tier` of `Tier`. Those codes are registered like
  `SectionKind` (a discriminant never changes meaning); an unknown code is a
  typed decode refusal, never a default.
- **Revisions.** `capture.revision` and `index_coverage.revision` hold the
  writer's index revision (one integer constant for the layout-2 tables).
  `symbol_fact.revision` and `file_version.fact_revision` hold the
  separately versioned declaration-fact projection revision (rule 5). A
  reader trusts only rows whose revision equals its own.
- **Capability profile.** `capability_profile.digest` is the canonical digest
  of the compiled language set and the resolver and route revisions; its
  `description` is the same data as canonical JSON for `cache dump`. Heads,
  captures, coverage rows and candidate results all carry the profile, so a
  narrower build (Core in `md`) never overwrites or reuses a wider build's
  (Extended in `hug`) evidence, and a newer writer never reuses an older
  writer's coverage.
- **Times** are integer Unix seconds. Every last-use update is
  `max(existing, new)`, so a late or backward-clock touch never moves a
  time back.
- **Foreign keys** are enforced (`PRAGMA foreign_keys = ON`, as layout 1
  configures every connection) wherever the child column leads an index, so
  SQLite can check a parent delete with one seek. Rows that belong to one
  capture and point at a shared `symbol_instance` or `file_version`
  (`public_name.instance_id`, `public_suggestion.instance_id`, the
  `reference_site` endpoints, route-step file versions,
  `coverage_limit.file_version_id`, the `candidate_match` endpoints) carry
  **no** declared foreign key: without an index leading on that column,
  SQLite checks every deleted instance by scanning each child table, which
  the scratch run showed for a 4,096-row instance chunk. Their integrity
  comes from the deletion order in [Deleting rows](#deleting-rows) (a
  capture's own rows always go before the shared rows it points at), from
  the readers' joins (a dangling reference is a typed damaged row), and from
  `cache dump`'s anti-join check.
- **Triggers and `REPLACE`.** `PRAGMA recursive_triggers` stays off (its
  default). Rows that `INSERT OR REPLACE` removes do not fire delete
  triggers in that mode, so writers never use `REPLACE` on index tables;
  they use `INSERT … ON CONFLICT … DO UPDATE` or an explicit `DELETE`.

## Fresh layout-2 schema

A new database is created exactly as layout 1 creates one today (absent or
zero-length file, `PRAGMA auto_vacuum=INCREMENTAL` prepared before the first
write transaction, identity recheck inside `BEGIN IMMEDIATE`), but executes
the two blocks below, inserts the identity row, and writes `user_version`
`2`:

```sql
BEGIN IMMEDIATE;
-- 1. the inherited layout-1 block
-- 2. the index block
INSERT INTO index_identity (singleton, database_uuid, next_capture_id) VALUES (1, :uuid, 1);
PRAGMA application_id = 1213548337;
PRAGMA user_version = 2;
COMMIT;
```

### Inherited from layout 1

This is `store/schema.rs::schema_sql()` without the `package` and `file`
tables and the `file_analysis` index, text unchanged. Its triggers delete a
name index's completion marker whenever a row of that index changes, so a
marker survives only when the writer inserted it after the rows.

```sql
CREATE TABLE meta (
    key TEXT PRIMARY KEY,
    value INTEGER NOT NULL
);
CREATE TABLE analysis (
    key BLOB PRIMARY KEY CHECK (length(key) = 32),
    language TEXT NOT NULL,
    generation INTEGER NOT NULL,
    coverage BLOB NOT NULL,
    last_used INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX analysis_last_used ON analysis (last_used);
CREATE TABLE section (
    analysis_key BLOB NOT NULL REFERENCES analysis (key) ON DELETE CASCADE,
    kind INTEGER NOT NULL,
    wire_version INTEGER NOT NULL,
    generation INTEGER NOT NULL,
    length INTEGER NOT NULL,
    checksum BLOB NOT NULL,
    payload BLOB NOT NULL,
    PRIMARY KEY (analysis_key, kind)
) WITHOUT ROWID;
CREATE TABLE declared_name (
    analysis_key BLOB NOT NULL REFERENCES analysis (key) ON DELETE CASCADE,
    name TEXT NOT NULL,
    kind INTEGER NOT NULL,
    scope INTEGER NOT NULL
);
CREATE INDEX declared_name_key ON declared_name (analysis_key, name);
CREATE INDEX declared_name_lookup ON declared_name (name, analysis_key);
CREATE TABLE import_name (
    analysis_key BLOB NOT NULL REFERENCES analysis (key) ON DELETE CASCADE,
    source TEXT,
    name TEXT NOT NULL
);
CREATE INDEX import_name_key ON import_name (analysis_key);
CREATE INDEX import_name_lookup ON import_name (name, analysis_key);
CREATE TABLE export_name (
    analysis_key BLOB NOT NULL REFERENCES analysis (key) ON DELETE CASCADE,
    name TEXT NOT NULL
);
CREATE INDEX export_name_key ON export_name (analysis_key);
CREATE INDEX export_name_lookup ON export_name (name, analysis_key);
CREATE TABLE impl_member (
    analysis_key BLOB NOT NULL REFERENCES analysis (key) ON DELETE CASCADE,
    type_name TEXT NOT NULL,
    member TEXT NOT NULL
);
CREATE INDEX impl_member_key ON impl_member (analysis_key);
CREATE INDEX impl_member_lookup ON impl_member (type_name, analysis_key);
CREATE TABLE used_name (
    analysis_key BLOB NOT NULL REFERENCES analysis (key) ON DELETE CASCADE,
    name TEXT NOT NULL
);
CREATE INDEX used_name_key ON used_name (analysis_key, name);
CREATE INDEX used_name_lookup ON used_name (name, analysis_key);
CREATE TABLE projection (
    analysis_key BLOB NOT NULL REFERENCES analysis (key) ON DELETE CASCADE,
    projection INTEGER NOT NULL,
    revision INTEGER NOT NULL,
    generation INTEGER NOT NULL,
    cardinality INTEGER NOT NULL,
    digest BLOB NOT NULL,
    PRIMARY KEY (analysis_key, projection)
) WITHOUT ROWID;
CREATE TRIGGER declared_name_insert AFTER INSERT ON declared_name BEGIN DELETE FROM projection WHERE analysis_key = NEW.analysis_key AND projection = 1; END;
CREATE TRIGGER declared_name_update AFTER UPDATE ON declared_name BEGIN DELETE FROM projection WHERE analysis_key IN (OLD.analysis_key, NEW.analysis_key) AND projection = 1; END;
CREATE TRIGGER declared_name_delete AFTER DELETE ON declared_name BEGIN DELETE FROM projection WHERE analysis_key = OLD.analysis_key AND projection = 1; END;
CREATE TRIGGER import_name_insert AFTER INSERT ON import_name BEGIN DELETE FROM projection WHERE analysis_key = NEW.analysis_key AND projection = 2; END;
CREATE TRIGGER import_name_update AFTER UPDATE ON import_name BEGIN DELETE FROM projection WHERE analysis_key IN (OLD.analysis_key, NEW.analysis_key) AND projection = 2; END;
CREATE TRIGGER import_name_delete AFTER DELETE ON import_name BEGIN DELETE FROM projection WHERE analysis_key = OLD.analysis_key AND projection = 2; END;
CREATE TRIGGER export_name_insert AFTER INSERT ON export_name BEGIN DELETE FROM projection WHERE analysis_key = NEW.analysis_key AND projection = 3; END;
CREATE TRIGGER export_name_update AFTER UPDATE ON export_name BEGIN DELETE FROM projection WHERE analysis_key IN (OLD.analysis_key, NEW.analysis_key) AND projection = 3; END;
CREATE TRIGGER export_name_delete AFTER DELETE ON export_name BEGIN DELETE FROM projection WHERE analysis_key = OLD.analysis_key AND projection = 3; END;
CREATE TRIGGER impl_member_insert AFTER INSERT ON impl_member BEGIN DELETE FROM projection WHERE analysis_key = NEW.analysis_key AND projection = 4; END;
CREATE TRIGGER impl_member_update AFTER UPDATE ON impl_member BEGIN DELETE FROM projection WHERE analysis_key IN (OLD.analysis_key, NEW.analysis_key) AND projection = 4; END;
CREATE TRIGGER impl_member_delete AFTER DELETE ON impl_member BEGIN DELETE FROM projection WHERE analysis_key = OLD.analysis_key AND projection = 4; END;
CREATE TRIGGER used_name_insert AFTER INSERT ON used_name BEGIN DELETE FROM projection WHERE analysis_key = NEW.analysis_key AND projection = 5; END;
CREATE TRIGGER used_name_update AFTER UPDATE ON used_name BEGIN DELETE FROM projection WHERE analysis_key IN (OLD.analysis_key, NEW.analysis_key) AND projection = 5; END;
CREATE TRIGGER used_name_delete AFTER DELETE ON used_name BEGIN DELETE FROM projection WHERE analysis_key = OLD.analysis_key AND projection = 5; END;
```

### Index block

```sql
CREATE TABLE index_identity (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    database_uuid BLOB NOT NULL CHECK (length(database_uuid) = 16),
    next_capture_id INTEGER NOT NULL CHECK (next_capture_id >= 1)
) STRICT;
CREATE TABLE capability_profile (
    profile_id INTEGER PRIMARY KEY,
    digest BLOB NOT NULL UNIQUE CHECK (length(digest) = 32),
    description TEXT NOT NULL
) STRICT;
CREATE TABLE checkout (
    checkout_id INTEGER PRIMARY KEY,
    root_key BLOB NOT NULL UNIQUE CHECK (length(root_key) >= 2 AND substr(root_key, 1, 1) IN (x'00', x'01')),
    namespace BLOB NOT NULL UNIQUE CHECK (length(namespace) = 16),
    last_use INTEGER NOT NULL CHECK (last_use >= 0)
) STRICT;
CREATE TABLE scope (
    scope_id INTEGER PRIMARY KEY,
    checkout_id INTEGER NOT NULL REFERENCES checkout ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('package', 'area', 'residual', 'checkout')),
    root_key BLOB NOT NULL CHECK (length(root_key) >= 1 AND substr(root_key, 1, 1) IN (x'00', x'01')),
    area_scope_id INTEGER REFERENCES scope,
    invalidation_serial INTEGER NOT NULL DEFAULT 0 CHECK (invalidation_serial >= 0),
    last_use INTEGER NOT NULL CHECK (last_use >= 0),
    UNIQUE (checkout_id, kind, root_key)
) STRICT;
CREATE TABLE capture (
    capture_id INTEGER PRIMARY KEY,
    scope_id INTEGER NOT NULL REFERENCES scope,
    family TEXT NOT NULL CHECK (family IN ('declarations', 'links')),
    profile_id INTEGER NOT NULL REFERENCES capability_profile,
    revision INTEGER NOT NULL CHECK (revision >= 1),
    state TEXT NOT NULL CHECK (state IN ('staging', 'published', 'retired', 'superseded', 'invalidated', 'evicted')),
    inventory TEXT NOT NULL CHECK (inventory IN ('pending', 'complete', 'incomplete')),
    claim BLOB CHECK (claim IS NULL OR length(claim) = 16),
    claimed_at INTEGER NOT NULL,
    progress_at INTEGER NOT NULL,
    base_head_serial INTEGER NOT NULL CHECK (base_head_serial >= 0),
    base_invalidation_serial INTEGER NOT NULL CHECK (base_invalidation_serial >= 0),
    observation BLOB NOT NULL CHECK (length(observation) = 32),
    declarations_capture_id INTEGER REFERENCES capture,
    published_batches INTEGER NOT NULL DEFAULT 0 CHECK (published_batches >= 0),
    observed_at INTEGER NOT NULL,
    published_at INTEGER,
    last_use INTEGER NOT NULL CHECK (last_use >= 0),
    UNIQUE (capture_id, profile_id, revision),
    CHECK ((family = 'links') = (declarations_capture_id IS NOT NULL)),
    CHECK ((state = 'staging') = (claim IS NOT NULL)),
    CHECK ((state IN ('published', 'retired')) = (published_at IS NOT NULL) OR state IN ('invalidated', 'evicted'))
) STRICT;
CREATE UNIQUE INDEX capture_one_staging ON capture (scope_id, family, profile_id) WHERE state = 'staging';
CREATE INDEX capture_eviction ON capture (state, last_use, capture_id);
CREATE INDEX capture_pinned ON capture (declarations_capture_id) WHERE declarations_capture_id IS NOT NULL;
CREATE TABLE scope_head (
    scope_id INTEGER NOT NULL REFERENCES scope ON DELETE CASCADE,
    family TEXT NOT NULL CHECK (family IN ('declarations', 'links')),
    profile_id INTEGER NOT NULL REFERENCES capability_profile,
    head_capture_id INTEGER REFERENCES capture,
    advisory_capture_id INTEGER REFERENCES capture,
    head_serial INTEGER NOT NULL DEFAULT 0 CHECK (head_serial >= 0),
    PRIMARY KEY (scope_id, family, profile_id),
    CHECK (head_capture_id IS NULL OR advisory_capture_id IS NULL)
) STRICT, WITHOUT ROWID;
CREATE INDEX scope_head_capture ON scope_head (head_capture_id) WHERE head_capture_id IS NOT NULL;
CREATE TABLE capture_scope (
    capture_id INTEGER NOT NULL REFERENCES capture ON DELETE CASCADE,
    member_scope_id INTEGER NOT NULL REFERENCES scope,
    witnessed_capture_id INTEGER REFERENCES capture,
    witnessed_head_serial INTEGER NOT NULL CHECK (witnessed_head_serial >= 0),
    PRIMARY KEY (capture_id, member_scope_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX capture_scope_witnessed ON capture_scope (witnessed_capture_id, capture_id) WHERE witnessed_capture_id IS NOT NULL;
CREATE TABLE capture_input (
    capture_id INTEGER NOT NULL REFERENCES capture ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('source', 'config', 'ignore', 'listing', 'probe')),
    anchor TEXT NOT NULL CHECK (anchor IN ('checkout', 'absolute')),
    path_key BLOB NOT NULL CHECK (length(path_key) >= 1 AND substr(path_key, 1, 1) IN (x'00', x'01')),
    state TEXT NOT NULL CHECK (state IN ('present', 'absent', 'inaccessible')),
    digest BLOB CHECK (digest IS NULL OR length(digest) = 32),
    PRIMARY KEY (capture_id, kind, anchor, path_key),
    CHECK ((state = 'present') = (digest IS NOT NULL))
) STRICT, WITHOUT ROWID;
CREATE INDEX capture_input_path ON capture_input (path_key, anchor, capture_id);
CREATE TABLE file_version (
    file_version_id INTEGER PRIMARY KEY,
    scope_id INTEGER NOT NULL REFERENCES scope,
    path_key BLOB NOT NULL CHECK (length(path_key) >= 2 AND substr(path_key, 1, 1) IN (x'00', x'01')),
    version_key BLOB NOT NULL CHECK (length(version_key) = 32),
    analysis_key BLOB REFERENCES analysis (key) CHECK (analysis_key IS NULL OR length(analysis_key) = 32),
    fact_revision INTEGER CHECK (fact_revision IS NULL OR fact_revision >= 1),
    portable TEXT,
    display TEXT NOT NULL,
    read_state TEXT NOT NULL CHECK (read_state IN ('analyzed', 'unsupported', 'unanalyzable', 'inaccessible', 'evicted')),
    first_capture_id INTEGER NOT NULL,
    UNIQUE (scope_id, path_key, version_key),
    UNIQUE (file_version_id, scope_id),
    CHECK ((read_state = 'analyzed') = (analysis_key IS NOT NULL)),
    CHECK ((analysis_key IS NULL) = (fact_revision IS NULL) OR read_state = 'evicted')
) STRICT;
CREATE INDEX file_version_analysis ON file_version (analysis_key) WHERE analysis_key IS NOT NULL;
CREATE TABLE capture_file (
    capture_id INTEGER NOT NULL REFERENCES capture ON DELETE CASCADE,
    file_version_id INTEGER NOT NULL REFERENCES file_version,
    placement BLOB CHECK (placement IS NULL OR length(placement) = 32),
    batch INTEGER NOT NULL CHECK (batch >= 0),
    PRIMARY KEY (capture_id, file_version_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX capture_file_version ON capture_file (file_version_id, capture_id);
CREATE TABLE symbol_fact (
    analysis_key BLOB NOT NULL REFERENCES analysis (key) ON DELETE CASCADE CHECK (length(analysis_key) = 32),
    revision INTEGER NOT NULL CHECK (revision >= 1),
    kind INTEGER NOT NULL CHECK (kind BETWEEN 0 AND 255),
    qualified_name TEXT NOT NULL CHECK (length(qualified_name) >= 1),
    ordinal INTEGER NOT NULL CHECK (ordinal >= 0),
    name TEXT NOT NULL CHECK (length(name) >= 1),
    authored_struct INTEGER NOT NULL CHECK (authored_struct IN (0, 1)),
    docblocked INTEGER CHECK (docblocked IN (0, 1)),
    commented INTEGER CHECK (commented IN (0, 1)),
    local INTEGER NOT NULL CHECK (local IN (0, 1)),
    start_byte INTEGER NOT NULL CHECK (start_byte >= 0),
    end_byte INTEGER NOT NULL CHECK (end_byte >= start_byte),
    start_line INTEGER NOT NULL CHECK (start_line >= 0),
    start_column INTEGER NOT NULL CHECK (start_column >= 0),
    end_line INTEGER NOT NULL CHECK (end_line >= start_line),
    end_column INTEGER NOT NULL CHECK (end_column >= 0),
    PRIMARY KEY (analysis_key, revision, kind, qualified_name, ordinal)
) STRICT, WITHOUT ROWID;
CREATE TABLE symbol_fact_marker (
    analysis_key BLOB NOT NULL REFERENCES analysis (key) ON DELETE CASCADE CHECK (length(analysis_key) = 32),
    revision INTEGER NOT NULL CHECK (revision >= 1),
    generation INTEGER NOT NULL,
    cardinality INTEGER NOT NULL CHECK (cardinality >= 0),
    digest BLOB NOT NULL CHECK (length(digest) = 32),
    PRIMARY KEY (analysis_key, revision)
) STRICT, WITHOUT ROWID;
CREATE TABLE symbol_instance (
    instance_id INTEGER PRIMARY KEY,
    file_version_id INTEGER NOT NULL,
    scope_id INTEGER NOT NULL,
    kind INTEGER NOT NULL CHECK (kind BETWEEN 0 AND 255),
    qualified_name TEXT NOT NULL CHECK (length(qualified_name) >= 1),
    ordinal INTEGER NOT NULL CHECK (ordinal >= 0),
    symbol_id BLOB NOT NULL CHECK (length(symbol_id) = 32),
    FOREIGN KEY (file_version_id, scope_id) REFERENCES file_version (file_version_id, scope_id),
    UNIQUE (file_version_id, kind, qualified_name, ordinal)
) STRICT;
CREATE INDEX symbol_instance_qualified ON symbol_instance (scope_id, qualified_name, file_version_id);
CREATE INDEX symbol_instance_kind ON symbol_instance (scope_id, kind, file_version_id);
CREATE TABLE public_name (
    capture_id INTEGER NOT NULL REFERENCES capture ON DELETE CASCADE,
    spelling TEXT NOT NULL CHECK (length(spelling) >= 1),
    instance_id INTEGER NOT NULL,
    alias INTEGER NOT NULL CHECK (alias IN (0, 1)),
    preference INTEGER NOT NULL CHECK (preference >= 0),
    PRIMARY KEY (capture_id, spelling, instance_id)
) STRICT, WITHOUT ROWID;
CREATE TABLE public_route_step (
    capture_id INTEGER NOT NULL,
    spelling TEXT NOT NULL,
    instance_id INTEGER NOT NULL,
    ordinal INTEGER NOT NULL CHECK (ordinal >= 0),
    kind INTEGER NOT NULL CHECK (kind BETWEEN 0 AND 255),
    file_version_id INTEGER NOT NULL,
    placement BLOB CHECK (placement IS NULL OR length(placement) = 32),
    line INTEGER NOT NULL CHECK (line >= 0),
    PRIMARY KEY (capture_id, spelling, instance_id, ordinal),
    FOREIGN KEY (capture_id, spelling, instance_id) REFERENCES public_name ON DELETE CASCADE
) STRICT, WITHOUT ROWID;
CREATE TABLE public_suggestion (
    capture_id INTEGER NOT NULL REFERENCES capture ON DELETE CASCADE,
    rank INTEGER NOT NULL CHECK (rank BETWEEN 0 AND 4999),
    spelling TEXT NOT NULL CHECK (length(spelling) >= 1),
    instance_id INTEGER NOT NULL,
    PRIMARY KEY (capture_id, rank),
    UNIQUE (capture_id, spelling)
) STRICT, WITHOUT ROWID;
CREATE TABLE reference_site (
    site_id INTEGER PRIMARY KEY,
    capture_id INTEGER NOT NULL REFERENCES capture ON DELETE CASCADE,
    kind INTEGER NOT NULL CHECK (kind BETWEEN 0 AND 3),
    tier INTEGER NOT NULL CHECK (tier IN (0, 1)),
    target_instance_id INTEGER NOT NULL,
    owner_instance_id INTEGER,
    source_file_version_id INTEGER NOT NULL,
    source_placement BLOB CHECK (source_placement IS NULL OR length(source_placement) = 32),
    target_placement BLOB CHECK (target_placement IS NULL OR length(target_placement) = 32),
    region_start INTEGER NOT NULL CHECK (region_start >= 0),
    start_byte INTEGER NOT NULL CHECK (start_byte >= 0),
    end_byte INTEGER NOT NULL CHECK (end_byte >= start_byte),
    line INTEGER NOT NULL CHECK (line >= 0),
    column INTEGER NOT NULL CHECK (column >= 0),
    written TEXT NOT NULL
) STRICT;
CREATE INDEX reference_site_target ON reference_site (capture_id, target_instance_id, owner_instance_id);
CREATE INDEX reference_site_owner ON reference_site (capture_id, owner_instance_id, target_instance_id) WHERE owner_instance_id IS NOT NULL;
CREATE INDEX reference_site_source ON reference_site (capture_id, source_file_version_id);
CREATE TABLE reference_route_step (
    site_id INTEGER NOT NULL REFERENCES reference_site ON DELETE CASCADE,
    ordinal INTEGER NOT NULL CHECK (ordinal >= 0),
    kind INTEGER NOT NULL CHECK (kind BETWEEN 0 AND 255),
    file_version_id INTEGER NOT NULL,
    placement BLOB CHECK (placement IS NULL OR length(placement) = 32),
    start_byte INTEGER NOT NULL CHECK (start_byte >= 0),
    line INTEGER NOT NULL CHECK (line >= 0),
    PRIMARY KEY (site_id, ordinal)
) STRICT, WITHOUT ROWID;
CREATE TABLE index_coverage (
    capture_id INTEGER NOT NULL,
    family TEXT NOT NULL CHECK (family IN ('declarations', 'public', 'suggestions', 'call', 'usage', 'implements', 'extends')),
    profile_id INTEGER NOT NULL,
    revision INTEGER NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('complete', 'partial')),
    files INTEGER NOT NULL CHECK (files >= 0),
    rows INTEGER NOT NULL CHECK (rows >= 0),
    limits INTEGER NOT NULL CHECK (limits >= 0),
    written_at INTEGER NOT NULL,
    PRIMARY KEY (capture_id, family),
    FOREIGN KEY (capture_id, profile_id, revision) REFERENCES capture (capture_id, profile_id, revision) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;
CREATE TABLE coverage_limit (
    capture_id INTEGER NOT NULL REFERENCES capture ON DELETE CASCADE,
    family TEXT NOT NULL CHECK (family IN ('declarations', 'public', 'suggestions', 'call', 'usage', 'implements', 'extends')),
    ordinal INTEGER NOT NULL CHECK (ordinal >= 0),
    reason TEXT NOT NULL CHECK (reason IN ('missing-inventory', 'invalidated-inputs', 'inaccessible', 'unsupported-language', 'unsupported-construct', 'opaque-macro', 'conditional-route', 'unfollowed-reexport', 'configuration', 'name-only')),
    file_version_id INTEGER,
    path_key BLOB CHECK (path_key IS NULL OR (length(path_key) >= 1 AND substr(path_key, 1, 1) IN (x'00', x'01'))),
    detail TEXT,
    PRIMARY KEY (capture_id, family, ordinal)
) STRICT, WITHOUT ROWID;
CREATE TABLE candidate_result (
    candidate_id INTEGER PRIMARY KEY,
    checkout_id INTEGER NOT NULL REFERENCES checkout ON DELETE CASCADE,
    query_digest BLOB NOT NULL CHECK (length(query_digest) = 32),
    input_digest BLOB NOT NULL CHECK (length(input_digest) = 32),
    profile_id INTEGER NOT NULL REFERENCES capability_profile,
    revision INTEGER NOT NULL CHECK (revision >= 1),
    declarations_capture_id INTEGER NOT NULL REFERENCES capture,
    families INTEGER NOT NULL CHECK (families BETWEEN 1 AND 15),
    evidence_revision INTEGER NOT NULL CHECK (evidence_revision >= 1),
    support_digest BLOB NOT NULL CHECK (length(support_digest) = 32),
    state TEXT NOT NULL CHECK (state IN ('staging', 'complete')),
    coverage TEXT NOT NULL CHECK (coverage IN ('complete', 'partial')),
    rows INTEGER NOT NULL CHECK (rows BETWEEN 0 AND 4096),
    created_at INTEGER NOT NULL,
    last_use INTEGER NOT NULL CHECK (last_use >= 0),
    UNIQUE (checkout_id, query_digest, input_digest, profile_id, revision)
) STRICT;
CREATE INDEX candidate_result_lru ON candidate_result (checkout_id, last_use, candidate_id);
CREATE INDEX candidate_result_declarations ON candidate_result (declarations_capture_id);
CREATE TABLE candidate_match (
    candidate_id INTEGER NOT NULL REFERENCES candidate_result ON DELETE CASCADE,
    ordinal INTEGER NOT NULL CHECK (ordinal BETWEEN 0 AND 4095),
    row_kind TEXT NOT NULL CHECK (row_kind IN ('match', 'evidence', 'limit')),
    instance_id INTEGER,
    related_instance_id INTEGER,
    evidence_kind INTEGER CHECK (evidence_kind BETWEEN 0 AND 3),
    tier INTEGER CHECK (tier IN (0, 1)),
    source_file_version_id INTEGER,
    start_byte INTEGER CHECK (start_byte >= 0),
    end_byte INTEGER CHECK (end_byte >= start_byte),
    reason TEXT CHECK (reason IN ('missing-inventory', 'invalidated-inputs', 'inaccessible', 'unsupported-language', 'unsupported-construct', 'opaque-macro', 'conditional-route', 'unfollowed-reexport', 'configuration', 'name-only')),
    detail TEXT,
    PRIMARY KEY (candidate_id, ordinal),
    CHECK (row_kind <> 'match' OR (instance_id IS NOT NULL AND evidence_kind IS NULL AND reason IS NULL)),
    CHECK (row_kind <> 'evidence' OR (instance_id IS NOT NULL AND evidence_kind IS NOT NULL AND tier IS NOT NULL AND source_file_version_id IS NOT NULL AND start_byte IS NOT NULL AND end_byte IS NOT NULL AND reason IS NULL)),
    CHECK (row_kind <> 'limit' OR (reason IS NOT NULL AND instance_id IS NULL AND evidence_kind IS NULL))
) STRICT, WITHOUT ROWID;

CREATE TRIGGER symbol_fact_insert AFTER INSERT ON symbol_fact BEGIN
    DELETE FROM symbol_fact_marker WHERE analysis_key = NEW.analysis_key AND revision = NEW.revision; END;
CREATE TRIGGER symbol_fact_update AFTER UPDATE ON symbol_fact BEGIN
    DELETE FROM symbol_fact_marker WHERE (analysis_key = OLD.analysis_key AND revision = OLD.revision)
        OR (analysis_key = NEW.analysis_key AND revision = NEW.revision); END;
CREATE TRIGGER symbol_fact_delete AFTER DELETE ON symbol_fact BEGIN
    DELETE FROM symbol_fact_marker WHERE analysis_key = OLD.analysis_key AND revision = OLD.revision; END;

CREATE TRIGGER symbol_instance_insert AFTER INSERT ON symbol_instance BEGIN
    DELETE FROM index_coverage WHERE capture_id IN
        (SELECT capture_id FROM capture_file WHERE file_version_id = NEW.file_version_id); END;
CREATE TRIGGER symbol_instance_update AFTER UPDATE ON symbol_instance BEGIN
    DELETE FROM index_coverage WHERE capture_id IN
        (SELECT capture_id FROM capture_file WHERE file_version_id IN (OLD.file_version_id, NEW.file_version_id)); END;
CREATE TRIGGER symbol_instance_delete AFTER DELETE ON symbol_instance BEGIN
    DELETE FROM index_coverage WHERE capture_id IN
        (SELECT capture_id FROM capture_file WHERE file_version_id = OLD.file_version_id); END;

CREATE TRIGGER file_version_update AFTER UPDATE ON file_version BEGIN
    DELETE FROM index_coverage WHERE capture_id IN
        (SELECT capture_id FROM capture_file WHERE file_version_id IN (OLD.file_version_id, NEW.file_version_id)); END;
CREATE TRIGGER file_version_delete AFTER DELETE ON file_version BEGIN
    DELETE FROM index_coverage WHERE capture_id IN
        (SELECT capture_id FROM capture_file WHERE file_version_id = OLD.file_version_id); END;

CREATE TRIGGER capture_file_insert AFTER INSERT ON capture_file BEGIN
    DELETE FROM index_coverage WHERE capture_id = NEW.capture_id; END;
CREATE TRIGGER capture_file_update AFTER UPDATE ON capture_file BEGIN
    DELETE FROM index_coverage WHERE capture_id IN (OLD.capture_id, NEW.capture_id); END;
CREATE TRIGGER capture_file_delete AFTER DELETE ON capture_file BEGIN
    DELETE FROM index_coverage WHERE capture_id = OLD.capture_id; END;

CREATE TRIGGER capture_input_insert AFTER INSERT ON capture_input BEGIN
    DELETE FROM index_coverage WHERE capture_id = NEW.capture_id; END;
CREATE TRIGGER capture_input_update AFTER UPDATE ON capture_input BEGIN
    DELETE FROM index_coverage WHERE capture_id IN (OLD.capture_id, NEW.capture_id); END;
CREATE TRIGGER capture_input_delete AFTER DELETE ON capture_input BEGIN
    DELETE FROM index_coverage WHERE capture_id = OLD.capture_id; END;

CREATE TRIGGER capture_scope_insert AFTER INSERT ON capture_scope BEGIN
    DELETE FROM index_coverage WHERE capture_id = NEW.capture_id; END;
CREATE TRIGGER capture_scope_update AFTER UPDATE ON capture_scope BEGIN
    DELETE FROM index_coverage WHERE capture_id IN (OLD.capture_id, NEW.capture_id); END;
CREATE TRIGGER capture_scope_delete AFTER DELETE ON capture_scope BEGIN
    DELETE FROM index_coverage WHERE capture_id = OLD.capture_id; END;

CREATE TRIGGER public_name_insert AFTER INSERT ON public_name BEGIN
    DELETE FROM index_coverage WHERE capture_id = NEW.capture_id AND family IN ('public', 'suggestions'); END;
CREATE TRIGGER public_name_update AFTER UPDATE ON public_name BEGIN
    DELETE FROM index_coverage WHERE capture_id IN (OLD.capture_id, NEW.capture_id) AND family IN ('public', 'suggestions'); END;
CREATE TRIGGER public_name_delete AFTER DELETE ON public_name BEGIN
    DELETE FROM index_coverage WHERE capture_id = OLD.capture_id AND family IN ('public', 'suggestions'); END;

CREATE TRIGGER public_route_step_insert AFTER INSERT ON public_route_step BEGIN
    DELETE FROM index_coverage WHERE capture_id = NEW.capture_id AND family IN ('public', 'suggestions'); END;
CREATE TRIGGER public_route_step_update AFTER UPDATE ON public_route_step BEGIN
    DELETE FROM index_coverage WHERE capture_id IN (OLD.capture_id, NEW.capture_id) AND family IN ('public', 'suggestions'); END;
CREATE TRIGGER public_route_step_delete AFTER DELETE ON public_route_step BEGIN
    DELETE FROM index_coverage WHERE capture_id = OLD.capture_id AND family IN ('public', 'suggestions'); END;

CREATE TRIGGER public_suggestion_insert AFTER INSERT ON public_suggestion BEGIN
    DELETE FROM index_coverage WHERE capture_id = NEW.capture_id AND family = 'suggestions'; END;
CREATE TRIGGER public_suggestion_update AFTER UPDATE ON public_suggestion BEGIN
    DELETE FROM index_coverage WHERE capture_id IN (OLD.capture_id, NEW.capture_id) AND family = 'suggestions'; END;
CREATE TRIGGER public_suggestion_delete AFTER DELETE ON public_suggestion BEGIN
    DELETE FROM index_coverage WHERE capture_id = OLD.capture_id AND family = 'suggestions'; END;

CREATE TRIGGER reference_site_insert AFTER INSERT ON reference_site BEGIN
    DELETE FROM index_coverage WHERE capture_id = NEW.capture_id
        AND family IN ('call', 'usage', 'implements', 'extends'); END;
CREATE TRIGGER reference_site_update AFTER UPDATE ON reference_site BEGIN
    DELETE FROM index_coverage WHERE capture_id IN (OLD.capture_id, NEW.capture_id)
        AND family IN ('call', 'usage', 'implements', 'extends'); END;
CREATE TRIGGER reference_site_delete AFTER DELETE ON reference_site BEGIN
    DELETE FROM index_coverage WHERE capture_id = OLD.capture_id
        AND family IN ('call', 'usage', 'implements', 'extends'); END;

CREATE TRIGGER reference_route_step_insert AFTER INSERT ON reference_route_step BEGIN
    DELETE FROM index_coverage WHERE capture_id = (SELECT capture_id FROM reference_site WHERE site_id = NEW.site_id)
        AND family IN ('call', 'usage', 'implements', 'extends'); END;
CREATE TRIGGER reference_route_step_update AFTER UPDATE ON reference_route_step BEGIN
    DELETE FROM index_coverage WHERE capture_id IN (SELECT capture_id FROM reference_site WHERE site_id IN (OLD.site_id, NEW.site_id))
        AND family IN ('call', 'usage', 'implements', 'extends'); END;
CREATE TRIGGER reference_route_step_delete AFTER DELETE ON reference_route_step BEGIN
    DELETE FROM index_coverage WHERE capture_id = (SELECT capture_id FROM reference_site WHERE site_id = OLD.site_id)
        AND family IN ('call', 'usage', 'implements', 'extends'); END;

CREATE TRIGGER coverage_limit_insert AFTER INSERT ON coverage_limit BEGIN
    DELETE FROM index_coverage WHERE capture_id = NEW.capture_id AND family = NEW.family; END;
CREATE TRIGGER coverage_limit_update AFTER UPDATE ON coverage_limit BEGIN
    DELETE FROM index_coverage WHERE (capture_id = OLD.capture_id AND family = OLD.family)
        OR (capture_id = NEW.capture_id AND family = NEW.family); END;
CREATE TRIGGER coverage_limit_delete AFTER DELETE ON coverage_limit BEGIN
    DELETE FROM index_coverage WHERE capture_id = OLD.capture_id AND family = OLD.family; END;

CREATE TRIGGER capture_withdrawn AFTER UPDATE OF state ON capture
    WHEN NEW.state IN ('superseded', 'invalidated', 'evicted') BEGIN
    DELETE FROM index_coverage WHERE capture_id = NEW.capture_id; END;

CREATE TRIGGER index_coverage_delete AFTER DELETE ON index_coverage BEGIN
    DELETE FROM index_coverage WHERE family = OLD.family AND capture_id IN
        (SELECT capture_id FROM capture_scope WHERE witnessed_capture_id = OLD.capture_id);
    UPDATE candidate_result SET state = 'staging' WHERE state = 'complete' AND OLD.family = 'declarations'
        AND (declarations_capture_id = OLD.capture_id OR declarations_capture_id IN
            (SELECT capture_id FROM capture_scope WHERE witnessed_capture_id = OLD.capture_id)); END;

CREATE TRIGGER candidate_match_insert AFTER INSERT ON candidate_match BEGIN
    UPDATE candidate_result SET state = 'staging' WHERE candidate_id = NEW.candidate_id AND state = 'complete'; END;
CREATE TRIGGER candidate_match_update AFTER UPDATE ON candidate_match BEGIN
    UPDATE candidate_result SET state = 'staging' WHERE candidate_id IN (OLD.candidate_id, NEW.candidate_id) AND state = 'complete'; END;
CREATE TRIGGER candidate_match_delete AFTER DELETE ON candidate_match BEGIN
    UPDATE candidate_result SET state = 'staging' WHERE candidate_id = OLD.candidate_id AND state = 'complete'; END;

CREATE TRIGGER analysis_evict_index BEFORE DELETE ON analysis BEGIN
    UPDATE file_version SET analysis_key = NULL, read_state = 'evicted' WHERE analysis_key = OLD.key; END;
```

### What each table holds

**`index_identity`** is one row: the database UUID and the capture-ID
allocator. It is created with the layout and survives `clear`, so a capture
ID is never reused within one file, and the pair (UUID, capture ID) never
repeats across files. A layout rebuilt at a fresh path gets a new UUID, so a
capture ID remembered from another file cannot be mistaken for one of this
file.

**`capability_profile`** turns the profile digest into a small integer used
by every proof row.

**`checkout`** is keyed by the checkout's native root (`root_key`). Its
`namespace` is a random 16-byte token assigned when the row is created; a
checkout that is evicted and later recreated gets a new namespace, so
anything that remembered the old row (for example an editor's cached scope)
can tell it apart. `last_use` drives eviction of empty checkouts.

**`scope`** is one package, area, residual directory scope, or the whole
checkout, keyed by checkout, kind and checkout-relative root. A package or
residual scope names its owning area in `area_scope_id`; a residual scope
with no area is the checkout-level residual scope (rule 2).
`invalidation_serial` increases whenever an observed change touches any
input recorded for the scope; publication compares it (see
[Publishing declarations](#publishing-declarations)).

**`scope_head`** holds, per scope, family and capability profile, the
published head (`head_capture_id`), the explicitly incomplete advisory
capture shown only while no complete head exists (`advisory_capture_id`),
and `head_serial`, which every head change increments. Publication is a
compare-and-swap on that serial.

**`capture`** is one immutable observation of one scope for one family
(`declarations` or `links`) under one profile and revision. Its life:

```mermaid
stateDiagram-v2
    [*] --> staging: claim (token, base serials)
    staging --> superseded: newer claim of same scope/family/profile
    staging --> published: complete publication (head CAS)
    published --> retired: a newer capture becomes head
    published --> invalidated: eviction visibility step
    retired --> invalidated: eviction visibility step
    superseded --> invalidated: eviction visibility step
    staging --> invalidated: stale claim (no progress for 1 h)
    invalidated --> evicted: last row chunk deleted
    evicted --> [*]: tombstone aged out
```

A partial unique index allows only one `staging` capture per scope, family
and profile, so a newer claim must supersede the older one in the same
transaction. `inventory` records `complete` or explicitly `incomplete`
inventory (an inaccessible directory, a denied or missing configuration),
which also appears as a `missing-inventory` or `inaccessible`
`coverage_limit`. `observation` is the rule-10 fingerprint of everything the
capture read; `base_head_serial` and `base_invalidation_serial` are the
serials observed at claim. A `links` capture names the declarations capture
its endpoints come from (`declarations_capture_id`), so links can never be
combined with another version of either endpoint. `evicted` rows are small
tombstones, so `hug index query --at ID` can say "evicted" instead of
"unknown".

**`capture_scope`** lists, for an area or checkout capture, every member
scope the area inventory recorded and the member capture it witnessed
(`NULL` when that member had no published head). Area captures copy no rows:
a read of an area reads its witnessed member captures.

**`capture_input`** records every input the capture observed, keyed by kind
(`source`, `config`, `ignore`, `listing`, `probe`), anchor and path, with
the content or listing digest, or the absent or inaccessible state. Its
`path_key` index finds every capture that read a path when the editor or a
foreground check observes a change.

**`file_version`** is one immutable version of one path in one scope:
`version_key` is the analysis key for an analyzed file (its bytes plus every
extraction input), and otherwise the canonical digest of the bytes, language
and read state; `analysis_key` points at the layout-1 analysis,
`fact_revision` names the fact projection its instances were built from,
and `read_state` says whether the file was analyzed or why not. Unchanged
files keep their `file_version` across captures; only the membership row in
`capture_file` is new. When the analysis is evicted, the version stays as a
recorded path with `read_state = 'evicted'` and no trusted facts.

**`capture_file`** is capture membership plus the file's placement in that
capture (the module-route digest that rule 7 needs, separate from the
source version), and the staging batch that wrote it.

**`symbol_fact`** stores, once per analysis and fact revision, each
declaration's locator (`kind`, `qualified_name`, `ordinal`), simple name,
`authored_struct`, `docblocked`, `commented` (`NULL` = unknown, matching
neither Boolean), `local`, and span. It has no secondary index; see
[Lookups](#lookups-and-their-plans) for why the trial's 53 MB of name and
flags indexes are gone. **`symbol_fact_marker`** is its completion marker,
deleted by trigger on any fact change and written after the facts, like
layout 1's `projection`. A writer skips fact staging for an analysis whose
marker exists at its revision.

**`symbol_instance`** is a declaration at a path: file version plus locator,
the public `SymbolId` (non-unique by design; joins use the native file and
locator key), and a copy of the scope so the name and kind indexes can
start at the scope. The composite foreign key on
`(file_version_id, scope_id)` keeps that copy consistent.

**`public_name`** and **`public_route_step`** hold each exposed spelling of a
package's public interface and the ordered route that proves it, with the
file version and placement of every step so a reader can re-check
admission of every supporting input (rule 9). **`public_suggestion`** is
the ranked suggestion projection: at most 5,000 rows, unique by spelling.

**`reference_site`** and **`reference_route_step`** are the dormant link
tables. A site keeps its evidence source version (`source_file_version_id`)
separate from its endpoint versions (the owner and target instances, each
bound to its own file version) and from the placements of both ends.

**`index_coverage`** is the completion marker of one family of one capture,
carrying the profile and revision (constrained to equal the capture's), the
state (`complete` or `partial`), counts and the number of typed limits.
**`coverage_limit`** holds those typed limits relationally.

**`candidate_result`** and **`candidate_match`** are the retained on-demand
relationship answers described above. A `candidate_match` row is a matched
declaration (`match`), one piece of supporting evidence (`evidence`), or a
typed limit (`limit`), each shape enforced by `CHECK`.

### Invalidation triggers

Every trigger follows the layout-1 rule: **any write to rows a marker vouches
for deletes the marker; a marker survives only when the writer inserts it
after those rows in the same transaction.**

| A write to | Deletes |
| --- | --- |
| `symbol_fact` | that analysis's `symbol_fact_marker` at that revision |
| `symbol_instance`, `file_version` (update, delete) | every `index_coverage` row of every capture whose membership includes that file version |
| `capture_file`, `capture_input`, `capture_scope` | every `index_coverage` row of that capture |
| `public_name`, `public_route_step` | that capture's `public` and `suggestions` markers |
| `public_suggestion` | that capture's `suggestions` marker |
| `reference_site`, `reference_route_step` | that capture's link-family markers |
| `coverage_limit` | the marker of that capture and family |
| `capture.state` → `superseded`, `invalidated`, `evicted` | every marker of that capture |
| `index_coverage` (delete) | the same family's marker of every area or checkout capture that witnessed it, and marks dependent `candidate_result` rows `staging` (untrusted) |
| `candidate_match` | marks its `candidate_result` `staging` |
| `analysis` (before delete) | sets its file versions to `evicted`, which (through the rows above) withdraws every marker that relied on it; its facts and fact marker go by `ON DELETE CASCADE` |

The scratch run confirmed each row of this table, including that deleting
one analysis used by a published capture took 2.8 ms and withdrew the
capture's three markers, the area capture that witnessed it, and a
candidate result that depended on it, while a retired capture that did not
contain that file kept its markers.

## Upgrading from layout 1

The upgrade happens in the first updated writer that opens a layout-1 file
(the refresh entry or an ordinary cached report). Readers never upgrade:
a read-only index open leaves a missing database absent and reports a
layout-1 database as pending.

```mermaid
flowchart TD
    A[Read-only, no-create, zero-timeout open] --> B{application_id, user_version}
    B -- "foreign id" --> R1[Typed refusal: foreign, file untouched, uncached path]
    B -- "unknown layout" --> R2[Typed refusal: unknown layout, untouched, uncached]
    B -- "2" --> L2[Verify layout-2 schema, use it]
    B -- "1" --> C[Close, open no-create read-write, zero timeout]
    C --> D[PRAGMA locking_mode=EXCLUSIVE, read back]
    D --> E[BEGIN EXCLUSIVE, re-read header]
    E -- busy --> F[Leave layout 1 untouched, this request runs uncached]
    E --> G{Exact layout-1 schema and integrity_check ok?}
    G -- no --> R3[ROLLBACK, typed refusal: damaged layout, untouched]
    G -- yes --> H[Drop file and package, create index block, identity row, user_version 2]
    H -- any error --> I[ROLLBACK: still layout 1, uncached this request]
    H --> J[COMMIT: layout 2]
```

Step by step:

1. **Inspect read-only.** Open with `SQLITE_OPEN_READ_ONLY` (never
   `CREATE`) and a zero busy timeout; read `application_id` and
   `user_version`. A foreign application ID or an unknown layout returns the
   typed cache refusal and the file is never opened for writing. An absent
   or zero-length file is not upgraded; it is initialized directly as
   layout 2.
2. **Take exclusive pager access.** Close, reopen no-create read-write with a
   zero timeout, disable close-time and automatic checkpoints, set
   `PRAGMA locking_mode=EXCLUSIVE` and read it back before the first read,
   then `BEGIN EXCLUSIVE`. This is the eviction design's verified sequence:
   `BEGIN EXCLUSIVE` alone does not exclude WAL readers. The scratch run
   confirmed that both an open read transaction **and an idle open normal
   connection** make this step report busy.
3. **Verify.** Re-read the header inside the transaction, compare the ordered
   non-internal `sqlite_schema` tuples (type, name, table, SQL) with
   `schema_sql()` generated in memory, and run `PRAGMA integrity_check`.
   A mismatch is a damaged recognized layout: roll back, return the typed
   refusal, change nothing.
4. **Upgrade in the same transaction**, then commit:

```sql
-- Inside the BEGIN EXCLUSIVE transaction of step 2, after step 3 verified the file.
DROP TABLE file;
DROP TABLE package;
-- Then the index block above, verbatim.
INSERT INTO index_identity (singleton, database_uuid, next_capture_id) VALUES (1, :uuid, 1);
PRAGMA user_version = 2;
COMMIT;
```

`analysis`, `section`, the five name indexes, `projection`, their triggers,
`meta` (including the maintenance rows) and every `last_used` value are
untouched; the scratch run compared counts, payload bytes, the `last_used`
sum and `meta` before and after, and the migrated `sqlite_schema` equals a
fresh layout-2 schema compared by name. The dropped mapping tables leave
free pages; the upgrade does not compact (existing files keep their
auto-vacuum mode until explicit `prune` or `clear` compaction, as in the
eviction design).

| Failure | Result |
| --- | --- |
| Busy at step 2 or 3 (any other connection open) | Layout 1 untouched (checked by file hash in the scratch run); the request runs uncached; the next writer tries again |
| Damaged layout-1 schema or failed integrity check | Typed refusal, untouched; ordinary reports use the uncached path |
| Error during step 4 (disk full, crash, injected failure) | Rolled back as one transaction; the file is still a verified layout 1 (checked in the scratch run with a failure injected after the first `CREATE`) |
| Foreign or unknown header | Typed refusal at the read API; untouched |

**Old binaries.** A layout-1 binary opening a layout-2 file fails
`check_identity` with `unknown Tree Hugger database layout 2` before any
write, `clear` or `dump`, and its reports run uncached. Nothing it does can
modify the file.

**`cache dump`** uses a dual-layout read-only probe: read-only, no-create
open; accept `user_version` 1 or 2 after verifying that layout's exact
schema; read `analysis` and `section`, which are identical in both layouts.
It never upgrades.

**`clear` and `prune`** verify and maintain whichever layout they find and
never upgrade: layout 1 with the eviction design's rules (including its
`file` anti-join), layout 2 with the rules in
[Locks, maintenance and recovery](#locks-maintenance-and-recovery).

**Rollback.** Point `TREE_HUGGER_DB` at a fresh path; the old tools create a
layout-1 cache there. Keep the layout-2 file for returning to the new tools.
There is no downgrade migration; the author approved a cold restart and
temporary uncached operation.

## Write transactions

Every write below runs in one `BEGIN IMMEDIATE` transaction on the
ordinary writer connection. Parameters are named `:name`. Each block was
executed in the scratch run.

### Claiming a capture

```sql
-- Supersede any earlier staging claim of the same scope, family and profile.
UPDATE capture SET state = 'superseded', claim = NULL
WHERE scope_id = :scope AND family = :family AND profile_id = :profile AND state = 'staging';
-- The head row exists before the first publication of this profile.
INSERT INTO scope_head (scope_id, family, profile_id) VALUES (:scope, :family, :profile)
ON CONFLICT (scope_id, family, profile_id) DO NOTHING;
-- Allocate the capture ID and open the claim, recording the serials it observed.
INSERT INTO capture (capture_id, scope_id, family, profile_id, revision, state, inventory, claim,
                     claimed_at, progress_at, base_head_serial, base_invalidation_serial,
                     observation, declarations_capture_id, observed_at, last_use)
SELECT i.next_capture_id, :scope, :family, :profile, :revision, 'staging', 'pending', :claim,
       :now, :now, h.head_serial, s.invalidation_serial, :observation, NULL, :now, :now
FROM index_identity AS i, scope_head AS h, scope AS s
WHERE i.singleton = 1 AND h.scope_id = :scope AND h.family = :family
  AND h.profile_id = :profile AND s.scope_id = :scope;
UPDATE index_identity SET next_capture_id = next_capture_id + 1 WHERE singleton = 1
RETURNING next_capture_id - 1;
```

A `links` claim also sets `declarations_capture_id` to the declarations head
it resolves against. The claim token is 16 random bytes; the capture ID is
returned to the caller with the database UUID.

### Staging declarations

Declarations are staged in transactions of at most 32 files, root files
first, the order the trial measured (first useful names after 484 ms). Each
transaction first proves the claim is still live:

```sql
-- The claim is still live; no row means superseded or cleared: ROLLBACK and stop.
SELECT 1 FROM capture WHERE capture_id = :capture AND state = 'staging' AND claim = :claim;
-- Facts once per (analysis, fact revision); skipped entirely while a marker exists.
INSERT INTO symbol_fact (analysis_key, revision, kind, qualified_name, ordinal, name,
                         authored_struct, docblocked, commented, local, start_byte, end_byte,
                         start_line, start_column, end_line, end_column)
VALUES (:analysis, :fact_revision, :kind, :qualified, :ordinal, :name, :authored_struct,
        :docblocked, :commented, :local, :start_byte, :end_byte, :start_line, :start_column,
        :end_line, :end_column)
ON CONFLICT DO NOTHING;
-- The fact marker last, after every fact row of that analysis.
INSERT INTO symbol_fact_marker (analysis_key, revision, generation, cardinality, digest)
VALUES (:analysis, :fact_revision, :generation, :cardinality, :fact_digest)
ON CONFLICT (analysis_key, revision) DO UPDATE SET generation = excluded.generation,
    cardinality = excluded.cardinality, digest = excluded.digest;
-- The immutable file version; an unchanged file reuses the existing row.
INSERT INTO file_version (scope_id, path_key, version_key, analysis_key, fact_revision,
                          portable, display, read_state, first_capture_id)
VALUES (:scope, :path, :version, :analysis, :fact_revision, :portable, :display, 'analyzed', :capture)
ON CONFLICT (scope_id, path_key, version_key) DO NOTHING;
-- Instances only when the statement above inserted (changes() = 1).
INSERT INTO symbol_instance (file_version_id, scope_id, kind, qualified_name, ordinal, symbol_id)
SELECT file_version_id, :scope, :kind, :qualified, :ordinal, :symbol_id FROM file_version
WHERE scope_id = :scope AND path_key = :path AND version_key = :version;
-- Membership, placement and the observed source input.
INSERT INTO capture_file (capture_id, file_version_id, placement, batch)
SELECT :capture, file_version_id, :placement, :batch FROM file_version
WHERE scope_id = :scope AND path_key = :path AND version_key = :version;
INSERT INTO capture_input (capture_id, kind, anchor, path_key, state, digest)
VALUES (:capture, 'source', 'checkout', :path, 'present', :source_digest);
-- Progress doubles as the heartbeat that recovery reads.
UPDATE capture SET progress_at = :now WHERE capture_id = :capture;
```

The statements in the middle repeat for every declaration and file of the
batch. Fact rows are written only for an analysis whose
`symbol_fact_marker` is absent at this fact revision, and instances only
when the `file_version` insert added a row. A version found in state
`evicted` (same bytes, analysis evicted earlier) is revived in the same
batch with `UPDATE file_version SET analysis_key = :analysis, read_state =
'analyzed' WHERE file_version_id = …`; its instances were kept, and its
facts are restaged. If the claim check returns no row, the writer rolls back and stops:
a newer claim superseded it, or `clear` removed it. Because capture IDs are
never reused, a stale worker can never attach rows to a recreated capture.

Link sites (only if a link kind is ever persisted) are staged the same way
in transactions of at most 4,096 site rows.

### Early advisory batches

While a scope has no complete head, a staging batch can expose what it has
so far to advisory readers (editor suggestions). The batch transaction ends
with:

```sql
-- Appended to a staging batch transaction while the scope has no complete head.
UPDATE scope_head SET advisory_capture_id = :capture
WHERE scope_id = :scope AND family = 'declarations' AND profile_id = :profile AND head_capture_id IS NULL;
UPDATE capture SET published_batches = :batch + 1, progress_at = :now WHERE capture_id = :capture AND claim = :claim;
INSERT INTO index_coverage (capture_id, family, profile_id, revision, state, files, rows, limits, written_at)
VALUES (:capture, 'suggestions', :profile, :revision, 'partial', :files, :rows, 0, :now)
ON CONFLICT (capture_id, family) DO UPDATE SET state = 'partial', files = excluded.files,
    rows = excluded.rows, written_at = excluded.written_at;
```

An advisory reader reads `advisory_capture_id` only when `head_capture_id`
is `NULL`, and only with a `partial` marker present; every committed batch
is a coherent unit because it is one transaction. A complete head is never
replaced by an advisory capture; the last complete snapshot stays the head
until the new one activates.

### Publishing declarations

Before publication, the public names, their routes and the suggestion
projection are staged under the same claim in one transaction (at most
5,000 suggestion rows plus the public names; the claim check comes first,
as above). The publication transaction then writes the typed limits, the
markers last among row writes, and moves the head:

```sql
SELECT 1 FROM capture WHERE capture_id = :capture AND state = 'staging' AND claim = :claim;
-- Typed limits (coverage_limit rows) are written before the markers, then the markers last.
INSERT INTO index_coverage (capture_id, family, profile_id, revision, state, files, rows, limits, written_at)
VALUES (:capture, 'declarations', :profile, :revision, 'complete', :files, :rows, 0, :now),
       (:capture, 'public', :profile, :revision, 'complete', :files, 0, 0, :now),
       (:capture, 'suggestions', :profile, :revision, 'complete', :files, 0, 0, :now)
ON CONFLICT (capture_id, family) DO UPDATE SET state = excluded.state, files = excluded.files,
    rows = excluded.rows, limits = excluded.limits, written_at = excluded.written_at;
-- The previous head stays readable by ID (retired) until maintenance evicts it.
UPDATE capture SET state = 'retired'
WHERE capture_id = (SELECT head_capture_id FROM scope_head
                    WHERE scope_id = :scope AND family = :family AND profile_id = :profile);
UPDATE capture SET state = 'published', claim = NULL, inventory = :inventory,
                   published_at = :now, last_use = :now
WHERE capture_id = :capture AND state = 'staging' AND claim = :claim;
-- Compare-and-swap: changes() must be 1, otherwise ROLLBACK (superseded, cleared or invalidated).
UPDATE scope_head SET head_capture_id = :capture, advisory_capture_id = NULL, head_serial = head_serial + 1
WHERE scope_id = :scope AND family = :family AND profile_id = :profile
  AND head_serial = :base_head_serial
  AND (SELECT invalidation_serial FROM scope WHERE scope_id = :scope) = :base_invalidation_serial;
```

The writer checks `changes()` after the last statement; anything but 1 means
the head moved (another publication, an eviction, `clear`) or an observed
change bumped the scope's invalidation serial after the claim. It rolls
back, which also restores the previous head's `published` state. A
foreground request retries once, then reports `InvalidatedInputs`; an editor
worker discards the capture and waits for the next demand.

A capture that found nothing still publishes: a `complete` marker with
`rows = 0` is a **verified empty** result, reusable and counted as last use
like any other. A capture whose inventory was incomplete publishes
`inventory = 'incomplete'` with `partial` markers and its typed limits.

### Publishing an area or checkout

An area capture witnesses the current heads of every member scope its
inventory recorded. It is `complete` only when every member has a complete
marker of the same profile and revision; a member with no head makes it
`partial`, so an area read never certifies a missing package:

```sql
SELECT 1 FROM capture WHERE capture_id = :capture AND state = 'staging' AND claim = :claim;
-- Every member scope the area inventory recorded, with the head it witnessed (NULL: none yet).
INSERT INTO capture_scope (capture_id, member_scope_id, witnessed_capture_id, witnessed_head_serial)
SELECT :capture, s.scope_id, h.head_capture_id, coalesce(h.head_serial, 0)
FROM scope AS s LEFT JOIN scope_head AS h
  ON h.scope_id = s.scope_id AND h.family = 'declarations' AND h.profile_id = :profile
WHERE s.area_scope_id = :area;
-- Complete only when every member has a complete marker of this profile and revision.
INSERT INTO index_coverage (capture_id, family, profile_id, revision, state, files, rows, limits, written_at)
SELECT :capture, 'declarations', :profile, :revision,
       CASE WHEN count(*) > 0 AND count(*) = sum(v.state IS 'complete') THEN 'complete' ELSE 'partial' END,
       coalesce(sum(v.files), 0), coalesce(sum(v.rows), 0), coalesce(sum(v.limits), 0), :now
FROM capture_scope AS cs LEFT JOIN index_coverage AS v
  ON v.capture_id = cs.witnessed_capture_id AND v.family = 'declarations'
 AND v.profile_id = :profile AND v.revision = :revision
WHERE cs.capture_id = :capture;
UPDATE capture SET state = 'published', claim = NULL, inventory = :inventory, published_at = :now, last_use = :now
WHERE capture_id = :capture AND state = 'staging' AND claim = :claim;
UPDATE scope_head SET head_capture_id = :capture, advisory_capture_id = NULL, head_serial = head_serial + 1
WHERE scope_id = :area AND family = 'declarations' AND profile_id = :profile AND head_serial = :base_head_serial;
```

If a witnessed member's marker is later withdrawn, the `index_coverage`
delete trigger withdraws the area's marker in the same transaction.

### Publishing links (dormant)

The same as declarations, plus one condition in the head update: the
declarations head must still be the capture the links were resolved
against.

```sql
UPDATE scope_head SET head_capture_id = :capture, head_serial = head_serial + 1
WHERE scope_id = :scope AND family = 'links' AND profile_id = :profile
  AND head_serial = :base_head_serial
  AND (SELECT head_capture_id FROM scope_head
       WHERE scope_id = :scope AND family = 'declarations' AND profile_id = :profile)
      = :declarations_capture_id;
```

### Retaining a candidate result

```sql
-- The endpoint capture still carries a complete declarations marker of this profile and revision.
SELECT 1 FROM index_coverage WHERE capture_id = :declarations AND family = 'declarations'
   AND profile_id = :profile AND revision = :revision AND state = 'complete';
DELETE FROM candidate_result WHERE checkout_id = :checkout AND query_digest = :query
   AND input_digest = :inputs AND profile_id = :profile AND revision = :revision;
INSERT INTO candidate_result (checkout_id, query_digest, input_digest, profile_id, revision,
       declarations_capture_id, families, evidence_revision, support_digest, state, coverage, rows,
       created_at, last_use)
VALUES (:checkout, :query, :inputs, :profile, :revision, :declarations, :families,
        :evidence_revision, :support, 'staging', :coverage, :rows, :now, :now);
-- Up to 4,096 match, evidence and limit rows, then the result marks itself complete.
INSERT INTO candidate_match (candidate_id, ordinal, row_kind, instance_id, related_instance_id,
       evidence_kind, tier, source_file_version_id, start_byte, end_byte, reason, detail)
VALUES (last_insert_rowid(), 0, 'match', :instance, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL);
UPDATE candidate_result SET state = 'complete'
WHERE checkout_id = :checkout AND query_digest = :query AND input_digest = :inputs
  AND profile_id = :profile AND revision = :revision;
-- Least recently used beyond 64 per checkout.
DELETE FROM candidate_result WHERE candidate_id IN (
    SELECT candidate_id FROM candidate_result WHERE checkout_id = :checkout
    ORDER BY last_use DESC, candidate_id DESC LIMIT -1 OFFSET 64);
```

A result with more than 4,096 rows is answered but not retained, so writing
and removing one result each stays within one bounded transaction.

### Recording an observed change

When the editor's watcher or a foreground check sees a change to a recorded
input, it bumps the invalidation serial of every scope that read it. That
makes in-flight publications for those scopes fail their compare-and-swap;
already published captures stay readable for named and advisory reads and
become `Stale` for current reads, because the request's own observations no
longer match `capture_input`:

```sql
UPDATE scope SET invalidation_serial = invalidation_serial + 1
WHERE checkout_id = :checkout AND scope_id IN (
    SELECT c.scope_id FROM capture_input AS i JOIN capture AS c ON c.capture_id = i.capture_id
    WHERE i.path_key = :path AND i.anchor = 'checkout' AND c.state IN ('staging', 'published'));
```

### Touching at request finish

Stored reads never write. The finishing request batches its touches, in
chunks of 256 keys, in one writer transaction (queued off the read path in
the editor), together with the layout-1 analysis touches of the eviction
design:

```sql
UPDATE capture SET last_use = max(last_use, :now) WHERE capture_id IN (SELECT value FROM json_each(:captures));
UPDATE scope SET last_use = max(last_use, :now) WHERE scope_id IN (SELECT value FROM json_each(:scopes));
UPDATE checkout SET last_use = max(last_use, :now) WHERE checkout_id = :checkout;
UPDATE candidate_result SET last_use = max(last_use, :now) WHERE candidate_id IN (SELECT value FROM json_each(:candidates));
```

A verified empty answer touches the capture that certified it, exactly like
a non-empty one.

## Locks, maintenance and recovery

Layout 2 uses the eviction design's maintenance unchanged where it already
decides something, and extends its deletion to the index tables.

### What stays the same

- Destructive work uses a fresh no-create, read-write connection with a zero
  busy timeout, `PRAGMA locking_mode=EXCLUSIVE` read back before the first
  read, identity verified, then `BEGIN EXCLUSIVE`; close-time and automatic
  checkpoints are disabled on it. Automatic eligibility is decided first on
  a separate zero-timeout read-only connection, which is closed before
  exclusive access is attempted. Busy at any point defers automatic work
  silently and fails a manual command with a busy error.
- The maintenance claim is `meta.collection_claim` plus
  `meta.maintenance_claim_serial`, with a one-hour lease, checked inside
  every destructive transaction; `meta.last_collection` is the last
  completed automatic age pass, due again 24 hours after completion.
- Age uses a fixed cutoff `start − 30 days`, inclusive. Size uses
  `page_size × (page_count − freelist_count)` measured in the same
  transaction as selection and deletion, against a 2,000,000,000-byte
  target; WAL bytes are reported separately and never counted. Publication
  never measures size and may exceed the target temporarily.
- An automatic pass runs at most **eight deletion batches**, closing the
  exclusive connection after each so ordinary work can run, then at most
  **four reclaim batches** of `PRAGMA incremental_vacuum(64)` (each on its
  own exclusive connection, every result row consumed), then **one**
  zero-timeout `PRAGMA wal_checkpoint(TRUNCATE)` attempt on a freshly
  acquired exclusive connection. A depleted deletion budget does not
  consume the reclaim budget.
- Manual `prune` keeps one exclusive connection through claim, all
  batches, compaction (`PRAGMA auto_vacuum=INCREMENTAL`, in-place `VACUUM`,
  verify mode 2) and checkpoint, without the automatic batch cap. Manual
  `clear` deletes everything in the claim's transaction, preserves the
  maintenance rows of `meta`, compacts after commit, and returns
  `Cleared::Absent`, `Cleared::Cleared` or `Cleared::CompactionDeferred`.

### Eviction units and order

A **unit** is the smallest thing maintenance removes: one capture with
everything only it owns, one candidate result, one analysis with its
sections, name rows and facts, one orphaned file version with its
instances, or one empty scope or checkout. Units are taken in this order,
ties broken by stable key (`capture_id`, `candidate_id`, analysis `key`,
`file_version_id`):

| Order | Units | Selected when |
| --- | --- | --- |
| 1. Idle captures and analyses (age pass) | `superseded` and `retired` captures (immediately: the previous complete generation is kept only while its replacement stages); `staging` captures with `progress_at` older than one hour (a vanished provider); `published` captures with `last_use ≤ cutoff`; `invalidated` captures left over from an interrupted pass (always first); `evicted` tombstones with `last_use ≤ cutoff`; analyses with `last_used ≤ cutoff` that no `staging` or `published` capture used after the cutoff; orphaned file versions; empty scopes and checkouts | always in the age pass |
| 2. Derived results (pressure) | candidate results by `last_use`; link captures by `last_use` | occupied bytes above the target |
| 3. Cold declaration captures (pressure) | `published` declaration captures by `last_use` | still above the target |
| 4. Remaining analyses (pressure) | analyses by `last_used, key` | still above the target |

The finishing request's active inputs are protected: the analysis keys,
captures and candidate results it read, **including those behind a verified
negative answer**, are excluded in Rust while the indexed cursor is
consumed, as the eviction design does for analysis keys. Evicting an
analysis that a surviving capture still lists is allowed (live inventories
must not pin analyses forever); its trigger withdraws that capture's
markers in the same transaction, and the path stays recorded with no
trusted version until a refresh.

### Deleting rows

Deleting a derived unit is two steps, so a reader can never see half a unit:

1. **Visibility, atomically.** One transaction per batch, for up to 32
   units: unhook any head or advisory pointer (incrementing `head_serial`),
   set the capture `invalidated` (its trigger deletes its markers and,
   through the coverage trigger, any area marker and candidate result that
   relied on it), and delete pinned candidate results. Until this commits,
   the old snapshot is fully readable and reusable.
2. **Rows, in chunks of at most 4,096.** Each chunk is its own transaction
   and deletes from one table, children first. When no row is left the
   capture becomes an `evicted` tombstone.

```sql
-- Visibility: one transaction per batch of up to 32 units.
UPDATE scope_head SET head_capture_id = NULL, head_serial = head_serial + 1 WHERE head_capture_id = :capture;
UPDATE scope_head SET advisory_capture_id = NULL WHERE advisory_capture_id = :capture;
UPDATE capture SET state = 'invalidated', claim = NULL WHERE capture_id = :capture;
-- chunk
DELETE FROM reference_route_step WHERE (site_id, ordinal) IN (
    SELECT r.site_id, r.ordinal FROM reference_site AS s JOIN reference_route_step AS r ON r.site_id = s.site_id
    WHERE s.capture_id = :capture LIMIT 4096);
DELETE FROM reference_site WHERE site_id IN (
    SELECT site_id FROM reference_site WHERE capture_id = :capture
      AND NOT EXISTS (SELECT 1 FROM reference_route_step AS r WHERE r.site_id = reference_site.site_id)
    LIMIT 4096);
-- finish
UPDATE capture SET state = 'evicted' WHERE capture_id = :capture AND state = 'invalidated'
  AND NOT EXISTS (SELECT 1 FROM reference_site WHERE capture_id = :capture)
  AND NOT EXISTS (SELECT 1 FROM capture_file WHERE capture_id = :capture)
  AND NOT EXISTS (SELECT 1 FROM public_name WHERE capture_id = :capture);
```

For a declarations capture the chunk tables are, in order:
`public_route_step`, `public_name`, `public_suggestion`, `coverage_limit`,
`capture_scope`, `capture_input`, `capture_file`. File versions and their
instances are shared by captures of the same scope, so they are not part of
the capture's unit; a file version that no `capture_file` row references is
its own orphan unit (instances deleted in 4,096-row chunks through the
unique `(file_version_id, …)` index, then the version).

A batch is one exclusive connection: one visibility transaction for at most
32 units followed by at most 32 chunk transactions. Rows left over are
resumed first by the next batch (their captures are already `invalidated`,
so they are invisible meanwhile). In the scratch run each 4,096-row chunk
took about 64 ms, so a batch holds exclusive access for about two seconds
at most; deleting a full stored link capture of `darkmatter/lib` (435,208
sites, 136,667 route steps) took 143 chunks, more than one automatic pass,
which is acceptable because no link kind is stored. An analysis is deleted
as in the eviction design, at most 32 per batch transaction; layout 2 adds
about 150 fact rows per analysis to each cascade.

### Clearing a layout-2 database

`clear` runs this in the claim's exclusive transaction. It keeps
`index_identity` (so capture IDs continue upward and stale workers fail
their claim check) and the maintenance rows of `meta`:

```sql
DELETE FROM candidate_match;
DELETE FROM candidate_result;
DELETE FROM reference_route_step;
DELETE FROM reference_site;
DELETE FROM public_suggestion;
DELETE FROM public_route_step;
DELETE FROM public_name;
DELETE FROM coverage_limit;
DELETE FROM index_coverage;
DELETE FROM capture_scope;
DELETE FROM capture_input;
DELETE FROM capture_file;
DELETE FROM scope_head;
DELETE FROM symbol_instance;
DELETE FROM file_version;
DELETE FROM capture;
DELETE FROM scope;
DELETE FROM checkout;
DELETE FROM capability_profile;
DELETE FROM symbol_fact_marker;
DELETE FROM symbol_fact;
DELETE FROM declared_name;
DELETE FROM import_name;
DELETE FROM export_name;
DELETE FROM impl_member;
DELETE FROM used_name;
DELETE FROM projection;
DELETE FROM section;
DELETE FROM analysis;
DELETE FROM meta WHERE key NOT IN ('last_collection', 'collection_claim', 'maintenance_claim_serial');
```

On the sample database (layout 1 plus the full trial index) the clear
transaction took 5.0 s in the scratch run.

### Recovery after a vanished provider

- **No lock outlives a process.** SQLite releases a dead process's locks;
  nothing in the file records a lock.
- **Stale claims.** A `staging` capture whose `progress_at` is older than
  one hour is eligible as a stale unit. A newer claim never waits for it:
  claiming supersedes any existing staging capture of the same scope,
  family and profile.
- **Stale maintenance lease.** The eviction design's one-hour lease and
  compare-and-release apply unchanged.
- **Advisory pointers** to an abandoned capture are cleared in that
  capture's visibility transaction.
- **Interrupted deletion.** A capture left `invalidated` is invisible and is
  finished first by the next batch.
- **Long-lived providers** (DMLS, a future Rendezvous daemon) release their
  connections between work units; otherwise maintenance and the layout
  upgrade cannot acquire exclusive access, which the scratch run showed is
  refused even for an idle open connection.

## Maintenance charge

Every table and index, with its eviction unit and size. "Sample" is
occupied `dbstat` bytes of the layout-2 schema populated with the trial's
`darkmatter/lib` rows (1,178 files, 176,262 declarations, 8,250 public
names, 5,000 suggestions, 435,208 sites); "Repository" scales per-analysis
and per-path rows by 7,156 / 1,178, links by Rust paths (6,539 / 1,177), and
public rows per package as `spikes.md` did. The trial's own figure for the
same data is given where the table changed.

| Table or index | Eviction unit | Sample | Repository estimate | Trial |
| --- | --- | ---: | ---: | ---: |
| layout 1 (`analysis`, `section`, name indexes, `projection`, `meta`) | analysis | 133.5 MB | 811.1 MB | 133.5 MB |
| `symbol_fact` | analysis (cascade) | 22.5 MB | 136.6 MB | 31.6 MB |
| (trial `name`, `flags` fact indexes) | removed | 0 | 0 | 53.1 MB |
| `symbol_fact_marker` | analysis (cascade) | 0.1 MB | 0.6 MB | — |
| `symbol_instance` | orphan file version | 17.9 MB | 108.7 MB | 23.8 MB |
| unique locator index of `symbol_instance` | orphan file version | 10.9 MB | 66.4 MB | 11.0 MB |
| `symbol_instance_qualified` (scope, qualified name, file version) | orphan file version | 11.0 MB | 67.0 MB | 10.4 MB |
| `symbol_instance_kind` (scope, kind, file version) | orphan file version | 2.7 MB | 16.4 MB | — |
| (trial `symbol_instance_name`) | removed | 0 | 0 | 3.8 MB |
| **Declarations total** | | **65.1 MB** | **395.7 MB** | **133.7 MB / 811.9 MB** |
| `file_version` and its two unique indexes, `file_version_analysis` | orphan file version | 0.5 MB | 3.1 MB | 0.6 MB |
| `capture_file`, `capture_file_version` | capture | 0.08 MB | 0.5 MB | 0.03 MB |
| `capture_input`, `capture_input_path` | capture | 0.26 MB | 1.6 MB | 0.39 MB |
| `public_name`, `public_route_step` | capture | 0.68 MB | 0.7 MB per package | 0.66 MB |
| `public_suggestion` and its unique spelling index | capture | 0.54 MB | 0.5 MB per package | 0.28 MB |
| `coverage_limit`, `index_coverage` | capture | 0.02 MB | 0.1 MB | 0.01 MB |
| `checkout`, `scope`, `scope_head`, `capture` and their indexes, `capture_scope`, `index_identity`, `capability_profile` | checkout, scope, capture | about 0.06 MB (one page each) | 0.1 MB | 0.05 MB |
| `candidate_result`, `candidate_match` and indexes | candidate result | 0.14 MB for 64 results of 50 rows | at most about 9.5 MB per active checkout (64 × 4,096 rows) | — |
| `reference_site` | link capture (dormant: empty) | 22.8 MB if filled | 126.7 MB if filled | 21.8 MB |
| `reference_site_target` (capture, target, owner) | link capture | 8.5 MB if filled | 47.0 MB if filled | 6.7 MB |
| `reference_site_owner` (capture, owner, target), partial | link capture | 7.5 MB if filled | 41.6 MB if filled | 6.6 MB |
| `reference_site_source` (capture, source version) | link capture | 6.4 MB if filled | 35.6 MB if filled | 6.4 MB |
| `reference_route_step` | link capture | 3.1 MB if filled | 17.0 MB if filled | 2.9 MB |

**Steady state** under the measured policy: 811.1 (layout 1) + 395.7
(declarations) + 5.2 (per-file rows) + about 1 (public rows) + 0.1 (fixed)
≈ **1,213 MB**, plus at most about 9.5 MB of candidate results per active
checkout, against the trial's 1,630 MB without links. A staged declaration
edit keeps the old and new versions of one file (the trial measured
2.2 MB with its heavier rows), so the declarations-only peak stays far
under 2,000,000,000 bytes. If all four link kinds were ever stored, they
would add about 268 MB.

## Lookups and their plans

Each lookup runs in one dedicated read-only, zero-timeout, deferred read
transaction: first the coverage witness, then the rows, so the witness and
rows come from one snapshot. Stored reads do no source work, path
projection, touch or repair. Plans below are the real `EXPLAIN QUERY PLAN`
output on the populated sample without `ANALYZE` statistics (production
never runs `ANALYZE`); medians are five warm runs through Python, shown
only to compare access paths.

### When an answer is trusted

An answer from a capture is trusted only if, in the same read
transaction:

1. the database identity and exact layout-2 schema were verified when the
   connection opened (a foreign or unknown file is a typed refusal; layout 1
   is pending; a missing file is absent and is not created; busy is
   unavailable coverage);
2. the capture is the head of its scope for the reader's profile (current
   and advisory views), or is the named capture with state `published` or
   `retired` (a named view; `evicted` or absent is unavailable);
3. the `index_coverage` row for every family the query needs exists with
   **the reader's profile and revision**; `complete` permits positives and
   negatives, `partial` permits only positives plus the typed limits from
   `coverage_limit`, and a missing row is pending, never empty;
4. every row decodes: known `kind` and evidence codes, a path key of this
   platform's tag, lengths within bounds, and for each instance its
   `symbol_fact` row present (the `LEFT JOIN` below returns
   `has_fact = 0` otherwise). One bad row makes its file version a damaged
   unit: that unit's positives and negatives are withheld, coverage becomes
   partial, and a foreground request can recapture it as a separate
   operation. No read repairs anything;
5. for a whole-scope selection (`*`), the number of rows equals the marker's
   `rows`.

**Freshness is separate from trust.** Trust says the stored rows are
exactly what the capture saw; whether the capture is still current is
decided by comparing the request's admitted observations with the
capture's `observation` and `capture_input` rows, as the interfaces draft
specifies. **A zero-row answer is verified empty** only with a `complete`
marker of the right profile and revision for the capture and every family
the predicate uses; for an area, that is the area capture's marker, which
exists only if every member was complete.

### Coverage witness

```sql
SELECT h.head_capture_id, h.head_serial, c.state, c.inventory, c.observation,
       v.state, v.files, v.rows, v.limits
FROM scope_head AS h
JOIN capture AS c ON c.capture_id = h.head_capture_id
LEFT JOIN index_coverage AS v ON v.capture_id = c.capture_id AND v.family = :family
     AND v.profile_id = h.profile_id AND v.revision = :revision
WHERE h.scope_id = :scope AND h.family = 'declarations' AND h.profile_id = :profile
```

```text
SEARCH h USING PRIMARY KEY (scope_id=? AND family=? AND profile_id=?)
SEARCH c USING INTEGER PRIMARY KEY (rowid=?)
SEARCH v USING PRIMARY KEY (capture_id=? AND family=?) LEFT-JOIN
```

Named capture (`--at ID`):

```sql
SELECT c.state, c.scope_id, c.inventory, c.observed_at, v.state, v.files, v.rows, v.limits
FROM capture AS c
LEFT JOIN index_coverage AS v ON v.capture_id = c.capture_id AND v.family = :family
     AND v.profile_id = :profile AND v.revision = :revision
WHERE c.capture_id = :capture
```

```text
SEARCH c USING INTEGER PRIMARY KEY (rowid=?)
SEARCH v USING PRIMARY KEY (capture_id=? AND family=?) LEFT-JOIN
```

Typed limits of a family:

```sql
SELECT ordinal, reason, file_version_id, path_key, detail FROM coverage_limit
WHERE capture_id = :capture AND family = :family ORDER BY ordinal
```

```text
SEARCH coverage_limit USING PRIMARY KEY (capture_id=? AND family=?)
```

### Exact name

The selection body is shared by every name and kind lookup. The trial
measured that without statistics SQLite chose weak index prefixes; the
`INDEXED BY` clause pins the intended index and turns a missing index into
an error (a damaged schema) instead of a silent full scan.

```sql
SELECT i.instance_id, i.kind, i.qualified_name, i.symbol_id,
       fv.path_key, fv.portable, fv.display, fv.read_state,
       f.analysis_key IS NOT NULL AS has_fact, f.authored_struct, f.docblocked, f.commented,
       f.start_byte, f.start_line, f.start_column, f.end_line, f.end_column
FROM symbol_instance AS i INDEXED BY symbol_instance_qualified
JOIN capture_file AS cf ON cf.capture_id = :capture AND cf.file_version_id = i.file_version_id
JOIN file_version AS fv ON fv.file_version_id = i.file_version_id
LEFT JOIN symbol_fact AS f ON f.analysis_key = fv.analysis_key AND f.revision = fv.fact_revision
     AND f.kind = i.kind AND f.qualified_name = i.qualified_name AND f.ordinal = i.ordinal
WHERE i.scope_id = :scope AND i.qualified_name = :name
```

```text
SEARCH i USING INDEX symbol_instance_qualified (scope_id=? AND qualified_name=?)
SEARCH cf USING PRIMARY KEY (capture_id=? AND file_version_id=?)
SEARCH fv USING INTEGER PRIMARY KEY (rowid=?)
SEARCH f USING PRIMARY KEY (analysis_key=? AND revision=? AND kind=? AND qualified_name=? AND ordinal=?) LEFT-JOIN
```

Median 0.01 ms. A proven alias or other public spelling is looked up
separately and unioned:

```sql
SELECT p.spelling, p.instance_id, p.alias FROM public_name AS p
WHERE p.capture_id = :capture AND p.spelling = :spelling
```

```text
SEARCH p USING PRIMARY KEY (capture_id=? AND spelling=?)
```

### Name glob

A glob with a literal prefix (`Config*`, `config::load::*`) becomes a range
over the qualified-name index: `:prefix` is the text before the first `*`,
and `:prefix_end` is the prefix with its last character incremented
(computed in Rust; with an empty prefix the range is dropped). The full
pattern is then applied with `file/pattern.rs::glob_match`, because SQLite's
`GLOB` treats `?` and `[` as wildcards.

```sql
SELECT i.instance_id, i.kind, i.qualified_name, i.symbol_id,
       fv.path_key, fv.portable, fv.display, fv.read_state,
       f.analysis_key IS NOT NULL AS has_fact, f.authored_struct, f.docblocked, f.commented,
       f.start_byte, f.start_line, f.start_column, f.end_line, f.end_column
FROM symbol_instance AS i INDEXED BY symbol_instance_qualified
JOIN capture_file AS cf ON cf.capture_id = :capture AND cf.file_version_id = i.file_version_id
JOIN file_version AS fv ON fv.file_version_id = i.file_version_id
LEFT JOIN symbol_fact AS f ON f.analysis_key = fv.analysis_key AND f.revision = fv.fact_revision
     AND f.kind = i.kind AND f.qualified_name = i.qualified_name AND f.ordinal = i.ordinal
WHERE i.scope_id = :scope AND i.qualified_name >= :prefix AND i.qualified_name < :prefix_end
```

```text
SEARCH i USING INDEX symbol_instance_qualified (scope_id=? AND qualified_name>? AND qualified_name<?)
SEARCH cf USING PRIMARY KEY (capture_id=? AND file_version_id=?)
SEARCH fv USING INTEGER PRIMARY KEY (rowid=?)
SEARCH f USING PRIMARY KEY (analysis_key=? AND revision=? AND kind=? AND qualified_name=? AND ordinal=?) LEFT-JOIN
```

`Config*`: 412 rows in range, median 0.69 ms (the trial's plan ignored the
qualified-name index for globs). The alias side uses the same range:

```sql
SELECT p.spelling, p.instance_id, p.alias FROM public_name AS p
WHERE p.capture_id = :capture AND p.spelling >= :prefix AND p.spelling < :prefix_end
```

```text
SEARCH p USING PRIMARY KEY (capture_id=? AND spelling>? AND spelling<?)
```

A glob with no literal prefix (`*Event`) scans the scope's range of the
same index. Materializing all 176,262 rows took 529 ms; doing the
`glob_match` filter on the covering columns first
(`SELECT i.qualified_name, i.file_version_id … INDEXED BY
symbol_instance_qualified`, membership joined; 76 ms through Python for the
whole scope) and joining facts only for matches is the intended order.

A path glob (`src/markdown/**#*`) with a literal directory prefix narrows by
the native path range of the file-version unique index, then the
captured-path matcher filters:

```sql
SELECT i.instance_id, i.qualified_name, fv.path_key, fv.portable
FROM file_version AS fv
JOIN capture_file AS cf ON cf.capture_id = :capture AND cf.file_version_id = fv.file_version_id
JOIN symbol_instance AS i ON i.file_version_id = fv.file_version_id
WHERE fv.scope_id = :scope AND fv.path_key >= :path_prefix AND fv.path_key < :path_prefix_end
```

```text
SEARCH fv USING INDEX sqlite_autoindex_file_version_1 (scope_id=? AND path_key>? AND path_key<?)
SEARCH cf USING PRIMARY KEY (capture_id=? AND file_version_id=?)
SEARCH i USING COVERING INDEX sqlite_autoindex_symbol_instance_1 (file_version_id=?)
```

The native prefix bytes come from the same `PathKey` encoding (on Windows,
UTF-16LE). Results are sorted in Rust by native repository-relative path in
Rust path order, declaration start byte and `SymbolId`, because SQL byte
order of `path_key` differs from `Path` component order.

### Kinds and flags

`{ kinds: ["struct", "enum"], docblocked: false }` narrows by the kind index
and checks flags through the fact primary key. A row whose fact is missing
is kept (`f.analysis_key IS NULL`) so the reader can report it as damaged
instead of silently dropping it. `NULL` flags match neither Boolean.

```sql
SELECT i.instance_id, i.kind, i.qualified_name, i.symbol_id,
       fv.path_key, fv.portable, fv.display, fv.read_state,
       f.analysis_key IS NOT NULL AS has_fact, f.authored_struct, f.docblocked, f.commented,
       f.start_byte, f.start_line, f.start_column, f.end_line, f.end_column
FROM symbol_instance AS i INDEXED BY symbol_instance_kind
JOIN capture_file AS cf ON cf.capture_id = :capture AND cf.file_version_id = i.file_version_id
JOIN file_version AS fv ON fv.file_version_id = i.file_version_id
LEFT JOIN symbol_fact AS f ON f.analysis_key = fv.analysis_key AND f.revision = fv.fact_revision
     AND f.kind = i.kind AND f.qualified_name = i.qualified_name AND f.ordinal = i.ordinal
WHERE i.scope_id = :scope AND i.kind IN (SELECT value FROM json_each(:kinds)) AND (f.analysis_key IS NULL OR (f.docblocked = 0))
```

```text
SEARCH i USING INDEX symbol_instance_kind (scope_id=? AND kind=?)
LIST SUBQUERY 1
SCAN json_each VIRTUAL TABLE INDEX 1:
SEARCH cf USING PRIMARY KEY (capture_id=? AND file_version_id=?)
SEARCH fv USING INTEGER PRIMARY KEY (rowid=?)
SEARCH f USING PRIMARY KEY (analysis_key=? AND revision=? AND kind=? AND qualified_name=? AND ordinal=?) LEFT-JOIN
```

The authored `struct` predicate is the `type` kind with
`authored_struct = 1`:

```sql
SELECT i.instance_id, i.kind, i.qualified_name, i.symbol_id,
       fv.path_key, fv.portable, fv.display, fv.read_state,
       f.analysis_key IS NOT NULL AS has_fact, f.authored_struct, f.docblocked, f.commented,
       f.start_byte, f.start_line, f.start_column, f.end_line, f.end_column
FROM symbol_instance AS i INDEXED BY symbol_instance_kind
JOIN capture_file AS cf ON cf.capture_id = :capture AND cf.file_version_id = i.file_version_id
JOIN file_version AS fv ON fv.file_version_id = i.file_version_id
LEFT JOIN symbol_fact AS f ON f.analysis_key = fv.analysis_key AND f.revision = fv.fact_revision
     AND f.kind = i.kind AND f.qualified_name = i.qualified_name AND f.ordinal = i.ordinal
WHERE i.scope_id = :scope AND i.kind = :type_kind AND (f.analysis_key IS NULL OR f.authored_struct = 1)
```

```text
SEARCH i USING INDEX symbol_instance_kind (scope_id=? AND kind=?)
SEARCH cf USING PRIMARY KEY (capture_id=? AND file_version_id=?)
SEARCH fv USING INTEGER PRIMARY KEY (rowid=?)
SEARCH f USING PRIMARY KEY (analysis_key=? AND revision=? AND kind=? AND qualified_name=? AND ordinal=?) LEFT-JOIN
```

This replaces the trial's two fact indexes (27.2 MB name, 25.8 MB flags in
the sample): the kind index costs 2.7 MB, and the flags are read only for
rows already selected.

### Public query and suggestions

```sql
SELECT p.spelling, p.alias, p.preference, p.instance_id FROM public_name AS p
WHERE p.capture_id = :capture ORDER BY p.spelling
```

```text
SEARCH p USING PRIMARY KEY (capture_id=?)
```

```sql
SELECT s.rank, s.spelling, fv.path_key, fv.portable, i.qualified_name
FROM public_suggestion AS s
JOIN symbol_instance AS i ON i.instance_id = s.instance_id
JOIN file_version AS fv ON fv.file_version_id = i.file_version_id
WHERE s.capture_id = :capture ORDER BY s.rank
```

```text
SEARCH s USING PRIMARY KEY (capture_id=?)
SEARCH i USING INTEGER PRIMARY KEY (rowid=?)
SEARCH fv USING INTEGER PRIMARY KEY (rowid=?)
```

5,000 rows in 5.2 ms (the trial measured 6.6 ms through its Rust reader).
The reader applies admission per row (the target's file and every route
step's input), deduplicates by spelling, and applies the cap after
admission, so denied rows never consume slots. The route of a spelling:

```sql
SELECT r.instance_id, r.ordinal, r.kind, r.placement, fv.path_key, r.line
FROM public_route_step AS r JOIN file_version AS fv ON fv.file_version_id = r.file_version_id
WHERE r.capture_id = :capture AND r.spelling = :spelling ORDER BY r.instance_id, r.ordinal
```

```text
SEARCH r USING PRIMARY KEY (capture_id=? AND spelling=?)
SEARCH fv USING INTEGER PRIMARY KEY (rowid=?)
```

### Relationships: both directions of the reference join

Only used if a link kind is stored. `depends_on: "parse"` returns the owners
of sites whose target is a selected `parse`; `dependants: "run"` returns the
targets of sites owned by a selected `run`. The selected instance IDs are
bound as one JSON array. Without `INDEXED BY`, SQLite chose
`reference_site_owner (capture_id=? AND owner_instance_id>?)` for
`depends_on` and only `capture_id` for `dependants` (17.7 ms and 20.4 ms);
with it, both are seeks on the composite covering indexes (0.42 ms for
1,976 owners, 0.12 ms for 438 targets):

```sql
SELECT DISTINCT s.owner_instance_id
FROM reference_site AS s INDEXED BY reference_site_target
WHERE s.capture_id = :links AND s.target_instance_id IN (SELECT value FROM json_each(:targets))
  AND s.owner_instance_id IS NOT NULL
```

```text
SEARCH s USING COVERING INDEX reference_site_target (capture_id=? AND target_instance_id=? AND owner_instance_id>?)
LIST SUBQUERY 1
SCAN json_each VIRTUAL TABLE INDEX 1:
USE TEMP B-TREE FOR DISTINCT
```

```sql
SELECT DISTINCT s.target_instance_id
FROM reference_site AS s INDEXED BY reference_site_owner
WHERE s.capture_id = :links AND s.owner_instance_id IN (SELECT value FROM json_each(:owners))
```

```text
SEARCH s USING COVERING INDEX reference_site_owner (capture_id=? AND owner_instance_id=?)
LIST SUBQUERY 1
SCAN json_each VIRTUAL TABLE INDEX 1:
USE TEMP B-TREE FOR DISTINCT
```

The link capture is trusted only if it is the head, is pinned to the
declarations capture the selection read, and carries a marker for every
requested evidence family:

```sql
SELECT c.capture_id, c.declarations_capture_id, v.family, v.state, v.rows
FROM scope_head AS h
JOIN capture AS c ON c.capture_id = h.head_capture_id AND c.declarations_capture_id = :declarations
JOIN index_coverage AS v ON v.capture_id = c.capture_id AND v.profile_id = h.profile_id AND v.revision = :revision
WHERE h.scope_id = :scope AND h.family = 'links' AND h.profile_id = :profile
```

```text
SEARCH h USING PRIMARY KEY (scope_id=? AND family=? AND profile_id=?)
SEARCH c USING COVERING INDEX capture_pinned (declarations_capture_id=? AND rowid=?)
SEARCH v USING PRIMARY KEY (capture_id=?)
```

### Candidate results

A relationship query first looks for a retained answer for the same
normalized query and the same observed inputs; it is usable only while its
endpoint capture still has its complete marker:

```sql
SELECT c.candidate_id, c.coverage, c.rows, c.families, c.evidence_revision, c.support_digest,
       v.state AS endpoint_state
FROM candidate_result AS c
LEFT JOIN index_coverage AS v ON v.capture_id = c.declarations_capture_id AND v.family = 'declarations'
     AND v.profile_id = c.profile_id AND v.revision = c.revision
WHERE c.checkout_id = :checkout AND c.query_digest = :query AND c.input_digest = :inputs
  AND c.profile_id = :profile AND c.revision = :revision AND c.state = 'complete'
```

```text
SEARCH c USING INDEX sqlite_autoindex_candidate_result_1 (checkout_id=? AND query_digest=? AND input_digest=? AND profile_id=? AND revision=?)
SEARCH v USING PRIMARY KEY (capture_id=? AND family=?) LEFT-JOIN
```

```sql
SELECT ordinal, row_kind, instance_id, related_instance_id, evidence_kind, tier,
       source_file_version_id, start_byte, end_byte, reason, detail
FROM candidate_match WHERE candidate_id = :candidate ORDER BY ordinal
```

```text
SEARCH candidate_match USING PRIMARY KEY (candidate_id=?)
```

When the exact inputs differ, the refresh looks for the most recent retained
answer to the same query whose `support_digest` still matches, as the
starting point for the body-guard revalidation:

```sql
SELECT c.candidate_id, c.input_digest, c.support_digest, c.families
FROM candidate_result AS c
WHERE c.checkout_id = :checkout AND c.query_digest = :query AND c.profile_id = :profile
  AND c.revision = :revision AND c.state = 'complete'
ORDER BY c.last_use DESC
```

```text
SEARCH c USING INDEX candidate_result_lru (checkout_id=?)
```

## How this draft was checked

All in `/tmp/storage-draft-check/`, with SQLite 3.46.1 through Python 3.13:

| Check | Result |
| --- | --- |
| Fresh layout-2 creation | 124 schema objects, `auto_vacuum` 2, `integrity_check` ok |
| Layout-1 fixture | copy of the trial's `darkmatter/lib` database with the trial tables dropped; its schema equals `schema_sql()` reconstructed from `schema.rs`; `package`/`file` and `meta` rows added |
| Migration with an open read transaction, and with an idle open connection | busy, file hash unchanged, still layout 1 |
| Migration with a failure injected after the first `CREATE` | rolled back, exact layout-1 schema |
| Foreign file | refused, unchanged |
| Successful migration | counts, payload bytes, `last_used`, projection markers and `meta` preserved; `user_version` 2; `integrity_check` and `foreign_key_check` clean; schema equals the fresh layout 2 |
| Population from the trial rows | all constraints accepted; sizes in [Maintenance charge](#maintenance-charge) |
| Claim, supersession, one-staging index, stale claim, staging batch, publication CAS, advisory batch, area composite, candidate result with LRU trim to 64, touch | as described above |
| Marker invalidation and the analysis-eviction cascade | as in [Invalidation triggers](#invalidation-triggers) |
| Link-capture eviction in 4,096-row chunks and layout-2 `clear` | as in [Deleting rows](#deleting-rows) |

Not checked here: Rust decode paths, concurrency across processes beyond
the busy cases, Windows path keys, and timings on bundled SQLite; Phase 4
covers those.

## Choices a reviewer might reverse

1. **Six tables beyond the plan's list.** `index_identity` (UUID and
   allocator), `capability_profile`, `scope_head`, `capture_file`,
   `symbol_fact_marker` and `coverage_limit`. Alternatives: fold heads into
   `scope` columns (loses per-profile heads); fold membership into
   `capture_input` with a `file_version_id` column (one table fewer, but
   observations and membership have different lifetimes and access paths);
   store limits as JSON in `index_coverage` (contradicts "keep typed
   reasons relational").
2. **No secondary index on `symbol_fact`.** Name selection runs on
   `symbol_instance`; flags are read through the fact primary key for
   already selected rows; kind has its own small index on the instance.
   Saves about 53 MB per sample package (about 320 MB repository-wide).
   Alternatives: a partial flags index for undocumented declarations only,
   or copying the flags onto `symbol_instance` (faster unconstrained flag
   queries, but the flags then belong to a path row instead of the shared
   analysis).
3. **No declared foreign keys from per-capture rows to shared instances
   and file versions.** Measured to be necessary for bounded chunk deletes.
   Alternative: child-leading indexes on every such column (several MB more
   per package, and more write cost) to keep SQLite-enforced integrity.
4. **Link tables kept but empty.** Alternative: drop them until a kind
   qualifies, at the price of a layout 3 later.
5. **Retained candidate results are capped at 4,096 rows each.**
   Alternative: chunked writing and deletion of larger results, which needs
   its own visibility step.
6. **Markers are trusted without per-read row counts**, except for
   whole-scope reads. Alternative: always count (adds a scope scan to every
   selective read) or never count (relies only on triggers and decoding).
7. **Profile and revision must match exactly.** A narrower build never
   reuses a wider build's coverage even for a language both support.
   Alternative: subset matching by language, which needs per-language
   markers.
8. **Evicting an analysis keeps its file versions and instances** (state
   `evicted`) so advisory names survive and current reads become untrusted.
   Alternative: delete the instances immediately (smaller, but the editor
   loses names until a refresh).
9. **Retired captures are evicted at the next pass**, as rule 12 asks, so
   `--at ID` for a replaced head works only until then. Alternative: keep
   the last N retired captures per scope for 30 days.
10. **The upgrade runs a full `PRAGMA integrity_check`** under exclusive
    access (seconds on an 800 MB file, once). Alternative: `quick_check`.
11. **The upgrade needs every other connection closed**, so a long-running
    editor or daemon must release its handles before the cache can move to
    layout 2. There is no safe alternative with exclusive locking; the
    choice is only how often writers retry.
12. **A deletion batch is 32 units plus at most 32 chunk transactions.**
    Alternative budgets trade exclusive hold time against passes needed.
13. **`INDEXED BY` pins plans** for name, kind and link lookups instead of
    seeding `sqlite_stat1` or running `ANALYZE`. Alternative: seed fixed
    statistics at creation (keeps queries free of index names, but plans
    can still drift).
14. **Integer codes in large tables, text in small tables.** Alternative:
    text everywhere (readable dumps, larger rows).
15. **Checkout-relative path keys** with an `anchor` for outside inputs.
    Alternative: absolute keys everywhere (simpler watcher lookups, longer
    rows, breaks when a checkout moves).
16. **Area captures copy no rows** and witness member heads. Alternative:
    materialize area rows (faster area reads, double the declaration
    bytes).
17. **`public_suggestion` is unique by spelling** (0.26 MB per sample
    package). Alternative: deduplicate only in the reader.
18. **`clear` removes capability profiles and checkouts but keeps the
    identity row.** Alternative: also reset the UUID (then a remembered
    capture ID from before the clear reads as a foreign database's).
19. **Evicted captures leave tombstones** for 30 days. Alternative: delete
    the row and report a missing named capture as unknown.
20. **`checkout.namespace` interpretation.** The plan names a "capture
    namespace" on `checkout` without defining it; this draft makes it a
    random token per checkout-row incarnation. Alternative: a repository
    identity from Sniff (Git common directory), which would survive
    eviction of the checkout row.
