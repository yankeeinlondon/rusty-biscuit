# Stored Analyses and Their Key

Part of [Tree Hugger's Persistent Symbol Cache](../cache-design.md).

This page describes what a stored analysis's key is made of, how a file's
identity and its declarations' IDs are decided, which inputs invalidate an
analysis, and how the database holds it: the database file, the sections,
the path-free links and the name indexes. Read the
[cache page](../cache-design.md) first for how the cache is used.

## The key

An analysis is **content-addressed**: its key is a BLAKE3 digest of what the
file is, never of where it is. The key digests a fixed `analysis` tag and:

1. the BLAKE3 digest of the file's bytes, the same bytes that are parsed (the
   file is read once);
2. the language the file is analyzed as;
3. the language again when it was forced with `--language` (or
   `SourceFile::read_with_language`), otherwise the word `detected`, so a
   forced and a detected analysis never share a key;
4. the [records fingerprint](#the-fingerprint);
5. whether the file has an ECMAScript module extension (`.mjs`, `.cjs`,
   `.mts` or `.cts`), the one fact about the path that extraction reads.

Editing the file changes its digest, so the next run uses a new key and the
old analysis is never read for that file again.

The path is not an input. Neither the scan root nor a library caller's
`NamingContext` changes a stored record (they only change how paths and
qualified names are displayed, which happens after the lookup), and nothing
stored names the file's path, so the same bytes anywhere (another scan root,
another checkout, a copy in the same repository) reuse one analysis. Likewise
a query's predicates (scope, visibility, names, flags, signature shape) are
applied after the lookup: the stored analysis always holds every record of
its covered kinds under its in-file name, and a predicate only adds the kinds
and capabilities it reads to what the lookup must cover.

`SymbolCache::key(&source)` returns the key as 64 lowercase hex digits, and
`hug cache dump` prints it as `analysis_key`. Every digest is BLAKE3 (from
`biscuit-hash`) over a canonical encoding: `canonical_digest` writes each
field as its byte length, `:` and its bytes, so `["a|b", "c"]` and
`["a", "b|c"]` can never collide.

## File identity

A file can be named many ways: `src/lib.rs`, `./src/../src/lib.rs`, its
absolute path, a symlink to it, or (on macOS) `/var/…` and `/private/var/…`
for the same temporary file. All of them are one file, so they must produce
the same records and IDs, and `--prelude` must find the analysis it already
made under whatever name the scan lists the file. `SourceFile` therefore
reads the file through the name it is given and then analyzes it under its
**identity**, which `tree_hugger::file_identity` computes:

- the path made absolute, with `.`, `..` and every symlink resolved
  (`std::fs::canonicalize`), and on Windows written in its ordinary
  `C:\…` form rather than `\\?\C:\…`, with long names in place of 8.3
  short names;
- if the path cannot be resolved (the file vanished after it was read), the
  path made absolute against the working directory, unresolved.

```text
src/lib.rs                  ┐
./src/../src/lib.rs         │
/repo/src/lib.rs            ├──> identity /repo/src/lib.rs ──> one file_path, one set of IDs
lib_link.rs -> src/lib.rs   ┘
```

