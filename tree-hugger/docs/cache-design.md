# Tree Hugger's Persistent Symbol Cache

`hug` stores the analysis of every source file it reads in one SQLite
database, so a second run over unchanged files reads the stored analysis
instead of parsing the files again. You do not have to do anything to use it,
the output never depends on it, and clearing it is always safe.

```console
$ hug --verbose functions src/shapes.rs
  - public method area(self) -> f64 [in type Square] src/shapes.rs:3:5
  - public function helper() -> u32 src/shapes.rs:5:1
cache: 0 hits, 0 partial hits, 1 misses; parsed 1 files, 1 definition captures, 0 diagnostics runs

$ hug --verbose functions src/shapes.rs
  - public method area(self) -> f64 [in type Square] src/shapes.rs:3:5
  - public function helper() -> u32 src/shapes.rs:5:1
cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files, 0 definition captures, 0 diagnostics runs
```

The first run parses the file and stores its analysis (a **miss**); the
second finds the stored analysis and parses nothing (a **hit**). This page
explains how to use, locate and maintain the database, and when a stored
analysis is used, widened or replaced. Four detail pages go further, one
of them planned:

- [Stored Analyses and Their Key](./cache-design/entry-format.md): what the
  key is made of, how a file's identity and IDs are decided, what
  invalidates an analysis, and how the database and its sections are laid
  out.
- [How a Lookup Is Decided](./cache-design/lookup.md): the full lookup,
  which sections a query reads, widening, narrowing, and how a write merges
  with what is already stored.
- [Damaged Stored Analyses](./cache-design/robustness.md): exactly which
  damaged, foreign or outdated data is refused, and what happens instead.
