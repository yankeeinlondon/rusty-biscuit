---
kind: feature
name: blast-radius
date: 2026-11-26
status: draft-spec
area: tree-hugger
packages:
  - tree-hugger
  - tree-hugger-cli
  - sniff
depends-on:
  - 2026-10-08-scoped-references
  - 2026-10-09-changed-files-filter
  - 2026-10-11-reexports-all-languages
$schema:
  status: |-
    enum(
        draft-spec,
        finalized-spec,
        planned,
        implemented,
        review-findings,
        human-in-the-loop,
        completed,
        on-hold,
        abandoned
    ) -> an indicator of progress for this specification
  reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
  reviewed_by: string -> the agent and model used in the spec review
  reviewed_on: date -> the date the spec was reviewed
  review_iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
  clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
  implemented: boolean -> indicates whether this spec's plan has been implemented
  implemented_by: string -> the agent who implemented the plan
reviewed: false
implemented: false
---

# Spec: Symbol Blast Radius and `hug blast-radius`

## Problem

Tree Hugger can list the declarations in changed *files* (`--changed`) and
the references to one declaration inside its own file (`hug refs`). It cannot
answer the two questions a developer or agent asks before committing or
reviewing:

1. Which symbols did I actually change?
2. Which other symbols depend on them?

`--changed` reports a changed file whole and never reads source from a
commit, so one edited function lists every declaration beside it. References
stop at the file boundary, so a caller in another file is never found. The
only cross-file resolution today is the Rust `--prelude` lookup.

## Goal and boundaries

Add a library capability, exposed as `hug blast-radius`, that:

- compares the working tree with a base commit and reports each **changed
  symbol** (added, removed, modified), not each changed file;
- reports the **dependents** of those symbols, in the same file and across
  the files of the current package, each with the evidence that supports it;
- keeps a persistent cross-file index so the second question stays fast;
- gives `hug refs` the same cross-file resolution, so the two commands share
  one reference model.

Tree Hugger has no external users yet, so this spec prefers the design that
is right in the long term over preserving current assumptions: the per-file
JSON cache is replaced, not kept beside a second store, and the documented
one-file limit of references is lifted, not worked around.

```bash
hug blast-radius                      # working tree vs HEAD, current package
hug blast-radius --base upstream      # vs the merge base with the branch's upstream
hug blast-radius --base default       # vs the merge base with the remote default branch
hug blast-radius --base v1.4.0        # vs an explicit local ref
hug blast-radius --no-dependents      # changed and removed symbols only
hug functions --changed               # only the functions that changed
hug functions --changed-files         # every function in a changed file
hug blast-radius --depth 2 --json     # dependents of dependents, as JSON
```

All behavior lives in the `tree-hugger` library; the CLI parses arguments and
renders. Not in this feature:

- dependents in another package of a monorepo, or in another repository
  (a follow-on spec; the default scope here is the current package);
- receiver type inference: a method called through a value of unproven type
  stays a name-only suggestion, as in `hug refs`;
- fetching: no command here touches the network;
- deciding which tests to run from the result.

## Choosing the base

One flag, `--base`, replaces a family of switches. The compared content is
always the **on-disk working tree** (staged, unstaged and nonignored
untracked files included), as with `--changed`.

| `--base` | Base commit |
|---|---|
| `head` (default) | `HEAD`: uncommitted changes only |
| `upstream` | merge base of `HEAD` and the current branch's upstream tracking ref |
| `default` | merge base of `HEAD` and the remote's default branch (`origin/HEAD`'s target) |
| any other value | that local ref, tag or commit, compared directly |

- `upstream` and `default` use the **merge base**, so commits that landed on
  the other branch after this one forked are not reported as this branch's
  changes.
- Only local remote-tracking refs are read. The report names the base commit
  it used, so a stale tracking ref is visible.
- `upstream` on a branch with no upstream is an error that names
  `--base default`; it does not substitute silently.
- A ref literally named `head`, `upstream` or `default` is written
  `refs/heads/<name>`.
- An unborn `HEAD` under `--base head` is valid: every symbol is added.

The resolution belongs in sniff: `ChangedBase` gains the upstream and
default-branch merge-base forms, and `--changed` and `--changed-files`
accept the same vocabulary (`--changed=upstream`), so the flags cannot
drift. The checkout-ownership rules of `--changed`
(aliases, nested repositories, submodules, linked worktrees) apply unchanged;
that logic moves from the CLI into the library so both features share it.

## Changed symbols

For each changed file the library analyzes two sources, the base blob and
the on-disk file, and compares their declaration records. This requires a
`SourceFile` built from bytes and a logical path, which does not exist today.

### Matching

A declaration in the base is matched to one in the working tree by the parts
of its identity that do not depend on location. The stable key's ordinal
alone is not enough: `Display::fmt` and `Debug::fmt` on one type are
`X::fmt::0` and `X::fmt::1`, so inserting an `impl` renumbers the rest.
Matching therefore runs in this order:

1. **Key**: language, kind, in-file qualified name, and the declaration's
   implemented trait or interface (`relations.implements`) when it has one.
2. **Within a group that still shares a key** (`#[cfg(unix)]` and
   `#[cfg(windows)]` twins, `impl IntoIterator for X` and `for &X`, C++
   overloads): declarations with equal token fingerprints are paired first
   and are unchanged; the rest are paired by equal header fingerprint, then
   by ordinal.
3. Whatever is left unpaired is `added` or `removed`.

Step 2 makes a false `modified` from renumbering impossible by construction,
for every language, without per-language disambiguators. A file Git reports
as renamed is compared with its base path.

### What counts as modified

A matched declaration is `modified` when its **token fingerprint** differs:
the BLAKE3 hash (via `biscuit-hash`) of its syntax leaves in order, with
comment nodes excluded and whitespace not represented. Reformatting a
function therefore changes nothing by default.

`--include formatting-changes` adds the matched declarations whose
fingerprint is equal but whose source text differs (whitespace, line breaks,
ordinary comments), as class `formatting`. They never have dependents
listed: nothing that uses the declaration can be affected.

Each modification carries a class, so a reader can tell breakage from a
behavior change:

| Class | Meaning |
|---|---|
| `signature` | the declaration header differs (name aside): parameters, return type, generics, modifiers, visibility, declared relations |
| `body` | only the body differs |
| `docs` | only the attached doc comment differs |
| `formatting` | only whitespace or ordinary comments differ; reported only under `--include formatting-changes` |

`signature` outranks `body`, which outranks `docs`; a declaration reports the
highest class that applies and lists the others.

### Attribution

- The **innermost** changed declaration is reported. A changed method does
  not make its class, `impl` or module `modified`; the container is listed
  only as the context of its changed member, unless its own header changed.
- A change inside a local (a nested closure, a local variable) is attributed
  to the nearest enclosing item or member, matching the default scopes of
  `hug symbols`.
- Enum variants and fields are declarations in their own right, but their
  recorded span today is the name token alone (`Io` for
  `Io(std::io::Error)`), so an edit to a variant's payload or a field's type
  cannot be seen on the record. This feature extends the declaration span of
  variants and fields to the whole member (an extracted-record change, so
  `EXTRACTOR_REVISION` is bumped); the change is then attributed to the
  member, not to its enum or struct.
- A change outside every declaration (imports, file-level statements) is
  reported once per file as a `file_level` change with no symbol.
- A symbol renamed in place is one `removed` and one `added` record. When
  both have the same body fingerprint, each names the other as a
  `likely_rename`.
- A base or working-tree file that cannot be parsed is reported as
  `unanalyzable` for that file; the run continues and exits `1`, as failed
  files do elsewhere.

### `--changed` on the declaration commands

Today `--changed` on `functions`, `types`, `symbols` and `classes` selects
whole files: every declaration in a file Git reports as changed, about 17
times more than actually changed in the measured history. With changed
symbols available, the name is given the meaning it suggests:

| Flag | Selects |
|---|---|
| `--changed[=BASE]` | declarations that are `added` or `modified` against the base (formatting-only edits excluded) |
| `--changed-files[=BASE]` | every declaration in a changed file: today's `--changed`, renamed |

- `--changed` composes with every selector and output mode those commands
  already have (`--stats`, `--tree`, `--json-full`, the export formats), so
  `hug blast-radius` does not re-implement them.
- These commands list current declarations, so a removed symbol cannot
  appear; removed symbols are reported by `hug blast-radius` only.
- A record selected by `--changed` carries its change and classes in the
  JSON report.
- The two flags conflict with each other. Both analyze the base version of
  each changed file through the same content-addressed store, so the base
  side is a cache hit after the first run.

## Dependents

A declaration **D depends on** a changed symbol **S** when an occurrence
owned by D refers to S, or when D declares a type relation
(`extends`/`implements`) to S. An occurrence with no owning declaration makes
the file-level region the dependent. A re-export of S is a transparent hop:
dependents of the forwarded name are dependents of S at the same distance.

Every dependent carries the evidence tier that supports it. The tiers extend
the existing confidence vocabulary and never claim more than was proven:

| Tier | Evidence |
|---|---|
| `established` | a `Scoped` occurrence in S's own file |
| `resolved` | the occurrence is bound to an import, or written as a path (`crate::a::f`, `Type::f`, `Enum::Variant`), that resolves to S's file and declaration |
| `name_only` | the same name is used with no proof it means S (method calls through a receiver, ambiguous or unresolved imports) |