The identity is not part of the key: it decides the paths and IDs a stored
analysis is **rebound** to when it is read (see
[Path-free links](#path-free-links)).

**Symlinks share their target's identity.** A symlink and the file it points
to are analyzed and reported as the target: the same records, the same
`file_path` and the same IDs. Language detection reads the identity too, so a
symlink named `script` that points at `script.rs` is Rust.

**Errors still use the name you gave.** A missing or unreadable file is
`TreeHuggerError::Io` for that spelling, and an undetectable language names
it as well. The file's bytes are read once, through that spelling; resolving
the identity reads no file contents.

**Library callers pick the constructor by what they hold.** Every path the
scanner (`collect_files`) returns is already an identity, so `hug` reads
scanned files with `SourceFile::read_identified`, which keeps the path it is
given instead of resolving it a second time. That constructor is only for
identities: any other spelling would become the file's path and IDs. Library
callers with arbitrary paths use `SourceFile::read` or `read_with_language`.

The same identity is used everywhere `hug` compares files:

- `scanner::collect_files` and `collect_selected_files` (which adds the
  files `hug --file` names) return identities, so a file named twice under
  different spellings, or named and also matched by a glob, is analyzed and
  listed once;
- `hug` resolves its working directory to its identity before deriving the
  scan, Git and package roots, so they are spelled like the files beneath
  them and paths display relative to them;
- `--changed-files` compares scanned files with its changed set by identity;
- the `--prelude` reuse map is keyed by identity;
- `god-files` reports paths relative to its root's identity.

Reports never show the identity directly: JSON paths are projected relative
to the scan root and terminal paths relative to the Git root
([Symbol Reports](../symbol-reports.md)).

### What decides a declaration's ID

A record's stable key, from which its ID is derived, is
`{language}::{file identity}::{kind}::{qualified name}::{ordinal}` (the full
recipe is in [Field Reference](../symbol-records/fields.md#ids)). Two
consequences follow.

**IDs follow the identity.** One file in one checkout has the same IDs
whichever spelling named it and whichever scan root reached it. They are not
equal across checkouts in different directories, since the identity is
absolute, even when both checkouts read one stored analysis.

**IDs follow the kind and the qualified name.** An extractor change that
reclassifies a declaration gives its record a new ID, and so does one that
changes a name segment above it. When an extractor revision began reporting
Python `__init__` as a Constructor instead of a Method, its ID changed; a
constructor parameter kept its own, because its kind and qualified name
(`C.__init__.value`) did not change. Records that did not change keep their
IDs, including the members of a namespace that became a record of its own
(`App\inside` stays `App\inside`). Old IDs are never kept as aliases:
anything that stored an ID across an extractor upgrade must look it up
again.

## The fingerprint

The **records fingerprint** is a `PassFingerprint` computed from everything
besides the file's bytes that decides its records, imports, exports and every
analysis pass but diagnostics:

| Input | Where it comes from | Changes when |
|---|---|---|
| schema version | `SchemaVersion::CURRENT` | the record shape or meaning changes |
| implementation version | crate version and `EXTRACTOR_REVISION`, written `<version>+rev.<revision>` (for example `0.1.0+rev.56`) | extraction code changes |
| grammar identity | the compiled grammar: name, declared version (if any), ABI, node-kind, field and parse-state counts | a grammar crate is upgraded |
| grammar ID | the grammar variant (`typescript` or `tsx`, …) | the file's grammar variant differs |
| query text | the effective `locals`, `imports` and `references` query text, with inherited vendored queries and overlays resolved | a `.scm` file the analysis compiles changes |

A change to Rust extraction code cannot be seen in query text, so
`EXTRACTOR_REVISION` must be bumped with any change to extracted records,
including a repair on an unreleased branch and a change to a
[cyclomatic counting rule](../cyclomatic-complexity.md), which changes the
numbers reported for unchanged source. For example, revision 56 stopped
reporting a local declaration inside an exported function as exported; every
analysis stored by revision 55 has a different key and is recomputed on
first use. Nothing is migrated.

### The diagnostics fingerprint

Diagnostics depend on more inputs, which only diagnostics use. They have
their own fingerprint, stored **in the coverage** rather than in the key, so
a rule change does not throw away a file's symbols:

| Input | Changes when |
|---|---|
| schema, implementation and grammar inputs | as above |
| `lint` and `comments` query text | a lint pattern or the ignore-comment query changes |
| built-in rule metadata (ID, version, category, default severity, confidence, languages, default enablement, experimental flag of every rule) | a rule is added or its metadata changes |
| `experimental_semantics` | `hug lint --experimental-semantics` is toggled |

Stored diagnostics with a different diagnostics fingerprint are treated as
not computed: a symbol listing is still served from the stored analysis, and
a request that needs diagnostics recomputes them and stores the analysis
again. Lint policy (`--deny`, `--warn`, `--allow`, `--strict`) and external
adapters such as Oxlint run after the cache and are not inputs.

The query text is an injectable input (`SymbolCache::with_query_text`,
`FingerprintInputs::with_query_text`), so a test can change one query's text
and watch the stored analysis stop matching without rebuilding the crate.

## The database file

The database is one SQLite file (see
[Where the database lives](../cache-design.md#where-the-database-lives)). It
identifies itself in its header, and Tree Hugger checks both values before
it changes anything:

| Header value | Tree Hugger's | A file with another value |
|---|---|---|
| `PRAGMA application_id` | `0x48554731` (`HUG1`) | refused as foreign |
| `PRAGMA user_version` | `1`, the layout version | refused as an unknown layout |

An absent or zero-length file is initialized in one transaction (and a second
process creating the same file at the same moment finds it initialized and
checks it instead). An existing file is verified first and only then put in
WAL mode. A refused file is left byte-for-byte as it was; the scan runs
uncached.

The layout-1 tables are:

| Table | Holds |
|---|---|
| `analysis` | one row per stored analysis: its key, language, generation, encoded coverage and last use |
| `section` | one row per stored section of an analysis (see [Sections](#sections)) |
| `declared_name`, `import_name`, `export_name`, `impl_member`, `used_name` | name indexes derived from the sections (see [Name indexes](#name-indexes)) |
| `projection` | one completion marker per name index of an analysis |
| `package`, `file` | published [scope inventories](tree-hugger/docs/cache-design.md#scope-inventories): the scope, its generation, when it was last verified, and which analysis each of its files matched |
| `meta` | bookkeeping such as when collection last ran |

`package.root` is the scope's identity in bytes. For every source file below a
directory it is the directory's path: tag byte `0` and the native bytes on
macOS and Linux, tag byte `1` and the UTF-16 code units on Windows. A scope
that holds only some files (a path glob, for example) starts with tag byte
`2`, then the length of the directory's key as eight little-endian bytes, that
key, and a text chosen by the program that published the scope. `file.path` is
a path in the same native form. A `generation` of `0` means the scope was
never published.

Every row that belongs to an analysis references it with a foreign key and
is deleted with it.

### Generations

Each time an analysis is written, its **generation** increases by one, and
every section row is written with that generation. A reader takes only the
section rows of the analysis's current generation, so a section left over
from an earlier write is never mixed into a newer analysis: it reads as
missing, and the analysis is refused as inconsistent.

## Coverage

An analysis's **coverage** says what it holds:

- `kinds`: every kind (`null` in a dump), or a non-empty list of symbol kinds
  in ascending order, such as `["Function", "Method", "Constructor"]`. An
  empty list is never written and never read as "every kind".
- `capabilities`: the
  [capabilities](../symbol-records/file-index.md#capabilities) (analysis
  results) it holds, in ascending order and closed under prerequisites, so
  it always contains `declarations`. Every analysis also computes the
  documentation and the imports, so `documentation` and `imports` are always
  among them.
- `diagnostics_fingerprint`: present exactly when `diagnostics` is among the
  capabilities.

Coverage is stored in the `analysis` row, not in a section, so a lookup knows
what an analysis holds before it decodes any section. A coverage of any
other shape is refused as malformed (see
[Damaged Stored Analyses](./robustness.md#coverage)).

## Sections

The records and evidence of an analysis are split into sections, so that a
query decodes only what it reads. Each section has a stored code that never
changes meaning:

| Code | Section | Holds | Row exists when |
|---|---|---|---|
| 1 | Items | item and member records, and the positions the locals take among all of the file's records | always |
| 2 | Locals | local records | always |
| 3 | Imports | imports, exports, the re-export report and the import inventory digest | always |
| 7 | Docs | each record's documentation (`docs`) and the doc comments of its parameters, fields and variants | always |
| 8 | Metrics | each record's `metrics` facet | `metrics` is among the capabilities |
| 4 | Occurrences | reference occurrences and reference coverage | `occurrences` is among the capabilities |
| 5 | Diagnostics | diagnostics and the diagnostics fingerprint they were made under | `diagnostics` is among the capabilities |
| 6 | Comparison | the file's [comparison facts](#the-comparison-section): fingerprints and source ranges of every declaration and of the file-level syntax | `comparison` is among the capabilities |
| 9 | InputReads | the file's [input reads](#the-input-reads-section): each path it spells, relative to its anchor | `input_reads` is among the capabilities |

Records are split by scope because the common declaration commands never
show locals: `hug functions` decodes the Items section alone, not the often
larger Locals. Items records where each local sits among all the file's
records, so a reader that loads both rebuilds the analysis order exactly.

Documentation, metrics and imports are split out for the same reason. A
query reads them only when it asks for them:

| A query that requires | also reads |
|---|---|
| `documentation` (`--json`, `--jsonl`, `--json-full`, `--comments`) | Docs |
| `metrics` (or `--undocumented`) | Metrics |
| `imports`, which `reexports`, `occurrences` and `references` imply | Imports |

So `hug functions --count` decodes the Items section alone, while
`hug --json functions` also decodes Docs. The Docs and Metrics sections hold
one list for the item and member records and one for the locals, each with a
digest of the records it was written for (their kinds, qualified names and
ordinals), so a list is applied only to the records it describes.

**Computed-empty is not the same as not computed.** A section that was
computed and found nothing is a row holding an empty list: the Locals row of
a file with no locals, or the Occurrences row of a file with no references.
A section that was not computed has no row at all, and the coverage says so.
A file's empty export list is therefore a fact, while a missing Occurrences
row only means references were never asked for.

### The comparison section

The Comparison section holds what comparing this version of the file with
another needs, so a warm comparison reuses the syntax work: one entry per
declaration (in record order, every kind and scope, whatever kinds the
coverage selects) and the file-level syntax outside every item and member.
A file whose parse held a syntax error stores only the reason and the byte
where it was found, because such a file is never compared. Each declaration
entry stores:

| Field | Holds |
|---|---|
| `kind`, `scope`, `name`, `qualified_name`, `ordinal` | the record it describes, by its [locator](#path-free-links) |
| `impl_trait`, `context` | Rust impl members only: the impl's written trait (`fmt::Display`) and a fingerprint of the rest of the impl header |
| `parent` | the position of the nearest enclosing item or member entry |
| `declaration`, `name_span`, `doc_span` | byte ranges `[start, end]` in the source |
| `header`, `body`, `docs`, `text` | BLAKE3 fingerprints of the declaration's signature, body, attached documentation and raw text |
| `body_significant` | whether the body holds code beyond brackets and separators |

The file-level syntax is a list of atoms (`[hash, start, end]`, one per
significant token outside every item and member, in source order) and one
fingerprint of the raw text there. Like every section it holds no path, so
two checkouts of the same bytes share it.

The section also stores a **comparison revision**. Facts made by another
revision of the fact extraction are refused and recomputed, never compared
with facts made by this one. Its ranges must lie inside the source, each
`parent` must be an earlier entry, and the entries of the covered kinds must
match the stored records one for one, or the section is refused
([Damaged Stored Analyses](./robustness.md#section-rows-and-frames)).

### The input reads section

The InputReads section holds the repository files a Rust source reads by a
path it spells ([Files a Package's Rust Code Reads](../input-reads.md)), in
source order. Each entry stores the literal's span, the path relative to its
anchor (`/`-separated, with any `..` leading), the anchor (`declaring_file`,
`manifest_root`, `repository_root` or `listed`), whether it is an embed or
a read, whether it reads below its path, whether the file marks it as test
code, and where the name of the item around it starts (how the read finds
its owning record). No entry names a checkout: resolving a path to a repository path
happens when the reads are asked for, so two checkouts of the same bytes
share the section. A file in another language stores an empty list.

The section also stores an **input reads revision**, like the comparison
revision: a section made by another revision of the extraction is refused
and recomputed. An entry whose span lies outside the source, whose path is
not in that form for its anchor, or that marks a directory read on anything
but a root join is refused the same way
([Damaged Stored Analyses](./robustness.md#section-rows-and-frames)).

### Section frames

Each section row holds one **frame**:

- the section value, encoded with [postcard](https://docs.rs/postcard) (a
  compact, positional binary format: every field is always written, in
  declaration order, with no field names);
- compressed with zstd at level 3;
- with the uncompressed length and a BLAKE3 checksum of the compressed
  bytes;
- tagged with the **section wire version**, currently `4`.

A reader verifies the checksum, refuses a length over 512 MiB (so a damaged
length cannot make it allocate without bound), checks that the decompressed
bytes have exactly the recorded length, and requires the value to consume
every byte. A section of another wire version is a miss and is recomputed.
Any change to a stored type, or to the meaning of a stored value, bumps the
wire version.

The public record types are never stored as they are: their serde attributes
(omitted empty fields, tagged enums) only round-trip through self-describing
formats such as JSON, and they repeat the file's path in every record. Each
stored type mirrors one public type field by field, without the values a
reader rebuilds from the file (`id`, `source.file_path`,
`identity.stable_key`, `schema_version`, `language`, `provenance`).

### Path-free links

Nothing in a section names the file's path. Wherever a record or an
occurrence links to another declaration of the file (a parent, a reference
target, a candidate, an export target), the link is stored as a **locator**:

```json
{ "kind": "Method", "qualified_name": "Square::area", "ordinal": 1 }
```

A locator is everything a stable key holds besides the language and the
path. When a stored analysis is read, every locator is turned back into the
stable key and ID that declaration has **at the reading file's identity**.
The same bytes read in `~/work/app` and in `~/work/app-review` give each
checkout its own absolute `file_path` and its own IDs, exactly as a fresh
analysis there would. A link to something that is not a declaration of the
file cannot be stored path-free, so such a write is abandoned and reported
as a write error.

## Name indexes

Beside the sections, each write publishes small name indexes in the same
transaction: the declared names (with kind and scope), the imported names
(the original name for a renamed import, with its source as written), the exported names, each member name under
the name of its container (for Rust, an `impl` block's self type), and, when
occurrences are stored, the distinct names the file uses. Names are normalized the way the language compares identifiers.

Each index has a completion marker that records its revision, the analysis
generation, its row count and a digest of its rows. SQL triggers delete the
marker whenever a row of that index is inserted, changed or deleted, so a
marker survives only when the writer inserted it after the rows. An index
whose marker is missing, stale or disagrees with its rows is treated as
unknown, never as "no such name", and is rebuilt the next time its analysis
is served (see
[Damaged name indexes](./robustness.md#damaged-name-indexes)). An index
with no rows and a marker that counts none is a complete, empty index: the
file declares, imports or uses no such name.

`hug blast-radius` and incoming `hug refs` read the use-name and import
indexes to learn which files can mention a searched declaration's name.
One lookup answers a whole set of files and names:

- **One snapshot.** Every marker and row the lookup reads comes from one
  read transaction, so the answer cannot mix two generations of an
  analysis or catch a writer half-way.
- **Completeness first.** For each distinct analysis, the lookup reads its
  stored generation once and checks both markers (revision, generation and
  actual row count). The analysis's answer is *known* only when both are
  trusted; a missing analysis or one untrusted index makes it *unknown*.
  The rows of an unknown analysis are never matched.
- **Combined names.** A known answer is the union of the requested names
  found in either index, sorted and without duplicates: the caller does
  not learn which index held a name. Rows are matched with set-based
  statements over batches of analyses and batches of names, constrained by
  each index's key, so a requested name that no analysis holds costs no
  per-name work. A lookup that requests no names still decides each
  analysis's completeness and matches nothing.
- **Repair elsewhere.** The lookup never writes. An unknown answer makes
  the caller analyze the file the ordinary way, and serving that analysis
  rebuilds a damaged index (see
  [Damaged name indexes](./robustness.md#damaged-name-indexes)). A database
  error fails the whole lookup, and every file is then treated as unknown.

See [Blast Radius](../blast-radius.md#cache) for how the search uses the
answers. The declared-name, export-name and member indexes are not looked
up by any command yet, but their markers are checked and repaired the same
way.

## Inspecting a stored analysis

`hug cache dump <file>` prints what is stored for a file's current bytes,
with every path and ID rebound to that file. For `shapes.rs` after
`hug functions`, with the lists trimmed:

```json
{
  "database": "/home/me/.tree-hugger.db",
  "source": "/repo/src/shapes.rs",
  "analysis_key": "abbe6729a868db81adfeda569d93d45f692208afc02bb584377bb1fefeaf63b6",
  "language": "Rust",
  "generation": 1,
  "coverage": {
    "kinds": ["Function", "Method", "Constructor"],
    "capabilities": ["declarations"],
    "diagnostics_fingerprint": null
  },
  "sections": [
    { "kind": "items", "compressed_bytes": 225, "uncompressed_bytes": 441,
      "contents": { "items": { "records": [ ... ] } } },
    { "kind": "locals", "compressed_bytes": 12, "uncompressed_bytes": 3,
      "contents": { "locals": { "records": [] } } },
    { "kind": "imports", "compressed_bytes": 107, "uncompressed_bytes": 114,
      "contents": { "imports": { "imports": [], "exports": [ ... ], "reexports": null } } }
  ]
}
```

- `source` is the file's [identity](#file-identity), and the records inside
  carry the IDs that identity gives them.
- `sections` lists the sections present, in section order; there is no
  Occurrences or Diagnostics section because the coverage lacks those
  capabilities.
- The Locals section exists and is empty: locals were computed, and the
  file has none.
- `reexports` is `null` because the `reexports` capability is not covered;
  under it the report is always present.

The library returns the same value as `tree_hugger::cache::database::dump`
(a `CacheDump`). [Using the `hug` CLI](../cli.md#cache) gives the command's
options and exit status.

## Related pages

- [Tree Hugger's Persistent Symbol Cache](../cache-design.md): the cache page.
- [How a Lookup Is Decided](./lookup.md): how a stored analysis is used,
  widened, narrowed and written back.
- [Damaged Stored Analyses](./robustness.md): which damaged data is refused.