- [The Symbol Index](./cache-design/symbol-index.md) (planned): multi-file
  declaration and relationship queries (`hug index`), what their answers
  mean, and the layout-2 database that stores them. The simpler
  [scope inventories](#scope-inventories) below exist today.

## Using the cache

From the CLI there is nothing to do: every command that analyzes source
(`symbols`, `functions`, `types`, `classes`, `imports`, `lint` and `refs`)
uses the cache unless you pass `--no-cache`, which neither reads nor writes
it. `god-files` only measures file sizes and does not use it.

```sh
hug --json symbols src/lib.rs            # cold: parses, analyzes, stores the analysis
hug --json symbols src/lib.rs            # warm: reads the stored analysis, parses nothing
hug --json symbols --no-cache src/lib.rs # never touches the database
```

The output of all three runs is byte-for-byte identical. The cache only saves
work; it never changes an answer.

Cache use and cache failures print nothing unless `--verbose` is given (it
goes before the command, as above). A stored analysis that cannot be used is
recomputed, and a write that fails is ignored. With `--verbose`, `hug`
prints each such failure on stderr and ends with one stats line:

```text
cache: src/shapes.rs: malformed stored analysis: section checksum mismatch
cache: 0 hits, 0 partial hits, 1 misses; parsed 1 files, 1 definition captures, 0 diagnostics runs
```

A **partial hit** is a stored analysis that held part of what the command
needed and was widened (see
[When a stored analysis is used](#when-a-stored-analysis-is-used)). A file
that simply has no stored analysis yet is counted as a miss but not listed.
Under `--no-cache` the stats line starts `cache: disabled;`, and a
`--prelude` run adds `, N reused in this run` for files analyzed once for the
prelude and reused by the scan.

### From the library

The same cache is available to library callers as
`tree_hugger::cache::SymbolCache`. Read the file once with `SourceFile` and
hand it to the cache with a `SymbolQuery`:

```rust
use tree_hugger::cache::{CacheLookup, SymbolCache};
use tree_hugger::{Capability, SourceFile, SymbolKindV2, SymbolQuery};

let cache = SymbolCache::configured()?; // TREE_HUGGER_DB, else ~/.tree-hugger.db
let query = SymbolQuery::new()
    .kinds([SymbolKindV2::Function, SymbolKindV2::Method])
    .capabilities([Capability::Containment]);
let cached = cache.query(SourceFile::read("src/lib.rs")?, &query)?;
if cached.lookup == CacheLookup::Hit {
    // nothing was parsed or analyzed
}
let records = cached.result.index.symbols;
```

`SymbolCache::open(path)` uses a database at a path you choose instead. The
database is opened (and created when absent) on first use, not when the
cache is built. `cached.result` is exactly what `SourceFile::query` returns
for the same query without a cache. `cached.lookup` says how the stored
analysis was used (`Hit`, `WidenedCapabilities`, `WidenedKinds` or `Miss`
with its reason), and `cached.write_error` holds a failed write, if any.

## Where the database lives

There is one database per user, shared by every scan root and every
checkout:

| Setting | Database |
|---|---|
| `TREE_HUGGER_DB` set to an absolute path | that path |
| `TREE_HUGGER_DB` set to a relative path | that path, relative to the directory `hug` runs in |
| `TREE_HUGGER_DB` unset | `.tree-hugger.db` in your home directory |
| `TREE_HUGGER_DB` set but empty | an error; scans run uncached |

`TREE_HUGGER_DB` is read as an operating-system path, so it is written the
way your platform writes paths (`C:\Users\me\th.db` on Windows). Under WAL
mode (see [Concurrent runs](#concurrent-runs-and-writes)) SQLite keeps two
companion files next to the database, `-wal` and `-shm`; they belong to it.

`hug cache path` prints the path without opening or creating anything:

```console
$ hug cache path
/home/me/.tree-hugger.db
$ TREE_HUGGER_DB=/tmp/scratch.db hug cache path
/tmp/scratch.db
```

Pointing `TREE_HUGGER_DB` at a fresh path gives a run a private cache. That
is how tests isolate it, and it is the way to start over when a database
cannot be cleared.

Earlier versions of Tree Hugger kept one JSON file per file under
`<temp>/tree-hugger/cache/`. Those files are never read, changed or deleted;
remove the directory yourself if you want the space back.

### When the database cannot be used

The cache is optional. When the database cannot serve, every file is
analyzed in memory and the output is unchanged; nothing is written. That
happens when:

- there is no usable path (`TREE_HUGGER_DB` is empty, or there is no home
  directory and the variable is unset);
- the file is another application's SQLite database, a Tree Hugger database
  of a layout this version does not know, or not a SQLite database at all;
- the database stays locked by another process past a short timeout, or
  cannot be opened, read or put in WAL mode.

A file that is not a Tree Hugger database is never changed: `hug` refuses it
before writing anything. With `--verbose`, the reason is printed once per
run, not once per file, by every command that uses the cache, including
`blast-radius` and a `--changed` comparison whose lookups the scan never
sees:

```text
cache: uncached fallback: not a Tree Hugger database (foreign application id)
```

## Maintaining the database

`hug cache` has three subcommands. None of them scans or parses source.

```sh
hug cache path               # print where the database is
hug cache clear              # delete every stored analysis, keep the file
hug cache dump src/lib.rs    # print the stored analysis of this file's current bytes as JSON
```

`clear` empties the database in one transaction and keeps the file, so a
scan running at the same time keeps working and refills it. It succeeds when
no database exists, and refuses (exit status `1`) a database it does not
recognize or cannot lock. `dump` is read-only: it shows what is stored for
the file's bytes as they are now, or fails when nothing usable is stored.
[Using the `hug` CLI](./cli.md#cache) gives every option, the output and the
exit status.

The database grows as files change, because the analysis of a file's old
bytes stays stored. Clearing it is always safe; the next run parses again.

Removal is also automatic. Publishing a [scope inventory](#scope-inventories)
runs a **collection** when none ran in the last 24 hours. It removes:

- an inventory whose root directory no longer exists, or that nothing has
  published or confirmed for 30 days;
- an analysis that no inventory lists and no run has used for 30 days.

An unused analysis is never needed for a correct answer, so removing one only
means its file is parsed again. `hug` itself publishes no inventory; a
database only `hug` uses grows until you clear it.

## Scope inventories

Each stored analysis describes one file. A **scope inventory** adds the piece
that is missing to answer for a whole directory: which source files it had,
and which stored analysis each one matched. With it, a caller gets every
declaration of a package without listing a folder or opening a source file.
Darkmatter's symbol functions use inventories for editor suggestions, where a
fast answer that may be a little old is better than a slow current one.

Suppose a package holds `src/lib.rs` and `src/io.rs`. A program that indexes
it does three things:

```rust
use tree_hugger::cache::{ScopeName, SymbolCache};
use tree_hugger::{SourceFile, SymbolQuery, SymbolScope};

let cache = SymbolCache::configured()?;
let query = SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member]);

// 1. Claim the scope before listing it.
let claim = cache.begin_scope(ScopeName::directory("/work/demo"))?;
// 2. Analyze every file, through the cache.
let mut files = Vec::new();
for path in ["/work/demo/src/lib.rs", "/work/demo/src/io.rs"] {
    files.push((path.into(), cache.query(SourceFile::read(path)?, &query)?.analysis));
}
// 3. Publish the whole list at once.
cache.publish_scope(&claim, files)?;

// Later, or in another process: no listing and no source read.
let stored = cache.stored_scope(&ScopeName::directory("/work/demo"), &query)?;
```

Two programs may index the same scope at the same time, and a file may
change while one of them works. These rules keep every reader's answer
consistent:

- **A reader sees one whole inventory**, the previous one or the new one,
  never a mixture. Publishing is one transaction, and a reader takes the list
  and the declarations in one transaction too.
- **A slow publisher cannot replace a newer inventory.** Each inventory has a
  **generation** that goes up by one when the list changes. A claim remembers
  the generation it saw, and a publication whose claim is out of date changes
  nothing.
- **An inventory is complete or not published.** If any listed analysis is
  not in the database, nothing changes.
- **Confirming an unchanged scope keeps its generation** and moves only the
  time it was last verified, so a reader can tell how old its answer may be.

| `publish_scope` returns | Meaning |
| --- | --- |
| `Published { generation }` | the inventory is now exactly your files |
| `Unchanged { generation }` | it already was; it now counts as verified just now |
| `Superseded` | someone else published after your claim; read theirs |
| `Incomplete { missing }` | that many of your files have no stored analysis |

A reader gets `None` for a scope nobody has published, which is different
from an empty inventory: that one says the scope holds no source file. A
stored file whose analysis is damaged, or lacks something the query asks for,
is reported as unusable (`UnusableFile`) instead of as a file without
declarations.

## One analysis per file content

A stored analysis is addressed by **content**, not by path. Its **key** is a
digest of:

1. the file's bytes;
2. its language, and whether that language was forced with `--language` or
   detected;
3. a **fingerprint** of everything else that decides the file's records: the
   schema version, the Tree Hugger version and extractor revision, the
   compiled grammar, and the text of the queries the analysis runs;
4. whether a JavaScript or TypeScript file has a module extension (`.mjs`,
   `.cjs`, `.mts`, `.cts`), which changes how it is analyzed.

So a stored analysis goes stale in exactly two ways: the file is edited, or
Tree Hugger is upgraded in a way that changes what it extracts. Either one
gives the next run a new key, and the old analysis is never read for that
file again. Nothing is migrated.
[Stored Analyses and Their Key](./cache-design/entry-format.md#the-fingerprint)
lists every fingerprint input.

Nothing about the request is in the key. `hug functions` and `hug lint` over
the same unchanged file use the same stored analysis: it records which
symbol kinds and which analysis results it holds, and each command takes
what it needs from it.

The path is not in the key either, and nothing stored depends on it. A file
reached from two scan roots, a copy of it in another checkout, and an
identical file elsewhere in the same repository all share one analysis:

```sh
cd ~/work/app        && hug functions src/shapes.rs   # miss: stores the analysis
cd ~/work/app-review && hug functions src/shapes.rs   # hit: same bytes, other checkout
```

Every path and ID in a stored analysis is rebuilt for the file that reads
it, so each checkout still sees its own absolute `file_path` and its own
IDs. Paths in JSON output are made relative to the scan root after the
lookup ([Symbol Reports](./symbol-reports.md)), and so is the file prefix of
a qualified name
([Qualified names](./symbol-kinds-and-visibility/scope-and-qualified-names.md#qualified-names)).
The filters a command applies (scope, visibility, names, test flags,
signature shape) also run after the lookup, so a stored analysis always
holds every record of the kinds it covers.

### File identity

A file can be named many ways: `src/lib.rs`, `./src/../src/lib.rs`, its
absolute path, a symlink to it, or (on macOS) `/var/…` and `/private/var/…`
for the same temporary file. All of them are one file. Tree Hugger reads the
file through the name you give and then analyzes it under its **identity**:
the path made absolute, with `.`, `..` and every symlink resolved.

```text
src/lib.rs                  ┐
./src/../src/lib.rs         │
/repo/src/lib.rs            ├──> identity /repo/src/lib.rs ──> one file_path, one set of IDs
lib_link.rs -> src/lib.rs   ┘
```

What this means in practice:

- **A symlink is reported as its target**: the same records, the same
  `file_path` and the same IDs. Language detection reads the identity too,
  so a symlink named `script` that points at `script.rs` is Rust.
- **A file is listed once**, even when you name it twice under different
  spellings, or name it and also match it with a glob.
- **IDs follow the identity.** A declaration's ID is built from its file's
  identity, so it is the same whichever spelling or scan root reached the
  file. Because the identity is absolute, IDs differ between two checkouts
  in different directories, even though they share one stored analysis.
- **Errors use the name you gave.** A missing file is reported under your
  spelling, not the resolved one.

The identity is never shown directly: JSON paths are relative to the scan
root and terminal paths relative to the Git root. The Windows spelling rules,
what happens when a path cannot be resolved, and what changes a
declaration's ID are in
[Stored Analyses and Their Key](./cache-design/entry-format.md#file-identity).

## What is stored

Each stored analysis is one row that records its **coverage** (the symbol
kinds and analysis results it holds) plus a few independent **sections**,
each compressed and checksummed on its own:

| Section | Holds | Present |
|---|---|---|
| Items | item and member declaration records | always |
| Locals | local declaration records | always |
| Imports | imports, exports and the re-export report | always |
| Occurrences | reference occurrences and their coverage | only when references were computed |
| Diagnostics | lint and syntax diagnostics | only when diagnostics were computed |

A query reads only the sections it needs: a plain `hug functions` reads the
items alone and never decodes the file's locals, documentation, metrics,
imports or reference evidence.
A section that was computed and found nothing is stored as an empty list,
which is different from a section that was never computed and has no row.
[Stored Analyses and Their Key](./cache-design/entry-format.md#sections)
describes the layout, and `hug cache dump` shows it for any file.

## When a stored analysis is used

A lookup has one of four outcomes:

| Outcome | When | Work done |
|---|---|---|
| **Hit** | the stored analysis holds every requested symbol kind and analysis result | none |
| **WidenedCapabilities** (partial hit) | it holds every requested kind, but not every requested analysis (references, diagnostics, docs, …) | the missing passes only; a parse when they need the syntax tree |
| **WidenedKinds** (partial hit) | it lacks a requested kind | one parse for the union of what is stored and what is requested |
| **Miss** | nothing is stored for these bytes, the stored analysis is damaged, or the database cannot be used | a full parse and analysis |

Every outcome but a hit stores the analysis again, and a widened analysis
holds the union of the old and the new work. That is why the cache keeps
paying off as you run different commands over the same files: after
`hug symbols`, `hug functions` is a complete hit.

```mermaid
flowchart TD
    Q["hug runs a command over a file"] --> K["compute the key from the<br/>file's bytes, language and fingerprint"]
    K --> RS["read only the sections<br/>this query needs"]
    RS --> V{"stored, intact, and consistent<br/>with its coverage and the source?"}
    V -- no --> M["Miss: parse and analyze"]
    V -- yes --> C{"covers every requested<br/>kind and analysis?"}
    C -- yes --> H["Hit: nothing is parsed"]
    C -- "missing analyses" --> WC["WidenedCapabilities:<br/>run the missing passes"]
    C -- "missing kinds" --> WK["WidenedKinds: parse once<br/>for the union"]
    M & WC & WK --> W["write, merged with what is stored now:<br/>keep it, replace it, or store the union"]
    H & W --> N["trim the result to exactly<br/>what was requested"]
    N --> F["apply the scan root, file-wide<br/>test rules and filters"]
```

For example, over one unchanged `shapes.rs`:

| Run | Stored before | Outcome | Stored after |
|---|---|---|---|
| `hug functions` | nothing | Miss | functions, methods, constructors |
| `hug functions` | as above | Hit | unchanged |
| `hug types` | function kinds | WidenedKinds (one parse) | function and type kinds |
| `hug functions` | as above | Hit | unchanged |

The last two steps of the flow are what keep cached and uncached output
identical. A result is first **narrowed**: kinds and analysis results that
were not asked for are dropped, so a narrow request served from a wide
analysis equals an uncached run of the narrow request. It is then
**finished**: the scan root's prefix is added to qualified names, the rules
that make a file a test file are applied, and the command's filters drop the
records they do not match. Because the analysis is stored before this step,
it never depends on the scan root or the filters.

[How a Lookup Is Decided](./cache-design/lookup.md) gives the full decision,
which analysis passes can widen a stored analysis without parsing, and why
test flags are partly stored and partly decided after every lookup.

## Concurrent runs and writes

Many `hug` processes, and many threads in one process, can use the database
at once. SQLite's write-ahead log (WAL) lets readers keep reading while one
writer commits. Inside one process, each database has one reader thread and
one writer thread; queued reads and writes are batched, up to 64 per
transaction, and a waiting connection gives up after 250 ms rather than
stalling a scan.

A write never blindly overwrites. Inside its transaction it compares its
coverage with what is stored at that moment:

| Stored now | Result |
|---|---|
| nothing, or a damaged analysis the writer had found | the new analysis is stored |
| an analysis that already covers the new one | the stored one is kept |
| an analysis the new one covers | the new analysis replaces it |
| neither covers the other (another run stored different kinds) | the file is analyzed for the union, and the union is written |

If other writers keep storing incomparable coverage, the writer gives up
after three attempts and reports the contention as a write error. Whatever
happens to the write, the command's own result is already complete and is
returned unchanged.

## Damaged and outdated analyses

A stored analysis is used only when every section it needs is intact (its
checksum and length match and it decodes completely), was written in the
current section format, and agrees with its coverage, with the other
sections and with the file's text. Anything else is a miss with a reason,
and the file is analyzed again: a damaged analysis is never served as an
empty or partial result, and the next write replaces it.

```text
cache: src/shapes.rs: malformed stored analysis: section checksum mismatch
cache: src/shapes.rs: stored analysis for a different section wire version
cache: src/shapes.rs: inconsistent stored analysis: <what disagreed>
```

[Damaged Stored Analyses](./cache-design/robustness.md) lists every check.

## What is not cached

- Parse trees: a widened analysis that needs the syntax tree parses the file
  again.
- `--prelude` resolution (each prelude file's analysis goes through the cache
  like any other and is reused within one run), and external lint adapters
  such as Oxlint.
- Lint policy (`--deny`, `--warn`, `--allow`, `--strict`), which is applied
  after the cache.
- Relationships across files: each stored analysis describes one file's
  bytes, and a [scope inventory](#scope-inventories) only lists files.

`InProcessCache` and `InMemorySymbolCache` remain in the library for callers
that want an in-memory map, but `hug` does not use them: each file is visited
once per run, so they would only add copies.

## Related pages

- [Stored Analyses and Their Key](./cache-design/entry-format.md): the key,
  file identity, the fingerprint, the database layout and the sections.
- [How a Lookup Is Decided](./cache-design/lookup.md): the full lookup,
  widening, narrowing, test flags and merged writes.
- [Damaged Stored Analyses](./cache-design/robustness.md): which damaged data
  is refused, and the tests that pin it.
- [The Symbol Index](./cache-design/symbol-index.md) (planned): the
  multi-file index, its query and refresh contracts, and layout 2.
- [Using the `hug` CLI](./cli.md#cache): `hug cache path`, `clear` and
  `dump`.
- [Symbol Reports](./symbol-reports.md): the commands that read the cache and
  their output.
- [Symbol Records](./symbol-records.md): the records a stored analysis holds.