- **`name_only` dependents are counted, not listed, unless they are few.**
  When a changed symbol has name-only candidates in at most five files they
  are listed like the other tiers; above that the report prints one line
  with the number of occurrences and files, and `--include name-only` lists them.
  Measured over this repository, 86% of changed symbols fall under the
  threshold, while a changed method named `new` has 11,300 candidates in 785
  files. The JSON report always carries the counts and carries the list
  under the same rule.
- An occurrence that the file's own scoping binds to something else (a local
  declaration of the same name) is never a candidate.
- **Member uses are resolved from declared types, never inferred.** See
  [Member access](#member-access). Fields resolve well this way; methods
  mostly do not, and a changed method says so in one line, so an empty
  `resolved` list is not read as "no callers".
- **Removed symbols** are searched too: a reference whose import resolves to
  the changed file but finds no such declaration any more is a dependent of
  the removed symbol, flagged `dangling`. These are the most likely
  breakages.
- **Scope**: the current package, found the way a normal scan finds it.
  References from outside the package are not searched, and the report says
  so in one line.
- **Depth**: direct dependents by default. `--depth N` follows dependents of
  dependents; each record carries its distance, and a path's tier is its
  weakest edge. Only `established` and `resolved` edges are followed
  past the first hop.
- `--no-dependents` skips this half entirely and needs no index.

### Member access

A use of a field or method through a value (`p.x`, `p.run()`) can only be
tied to a declaration by knowing the type of `p`. Tree Hugger does not infer
types, but a type is often **written**, and a written type is evidence:

| Form | Receiver type comes from |
|---|---|
| `self.x`, `self.f()` (`this` in other languages) | the enclosing type |
| `p.x` where `p` is a parameter | the parameter's declared type |
| `p.x` where `p` is a local with a declared type | the declaration |
| `p.x` where `p` is initialized by a struct literal or by a constructor whose declared return type is the type itself | the initializer |
| `a.b.x` | each step's declared field type |
| struct literal `P { x: … }`, struct pattern `P { x, .. }` | the written type name |

The written type is resolved like any other path, through
[import resolution](#import-resolution), after removing references and the
language's standard owning pointers. A use tied this way is `established`
in the declaring file and `resolved` elsewhere. Every other receiver (an
unannotated local bound to a call result, a closure parameter, a pattern
binding, a call chain, a generic parameter) stays `name_only`.

For this to work, **field uses become occurrences**, which they are not
today (`p.x` records only `p`): field reads and writes, struct-literal
initializers and struct-pattern fields are recorded with the member's name
and the receiver as written. In the measured Rust code that adds about 8% to
the occurrence count, and 77% of field uses are provable by the forms above.

The same layer serves methods and is shared with `hug refs`. For methods it
proves much less (most receivers are call chains or unannotated locals), and
that limit is reported, not hidden.

### Import resolution

Resolving an import specifier to a file and a declaration is a new,
per-language layer in the library, and it is not private to this command.
`hug refs` adopts it in this feature: its report gains the
`resolved` tier for callers in other files of the package, and the
"resolved within one file" limit and its notice are removed for languages
that have a resolver.

**First pass:**

| Language | Resolved | Reported as limited |
|---|---|---|
| Rust | the crate's module tree (`mod`, `foo.rs`, `foo/mod.rs`, `#[path]`), `crate::`/`self::`/`super::` paths, `pub use` chains, **glob imports** (followed to a fixed point), type-qualified paths through a package-wide index of `impl` members (`Type::f`, `Self::f`, `Enum::Variant`), `self.f()` to a method of the enclosing type, paths written inside macro invocations | member uses whose receiver type is not written (see [Member access](#member-access)), items generated by macros and derives (`X::default()`), associated items of generic parameters, other crates |
| TypeScript, JavaScript | relative specifiers with extension and `index` probing, `tsconfig.json` `baseUrl`/`paths`, the package's own `exports`, barrel re-exports, `require()` with a literal | dynamic `import()`, computed specifiers, other packages |
| Python | relative imports, absolute imports rooted at the package (`pyproject.toml`, `src/` layout, `__init__.py`) | `from x import *` without a literal `__all__`, `importlib`, path manipulation |

**Second pass:** the remaining supported programming languages (Go, Java,
C#, C, C++, Swift, Scala, PHP, Perl, Lua, Bash, Zsh), each with the same
contract. Until a language has a resolver, its cross-file dependents are
`name_only`, and the report states that the language has no import
resolution.

Whatever a resolver cannot prove degrades to `name_only` with a coverage
reason; it never guesses. When a path matches several trait impls of one
type (`from`, `try_from`), every match is a candidate and the edge is
`name_only`.

Glob imports are not optional: in the measured crates they carry more
cross-file edges than named imports do. Resolving them needs every import
and declaration of the package at once, which is what the database's index
tables provide. Two defects in today's import records are fixed here because
the resolver depends on them: `use super::super::*;` produces no import
record at all, and `use super::*;` produces one named `super`.

## One store: the Tree Hugger database

The existing cache holds one JSON entry per file path under the system
temporary directory. It cannot answer "who imports this?", it stores every
checkout of a repository separately, and it decodes a whole entry to read
any part of it. This feature replaces it with one SQLite database in user
scope, designed around three measured facts (see
[Spike findings](#spike-findings)): decoding entries is about two-thirds of
the CPU of a warm run; 68% of stored records are locals that most commands
never read; and a record's identity needs its path only for a hash that
costs nothing to recompute.

The JSON cache and its code are removed; nothing migrates, because every
entry can be recomputed.

```mermaid
flowchart LR
    F["file<br/>(path → content key,<br/>package root)"] --> A
    B["base blob from Git<br/>(content only)"] --> A
    A["analysis<br/>content key + section → blob"] --> I["index tables<br/>content key → names,<br/>imports, exports, members"]
    P["package<br/>(root, last used)"] --> F
```

### Analysis is addressed by content

An analysis is keyed by **what was analyzed**, not where it was found:
content hash, language and implementation version (crate version plus
`EXTRACTOR_REVISION`).

- A few results depend on the file's name today: the grammar chosen for an
  extension, and test-file naming conventions. Those inputs enter the key as
  explicit facts (the grammar, "named as a test file"), never as the path,
  so two files with equal content and equal facts share an analysis.
- Stored records hold no path. A record's `id` and the path parts of its
  keys are derived when it is read, from the path it was reached by.
- Every checkout, worktree and clone of a repository shares one copy of each
  unchanged file's analysis. This repository's five worktrees stop costing
  five copies.
- The base side of a comparison is the same store: the blob Git returns for
  the base commit is looked up by its content, and is usually already
  there, because it was a working-tree file once.
- A file that moves, or a branch that is switched away and back, is a hit.

### Sections, not one entry

An analysis is stored as independent **sections**, one row each, and a
command reads only the sections it needs:

| Section | Read by |
|---|---|
| items and members | every declaration command |
| locals | `--scope local`, `--all-scopes`, `functions`/`types` nested declarations, references |
| imports and exports | `imports`, re-exports, import resolution |
| occurrences and reference coverage | `refs`, `blast-radius` |
| documentation and metrics | selectors and outputs that ask for them |
| diagnostics | `lint` |

- The sections a file has **are** its coverage: a partial hit is a missing
  section, computed and added without rewriting the others. This replaces
  the coverage bookkeeping an entry carries today.
- Each section is encoded with `postcard` (a compact positional format
  with a documented, stable wire format) over dedicated storage types,
  decoded into owned values, compressed, and stored with a checksum of its
  bytes. A zero-copy format was considered and rejected: its measured floor
  is 15 ms better over this whole repository, every consumer needs owned
  public records anyway, and archived types would spread through the read
  path. The public record types are not used for storage: their serde
  attributes (omitted empty fields, tagged enums) only round-trip in
  self-describing formats, and per-record constants (schema version,
  provenance, language) belong once per section.
- A section whose checksum, version or decoding fails is refused and
  recomputed, never served as empty.
- `hug cache dump <file>` prints a file's sections as JSON, since they are
  no longer readable on disk.

### Paths, packages and the cross-file index

- `file`: one row per path seen, with its content key and package root. It
  is the only path-dependent table.
- `package`: one row per package root, with when it was last used.
- **Index tables**, keyed by content key and written with the sections they
  derive from: declared names (kind, name, key within the file), imports
  (source as written, imported name), exports, `impl` members by type name,
  and the distinct names a file uses. "Which files of package P use name
  N?" joins a name to content keys, then to `file` rows of that package.
  The detail is then read from those files' sections.

Storing every record as its own row was measured and rejected: twice as slow
to read, many times slower to write, and three times the size.

### Rules

- **Location**: `~/.tree-hugger.db`, overridden by `TREE_HUGGER_DB` (which is
  how tests isolate it, replacing the `TMPDIR` technique). `rusqlite` with
  the `bundled` feature, as `biscuit-icon`, `dmls` and `claudine` use.
- **A cache result equals the uncached result**, for every command, as
  today. `SymbolCache` keeps its role as the library entry point; its
  storage changes underneath it.
- **Freshness** needs no invalidation: a changed file has a new content key.
  Its `file` row is repointed; the old analysis stays until collected.
- **Reads**: one connection reads sections inside one read transaction and
  hands the bytes to the workers that decode them; parallel connections
  were measured and are no faster.
- **Writes**: workers analyze, encode and compress in parallel; one thread
  writes, batching several files per transaction.
- **Collection**, at most once a day on open: delete `package` and `file`
  rows whose root no longer exists or that have not been used for 30 days;
  then delete every analysis and index row that no `file` row references
  and that has not been read for 30 days. There is no size cap.
- **Failure is silent and safe**: a database that cannot be opened, is locked
  past a short timeout, or has an unknown schema version is bypassed for the
  run (and rebuilt when writable); the failure is printed only under
  `--verbose`.
- **Concurrency**: WAL mode, so parallel `hug` runs in any number of
  checkouts share one file. SQLite is kept over a faster embedded key-value
  store because several processes must write to the store at once.
- The index's export rows hold item and member exports only. Today the
  complete index also lists the locals of an exported function as exports
  (`let local` inside `pub fn run`); that is a defect, fixed in this feature.
- `hug cache clear` and `hug cache path` replace "delete the directory" as
  the documented way to reset and locate the store.

## `hug blast-radius`

```text
$ hug blast-radius --base default
Base: origin/main at 3f9c2ab (merge base with HEAD)
Scope: package tree-hugger; references from other packages are not searched.

Modified (signature)
  public function parse(text: &str, strict: bool) -> usize  src/parse.rs:12:1
    established
      - src/parse.rs#run 30:1 — Call parse 34:17
    resolved
      - src/cli.rs#main 8:1 — Call parse 15:9

Removed
  public function legacy_parse  src/parse.rs (base 40:1)
    resolved (dangling)
      - src/compat.rs#shim 4:1 — Call legacy_parse 6:5

Modified (body)
  private method norm(self) -> f64 [in type Point]  src/shapes.rs:6:5
    name_only
      - src/draw.rs#render 20:1 — Call p.norm 24:14

Modified (body)
  public method new() -> Parser [in type Parser]  src/parse.rs:50:5
    name_only: 412 occurrences in 37 files (list with --include name-only)
```

- **Selectors** narrow the changed symbols, with the meaning they have on
  the declaration commands: file filters, `--name`, `--kind`, `--visibility`,
  `--exported`, `--exclude-tests`/`--tests-only`, `--language`,
  `--exclude-files`. `--change added|removed|modified` and
  `--class signature|body|docs|formatting` filter by change.
- **`--include`** widens the report, and may be repeated:
  `formatting-changes` (see
  [What counts as modified](#what-counts-as-modified)) and `name-only` (list
  name-only dependents past the threshold).
- **Output modes**: the default listing, `--json`, `--jsonl`, `--count`. The
  JSON envelope holds the resolved base, the scope, one record per changed
  symbol (its symbol record, change, classes, base and current spans) and
  its dependents (symbol ID, tier, distance, the occurrences as evidence).
- **Rendering** uses `biscuit-terminal` components, with an L2 check for the
  styled view on all three backends.
- **Exit status**: `0` whether or not anything changed; `1` when a file
  failed or Git failed; `2` for an argument error.

## Phases

1. **Base resolution (sniff).** Upstream and default-branch merge-base forms
   of `ChangedBase`; today's `--changed` is renamed `--changed-files` and
   accepts them.
2. **The database.** The content-addressed, sectioned SQLite store replaces
   the per-file JSON cache for every existing command, with the cache
   contract and its tests carried over; path-free stored records; `hug
   cache`.
3. **Changed symbols (library).** From-bytes `SourceFile`, token
   fingerprints, matching, classes and attribution; member spans for
   variants and fields; the changed-path logic moves into the library, which
   gains its `sniff` dependency; symbol-level `--changed` on the declaration
   commands.
4. **`hug blast-radius` without import resolution.** The command, its output
   modes, `established` same-file dependents and `name_only` cross-file
   dependents from the index tables.
5. **Resolution, first pass.** Rust, TypeScript/JavaScript, Python: import
   resolution, field-use occurrences and member access from declared types;
   `resolved` and `dangling` dependents; `--depth`; `hug refs` adopts the
   layer.
6. **Resolution, second pass.** The remaining languages, each with import
   resolution and member access.

Phases 1 and 2 are independent and may run in parallel. Each phase is usable
on its own and lands with its docs.

## Spike findings

Four throwaway spikes were run against this repository on 2026-11-26 before
the spec was finalized. Their code is not kept.

### Symbol matching over real history

The last 400 non-merge commits that modified Rust files (6,216 file pairs)
were replayed: `hug` analyzed the parent and the commit version of each
file, and a comment- and whitespace-free token fingerprint was compared per
declaration.

| Measure | Result |
|---|---|
| Declarations `--changed` would list for those files | 498,247 |
| Declarations actually modified or added | 28,558 (about 6%) |
| Modified, matched by kind + qualified name + ordinal | 13,875 |
| of which false, caused by ordinal renumbering | 2 (one file, `impl From<..>` inserted) |
| False with the implemented trait added to the key | 0 |
| Modified whose header changed (`signature` class) | 1,721 (12%) |
| Matched declarations that differ only in comments or whitespace | 279 (2% of modified) |
| Containers counted as modified only because a member changed | 527 (4%) |
| Declarations sharing kind and qualified name with another | 1,946; 818 once the trait is in the key |

- Symbol-level reporting is worth building: it cuts the file-level list by
  about 17 times.
- Ordinal renumbering is real but rare. The trait in the key removes every
  observed case and more than halves the groups that rely on an ordinal; the
  remaining groups are mostly `#[cfg]` twins and impls that differ only in
  the self type, which the fingerprint-first pairing in
  [Matching](#matching) covers.
- Cosmetic-only edits are uncommon, so ignoring them hides little.
- The innermost-declaration rule matters: without it one in 25 reported
  modifications is a module or type that merely contains the real change.

Limits: Rust only, a lexical tokenizer standing in for syntax leaves, and
"false" detected only where an identical declaration existed on the other
side. Enum variants and fields never registered as modified, because their
recorded span is the name alone (see [Attribution](#attribution)).

### JSON files versus SQLite

A cache was populated by `hug symbols` over the whole repository (6,569
files, 254,816 declarations) and its entries were loaded into three stores.
Times are for all entries, warm page cache, 32 threads.

| Store | Read and parse | Write | Size |
|---|---|---|---|
| JSON files (today) | 1.27 s | 0.06 s | 1,349 MB |
| SQLite, one blob per file | 1.7–2.1 s | 4.2 s | 1,362 MB |
| SQLite, one zstd blob per file | 1.1–1.2 s | 0.4 s | 131 MB |
| SQLite, one row per record | 2.2–2.4 s | 28.3 s | 3,869 MB |

For reference, `hug symbols --count` over the same files takes 5.0 s cold
and 1.2 s warm today.

- A compressed blob per file in SQLite costs nothing against the JSON cache
  and is ten times smaller. Fully relational storage is the wrong shape for
  the per-file read path.
- An indexed name lookup takes about 6 µs, so narrow index tables answer the
  cross-file question cheaply.
- These times parsed entries into generic JSON values, which is far slower
  than Tree Hugger's own typed decoding. They rank the stores correctly but
  overstate decoding; the next spike measures it properly.

Limits: one Linux host with the cache on `tmpfs`; no concurrent writers.
Windows and WSL2 file-locking behavior was not measured.

### Encoding, sections and store overhead

The same 6,569 entries (788,244 records, 68% of them locals) were decoded
into Tree Hugger's real record type. Times are for all entries on 32
threads; "items and members" leaves the locals out.

| Decoding | All records | Items and members only |
|---|---|---|
| JSON (today) | 285 ms | 88 ms |
| MessagePack with field names | 116 ms | 52 ms |
| Floor for any owning decoder (cloning the decoded records) | 53 ms | 23 ms |
| Floor for a zero-copy format (decompress and checksum only) | 38 ms | 14 ms |

- On one thread JSON decoding takes 3.8 s, against the 5.6 s of CPU a warm
  `hug symbols --count` uses in total: about two-thirds of a warm run.
- Splitting locals into their own section cuts decoding 3.2 times for the
  common commands before any change of encoding; a compact binary encoding
  on top is worth another 2 to 4 times.
- A positional binary format does not round-trip through the public record
  types' existing serde attributes, so storage needs its own types.
- The repeated file path is 17% of the JSON bytes. Recomputing an ID per
  record from the path takes 6 ms for all 788,244, so path-free storage is
  free.
- Reading and hashing every source file takes 8 ms; it is not worth a
  modification-time shortcut.

Raw read overhead for the 6,569 compressed blobs (118 MB), no decoding:

| Store | Time |
|---|---|
| Files | 6 ms |
| SQLite, parallel connections | 54–107 ms depending on page size |
| SQLite, one connection in one transaction | 66–77 ms |
| redb (embedded key-value store) | 1–4 ms, lookups only |

- SQLite costs roughly 0.1 s per full scan of this repository and does not
  improve with more connections. That is accepted: redb allows one process
  at a time, and concurrent `hug` runs are a requirement.

Rust field uses over 5,950 files (for [Member access](#member-access)):

| Form | Count | Provable from a written type |
|---|---|---|
| Field read or write `x.f` | 128,570 | 64,750 |
| of which receiver is `self` or a `self` chain | 30,105 | yes |
| of which receiver is a typed parameter | 26,742 | yes |
| of which receiver is a local with a declared type or a literal/constructor initializer | 7,903 | yes |
| of which receiver is an untyped local, closure parameter, pattern binding or other expression | 63,820 | no |
| Struct-literal field initializer | 139,689 | yes |
| Struct-pattern field | 12,323 | yes |
| **All field uses** | **280,582** | **216,762 (77%)** |

For scale, the repository has 3.7 million occurrences today and 532,987
method calls through a receiver.

Limits: one Linux host; the binary rows are a named-field format and two
floors, not the format that will be built; "provable" was classified by
syntax and assumes the written type then resolves, and it counts a
constructor initializer as provable without checking its return type; Rust
only.

### Name-only noise and index size

Run by a subagent over the same 400 commits: 9,016 distinct modified symbols
that still exist, each checked against the current checkout of its package
(nearest `Cargo.toml`), using the occurrences `hug --json-full` reports for
6,569 files.

Same-name occurrences in other files of the package were 23% bound to a
local declaration (ruled out), 2.5% bound to an import, and 74% unbound.
Unbound candidates per changed symbol:

| Group | Symbols | Files: median / p90 / p99 / max | With no candidates | With more than 100 occurrences |
|---|---|---|---|---|
| all | 9,016 | 0 / 7 / 300 / 785 | 59% | 5% |
| function | 5,270 | 0 / 1 / 40 / 588 | 82% | 2% |
| method | 1,738 | 2 / 85 / 784 / 785 | 30% | 20% |
| type-like | 1,728 | 1 / 2 / 19 / 86 | 19% | 1% |
| name declared once in the repository | 6,156 | 0 / 1 / 7 / 78 | 74% | 0.3% |
| name declared more than 50 times | 915 | 16 / 269 / 784 / 785 | 18% | 41% |

- The noise is concentrated in methods and common names (`new`, `clone`,
  `join`, `push`, `get`), with a long tail; most symbols have few or no
  candidates. Hence a count above a small threshold and a list below it.
- **Import resolution will not shrink this tier**: only 2.5% of the
  candidates are bound to an import. The tail is method calls through a
  receiver and unresolved paths, which only receiver typing addresses; the
  next spike measures that.
- A few distinctive types (`CompositionError`, `ComposeOptions`) also have
  hundreds of unbound uses, likely through glob imports and variant paths,
  so the tier cannot simply be hidden.
- A textual filter (the file imports the name, its container, or its module)
  cut candidate files at p99 from 301 to 32, but its recall was not
  measured, so it may order candidates and must not drop them.

Index tables built in SQLite for the whole repository:

| Table | Rows |
|---|---|
| declarations (items and members) | 254,816 |
| imports | 82,313 |
| exports (items and members) | 27,998 |
| distinct names used per file | 710,978 (from 3.7 M occurrences) |

- 70 MB with the per-file indexes that freshness needs (replacing one
  file's rows: 0.5 ms with them, 34 ms without), built in 4 s. About 10 KB
  per source file, beside the 131 MB of compressed entries: roughly 200 MB
  per checkout.
- "Files in package P that use name N" takes a median of 7 µs (p99 145 µs).
- Size alone does not call for a cap, but rows of deleted checkouts are
  never revisited, which is why the database has a collection rule.

Limits: Rust symbols only; candidates were counted, not true dependents, so
there is no false-positive rate; variants and fields are absent (name-only
spans); the package was taken from the current checkout, not from each
commit's tree; the tables were built in Python on one Linux host with no
concurrent writers; the per-checkout total is a linear extrapolation.

### How much import resolution proves in Rust

Run by a subagent: a 560-line Python resolver over `hug --json-full` output
for `tree-hugger/lib` and `darkmatter/lib` (562 files, 322,000 lines),
classifying every occurrence.

Share of each declaration kind's cross-file uses that resolution proves:

| Declaration | tree-hugger: named imports and paths only | tree-hugger: with globs | darkmatter: named imports and paths only | darkmatter: with globs |
|---|---|---|---|---|
| Free functions | 49% | 99.7% | 78% | 97% |
| Types | 18% | 99.9% | 69% | 99% |
| Associated functions (`Type::f()`) | 24% | 67% | 47% | 81% |
| Enum variants | 13% | 83% | 54% | 77% |
| Constants and statics | 78% | 97% | 63% | 89% |
| Methods (`x.f()`) | 0.0% | 0.1% | 0.1% | 0.1% |

- **Glob imports had to move from "limited" to "resolved".** Without them
  the headline tier misses most uses of types in one crate; with them it is
  near complete for everything except methods.
- **Type-qualified paths are worth an impl-member index**: 2,506 cross-file
  call edges in darkmatter, with no inference involved.
- **Paths inside macro invocations** lift enum variants further (to 98–99%).
- **Methods are out of reach.** Of all calls, 59–71% are `x.f()`. Typing
  `self.f()` resolves 99% of those calls but almost all are same-file, so it
  improves `established`, not the cross-file picture. Typing receivers from
  declared parameter, `let` and field types would add 1,764 edges in
  darkmatter against 35,621 name-only method candidates: 54% of receivers
  are call chains or expressions and 27% are unannotated `let`s.
- All 64 resolved edges read against the source were correct. Of 18
  name-only method candidates on names unique in the crate, 14 really called
  that method.
- The prototype's resolution core is about 300 lines; the estimate for the
  real Rust resolver is 1,500–2,500 lines plus tests, with the glob fixed
  point (cycles between `use super::*` and `pub use child::*`) the main
  design risk.

A later comparison with the repository's GitNexus call graph (indexed from
the main checkout) covered cross-file calls inside `tree-hugger/lib`, as
caller file, callee file and callee name:

| | Pairs |
|---|---|
| Found by both | 220 |
| Prototype only | 267 |
| GitNexus only | 179 |

- The prototype-only pairs are mostly reached through glob imports
  (`use super::*`), which GitNexus does not follow.
- Of the GitNexus-only pairs, 107 are receiver method calls that the
  prototype leaves `name_only`. GitNexus binds them by name when the file
  imports something from the declaring file. Some are right
  (`binding_count`, `add_dynamic`); some are wrong (`root_node` and `node`
  bound to Tree Hugger types when the call is on a tree-sitter value).
- GitNexus is therefore a second heuristic, not ground truth, and it
  confirms both conclusions: globs are essential, and method calls can only
  be guessed. Its guess is a useful ordering signal for `name_only`
  candidates and nothing more.

Limits: two crates by one author; no compiler or language-server ground
truth;
the method figures are upper bounds on candidates, not counts of true calls;
visibility, `#[cfg]`, items declared inside function bodies, macro-generated
items, trait default methods and type aliases were not modeled; field
reads are not occurrences, so field dependents were not measured.

## Acceptance and verification

- With `--include formatting-changes`, a reformatted function is reported
  as class `formatting` with no dependents.
- Reformatting a file, or editing only ordinary comments, reports no changed
  symbol.
- Editing one method reports that method alone, not its siblings or its
  container.
- Inserting a second trait `impl` with a same-named method, or a `#[cfg]`
  twin of a function, reports one added declaration and no modified one.
- A signature edit, a body edit and a doc edit are each classified as such.
- `--base upstream` and `--base default` ignore commits that exist only on
  the other branch; each of the four base forms has a test over a scratch
  repository, including an unborn `HEAD`, a branch with no upstream, and a
  renamed file.
- For each first-pass language, a fixture package proves a
  `resolved` dependent through a direct import, through a re-export,
  and a `dangling` dependent of a removed symbol; and proves that a
  same-named symbol in an unrelated file is not reported above `name_only`.
- Every command's run with the database equals the same run with
  `--no-cache`, including after editing, deleting and renaming indexed
  files, and with a corrupt, locked or wrong-version database. The existing
  cache tests (hits, partial hits, widening, damaged entries, cache-upgrade
  rows) pass against the database, and no code reads or writes the JSON
  cache.
- In Rust, a dependent is `resolved` through a glob import, through a
  cycle of glob imports between a module and its child, through `Type::f`
  where the `impl` is in another file, and through a path inside a macro
  invocation; `x.f()` on a changed method is `name_only` and the report says
  why.
- A changed symbol with name-only candidates in more than five files prints
  the count and no list; `--include name-only` lists them; a same-named local in
  another file is never a candidate.
- Editing an enum variant's payload or a field's type reports that variant
  or field as modified.
- A package whose root was deleted has no `file` rows after the next
  collection, its unreferenced analyses are removed once they are 30 days
  unread, and a live package's rows survive.
- `hug functions --changed` lists exactly the added and modified functions
  and none of their unchanged neighbors; `--changed-files` reproduces
  today's `--changed` output.
- Two checkouts of one repository share analysis rows: after one is scanned,
  scanning the other reports hits for every unchanged file, and the
  reported paths and IDs are each checkout's own.
- A command that needs only items and members reads no locals or occurrence
  section; a later command that needs them adds those sections and leaves
  the others untouched.
- A section with a flipped byte is refused and recomputed.
- Changing a field's type lists, as `resolved`, a reader through a typed
  parameter in another file, a struct literal, and a struct pattern; a
  reader through an unannotated local is `name_only`.
- For each first-pass language, `hug refs` lists a caller in another file of
  the package as `resolved`.
- The suite passes on macOS, Linux, native Windows and WSL2; the database
  path and locking are exercised on each.

## Documentation required with implementation

- A new `docs/blast-radius.md` topic page (what a changed symbol is, the
  tiers, a diagram of the run), and the command in `docs/cli.md`.
- `docs/cache-design.md` and its detail pages, rewritten for the database:
  location, rows, freshness, damaged rows, `hug cache`.
- `docs/references.md` and its detail pages: the import-resolution layer,
  its per-language limits, and `hug refs` across files (every "one file"
  statement is corrected); `docs/symbol-reports/changed-files.md`: `--changed`
  as a symbol selector, `--changed-files`, and the base forms.
- `docs/dependencies.md` for `rusqlite` and the library's `sniff` dependency.
- The `tree-hugger` repo skill, and the caller skill if one exists.

## Open Questions

None. Decisions taken while drafting are stated where they apply; the
measurements behind them are in [Spike findings](#spike-findings).
