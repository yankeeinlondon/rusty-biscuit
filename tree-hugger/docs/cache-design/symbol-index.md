# The Symbol Index

Part of [Tree Hugger's Persistent Symbol Cache](tree-hugger/docs/cache-design.md).

> **Planned.** What exists today is simpler: the current database can store
> [scope inventories](tree-hugger/docs/cache-design.md#scope-inventories)
> (which files a directory had and the stored analysis of each), and
> Darkmatter's `get_symbols`, `find_symbol` and `get_public_symbols` publish
> and read them. The rest of this page is not built yet. It describes the decided
> design of the symbol index: the commands, expression functions and
> library calls it will offer, what its answers mean, and the database
> layout that stores it. Every type, flag, function, error code, table and
> SQL statement below is planned unless a sentence says it exists today.
> The measured figures are real: they were taken on one Linux host at one
> pinned commit of this repository, on the `darkmatter/lib` package and
> the `claudine` package area.

Tree Hugger's [cache](tree-hugger/docs/cache-design.md) stores one
analysis per file. Many questions span files, though: where is `UserEvent`
declared, which structs still lack documentation, which functions call
`parse`? Today each of those questions reads and hashes every source file
of a package before it can use the cache. The symbol index records which
declarations a checkout's packages hold and at which paths, so one lookup
returns names, paths and spans together, and it answers relationship
questions from the same captured sources the existing reference search
uses.

```console
$ hug index query 'src/*.rs#run*' --kind function
Scope: package demo (.)   capture 7c1d…/42 at 2026-12-16 09:14 UTC
Freshness: current   Coverage: complete   Source: stored

src/caller.rs:3:1   function  run
src/caller.rs:8:1   function  run_text

2 matches
```

## What you can do

This section lists every way to use the index and what an answer tells
you. The [selector](#the-selector) and the
[library contracts](#library-contracts) give the exact rules afterward.

### Public actions

| Caller | Action | What it gets |
| --- | --- | --- |
| A developer at a terminal | [`hug index query [SELECTOR]`](#hug-index-query) | The matching declarations with path and span, plus how fresh and how complete the answer is |
| | [`hug index query --at ID [SELECTOR]`](#hug-index-query) | The same, read from one earlier capture without scanning anything |
| | [`hug index refresh`](#hug-index-refresh) | Prewarms the index for a scope and reports what it published |
| A Markdown document (`md`, DMLS, Claudine) | [`get_symbols(selector)`](#darkmatter-functions) | Every matching declaration record, in order |
| | [`find_symbol(selector)`](#darkmatter-functions) | The first matching record, or `null` |
| | [`get_public_symbols()`](#darkmatter-functions) | Up to 5,000 selector spellings of the package's public names, for editor suggestions |
| A Rust program | [`query_symbols`](#entry-points) | The same result the CLI and Darkmatter render |
| | [`refresh_symbol_index`](#entry-points) | The one call that reads sources and writes the index |

Every surface uses one selector grammar and one result type, so the same
selector gives the same matches in the same order on the CLI, in an
expression and in Rust.

### What an answer tells you

Besides its matches, every answer carries four independent facts:

| Fact | Values | Meaning |
| --- | --- | --- |
| **freshness** | `current` | checked against the files on disk for this request |
| | `stale` | known to be out of date: a newer capture of the scope exists, or a change was recorded since |
| | `unknown` | not checked (an advisory read or a named capture with no recorded change) |
| **coverage** | `complete` | every requested fact was established for every input in scope |
| | `partial` | some facts or inputs are missing; the limitations say which |
| | `pending` | nothing has been published for the scope yet |
| | `unavailable` | no answer could be produced (busy database, a capture no longer kept, a capture of another database) |
| **source** | `stored` | read from the database |
| | `resolved_on_demand` | worked out from the sources captured for this request |
| | absent | nothing produced an answer |
| **limitations** | typed reason tokens | why the answer falls short of complete, for example `unreadable_file` or `unexpanded_macro` ([full list](#limitations)) |

These are independent. An answer resolved on demand can be `current` and
still `partial`, because a macro the resolver cannot expand hides calls. A
stored answer can be `complete` and `stale`.

**An empty answer means "nothing matches" only when it is `current` and
`complete`.** That is a **verified empty** answer. Any other empty answer
means "not known", and no surface turns it into `[]`, `null` or "no
matches": the CLI prints the coverage, and an effectful Darkmatter call
fails with a typed error instead.

A few terms recur on this page:

- **checkout**: one working copy of a repository, identified by its root
  directory. Two worktrees of one repository are two checkouts.
- **scope**: what a query searches inside a checkout: one package, one
  package area, or the whole checkout.
- **capture**: one recorded observation of a scope's inputs (the file
  list, each file's content digest, manifests, ignore files, directory
  listings and paths found absent). An answer is always tied to one
  capture, and its ID names it.
- **publication**: making a capture's stored declarations the scope's
  current ones. The capture a scope currently publishes is its **head**.
- **advisory**: an answer read from the last publication without
  checking the files on disk; used for editor suggestions, which must
  never wait.

### What is stored and what is worked out per request

Measurements decided what the database keeps (see
[The measurements behind this layout](#the-measurements-behind-this-layout)):

- **Stored:** declarations (their facts per file content, and their
  instances per path), the public names each package exposes, and a
  ranked suggestion list of at most 5,000 spellings per scope. A stored
  suggestion list was read in a median 6.6 ms with no source work.
- **Not stored:** relationships. No link kind (`call`, `usage`,
  `implements`, `extends`) is persisted; `depends_on` and `dependants`
  are always resolved on demand from the request's capture, because
  rebuilding the shared link graph of one package took 222–230 s against
  a 30 s background budget. A finished relationship answer can be kept as
  a bounded **candidate result** (at most 64 per checkout, each at most
  4,096 rows) and read back as `stored` while its inputs are unchanged.
- **Built root first:** a first capture publishes declarations in batches
  of 32 files, starting at the library root, so the editor had useful
  names after 484 ms instead of waiting for the whole scope.

### Examples

The examples use a small Rust package with these files (the `demo`
package in the CLI output above):

```rust
// src/lib.rs
mod alpha;
mod beta;
mod forward;
pub mod caller;
pub mod generated;
pub mod shapes;

pub use alpha::parse as parse_text;
pub use forward::reparse;

// src/alpha.rs
/// Counts the input, plus one.
pub fn parse(input: &str) -> usize { input.len() + 1 }

// src/beta.rs
pub fn parse(input: &str) -> usize { input.len() + 2 }

// src/forward.rs
pub use crate::alpha::parse as reparse;

// src/caller.rs
use crate::alpha::parse;
pub fn run(input: &str) -> usize { let total = parse(input); total + 1 }
pub fn run_text(input: &str) -> usize { crate::parse_text(input) }

// src/shapes.rs: a documented `pub enum Kind { Round, Square }`, an
// undocumented `pub struct Plain`, traits `Measure` and `Weigh` that both
// declare `size`, and `impl Measure for Plain`.

// src/generated.rs: `macro_rules! make_parser`, used once as
// `make_parser!(parse_generated);`, whose expansion calls `alpha::parse`.
```

`run` calls `parse`, so **`depends_on: "parse"` returns `run`** (the
declaration that uses `parse`) and **`dependants: "run"` returns `parse`**
(the declaration `run` uses). Both fields describe the returned
declaration.

| Query (library or expression form) | Matches | Coverage and source |
| --- | --- | --- |
| `"parse"` | `src/alpha.rs#parse`, `src/beta.rs#parse` | complete, stored |
| `"src/beta.rs#parse"` (path-qualified) | `src/beta.rs#parse` | complete, stored |
| `"parse_text"` (`pub use` alias) | `src/alpha.rs#parse` | complete, stored |
| `"reparse"` (alias forwarded through `src/forward.rs`) | `src/alpha.rs#parse` | complete, stored |
| `"missing"` | none (verified empty) | complete, stored |
| `{ depends_on: "parse" }` | `run`, `run_text` | partial (`unexpanded_macro`, `name_only_evidence`), resolved on demand |
| `{ depends_on: "parse_text" }` | `run`, `run_text` | as above: the alias selects the declaration, so `run`'s call through its import matches too |
| `{ depends_on: "src/alpha.rs#parse" }` | `run`, `run_text` | as above |
| `{ dependants: "run" }` | `src/alpha.rs#parse`, `run::input`, `run::total` | complete, resolved on demand |
| `{ dependants: "parse" }` | `parse::input` (in both files) | partial (`region_limit`: `indirect_dispatch` on `input.len()`), resolved on demand |
| `{ depends_on: "Weigh" }` | none (verified empty) | complete, resolved on demand |
| `{ kinds: ["struct", "enum"], docblocked: false }` | `src/shapes.rs#Plain` | complete, stored |
| `{ kinds: ["function"], commented: true }` | `src/alpha.rs#parse` | complete, stored |
| `{ name: "src/*.rs#run*", kinds: ["function"], depends_on: ["parse", "Measure"] }` | `run`, `run_text` | partial, resolved on demand |
| `{ depends_on: [] }` | none (an explicit empty list matches nothing) | complete |

What these show:

- **Paths.** `src/beta.rs#parse` narrows `parse` to one file. A selector
  splits at its last `#`; the part before it is a path glob, so
  `src/events.rs#UserEvent` names the `UserEvent` declared in
  `src/events.rs` and `darkmatter/lib/src/**#*Event` every `…Event` below
  that directory.
- **Aliases.** `pub use alpha::parse as parse_text;` makes `parse_text`
  one more name of `src/alpha.rs#parse`, not a second record: `parse_text`
  and `src/alpha.rs#parse` return the same record. Only re-exports that
  the public-route proof follows count (here also `reparse`, forwarded
  through a private module); a private `use x as y` does not.
- **Relationships.** A relation selector first selects every declaration
  it matches, aliases included, and then searches all of them. A
  declaration found through two targets, or through two spellings of one
  target, is returned once.

**Partial because of an unreadable file.** If `src/beta.rs` cannot be
read, `"parse"` returns `src/alpha.rs#parse` with coverage `partial` and an
`unreadable_file` limitation on `src/beta.rs`. In an effectful expression,
`get_symbols("parse")` fails with `expression/symbol-index/incomplete` and
`reasons: [unreadable_file]` rather than returning the one known match.

**A named capture.** After the alias is retargeted to `beta::parse` and
the scope is refreshed, `hug index query --at <old id> parse_text` still
returns `src/alpha.rs#parse` from the old capture, with freshness `stale`
because a newer capture of the scope exists. Once maintenance removes the
old capture, the same command returns no matches with coverage
`unavailable` and a `capture_not_retained` limitation.

**An advisory read before the first publication.** `get_public_symbols()`
in a fresh checkout returns `[]` at once with coverage `pending`
(measured: 0.1 ms); the editor's background worker publishes the first
batch, and the next demand returns the library root's names.

## Lifecycle of an answer

Every answer goes through the same steps: something demands it, the
scope's inputs are captured, a capture that may be shared is published
under a guard that refuses an older capture overwriting a newer one, the
query reads either the stored rows or resolves on demand, and an observed
file change marks the affected scopes invalid so the next demand starts
again.

```mermaid
flowchart TD
    D["Demand: hug index query/refresh, effectful get_symbols, editor slot"] --> C["Capture through the host: admitted walk, listings, ignore and manifest bytes, source digests, absent probes"]
    C --> K{"Observations unchanged at the end of capture?"}
    K -- "no" --> X["Cancel publication: foreground retries once, then invalidated_inputs; editor discards"]
    K -- "yes" --> P{"Admit-all capture and storage enabled?"}
    P -- "no" --> L["Request-local: answer this request only"]
    P -- "yes" --> S["Stage declarations in 32-file batches under a claim token"]
    S --> H["One transaction: compare-and-swap scope head, coverage markers"]
    H --> M["invalidate_paths(scope root): suggestion memos go stale"]
    L --> Q
    H --> Q["query_symbols"]
    Q --> V{"View"}
    V -- "Current" --> VC{"Stored heads and candidate results match the capture?"}
    VC -- "yes" --> ST["source: stored"]
    VC -- "no" --> OD["Whole query resolved on demand from the capture"]
    V -- "Capture(id)" --> NC["Named capture's facts; freshness stale or unknown"]
    V -- "Advisory" --> AD["Last permitted publication, rows gated by stored proof"]
    WE["watch.rs events, stat recheck, gaps"] --> INV["Mark scope and candidate results invalid"]
    INV --> D
```

- **Capture** reads every input once, through a
  [host adapter](#host-adapter-and-editor) that applies the caller's read
  policy. At the end, listings and configuration are checked again; a
  difference cancels publication.
- **Guarded publication** stages rows under a claim and then moves the
  scope's head in one transaction that succeeds only if nobody else moved
  it and no change was recorded since the claim
  ([Publishing declarations](#publishing-declarations)). Until then the
  previous publication stays fully readable.
- **Query** answers from storage when the stored head (or a retained
  candidate result) matches the request's capture, and otherwise resolves
  the whole query on demand from that same capture. It never mixes stored
  and live relationship facts.
- **Invalidation** comes from the editor's file watcher, its stat
  recheck, or a foreground check. It can schedule work and mark answers
  stale; it never certifies an answer as `current`.

## The selector

A selector says which declarations a query returns. The same grammar and
matching rules apply on the CLI, in the Rust API and in Darkmatter
expressions; nothing is case-folded or substring-matched on any surface.

### Name and path

```text
[path-glob#]name-glob
```

The selector splits at its **last** `#`. Everything after it is the name
glob; everything before it, when present, is a path glob.

| Selector | Matches |
| --- | --- |
| `parse` | every declaration whose qualified name is exactly `parse` |
| `*Event` | every declaration whose qualified name ends in `Event` (`CoreEvent`, `Hooks::OnEvent`) |
| `Plain::size` | the member `size` of `Plain` |
| `src/beta.rs#parse` | `parse` declared in `src/beta.rs` only |
| `src/*.rs#run*` | `run`, `run::input`, `run::total`, `run_text`, `run_text::input` in any `.rs` file directly under `src/` |
| `darkmatter/lib/src/**#*Event` | every `…Event` declaration anywhere below `darkmatter/lib/src/` |
| `docs/#1 notes.md#*` | every declaration in the file `docs/#1 notes.md` (a `#` may appear in the path) |

**The name glob** is matched with the existing
`tree-hugger/lib/src/file/pattern.rs::glob_match`:

- `*` is the only wildcard and matches any run of characters, including
  `::` and `.`, so `run*` matches `run::input`.
- Matching is case-sensitive and covers the whole name: `parse` does not
  match `parse_text` or `Parse`.
- The name is tested against the declaration's in-file **qualified name**
  (`Point::norm`, `geo.Point.norm`; see
  [Qualified names](tree-hugger/docs/symbol-kinds-and-visibility/scope-and-qualified-names.md#qualified-names)).
  A declaration without a qualification is tested against its simple
  name.
- A **proven public alias** is one more qualified name of the declaration
  it names, as in the [examples](#examples). Only re-export spellings that
  [public-route proof](#public-names-and-suggestions) records count; a
  private `use x as y` does not.
- `#` cannot occur in a name glob (the split consumed it). To match an
  authored name that contains `#`, write `*` in its place.

**The path glob** is matched against the declaration's checkout-relative
path (see [Records](#records)) with Biscuit File's glob rules
(`biscuit-file/lib/src/file_reference/glob/parse.rs::compile`): `/` is the
only separator on every OS, `*` and `?` never cross `/`, `**` crosses any
number of directories, `[…]` and `{a,b}` work as in `globset`, matching is
case-sensitive, and `\` is never an escape. To match a path segment that
contains a glob character literally, escape it with
`GlobReference::escape` (`[id].rs` is written `[[]id[]].rs`). Matching a
captured path needs a new public, filesystem-free matcher in Biscuit File;
today `compile` is crate-private.

### Invalid selectors

A malformed selector is refused before anything is looked up: no database
is opened or created and no source is read. The refusal names where the
problem is (the field, and the element of an array) and a reason token.

| Refused | Example | Reason token |
| --- | --- | --- |
| The selector is empty | `` | `empty` |
| The path part is empty | `#parse` | `empty_path` |
| The name part is empty | `src/a.rs#` | `empty_name` |
| A path segment is empty | `src//a.rs#x`, `src/#x` | `empty_segment` |
| The path is absolute | `/repo/src/a.rs#x`, `C:/src/a.rs#x` | `absolute_path` |
| The path starts with a lookup prefix | `^docs/*.md#x`, `&src/*#x`, `~/x#y`, `!src/*#x`, `%src#x`, `$HOME/x#y` | `lookup_prefix` |
| A segment is `.` or `..` | `./src/a.rs#x`, `src/../a.rs#x` | `dot_segment` |
| The path holds `\` | `src\a.rs#x` | `backslash_separator` |
| The glob does not compile | `src/[ab#x`, `src/{a,#x` | `malformed_path_glob` (with the parser's words as `glob_error`) |
| A path-qualified selector where there is no checkout (a document outside any repository) | `src/a.rs#x` | `outside_checkout` |

`\` is refused rather than read literally so that a Windows author who
types a native separator gets an error instead of a verified empty
answer. A Unix file whose name really contains `\` is reached with `?` in
that position.

The structured form (an object with fields) is checked by one shared
validator for every surface. It reports the **first** invalid shape, in
the field order `name`, `kinds`, `public`, `commented`, `docblocked`,
`depends_on`, `dependants`, then unknown members in written order, and
within an array the lowest index:

| Field | Valid | Refused |
| --- | --- | --- |
| a selector string (`name`, or one relation element) | `"parse"`, `"src/*.rs#run*"` | the table above; `null`, `5`, `true` → `wrong_type` (`found`: `null`, `number`, `boolean`) |
| `commented`, `docblocked`, `public` | `true`, `false` | `null`, `"true"`, `1` → `wrong_type`; `public: false` → `unsupported_value`; on the CLI `--commented yes` is an argument error |
| `kinds` | `["struct", "enum"]`; `[]` (matches nothing); `["struct", "struct"]` (deduplicated) | `"function"` → `wrong_type` (`expected`: `array`); `["structure"]` → `unknown_kind` at element 0; `["Function"]` → `unknown_kind` (snake_case only); `["function", 3]` → `wrong_type` at element 1; `null` → `wrong_type` |
| `depends_on`, `dependants` | `"parse"`, `["parse", "run"]`; `[]` (matches nothing) | `""` → `empty`; `[""]` → `empty` at element 0; `["parse", 5]` → `wrong_type` at element 1; `["parse", "#x"]` → `empty_path` at element 1; `null`, `{}` → `wrong_type` |
| the object itself | library: `{}` (no constraint); expression: `{ name: "x" }` | `{ name: "x", nmae: "y" }` → `unknown_member` (`nmae`); expression `{}` → `missing_name`; expression `{ name: "x", kinds: ["enum"] }` → `unknown_member` (`kinds` is not in the first expression release); a top-level array or number → `wrong_type` at `selector` |

### Scope

A query runs inside one checkout (Sniff's repository root) and one
**scope** within it: one package, one package area (its packages plus the
area's own sources outside any package, excluding child areas), or the
whole checkout. The scope is chosen in this order:

1. **An explicit scope** (`--package`, `--area`, `--checkout`, or the
   `scope` field of the Rust request) is used.
2. **Otherwise a path-qualified selector** searches the whole checkout.
3. **Otherwise the location decides**: the deepest package containing the
   document (or the CLI's launch directory), else the deepest package area
   containing it, else the **empty scope**: nothing is searched and the
   answer is a verified empty one. A single-package repository counts as
   an enclosing package. Darkmatter reads the package and area from its
   repository observation through a revised `current_package_context`
   that picks the deepest match and supports a single-package repository
   (today it takes the first matching monorepo row and returns nothing for
   a single-package repository).

An explicit scope and a path glob **intersect**:
`hug index query --package darkmatter/lib 'claudine/**#run'` is a verified
empty answer, not an error. Every selector in a query, including each
relation selector, follows these rules.

### Fields and how they combine

| Field | Type | Meaning when present |
| --- | --- | --- |
| `name` | selector string | the name/path selector above |
| `kinds` | array of kind names | the declaration's kind is one of these |
| `public` | Boolean | `true`: only declarations a caller can reach from the package's public entry points ([Public names](#public-names-and-suggestions)); `false` is refused in the first release |
| `commented` | Boolean | the declaration has (`true`) or lacks (`false`) attached documentation or a leading ordinary comment |
| `docblocked` | Boolean | the declaration has (`true`) or lacks (`false`) documentation, by `MetricsFacet::has_docs` ([Documentation flags](tree-hugger/docs/symbol-kinds-and-visibility/documentation-flags-and-metrics.md)) |
| `depends_on` | selector string or array of them | the returned declaration **uses** one of the selected declarations |
| `dependants` | selector string or array of them | the returned declaration **is used by** one of the selected declarations |

- **Omitted** fields have no predicate. A library query with no fields
  returns every declaration in scope; the CLI's omitted `SELECTOR` means
  `*`.
- Fields combine with **AND**. Values within `kinds`, `depends_on` and
  `dependants` combine with **OR**.
- An explicit **empty array** (`kinds: []`, `depends_on: []`) matches no
  declaration. It is not the same as omitting the field.
- A Boolean fact that a language cannot establish is **unknown** and
  matches neither `true` nor `false`: `docblocked` in Lua, Perl, Bash and
  Zsh, and the ordinary-comment part of `commented` in any language other
  than Rust and Python (there, recognized documentation still counts as
  positive evidence). The result carries an `unsupported_fact` limitation
  for that language and field. A comment inside a body or trailing
  another declaration says nothing about the next declaration.
- `kinds` uses the snake_case names of `SymbolKindV2` that `hug --kind`
  already accepts (`function`, `method`, `type`, `enum`, `trait`,
  `type_alias`, `enum_variant`, …) plus **`struct`**, which matches a
  `type` record whose authored keyword is `struct` (Rust
  `IdentityFacet::keyword`, Go `type_spec` with a `struct_type`).
  `SymbolKindV2` has no struct kind, so the record's `kind` stays `type`.
- `public: false` is refused with `unsupported_value` in the first
  release: "not publicly reachable" is only a verified answer once every
  route language in scope proves routes, which the first release does
  not. Leave `public` out for "either".

### Matching relations

The two relation fields describe the **returned** declaration. With the
example package, where `run` calls `parse`:

| Query | Returns | Because |
| --- | --- | --- |
| `depends_on: "parse"` | `src/caller.rs#run`, `src/caller.rs#run_text` | both use a `parse` (the name selects `src/alpha.rs#parse` and `src/beta.rs#parse`) |
| `dependants: "run"` | `src/alpha.rs#parse`, `src/caller.rs#run::input`, `src/caller.rs#run::total` | `run` uses each of them |
| `dependants: "run"`, `kinds: [function]` | `src/alpha.rs#parse` | as above, functions only |

Proof follows the existing package reference search
(`tree-hugger/lib/src/package/references/`, see
[References](tree-hugger/docs/references.md)):

- Only `EvidenceKind::{Call, Usage, Extends, Implements}` evidence at
  `Tier::Established` or `Tier::Resolved` matches. A same-name lead
  (`Tier::NameOnly`), an ambiguous binding and evidence inside an
  unexpanded macro never match; they become limitations.
- A site must have an **owner** (the innermost item or member that
  contains it) to return a declaration. An ownerless site, such as
  file-level code or an initializer, is kept as evidence in `ownerless`
  and matches nothing.
- Local references use the occurrence's bound target; cross-file proof
  uses the resolver's ordered route steps.
- Only direct links are answered. A caller that needs transitive
  dependents (depth above 1), or uses of a removed declaration, stays on
  the traversal API, `package_references` with
  `PackageReferenceRequest::{depth, base}`, where evidence that dangles
  against a pinned base is resolved from the base tree and the current
  surviving uses.

### How a relation is answered without stored links

No link kind is persisted, so a relation predicate is answered in one of
two ways:

1. **From a retained candidate result** for the same normalized query
   whose recorded input versions match the request's capture
   (`source: stored`). After a single Rust file's edit confined to
   ordinary function bodies, the **file-only body guard** lets the refresh
   recompute that file's outgoing evidence and rebind incoming rows
   instead of discarding the result. The guard covers `call`, `usage` and
   `implements`, whose file-only and full results were measured equal. An
   answer that includes `extends` is never revalidated this way: `extends`
   had no site in the measured package, so its equivalence is unproven;
   any edit in its package discards the retained answer, a foreground
   query re-resolves it, and the editor's worker rebuilds it for the whole
   package in the background.
2. **On demand** from the request's capture
   (`source: resolved_on_demand`), for the **whole** query, never mixing
   stored and live link facts:
   - `depends_on` (incoming evidence to the selected targets) narrows the
     files to search with the same candidate rules as the existing search:
     the stored use-name and import indexes, every exposed alias spelling
     of each target, files with dynamic loaders, and every file whose
     index cannot answer (analyzed and indexed on the way).
   - `dependants` (outgoing evidence) starts at the selected owners,
     resolves the sites inside their declaration spans through one shared
     evidence projection, and keeps the targets.
   - Both reuse the captured bytes; nothing is read twice.

**When the body guard admits an edit.** The guard compares two
fingerprints, built with `cache::canonical_digest` over versioned, sorted,
length-framed fields: the full input fingerprint of the capture, and a
**support digest** of every binding input outside the eligible bodies (the
admitted inventory, resolver revision and capability profile,
configuration bytes and probe results, the module graph, imports and
aliases, declarations, members, headers, impls, generics and types,
visibility, and macro and attribute inputs). It admits an edit only when
exactly one Rust file changed, the support digest is unchanged, old and
new bytes both parsed, every declaration's locator is unchanged, and the
change is confined to ordinary callable bodies with no changed item,
import, macro or opaque attribute input. Anything else (a file added or
removed, a manifest edit such as a Rust edition change, a retargeted
alias, a changed `impl`, a macro input) refuses and the answer is
resolved again. The macro and attribute test reads the syntax tree, not
the text: an edited body is refused when it contains a macro invocation,
an attribute, a nested declaration other than a parameter, or an
unexpanded-macro region, while operators such as `!=` or a `!` negation
do not refuse it. Name-index digests are not enough for this decision: they
authenticate name rows but omit the binding inputs.

On the measured package one admitted body edit cost 17.3 s file-only,
against at least 180 s for a full rebuild (234 s unbudgeted), with equal
results for every kind.

## The `hug index` commands

The CLI runs in the foreground: it captures what it needs, answers, and
exits. It starts no background process and no watcher.

### `hug index query`

```text
hug index query [SELECTOR]
    [--package PATH | --area NAME | --checkout]
    [--public] [--kind KIND]... [--depends-on SELECTOR]... [--dependants SELECTOR]...
    [--commented true|false] [--docblocked true|false]
    [--at ID] [--no-cache] [--json]
```

| Option | Meaning |
| --- | --- |
| `SELECTOR` | `[path-glob#]name-glob`; omitted means `*` |
| `--package PATH` | the deepest package containing `PATH` (launch-relative or absolute) |
| `--area NAME` | the package area with this Sniff name (`darkmatter`, `claudine/rendezvous`) |
| `--checkout` | the whole checkout |
| `--public` | only declarations reachable from the package's public entry points |
| `--kind KIND` | repeatable; `function`, `struct`, `enum`, `type_alias`, … |
| `--depends-on SELECTOR` | repeatable; declarations that use a selected declaration |
| `--dependants SELECTOR` | repeatable; declarations used by a selected declaration |
| `--commented`, `--docblocked` | `true` or `false` |
| `--at ID` | read a named capture without scanning |
| `--no-cache` | storage disabled: capture and answer on demand, write nothing |
| `--json` (global) | one result envelope on stdout |

The three scope flags are mutually exclusive. `--at` conflicts with the
scope flags (the capture names its scope) and with `--no-cache`.

**What the command does.** Without `--at` it captures the scope through an
admit-all host, publishes declarations when the stored ones are out of
date (the same `refresh_symbol_index` work that `hug index refresh` runs,
plus retaining a candidate result when a relation flag is given), then
queries with the `Current` view. The answer is always `current`. With
`--at ID` it reads the named capture and scans nothing; the ID's text form
is `{database_uuid}/{capture}` (see [Results](#results)).

**Plain output** lists one declaration per line in result order, then the
coverage summary. A limitation line names its reason token and location.

```text
$ hug index query --depends-on parse
Scope: package demo (.)   capture 7c1d…/42 at 2026-12-16 09:14 UTC
Freshness: current   Coverage: partial   Source: resolved on demand

src/caller.rs:3:1   function  run
src/caller.rs:8:1   function  run_text

2 matches
Limitations:
  unexpanded_macro    src/generated.rs:1   links inside the expansion are not known
  name_only_evidence  1 site               an unproven use of parse in src/generated.rs
```

```text
$ hug index query --depends-on Weigh
Scope: package demo (.)   capture 7c1d…/42 at 2026-12-16 09:14 UTC
Freshness: current   Coverage: complete   Source: resolved on demand

No declarations match (verified empty).
```

```text
$ hug index query --at 7c1d4e0a-…/42 run
Scope: package demo (.)   capture 7c1d…/42 at 2026-12-16 09:14 UTC
Freshness: stale (a newer capture of this scope exists)   Coverage: complete   Source: stored

src/caller.rs:3:1   function  run

1 match
```

**JSON** (`--json`): one envelope, whatever the coverage.

```console
$ hug index query 'darkmatter/lib/src/**#*Event' --checkout --json
```

```json
{
  "index_report_version": 1,
  "scope": { "kind": "checkout", "root": "." },
  "query": { "name": "darkmatter/lib/src/**#*Event" },
  "capture": { "id": "0d6f1c3e-8a1b-4b47-9a52-3a1c7e0c9f10/1842", "observed_at": "2026-12-16T10:04:12Z" },
  "freshness": "current",
  "coverage": "complete",
  "source": "stored",
  "matches": [
    {
      "id": "9f2c…",
      "name": "CoreEvent",
      "qualified_name": "CoreEvent",
      "kind": "enum",
      "path": "darkmatter/lib/src/lifecycle/registry.rs",
      "span": { "start": { "line": 57, "column": 1 }, "end": { "line": 74, "column": 2 }, "start_byte": 2011, "end_byte": 2630 }
    },
    {
      "id": "51ab…",
      "name": "MdEvent",
      "qualified_name": "MdEvent",
      "kind": "type",
      "path": "darkmatter/lib/src/lifecycle/md_host.rs",
      "span": { "start": { "line": 909, "column": 1 }, "end": { "line": 915, "column": 2 }, "start_byte": 38410, "end_byte": 38602 }
    }
  ],
  "limitations": [],
  "ownerless": []
}
```

IDs, byte offsets and end positions above are illustrative. Each match
with relation evidence gains `"evidence": [{ "relation": "depends_on",
"counterpart": "…", "tier": "resolved", "site_path": "src/caller.rs",
"site": { "kind": "call", "written": "parse", "span": {…}, "route":
[{ "kind": "import", "path": "src/caller.rs", "span": {…} }] } }]`.

### `hug index refresh`

```text
hug index refresh [--package PATH | --area NAME | --checkout] [--json]
```

Prewarms the index: captures the scope and publishes its declarations,
public names and suggestions. Plain output names the publication outcome
and each coverage marker; `--json` writes the
[refresh report](#the-refresh-report) (committed token, coverage markers,
invalidated scopes). Links are reported as resolved on demand; nothing is
stored for them.

```text
$ hug index refresh --area claudine
Published claudine: capture 0d6f…/1843 (5 packages, 1 residual scope)
  declarations  complete  stored
  public names  partial   stored     80 route limits, 258 unfollowed re-exports in claudine/lib
  suggestions   partial   stored
  links         complete  on demand
```

### Exit status

| Status | `hug index query` | `hug index refresh` |
| --- | --- | --- |
| `0` | a result envelope, including empty, partial, pending and unavailable | a report, including `unchanged` and `request_local` |
| `1` | capture failed (no checkout, Sniff or Git failure), `--at` on a foreign or unknown-layout database, stdout could not be written | as for query, and `busy` or `superseded` (nothing published) |
| `2` | invalid arguments: malformed selector, unknown kind, conflicting flags, unknown package or area | as for query |

A refusal prints one `error: index query: <location>: <reason>` line and
launches no work: no database is opened or created and no source is read.

```text
$ hug index query 'src/[ab#parse'
error: index query: SELECTOR: malformed_path_glob: unclosed character class; missing ']'
$ hug index query --depends-on run --depends-on '#parse'
error: index query: --depends-on (2nd): empty_path
$ hug index query parse --package . --checkout
error: the argument '--package <PATH>' cannot be used with '--checkout'
```

A foreign or unknown-layout database does not fail an ordinary query: the
command answers uncached, as other commands do, and `--verbose` says why.

## Darkmatter functions

Three expression functions bring the index into Markdown documents
composed by `md`, DMLS and Claudine. They read through the document's
captured [read policy](darkmatter/docs/topics/permissions.md), so a shared
cache never reveals names, paths or relationships the document could not
read.

### Catalog signatures

The planned entries in `darkmatter/registration/partials/functions.yaml`,
under a new `Symbols` category (the exact point shape of `symbol-span` is
fixed when the entry is written):

```yaml
types:
    symbol-selector:
        $constraints: {closed: true}
        name: string(required) -> a `[path-glob#]name-glob` selector
    symbol-span:
        start: object(required)
        end: object(required)
        start_byte: number(integer; required)
        end_byte: number(integer; required)
    symbol:
        id: string(required) -> the declaration's stable ID
        name: string(required)
        qualified_name: string(required) -> the in-file qualified name
        kind: string(required) -> the snake_case declaration kind
        path: string(required) -> the checkout-relative path
        span: symbol-span(required)

    get_symbols: |-
        function(
            parameters(selector: string | symbol-selector);
            returns(symbol[]);
            category(Symbols);
            fallible;
            example(get_symbols("src/*.rs#run") => [{name: "run"}]; display-only: result depends on the captured checkout);
        ) -> Returns every declaration the selector matches in the document's package, its package area, or the checkout for a path-qualified selector, in path and source order. Returns an empty array only for a verified empty answer.
    find_symbol: |-
        function(
            parameters(selector: string | symbol-selector);
            returns(symbol | null);
            category(Symbols);
            fallible;
            example(find_symbol("parse_text") => {name: "parse"}; display-only: result depends on the captured checkout);
        ) -> Returns the first declaration get_symbols would return, or null only for a verified empty answer.
    get_public_symbols: |-
        function(
            parameters();
            returns(string[]);
            category(Symbols);
            fallible;
            example(length(get_public_symbols()) => 15; display-only: result depends on the captured checkout);
        ) -> Returns up to 5,000 selector spellings for the public declarations of the document's package or package area, preferred kinds first. Advisory: may come from an earlier snapshot, and is empty outside a package or area or before the first publication.
```

The first expression release accepts a selector string or the closed
object `{ name: glob }` with `name` required; the other fields stay
library and CLI only until a later release.

### Behavior

| Request | `get_symbols` / `find_symbol` | `get_public_symbols` |
| --- | --- | --- |
| Passive (completion, hover, validation) | the existing deferred/pending channel; never executed on the request thread | installed suggestions only |
| Schema slot, explicitly resolved | `Current` view through the document's host | `Advisory` view with public suggestions (cap 5,000); never fails for incompleteness |
| Effectful (`md compose`, Claudine) | refresh through the document's host, then the `Current` view; complete gives the value, anything else fails with `expression/symbol-index/incomplete` | as for a slot |

- A verified empty answer returns `[]` or `null`; any other answer that is
  not complete is never turned into `[]` or `null`.
- `find_symbol` returns the first record in result order. An unchecked
  file could add a match or change which comes first, which is why it
  promises current results like `get_symbols`.
- Within one command, `get_public_symbols()` is evaluated at most once per
  (scope, read-policy identity) and shared across documents with the same
  key.
- A denied input in an exact lookup is reported with the existing slot
  refusal and file-read classifications (`SlotReadRefused`,
  `FileReference`), never as `incomplete`.
- A refused cache database (foreign or unknown layout) is retried with
  storage disabled; it never reaches the author.

A registered schema offers the suggestions and lets a failed lookup
degrade to an open text field:

```yaml
kind: schema
types:
    symbol: string(suggest({{ try(get_public_symbols(), []) }}))
```

### Error codes

Two codes are registered, each with typed details an author can branch
on. They are produced as new `ExpressionError` variants, mapped in
`compose/report_diagnostics.rs::expression_code`, given user-event
templates under `darkmatter/user-events/expression/symbol-index/`, listed
in the lifecycle `err` catalog, and projected by DMLS so `err.detail.`
completes and is checked in handlers
([User events](darkmatter/docs/errors/user-events.md)).

**`expression/symbol-index/incomplete`**: the index could not give a
complete, current answer.

| `detail` field | Type | Meaning |
| --- | --- | --- |
| `function` | `enum(get_symbols, find_symbol)` | the call |
| `selector` | string | the selector as written (`name` for an object) |
| `scope` | `enum(package, area, checkout, empty)` | the scope searched |
| `freshness` | `enum(current, stale, unknown)` | |
| `coverage` | `enum(partial, pending, unavailable)` | |
| `reasons` | array of limitation tokens | sorted, deduplicated [limitation](#limitations) tokens |

**`expression/symbol-index/invalid-selector`**: the argument is not a
valid selector.

| `detail` field | Type | Meaning |
| --- | --- | --- |
| `function` | `enum(get_symbols, find_symbol)` | the call |
| `field` | string | `selector`, `name`, or the unknown member as written |
| `element` | `number(integer)` or absent | array index, for array fields |
| `reason` | reason token | `empty`, `empty_path`, `empty_name`, `empty_segment`, `absolute_path`, `lookup_prefix`, `dot_segment`, `backslash_separator`, `malformed_path_glob`, `wrong_type`, `missing_name`, `unknown_member`, `outside_checkout` |
| `value` | string | the offending value as written |
| `glob_error` | string | the glob parser's words, for `malformed_path_glob` |
| `expected`, `found` | string | the shapes, for `wrong_type` |

A lifecycle failure handler (`failed:` under `md`; Claudine calls the
event `failure:`; see [Lifecycle](darkmatter/docs/topics/lifecycle/index.md))
branches on the code and its typed details, never on message text:

```yaml
failed:
    - when: "err.code == 'expression/symbol-index/incomplete' && err.detail.coverage == 'pending'"
      warn: "The {{ err.detail.scope }} symbol index is not built yet; run `hug index refresh` and compose again."
    - when: "err.code == 'expression/symbol-index/incomplete' && contains(err.detail.reasons, 'unreadable_file')"
      warn: "{{ err.detail.function }}('{{ err.detail.selector }}') skipped a file it could not read; the answer may be missing matches."
    - when: "err.code == 'expression/symbol-index/invalid-selector' && err.detail.reason == 'malformed_path_glob'"
      warn: "Fix the path glob in {{ err.detail.value }}: {{ err.detail.glob_error }}"
```

### Registration

The three built-ins are context handlers in
`markdown/compose/expression/functions/mod.rs` with
`SlotClass::InputReading`. Today the registry refuses an input-reading
binding whose read fact does not describe its first argument
(`RegistryError::InconsistentReadFact`), and none of these functions takes
a path. They need a new read fact, `FunctionBinding::reads_scope()`
setting `ReadKind::Scope` ("reads the inputs of the document's symbol
scope"), with the registry check extended to accept it without a path
argument. Registering them as captured instead would wrongly reuse results
across file changes.

## Library contracts

The planned module is `tree-hugger/lib/src/symbol_index/`, with `query.rs`
(the selector and validator), `host.rs` (the capture adapter), `result.rs`
and `mod.rs` (the two entry points). The existing file-level
`tree-hugger/lib/src/file/query.rs::SymbolQuery` is unchanged and
unrelated.

### Entry points

```rust
/// Reads an answer: verified against a capture (`Current`), from a named
/// capture (`Capture`), or from the last permitted publication (`Advisory`).
/// Never captures, publishes, repairs, or probes paths itself.
pub fn query_symbols(request: &SymbolIndexRequest<'_>) -> Result<SymbolIndexResult, SymbolIndexError>;

/// The only blocking capture and publication entry. Captures the scope's
/// inputs through the request's host, does the requested work, and publishes
/// what an admit-all capture may publish.
pub fn refresh_symbol_index(request: SymbolIndexRefresh<'_>) -> Result<SymbolIndexRefreshReport, SymbolIndexError>;
```

The two calls split the blocking work from the read. A foreground caller
that needs a `current` answer refreshes first and hands the returned
capture to the query:

```rust
let host = AdmitAllHost::new(&checkout);
let report = refresh_symbol_index(SymbolIndexRefresh {
    checkout: &checkout,
    scope: SymbolIndexScope::Package("darkmatter/lib".into()),
    host: &host,
    storage: SymbolIndexStorage::Database(db_path.clone()),
    work: &[SymbolIndexWork::Declarations],
    observation: None,
    cancel: &cancel,
    on_batch: None,
})?;
let result = query_symbols(&SymbolIndexRequest {
    checkout: &checkout,
    scope: report.scope.clone(),
    host: &host,
    storage: SymbolIndexStorage::Database(db_path),
    query: &SymbolIndexQuery::from_selector("*Event")?,
    view: SymbolIndexView::Current,
    capture: Some(&report.capture),
    projection: SymbolIndexProjection::Records,
})?;
```

When the stored heads match the capture, the refresh stages nothing (the
capture only hashed sources) and the query reads storage. When they
differ, the refresh publishes the new declarations if the capture is
publishable, and the query answers from storage or, failing that, on
demand from the same capture.

### Requests

The scope of a request:

```rust
pub enum SymbolIndexScope {
    /// One package: its checkout-relative manifest directory.
    Package(PathBuf),
    /// One package area by its Sniff name (`darkmatter`, `claudine/rendezvous`):
    /// its packages plus the area's own residual sources, excluding child areas.
    Area(String),
    /// Every package, area and checkout-level residual source.
    Checkout,
    /// A verified empty scope: nothing to search, and the answer says so.
    Empty,
}
```

```rust
pub struct SymbolIndexRequest<'a> {
    /// The admitted checkout: root, Sniff package and area rows.
    pub checkout: &'a SymbolIndexCheckout,
    pub scope: SymbolIndexScope,
    /// Read policy, policy identity, source context and observation sink.
    pub host: &'a dyn SymbolIndexHost,
    pub storage: SymbolIndexStorage,
    /// Already validated; see [`SymbolIndexQuery::from_value`].
    pub query: &'a SymbolIndexQuery,
    pub view: SymbolIndexView,
    /// Required for `View::Current` (else `SymbolIndexError::CaptureRequired`);
    /// ignored by the other views, which do no source work.
    pub capture: Option<&'a SymbolIndexCapture>,
    pub projection: SymbolIndexProjection,
}

pub enum SymbolIndexView {
    /// Verified against `capture`: stored facts whose heads match it, else
    /// the whole query resolved on demand from it.
    Current,
    /// The recorded facts of one named capture, with no scanning.
    Capture(CaptureId),
    /// The last permitted declaration publication of the scope, rows gated
    /// against stored proof, no verification and no source work.
    Advisory,
}

pub enum SymbolIndexProjection {
    /// Ordered, deduplicated records in `matches`.
    Records,
    /// Public selector spellings in `suggestions`, at most `cap`.
    PublicSuggestions { cap: NonZeroUsize },
}

pub enum SymbolIndexStorage {
    /// An explicit database file. The library never reads `TREE_HUGGER_DB`;
    /// callers pass `cache::database::configured_db_path()` or their own.
    Database(PathBuf),
    /// No database: every answer is resolved on demand and nothing persists.
    Disabled,
}

pub struct SymbolIndexRefresh<'a> {
    pub checkout: &'a SymbolIndexCheckout,
    pub scope: SymbolIndexScope,
    pub host: &'a dyn SymbolIndexHost,
    pub storage: SymbolIndexStorage,
    /// Run in order; `Declarations` is implied by the others.
    pub work: &'a [SymbolIndexWork<'a>],
    /// The witness of the capture the caller last saw (editor generation);
    /// lets an unchanged scope finish without staging.
    pub observation: Option<&'a ObservationWitness>,
    /// Checked between batches and before publication.
    pub cancel: &'a AtomicBool,
    /// Called after each published 32-file declaration batch.
    pub on_batch: Option<&'a (dyn Fn(&BatchPublished) + Sync)>,
}

pub enum SymbolIndexWork<'a> {
    /// Inventory, declaration facts, public names, suggestion projection.
    Declarations,
    /// Link coverage for the scope. No link kind is persisted, so this
    /// checks that the link inputs were captured and reports an `OnDemand`
    /// marker in the refresh report; it writes no rows. Kept so a later
    /// persisted kind needs no API change.
    Links,
    /// Resolve `query` against the capture and retain it as a candidate result.
    QueryCandidates(&'a SymbolIndexQuery),
}
```

The supporting types the requests name:

```rust
/// One admitted checkout: its native root, and the Sniff package and area
/// rows used to assign every source to exactly one scope (deepest package,
/// then deepest area, then the checkout's residual scope).
pub struct SymbolIndexCheckout {
    pub root: PathBuf,
    pub packages: Vec<PackageRow>,
    pub areas: Vec<AreaRow>,
}

/// The inputs one capture observed, owned so a `Current` query and the
/// on-demand resolver read the same bytes. Produced only by
/// `refresh_symbol_index`.
pub struct SymbolIndexCapture {
    /// `None` for a request-local capture that was never published.
    pub id: Option<CaptureId>,
    pub scope: SymbolIndexScope,
    pub witness: ObservationWitness,
    /// Whether this capture may publish shared facts: admit-all, no editor
    /// buffers. A permission-projected capture answers only its own request.
    pub publishable: bool,
    // The captured inventory, source bytes, configuration, listings and
    // absent probes are private fields.
}

/// What a capture saw, reduced to digests a later observation can compare:
/// admitted inventory, configuration and probe results, directory listings,
/// the read-policy identity, and the editor buffer versions it used.
pub struct ObservationWitness {
    pub inputs: [u8; 32],
    pub policy: [u8; 32],
    pub buffers: Vec<(PathBuf, u64)>,
}

/// One 32-file declaration batch made visible to advisory readers while its
/// capture is still incomplete.
pub struct BatchPublished {
    pub scope: SymbolIndexScope,
    pub capture: CaptureId,
    pub batch: u32,
    pub files: u32,
    pub public_names: u32,
}

/// The scope an answer covers after defaulting and intersecting with a
/// path-qualified selector, with the package captures it witnessed
/// (an area or checkout answer lists one per package, plus its residual
/// sources).
pub struct ResolvedScope {
    pub scope: SymbolIndexScope,
    pub packages: Vec<(PathBuf, Option<CaptureId>)>,
}
```

`SymbolIndexQueryBuilder` (see [The selector validator](#the-selector-validator))
has one setter per selector field and a `build()` that runs the same
validator and returns the same `InvalidSelector` refusals as
`from_value`.

### Results

```rust
pub struct SymbolIndexResult {
    pub scope: ResolvedScope,
    /// Path order, then start byte, then `SymbolId`; one entry per declaration.
    pub matches: Vec<SymbolIndexMatch>,
    /// Filled only for `SymbolIndexProjection::PublicSuggestions`.
    pub suggestions: Vec<String>,
    /// The capture the answer came from; `None` when nothing answered.
    pub capture: Option<CaptureIdentity>,
    pub freshness: Freshness,
    pub coverage: Coverage,
    pub source: Option<AnswerSource>,
    /// Sorted by reason, then path and span; deduplicated.
    pub limitations: Vec<Limitation>,
    /// Relation evidence with no owning declaration (matches nothing).
    pub ownerless: Vec<OwnerlessEvidence>,
}

impl SymbolIndexResult {
    /// `matches.is_empty()` and the emptiness is proven: `Current` and `Complete`.
    pub fn is_verified_empty(&self) -> bool;
}

pub struct CaptureIdentity {
    pub id: CaptureId,
    /// When the capture's inputs were observed (UTC).
    pub observed_at: SystemTime,
}

/// A database-scoped capture: unique only with its database's UUID.
/// Text form: `{database_uuid}/{sequence}`.
pub struct CaptureId { pub database: Uuid, pub sequence: u64 }

pub enum Freshness {
    /// Verified against the inputs captured for this request.
    Current,
    /// Known out of date: a newer publication of the scope, or an
    /// invalidation recorded since the capture.
    Stale,
    /// Not checked (a named capture or an advisory read with no recorded
    /// invalidation).
    Unknown,
}

pub enum Coverage {
    /// Every requested fact was established for every input in scope.
    Complete,
    /// Some facts or inputs are missing; see `limitations`.
    Partial,
    /// Nothing published yet for the scope (absent database, layout-1 file
    /// awaiting upgrade, capture in progress).
    Pending,
    /// No answer could be produced (busy or damaged database, a named capture
    /// no longer retained, a capture from another database).
    Unavailable,
}

pub enum AnswerSource { Stored, ResolvedOnDemand }
```

`CaptureId` is unique only together with its database: `sequence` is the
capture number the database allocated, and the UUID is the database's
own, so an ID remembered from another database file (or from before the
file was recreated at a fresh path) is reported as
`capture_other_database` instead of being read. The CLI accepts and
prints the text form.

How the four facts combine for each view:

| View | Possible freshness | Possible source | Notes |
| --- | --- | --- | --- |
| `Current` | `current` | `stored`, `resolved_on_demand` | `pending` and `unavailable` never occur: the capture can always answer on demand |
| `Capture(id)` | `stale`, `unknown` | `stored`, absent | `unavailable` when the capture's rows left retention or the ID names another database |
| `Advisory` | `stale`, `unknown` | `stored`, absent | `pending` before the first publication; relation predicates are answered only from a retained candidate result, else `unavailable` with `relations_not_stored` |

#### Records

```rust
pub struct SymbolIndexMatch {
    pub record: SymbolIndexRecord,
    /// Relation evidence that made it match; empty without relation predicates.
    pub evidence: Vec<RelationEvidence>,
}

pub struct SymbolIndexRecord {
    /// `shared::SymbolId` from `stable_symbol_key` + `symbol_id_from_stable_key`.
    pub id: SymbolId,
    pub name: String,
    /// The in-file qualified name, never an alias.
    pub qualified_name: String,
    pub kind: SymbolKindV2,
    /// Checkout-relative.
    pub path: IndexPath,
    pub span: TextSpan,
}

pub enum IndexPath {
    /// `lossless_portable_relative` spelling, `/`-separated.
    Portable(String),
    /// No lossless text spelling: compared and matched by its native bytes.
    Native { display: String, native: NativePath },
}
```

JSON spelling, shared by `hug --json` and Darkmatter values:

```json
{
  "id": "4b1f0c…",
  "name": "parse",
  "qualified_name": "parse",
  "kind": "function",
  "path": "src/alpha.rs",
  "span": { "start": { "line": 2, "column": 1 }, "end": { "line": 4, "column": 2 }, "start_byte": 23, "end_byte": 71 }
}
```

- `kind` is snake_case in the index envelope, matching `--kind` (unlike
  the PascalCase `SymbolKindV2` serde form in today's record JSON).
- A `Native` path serializes `path` as its display spelling and adds
  `"path_encoding": { "os": "unix", "bytes": "<hex>" }` (UTF-16LE code
  units on Windows). Darkmatter records carry the display spelling only,
  so such a record's `path` does not round-trip into a selector; public
  suggestions never use those paths.
- The ID is Tree Hugger's existing declaration ID
  ([IDs](tree-hugger/docs/symbol-records/fields.md#ids)). It survives a
  span shift and can change on a rename, a kind change or a reorder of
  same-named siblings. Two worktrees with identical bytes give different
  paths and IDs (the ID hashes the path) while sharing analyses.

#### Ordering and deduplication

Matches are sorted by the native checkout-relative path in Rust `Path`
component order, then declaration start byte, then `SymbolId`. Two matches
with the same internal key (checkout file key and locator) are one match,
whatever spellings or relation targets selected them. The display
spelling is never the sort key, so the order is the same on every OS.

#### Relation evidence

```rust
pub struct RelationEvidence {
    pub relation: Relation,
    /// The selected declaration at the other end.
    pub counterpart: SymbolId,
    pub tier: Tier,                 // Established | Resolved, never NameOnly
    /// The file holding the site.
    pub site_path: IndexPath,
    /// Reused: kind, written text, span, route steps, field access.
    pub site: EvidenceSite,
}

pub enum Relation { DependsOn, Dependants }

pub struct OwnerlessEvidence {
    pub counterpart: SymbolId,
    pub tier: Tier,
    pub path: IndexPath,
    /// The ownerless region (file-level code, initializer, closure).
    pub region: TextSpan,
    pub site: EvidenceSite,
}
```

`EvidenceSite`, `EvidenceKind`, `Tier`, `RouteStep` and `RouteKind` are
the existing public types in `package/references/{mod.rs,resolver.rs}`;
the index adds none of its own.

#### Limitations

```rust
pub struct Limitation {
    pub reason: LimitationReason,
    /// The predicate it limits; `None` for the whole answer.
    pub fact: Option<QueryFact>,
    pub path: Option<IndexPath>,
    pub span: Option<TextSpan>,
    /// Region reason from today's occurrences, when one applies.
    pub region: Option<LimitReason>,
    /// Resolver reason, when one applies.
    pub resolution: Option<ResolutionLimit>,
    pub count: Option<u32>,
}

pub enum QueryFact { Declarations, Kinds, Public, Commented, Docblocked, DependsOn, Dependants }
```

`LimitationReason` tokens are snake_case on every surface. The tokens in
the first group are recorded when a capture is published and stored in
the `reason` column of [`coverage_limit`](#index-block); the second group
describes the read itself and is never stored.

| Token | Meaning |
| --- | --- |
| `missing_inventory` | the scope has no complete inventory to answer from |
| `invalidated_inputs` | inputs kept changing during capture; the one foreground retry also saw a change |
| `unreadable_file` | a source in scope could not be read or analyzed |
| `recovered_parse` | a source parsed only with recovery; facts it could change are withheld |
| `unsupported_language` | a language in scope has no support for the requested fact |
| `unsupported_fact` | the fact is unknown for that language (`docblocked` in Lua, ordinary `commented` outside Rust and Python) |
| `unexpanded_macro` | declarations or links inside an unexpanded macro are not known |
| `conditional_route` | a public route or binding depends on `#[cfg]` or a conditional import |
| `unfollowed_reexport` | a re-export could not be followed to a unique declaration |
| `resolver_config` | package configuration the resolver could not use |
| `resolution_limit` | a site the resolver could not prove; `resolution` names why |
| `region_limit` | an owning region with limited coverage; `region` names why (`indirect_dispatch`, …) |
| `name_only_evidence` | unproven same-name uses exist; `count` gives the number of sites |
| `relations_not_stored` | an advisory read asked for a relation and no retained candidate result matched |
| `input_withheld` | an input the request's policy did not admit could affect the answer (advisory reads only) |
| `index_busy`, `index_missing`, `index_damaged`, `index_pending_upgrade` | database states that make storage unusable for this read |
| `capture_not_retained`, `capture_other_database` | a named capture cannot be read |

### Errors

```rust
pub enum SymbolIndexError {
    /// The query or a scope flag is malformed. Nothing was looked up.
    InvalidSelector(InvalidSelector),
    /// An exact request needed an input its policy refuses.
    ReadRefused(ReadRefusal),
    /// The database is foreign, of an unknown layout, or failed integrity
    /// checks before any read. Callers retry with `SymbolIndexStorage::Disabled`.
    CacheRefused(CacheRefusal),
    /// Discovery or capture failed as a whole (no checkout, Sniff or Git failure).
    Capture(CaptureFailure),
    /// `View::Current` without a capture.
    CaptureRequired,
    Canceled,
}

pub struct InvalidSelector {
    pub location: SelectorLocation,
    pub reason: InvalidSelectorReason,
    /// The offending value as written (string form), when there is one.
    pub value: Option<String>,
}

pub struct SelectorLocation {
    pub field: SelectorField,
    /// Zero-based element index inside an array field.
    pub element: Option<usize>,
}

pub enum SelectorField {
    /// The whole argument (string form) or the CLI's positional SELECTOR.
    Selector,
    Name, Kinds, Public, Commented, Docblocked, DependsOn, Dependants,
    /// A member the surface does not accept, as written.
    Unknown(String),
    /// A scope flag or the request's scope (`--package`, `--area`).
    Scope,
}

pub enum InvalidSelectorReason {
    Empty, EmptyPath, EmptyName, EmptySegment, AbsolutePath, LookupPrefix,
    DotSegment, BackslashSeparator,
    MalformedPathGlob { glob_error: String },
    WrongType { expected: ShapeName, found: ValueKind },
    UnknownKind,
    UnknownMember,
    MissingName,
    UnsupportedValue,
    OutsideCheckout,
    UnknownPackage,
    UnknownArea,
}
```

Busy, missing and damaged-unit databases are **not** errors: they produce
`pending`, `unavailable` or `partial` coverage with an `index_*`
limitation. A foreign or unknown layout, or a layout-2 file whose schema
does not match exactly, is a `CacheRefused` error at the read API, and
every shipped caller retries with storage disabled, as ordinary reports
use their uncached path.

### The selector validator

```rust
impl SymbolIndexQuery {
    /// The shared field-shape validator: one JSON-shaped value (string or
    /// object) checked for `surface`. Used by Darkmatter and Rust callers.
    pub fn from_value(value: &serde_json::Value, surface: QuerySurface) -> Result<Self, InvalidSelector>;
    /// The string form alone (`[path-glob#]name-glob`).
    pub fn from_selector(text: &str) -> Result<Self, InvalidSelector>;
    /// Typed builder for the CLI; each string goes through the same parser.
    pub fn builder() -> SymbolIndexQueryBuilder;
    /// The canonical form candidate results are keyed on.
    pub fn normalized(&self) -> NormalizedQuery;
}

pub enum QuerySurface {
    /// Every field; an object may omit `name`.
    Library,
    /// The first Darkmatter release: a string, or the closed object
    /// `{ name: glob }` with `name` required.
    Expression,
}
```

The validator never looks anything up; its refusals are the ones in
[Invalid selectors](#invalid-selectors).

### Public names and suggestions

`SymbolIndexProjection::PublicSuggestions { cap }` with the `Advisory`
view returns author-facing spellings, built at publication and stored
ranked:

1. **Prove routes from entry points.** Collect public routes from the
   package's Rust library roots (`package/references/rust/crates.rs::build`
   and its Cargo target selection): reachable public module segments,
   declared visibility, and uniquely resolved public re-export chains,
   including a public forwarding route through a private module. Methods
   count only on reachable types with proven visibility. Bin, test,
   example and bench targets, locals and test-only declarations supply no
   route. Unsupported languages, conditional routes and macro expansion
   become limitations. A Rust `pub fn` inside a private module still has
   declared public visibility
   ([Visibility](tree-hugger/docs/symbol-kinds-and-visibility/visibility.md));
   it becomes public interface only through a proven route such as a
   `pub use` ([Re-exports](tree-hugger/docs/reexports.md)).
2. **Pick a spelling.** For each route, try in order: the simple spelling
   (`parse`), the exposed qualification (`shapes::Kind::Round`,
   `parse_text`), then `path#qualification` with the path escaped by
   `GlobReference::escape` (which writes `*` as `[*]`). Test each with the
   ordinary selector against admitted declarations and keep the first
   that selects **only** its target. A route with no such spelling is
   omitted.
3. **Rank.** Deduplicate spellings, sort Rust public functions, structs
   and enums first, then by spelling, and cut to 5,000 last.
4. **Filter at read time.** Keep only rows whose supporting inputs the
   host admits, then apply `cap`. A withheld row never takes a slot, so a
   reader that withholds rows gets fewer names rather than a denied one;
   the stored list holds 5,000, so a larger `cap` returns at most 5,000.

The example package's list, in order: `Kind`, `Plain`, `parse_text`,
`reparse`, `run`, `run_text`, `Measure`, `Weigh`, `caller`, `generated`,
`shapes`, `shapes::Kind::Round`, `shapes::Kind::Square`,
`shapes::Measure::size`, `shapes::Weigh::size`. `parse` is absent: it
names two declarations, and the public route to `src/alpha.rs#parse` is
spelled through its aliases.

On the measured `claudine` area, `claudine/lib` (851 files, 92,819
declarations) exposed 6,521 public names and reached the 5,000 cap, with
80 route limits and 258 unfollowed re-exports; its first 32-file batch
published 74 names after 484 ms, and the whole library was published
after 6.36 s.

### The refresh report

```rust
pub struct SymbolIndexRefreshReport {
    pub scope: SymbolIndexScope,
    /// The admitted capture, for a follow-up `View::Current` query.
    pub capture: SymbolIndexCapture,
    /// The publication this refresh committed; `None` when nothing was written.
    pub committed: Option<CommittedToken>,
    pub publication: Publication,
    /// One marker per scope and fact family the refresh added or replaced.
    pub coverage: Vec<CoverageMarker>,
    /// Scopes and candidate results whose earlier answers stopped being current.
    pub invalidated: Vec<InvalidatedScope>,
    /// The foreground retry after input churn was used.
    pub retried: bool,
}

pub struct CommittedToken { pub capture: CaptureId, pub head: u64 }

pub enum Publication {
    Published,
    /// The stored heads already matched the capture.
    Unchanged,
    /// The capture was permission-projected or held editor buffers.
    RequestLocal,
    /// A newer claim replaced this one before its head update.
    Superseded,
    /// Inputs changed during capture (after the one foreground retry).
    InputsChanged,
    Busy,
    Disabled,
    Canceled,
}

pub struct CoverageMarker {
    pub scope: SymbolIndexScope,
    pub family: FactFamily,       // Declarations, PublicNames, Suggestions, Links(EvidenceKind), Candidates
    pub state: Coverage,
    pub persistence: Persistence, // Stored | OnDemand
    pub limitations: Vec<Limitation>,
}
```

`CommittedToken::head` is the scope head's serial after the publication.
A `Links` marker carries `persistence: OnDemand`: it is computed for the
report and nothing is written for it. Its `state` says whether the inputs
on-demand resolution needs were captured completely (`Complete`), or with
limitations (`Partial`). A `Candidates` marker reports a retained
candidate result's own coverage.

## Host adapter and editor

The host adapter is the one place where index capture touches the
filesystem. The CLI passes an admit-all host; Darkmatter passes a host
backed by the document's captured read policy.

```rust
/// Planned: `tree-hugger/lib/src/symbol_index/host.rs`.
pub trait SymbolIndexHost: Send + Sync {
    /// Digest of the effective read policy and this run's approvals.
    fn policy_identity(&self) -> PolicyIdentity;
    /// Digest of the reading document's resolution context.
    fn source_context(&self) -> SourceContextId;

    /// Before any probe or walk step: may `path`, as written, be touched?
    /// Pure; never touches the filesystem.
    fn admits_lexically(&self, path: &Path, read: IndexRead) -> bool;
    /// Before a content read or before returning a fact: is the canonical
    /// target (and every supporting input passed in `support`) admitted?
    /// Pure; the caller has already canonicalized.
    fn admits_target(&self, canonical: &Path, support: &[SupportInput<'_>]) -> Admission;

    /// One directory's entries, each filtered for exposure.
    fn list_dir(&self, dir: &Path) -> Result<AdmittedListing, HostReadError>;
    /// A manifest (`Cargo.toml`, `package.json`, `go.mod`, …) or ignore file;
    /// `Ok(None)` is an observed absence.
    fn read_config(&self, path: &Path, input: ConfigInput) -> Result<Option<Vec<u8>>, HostReadError>;
    /// A source file, or the editor buffer that overlays it.
    fn read_source(&self, path: &Path) -> Result<SourceBytes, HostReadError>;
    /// A conventional-target existence check (Cargo `src/lib.rs`, `src/bin/`).
    fn probe(&self, path: &Path) -> Result<ProbeAnswer, HostReadError>;

    /// Records an accepted path, listing, content digest or absent probe, so
    /// the caller can watch it and the capture can recheck it.
    fn observe(&self, observation: IndexObservation);
}

pub enum IndexRead { Metadata, Listing, Content }
pub enum Admission { Allowed, Denied, Undecided }
pub struct SourceBytes { pub bytes: Vec<u8>, pub buffer: Option<BufferVersion> }
```

**Rules the capture follows through the host:**

- **Walk top-down with admitted listings.** Index capture uses a new
  admitted walker that lists each directory through `list_dir`, reads
  ignore files through `read_config`, and applies the ignore precedence
  and matcher shared with `scanner.rs::{walk_overrides, compile_ignore,
  HistoricalIgnores}`. `ignore::WalkBuilder` opens ignore files on its
  own, so it cannot be used here. With an admit-all host the walker must
  equal `SourceSelection::collect_identities` for ignore precedence,
  symlinks, nested packages, separate checkouts and alternate spellings.
  The legacy scanner and pinned traversal keep their own entry points.
- **Check before touching.** `admits_lexically` comes before any probe or
  metadata read; `admits_target` comes before any content read and before
  any fact is returned, covering the target and every supporting source,
  listing, configuration and forwarding input.
- **Refused inputs leave no trace.** Data and errors derived from a
  refused input are kept out of results. For an exact request a denial is
  a `ReadRefused` error; for an advisory read the affected rows are
  withheld and an `input_withheld` limitation is added only where the
  withheld input could change the answer.
- **Stored reads never probe.** An advisory or named-capture read checks
  each row's stored inputs with `admits_target` and withholds any row it
  cannot admit from captured evidence. No path is canonicalized, listed or
  stat-ed on a stored read.
- **Publish only admit-all captures.** A capture whose inputs were all
  admitted and that holds no editor buffer is publishable. Any other
  capture is request-local (`Publication::RequestLocal`): it answers its
  own request and is never written to the shared scope. Buffer overlays
  enrich only the request that captured them.
- **Recheck before publishing.** At the end of capture the inventory and
  configuration observations are checked again. A difference cancels
  publication; a foreground refresh retries once and then reports
  `InputsChanged` with an `invalidated_inputs` limitation; the editor
  worker discards the capture and waits for the next demand.

### Darkmatter's host

| Host method | Darkmatter implementation |
| --- | --- |
| `policy_identity` | digest of `SlotPermissions` plus the run's `GrantBook` |
| `source_context` | digest of the document's `FileResolutionContext` |
| `admits_lexically` | `slots/grants/gate.rs::may_admit_lexically(reading, target)` |
| `admits_target` | `decide_without_asking`; `Undecided` counts as not admitted, so nothing ever asks during index work |
| `list_dir` | a listing read, each entry filtered with `admits_listed` |
| `read_config`, `read_source`, `probe` | the slot read path, recording `ObservationKind::{File, MissingProbe, Exists}` |
| `observe` | `DataRuntime::{observe_read, observe_existence, observe_listing}`, which DMLS `slot_jobs.rs::slot_reads` turns into watched reads |

### Editor flow

The editor must never wait for the index. DMLS answers from what it has
already installed and does the index work on its background worker:

```mermaid
sequenceDiagram
    participant E as Editor request (completion, hover)
    participant S as DMLS SlotSnapshots
    participant W as dmls-slots worker
    participant I as Tree Hugger index
    E->>S: view(document): installed suggestions only
    S-->>E: last installed list (or none)
    S->>W: demand_with(document, key) when stale or missing
    W->>I: query_symbols(Advisory, PublicSuggestions)
    I-->>W: permitted stored names, or [] with coverage pending
    W->>S: install_checked(result + IndexHead observation)
    W->>I: refresh_symbol_index(Declarations), coalesced per key
    I-->>W: on_batch after each published 32-file batch
    W->>S: invalidate_paths([scope root])
    S->>W: next demand reads the newer publication
```

1. **Passive requests never wait.** Completion, hover and validation read
   the suggestions DMLS already installed for the document
   (`providers/frontmatter.rs::suggestion_completions`). They never
   execute a function and never start source discovery on the request
   thread.
2. **Demand runs on the worker.** An explicit slot demand
   (`slot_jobs.rs::demand_with`) runs `get_public_symbols()` on the
   `dmls-slots` worker. It returns the permitted stored names (median
   6.6 ms measured) or an empty advisory list immediately.
3. **Refresh is coalesced.** When that read reports `pending` or `stale`,
   the worker queues one declarations refresh for the key
   `(checkout root, scope, policy identity, source context, buffer
   versions, observation)`. Overlapping demands with the same key share
   it; a demand for another key cancels and replaces it through the
   `cancel` flag.
4. **Publication invalidates the memo.** Each published batch calls
   `SlotSnapshots::invalidate_paths(&[scope_root])`. The advisory read
   recorded a new `ObservationKind::IndexHead` entry for the scope root,
   so every document whose installed suggestions came from that scope goes
   stale and its next demand reads the newer list. `install_checked`
   already rejects a result whose inputs changed after dispatch.
5. **Watching.** `workspace/watch.rs` events for captured sources, rule
   and manifest files, directory listings and absent probes mark the scope
   invalid and, when the scope was demanded, queue a refresh. The stat
   fallback (`SlotSnapshots::recheck_stats`), startup, an event gap, a
   timestamp or a `HEAD`-only check can schedule work and mark answers
   stale; they never certify an answer as `current`.

A future Rendezvous daemon calls the same refresh entry; nothing depends
on it running.

## Storage: cache layout 2

The rest of this page is for whoever builds or maintains the index. It
describes how the answers above are stored in the
[cache database](tree-hugger/docs/cache-design/entry-format.md#the-database-file),
in a second version of its layout, **layout 2**.

Layout 2 keeps every stored analysis, section, name index and last-use
time of layout 1 unchanged, drops the two dormant mapping tables
(`package`, `file`), and adds the tables of the symbol index: which
checkouts, scopes and files a capture saw, the declarations they hold, the
names a package exposes, the editor's suggestion list, retained on-demand
relationship answers, and the coverage markers that say when an answer
can be trusted. Updated `hug`, `md` and Claudine share one layout-2 file;
older tools fall back to running uncached without modifying it.

A few storage terms, in plain language:

- **WAL** (write-ahead log): SQLite's journaling mode in which a writer
  appends changes to a side file (`-wal`) while readers keep reading the
  last committed state. Readers never block the writer, but an open
  reader can block work that needs the file exclusively.
- **claim**: a random token a writer takes before staging a capture. Every
  later write of that capture checks the token, so a writer that was
  overtaken cannot attach rows to someone else's capture.
- **head**: the published capture a scope currently answers from, kept
  per scope, family and capability profile. A **head serial** counts every
  change of the head; publication is a compare-and-swap on it.
- **coverage marker**: one `index_coverage` row saying that one family of
  facts (declarations, public names, suggestions) of one capture is
  complete or partial. Rows without a valid marker are never trusted, and
  an empty answer is believed only with a `complete` marker.

### The measurements behind this layout

What layout 2 stores was decided by measurement, on one Linux host
(Debian 13, AMD EPYC 9175F with 16 logical cores, 128 GB) at one pinned
commit (`763bfc21ba323cce60177ffb780bdf89fc77991d`, read from Git objects),
from fresh private databases. Size and upkeep were measured on
`darkmatter/lib` (1,178 eligible sources: 1,177 Rust, 1 Python);
suggestions on the `claudine` area (1,770 sources). The repository-wide
estimate scales to the whole checkout's 7,156 eligible sources (6,539
Rust).

| Question | Measured | Decision |
| --- | --- | --- |
| Can a stored suggestion list be read within 200 ms? | Median **6.6 ms** over five warm reads of 5,000 rows, with zero source reads, parses or resolutions | Keep the public-name index and the bounded 5,000-row suggestion projection |
| Do useful names appear within 2 s of an empty cache? | **484 ms** for the first 32-file batch of `claudine/lib` (74 names); an empty advisory answer in 0.1 ms; the whole area in 11.64 s | Keep root-first scheduling in 32-file batches, publishing from the first proved batch |
| Does any link kind rebuild within 30 s? | No: the shared edge resolution alone took **222–230 s** across four measured refreshes | No link kind is stored; `call`, `usage`, `implements` and `extends` resolve on demand |
| Is Rust file-only upkeep equal and cheaper? | Equal graphs for every kind; **17.3 s** file-only against **≥ 180 s** budgeted (234 s unbudgeted) for a full rebuild | Enable the Rust file-only body guard for `call`, `usage` and `implements`; `extends` (no site in the sample) rebuilds its package |
| Does the occupied peak fit the 2,000,000,000-byte cleanup target? | Estimated **1,632 MB** with declarations only; 1,924 MB with links (a lower bound) | Fits; declarations are stored and links stay on demand |

The `darkmatter/lib` sample held 176,262 declarations (129,071 of them
local to their file), 8,250 public names, 5,000 suggestions and 435,208
proven link sites (`call` 60,537, `usage` 374,463, `implements` 208,
`extends` 0). A file-only refresh of one body edit found 36 outgoing links
of the edited file, and the full and file-only graphs matched in
endpoints, tiers, routes and spans, including 57,606 ownerless sites and
25 incoming links to the edited file.

The size estimate behind the decision used the measurement database's
first layout:

| Component | Repository estimate |
| --- | --- |
| Layout 1 (analyses, sections, name indexes) | 811.1 MB |
| Declaration facts | 514.7 MB |
| Declaration instances | 297.2 MB |
| Per-file rows | 6.2 MB |
| Public names | 0.9 MB |
| Rust links (`call` 35.4, `usage` 211.2, `implements` 0.1 MB) | 246.8 MB |
| **Steady state** | **1,877 MB** (1,630 MB without links) |
| **Peak with declarations only** (plus a 2.2 MB staged edit) | **1,632 MB** |
| Peak with links (plus at least 44.4 MB of restaged links) | 1,924 MB |

Layout 2 drops that layout's two fact indexes and narrows its rows, which
brings the estimated steady state under the measured policy to about
**1,213 MB** ([Maintenance charge](#maintenance-charge)).

### At a glance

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

### What is stored

| Stored | Not stored |
| --- | --- |
| Declaration facts per analysis (`symbol_fact`) | No link kind: `call`, `usage`, `implements` and `extends` all resolve on demand |
| Declaration instances per path (`symbol_instance`) | |
| Public names and their routes | |
| The bounded 5,000-name suggestion projection | |
| Up to 64 retained on-demand relationship answers per checkout (`candidate_result`) | |

**The link tables exist in layout 2 but no writer fills them.**
`reference_site` and `reference_route_step` are created with composite
covering indexes in both directions, so a link kind that later qualifies
for storage (for example after edge resolution gets faster) needs a writer
change and no layout change. Under the measured policy nothing inserts
into them and they occupy one empty page each. A reader that finds no
published `links` head treats relationships as not stored, never as
empty.

**Relationship answers are retained, not links.** When a query with
`depends_on` or `dependants` is resolved on demand, its answer can be kept
as one `candidate_result` row and up to 4,096 `candidate_match` rows,
keyed by the checkout, the normalized query digest and the digest of the
observed input versions it was resolved from. Each retained result
remembers which evidence families it resolved (one bit per evidence kind),
their resolver revision, the capability profile, and the support digest
the [body guard](#how-a-relation-is-answered-without-stored-links)
compares. At most 64 results are kept per checkout, least recently used
removed first; a result with more than 4,096 rows is answered but not
retained.

**What the body guard governs.** With no stored links, the guard decides
whether a retained candidate result can be **revalidated** after a
one-file edit instead of being resolved again:

- The new observation differs from the retained result's `input_digest`
  only in one Rust file, the `support_digest` is unchanged, and the guard
  admits the edit: the refresh recomputes that file's outgoing evidence,
  rebinds incoming rows only after equivalent binding evidence and locator
  identity prove the rebind, and stores the result as a new
  `candidate_result` under the new input digest. The old row ages out.
- The guard refuses, or the result includes the `extends` family: the
  answer is resolved again, and an `extends` answer is rebuilt for its
  whole package in the background.
- If a link kind is persisted later, the same guard decides whether a
  staged link capture may restage only the edited file's sites
  (`reference_site_source` serves that delete).

### Conventions

These rules apply to every table below.

- **Header.** `PRAGMA application_id = 0x48554731` (`HUG1`, unchanged)
  and `PRAGMA user_version = 2`. A layout-1 binary already refuses `2` in
  `store/schema.rs::check_identity` before any write, clear or dump.
- **Strict tables.** Every new table is `STRICT`, so a value of the wrong
  storage class is rejected on write and cannot be read back silently
  coerced. The inherited layout-1 tables keep their exact text, because
  the upgrade and every destructive command verify the layout-1 schema
  text byte for byte.
- **Fixed-width binary values.** Analysis keys, version keys, digests,
  observation fingerprints and placements are 32-byte BLOBs; the database
  UUID, checkout namespaces and claim tokens are 16-byte BLOBs; each has a
  `CHECK (length(x) = …)`. `analysis_key` is a BLOB as in layout 1.
  `symbol_id` stores the 32 bytes of the BLAKE3 digest behind `SymbolId`
  (64 hex characters in memory).
- **Paths.** Every path column holds a `PathKey`: tag byte `0x00` then the
  native Unix bytes, or tag `0x01` then UTF-16LE code units on Windows.
  The `CHECK` accepts only those tags. Paths inside a checkout are stored
  relative to the checkout root; `capture_input.anchor` marks the few
  inputs outside it (for example a global ignore file), stored absolute. A
  key written on the other platform family decodes to "no path" and is
  treated as a damaged row. `file_version.portable` holds the lossless `/`
  spelling from `file/naming.rs::lossless_portable_relative`, or `NULL`
  when none exists; `display` always holds a human spelling. Comparison
  and matching use the native key; a path with a `NULL` portable spelling
  never appears in a suggestion.
- **Enumerations.** Small tables store readable text checked against a
  closed list. Large tables store integer codes: `kind` is the registered
  stored code of `SymbolKindV2`, `evidence_kind` of `EvidenceKind`, route
  `kind` of `RouteKind`, `tier` of `Tier`. Those codes are registered like
  `SectionKind` (a discriminant never changes meaning); an unknown code is
  a typed decode refusal, never a default. Limitation `reason` columns
  hold the snake_case [`LimitationReason`](#limitations) tokens the API
  returns, so no mapping exists between storage and results.
- **Revisions.** `capture.revision` and `index_coverage.revision` hold the
  writer's index revision (one integer constant for the layout-2 tables).
  `symbol_fact.revision` and `file_version.fact_revision` hold the
  separately versioned declaration-fact projection revision, so a change
  to how facts are derived (the `struct` predicate, `commented`) does not
  need a new extractor revision. A reader trusts only rows whose revision
  equals its own.
- **Capability profile.** `capability_profile.digest` is the canonical
  digest of the compiled language set and the resolver and route
  revisions; its `description` is the same data as canonical JSON for
  `cache dump`. Heads, captures, coverage rows and candidate results all
  carry the profile, so a narrower build (the core language set linked
  into `md`) never overwrites or reuses a wider build's (the extended set
  in `hug`) evidence, and a newer writer never reuses an older writer's
  coverage.
- **Times** are integer Unix seconds. Every last-use update is
  `max(existing, new)`, so a late or backward-clock touch never moves a
  time back.
- **Foreign keys** are enforced (`PRAGMA foreign_keys = ON`, as layout 1
  configures every connection) wherever the child column leads an index,
  so SQLite can check a parent delete with one seek. Rows that belong to
  one capture and point at a shared `symbol_instance` or `file_version`
  (`public_name.instance_id`, `public_suggestion.instance_id`, the
  `reference_site` endpoints, route-step file versions,
  `coverage_limit.file_version_id`, the `candidate_match` endpoints) carry
  **no** declared foreign key: without an index leading on that column,
  SQLite checks every deleted instance by scanning each child table, which
  makes a 4,096-row deletion chunk unbounded. Their integrity comes from
  the deletion order in [Deleting rows](#deleting-rows) (a capture's own
  rows always go before the shared rows they point at), from the readers'
  joins (a dangling reference is a typed damaged row), and from
  `cache dump`'s anti-join check.
- **Triggers and `REPLACE`.** `PRAGMA recursive_triggers` stays off (its
  default). Rows that `INSERT OR REPLACE` removes do not fire delete
  triggers in that mode, so writers never use `REPLACE` on index tables;
  they use `INSERT … ON CONFLICT … DO UPDATE` or an explicit `DELETE`.

### Fresh layout-2 schema

A new database is created exactly as layout 1 creates one today (absent
or zero-length file, `PRAGMA auto_vacuum=INCREMENTAL` prepared before the
first write transaction, identity recheck inside `BEGIN IMMEDIATE`), but
executes the two blocks below, inserts the identity row, and writes
`user_version` `2`:

```sql
BEGIN IMMEDIATE;
-- 1. the inherited layout-1 block
-- 2. the index block
INSERT INTO index_identity (singleton, database_uuid, next_capture_id) VALUES (1, :uuid, 1);
PRAGMA application_id = 1213548337;
PRAGMA user_version = 2;
COMMIT;
```

#### Inherited from layout 1

This is `store/schema.rs::schema_sql()` without the `package` and `file`
tables and the `file_analysis` index, text unchanged. Its triggers delete
a name index's completion marker whenever a row of that index changes, so
a marker survives only when the writer inserted it after the rows
([Name indexes](tree-hugger/docs/cache-design/entry-format.md#name-indexes)).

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

#### Index block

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
    reason TEXT NOT NULL CHECK (reason IN ('missing_inventory', 'invalidated_inputs', 'unreadable_file', 'recovered_parse', 'unsupported_language', 'unsupported_fact', 'unexpanded_macro', 'conditional_route', 'unfollowed_reexport', 'resolver_config', 'resolution_limit', 'region_limit', 'name_only_evidence')),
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
    reason TEXT CHECK (reason IN ('missing_inventory', 'invalidated_inputs', 'unreadable_file', 'recovered_parse', 'unsupported_language', 'unsupported_fact', 'unexpanded_macro', 'conditional_route', 'unfollowed_reexport', 'resolver_config', 'resolution_limit', 'region_limit', 'name_only_evidence')),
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
    DELETE FROM index_coverage WHERE family = OLD.family AND capture_id IN (
        WITH RECURSIVE reader (capture_id) AS (
            SELECT capture_id FROM capture_scope WHERE witnessed_capture_id = OLD.capture_id
            UNION
            SELECT w.capture_id FROM reader AS r JOIN capture_scope AS w ON w.witnessed_capture_id = r.capture_id)
        SELECT capture_id FROM reader);
    UPDATE candidate_result SET state = 'staging' WHERE state = 'complete' AND OLD.family = 'declarations'
        AND (declarations_capture_id = OLD.capture_id OR declarations_capture_id IN (
            WITH RECURSIVE reader (capture_id) AS (
                SELECT capture_id FROM capture_scope WHERE witnessed_capture_id = OLD.capture_id
                UNION
                SELECT w.capture_id FROM reader AS r JOIN capture_scope AS w ON w.witnessed_capture_id = r.capture_id)
            SELECT capture_id FROM reader)); END;

CREATE TRIGGER candidate_match_insert AFTER INSERT ON candidate_match BEGIN
    UPDATE candidate_result SET state = 'staging' WHERE candidate_id = NEW.candidate_id AND state = 'complete'; END;
CREATE TRIGGER candidate_match_update AFTER UPDATE ON candidate_match BEGIN
    UPDATE candidate_result SET state = 'staging' WHERE candidate_id IN (OLD.candidate_id, NEW.candidate_id) AND state = 'complete'; END;
CREATE TRIGGER candidate_match_delete AFTER DELETE ON candidate_match BEGIN
    UPDATE candidate_result SET state = 'staging' WHERE candidate_id = OLD.candidate_id AND state = 'complete'; END;

CREATE TRIGGER analysis_evict_index BEFORE DELETE ON analysis BEGIN
    UPDATE file_version SET analysis_key = NULL, read_state = 'evicted' WHERE analysis_key = OLD.key; END;
```

Executed against SQLite 3.46.1 and against the bundled SQLite 3.45.0
(`libsqlite3-sys 0.28.0`), a fresh database holds 124 schema objects,
reports `auto_vacuum` 2 and passes `integrity_check`.

### What each table holds

**`index_identity`** is one row: the database UUID and the capture-ID
allocator. It is created with the layout and survives `clear`, so a
capture ID is never reused within one file, and the pair (UUID, capture
ID) never repeats across files. A layout rebuilt at a fresh path gets a
new UUID, so a capture ID remembered from another file cannot be mistaken
for one of this file.

**`capability_profile`** turns the profile digest into a small integer
used by every proof row.

**`checkout`** is keyed by the checkout's native root (`root_key`). Its
`namespace` is a random 16-byte token assigned when the row is created; a
checkout that is evicted and later recreated gets a new namespace, so
anything that remembered the old row (for example an editor's cached
scope) can tell it apart. `last_use` drives eviction of empty checkouts.

**`scope`** is one package, area, residual directory scope, or the whole
checkout, keyed by checkout, kind and checkout-relative root. A
**residual** scope holds an area's sources that belong to none of its
packages; it is internal (callers name only packages, areas and the
checkout). A package or residual scope names its owning area in
`area_scope_id`; a residual scope with no area holds the checkout-level
sources outside every area. The empty scope has no row.
`invalidation_serial` increases whenever an observed change touches any
input recorded for the scope, whether checkout-relative or absolute, or
an input of a member capture (published or already retired) that a
published area or checkout capture of the scope witnessed, directly or
through another aggregate; publication compares it (see
[Publishing declarations](#publishing-declarations)).

**`scope_head`** holds, per scope, family and capability profile, the
published head (`head_capture_id`), the explicitly incomplete advisory
capture shown only while no complete head exists
(`advisory_capture_id`), and `head_serial`, which every head change
increments. Publication is a compare-and-swap on that serial.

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

A partial unique index allows only one `staging` capture per scope,
family and profile, so a newer claim must supersede the older one in the
same transaction. `inventory` records `complete` or explicitly
`incomplete` inventory (an inaccessible directory, a denied or missing
configuration), which also appears as a `missing_inventory` or
`unreadable_file` `coverage_limit`. `observation` is the fingerprint of
everything the capture read; `base_head_serial` and
`base_invalidation_serial` are the serials observed at claim. A `links`
capture names the declarations capture its endpoints come from
(`declarations_capture_id`), so links can never be combined with another
version of either endpoint. `evicted` rows are small tombstones that let
`hug index query --at ID` report `capture_not_retained` for a capture
this database once had.

**`capture_scope`** lists, for an area or checkout capture, every member
scope the area inventory recorded and the member capture it witnessed
(`NULL` when that member had no published head). Area captures copy no
rows: a read of an area reads its witnessed member captures.

**`capture_input`** records every input the capture observed, keyed by
kind (`source`, `config`, `ignore`, `listing`, `probe`), anchor and path,
with the content or listing digest, or the absent or inaccessible state.
Its `path_key` index finds every capture that read a path when the editor
or a foreground check observes a change.

**`file_version`** is one immutable version of one path in one scope:
`version_key` is the analysis key for an analyzed file (its bytes plus
every extraction input), and otherwise the canonical digest of the bytes,
language and read state; `analysis_key` points at the layout-1 analysis,
`fact_revision` names the fact projection its instances were built from,
and `read_state` says whether the file was analyzed or why not. Unchanged
files keep their `file_version` across captures; only the membership row
in `capture_file` is new. When the analysis is evicted, the version stays
as a recorded path with `read_state = 'evicted'` and no trusted facts.

**`capture_file`** is capture membership plus the file's placement in
that capture (a digest of the file's module route, which link proof needs
separately from its bytes), and the staging batch that wrote it.

**`symbol_fact`** stores, once per analysis and fact revision, each
declaration's locator (`kind`, `qualified_name`, `ordinal`), simple name,
`authored_struct`, `docblocked`, `commented` (`NULL` = unknown, matching
neither Boolean), `local`, and span. It has no secondary index; see
[Kinds and flags](#kinds-and-flags) for why.
**`symbol_fact_marker`** is its completion marker, deleted by trigger on
any fact change and written after the facts, like layout 1's
`projection`. A writer skips fact staging for an analysis whose marker
exists at its revision.

**`symbol_instance`** is a declaration at a path: file version plus
locator, the public `SymbolId` (non-unique by design; joins use the native
file and locator key, because the ID's path spelling can collide), and a
copy of the scope so the name and kind indexes can start at the scope.
The composite foreign key on `(file_version_id, scope_id)` keeps that copy
consistent.

**`public_name`** and **`public_route_step`** hold each exposed spelling
of a package's public interface and the ordered route that proves it,
with the file version and placement of every step so a reader can
re-check admission of every supporting input.
**`public_suggestion`** is the ranked suggestion projection: at most
5,000 rows, unique by spelling.

**`reference_site`** and **`reference_route_step`** are the dormant link
tables. A site keeps its evidence source version
(`source_file_version_id`) separate from its endpoint versions (the owner
and target instances, each bound to its own file version) and from the
placements of both ends.

**`index_coverage`** is the completion marker of one family of one
capture, carrying the profile and revision (constrained to equal the
capture's), the state (`complete` or `partial`), counts and the number of
typed limits. **`coverage_limit`** holds those typed limits relationally,
one `LimitationReason` token per row with its file and `detail` (the
resolver or region reason, when one applies).

**`candidate_result`** and **`candidate_match`** are the retained
on-demand relationship answers described above. A `candidate_match` row
is a matched declaration (`match`), one piece of supporting evidence
(`evidence`), or a typed limit (`limit`), each shape enforced by `CHECK`.

### Invalidation triggers

Every trigger follows the layout-1 rule: **any write to rows a marker
vouches for deletes the marker; a marker survives only when the writer
inserts it after those rows in the same transaction.**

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
| `index_coverage` (delete) | the same family's marker of every area or checkout capture that reads it, directly or through another aggregate (a checkout that witnessed an area that witnessed the package), and marks every `candidate_result` whose endpoint is that capture or one of those aggregates `staging` (untrusted) |
| `candidate_match` | marks its `candidate_result` `staging` |
| `analysis` (before delete) | sets its file versions to `evicted`, which (through the rows above) withdraws every marker that relied on it; its facts and fact marker go by `ON DELETE CASCADE` |

The `index_coverage` delete trigger walks the whole witness chain itself,
with a recursive query over `capture_scope`. It cannot rely on its own
deletes to fire it again: `PRAGMA recursive_triggers` stays off (see
[Conventions](#conventions)), so the aggregate markers it deletes fire no
further trigger. For example, evicting the analysis behind package `P`
withdraws, in that one transaction, the markers of `P`, of area `A` that
witnessed `P`, and of checkout `C` that witnessed `A`, and every
candidate result retained against any of the three:

```mermaid
flowchart LR
    E["analysis deleted"] --> F["file_version evicted"]
    F --> P["P's marker deleted"]
    P -- "witness closure" --> A["A's marker deleted"]
    P -- "witness closure" --> C["C's marker deleted"]
    P --> R["candidates on P, A or C: staging"]
```

On the `darkmatter/lib` sample, deleting one analysis used by a published
capture took 2.8 ms and withdrew the capture's three markers, the marker
of the area capture that witnessed it, and a candidate result that
depended on it, while a retired capture that did not contain that file
kept its markers.

### Upgrading from layout 1

The upgrade happens in the first updated writer that opens a layout-1
file (the refresh entry or an ordinary cached report). Readers never
upgrade: a read-only index open leaves a missing database absent and
reports a layout-1 database as pending.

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
   `user_version`. A foreign application ID or an unknown layout returns
   the typed cache refusal and the file is never opened for writing. An
   absent or zero-length file is not upgraded; it is initialized directly
   as layout 2.
2. **Take exclusive pager access.** Close, reopen no-create read-write
   with a zero timeout, disable close-time and automatic checkpoints, set
   `PRAGMA locking_mode=EXCLUSIVE` and read it back before the first read,
   then `BEGIN EXCLUSIVE`. `BEGIN EXCLUSIVE` alone does not exclude WAL
   readers. Both an open read transaction **and an idle open connection**
   make this step report busy.
3. **Verify.** Re-read the header inside the transaction, compare the
   ordered non-internal `sqlite_schema` tuples (type, name, table, SQL)
   with `schema_sql()` generated in memory, and run
   `PRAGMA integrity_check`. A mismatch is a damaged recognized layout:
   roll back, return the typed refusal, change nothing.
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

`analysis`, `section`, the five name indexes, `projection`, their
triggers, `meta` (including the maintenance rows) and every `last_used`
value are untouched: row counts, payload bytes, the `last_used` sum and
`meta` are equal before and after, and the upgraded `sqlite_schema`
equals a fresh layout-2 schema. The dropped mapping tables leave free
pages; the upgrade does not compact (an existing file keeps its
auto-vacuum mode until an explicit `prune` or `clear` compacts it).

| Failure | Result |
| --- | --- |
| Busy at step 2 or 3 (any other connection open) | Layout 1 untouched (its file hash unchanged); the request runs uncached; the next writer tries again |
| Damaged layout-1 schema or failed integrity check | Typed refusal, untouched; ordinary reports use the uncached path |
| Error during step 4 (disk full, crash, a failure after the first `CREATE`) | Rolled back as one transaction; the file is still a verified layout 1 |
| Foreign or unknown header | Typed refusal at the read API; untouched |

**Old binaries.** A layout-1 binary opening a layout-2 file fails
`check_identity` with `unknown Tree Hugger database layout 2` before any
write, `clear` or `dump`, and its reports run uncached. Nothing it does
can modify the file.

**`cache dump`** uses a dual-layout read-only probe: read-only, no-create
open; accept `user_version` 1 or 2 after verifying that layout's exact
schema; read `analysis` and `section`, which are identical in both
layouts. It never upgrades.

**`clear` and `prune`** verify and maintain whichever layout they find
and never upgrade: layout 1 with its own deletion rules (which still
protect analyses the `file` mapping names), layout 2 with the rules in
[Locks, maintenance and recovery](#locks-maintenance-and-recovery).

**Rollback.** Point `TREE_HUGGER_DB` at a fresh path; the old tools create
a layout-1 cache there. Keep the layout-2 file for returning to the new
tools. There is no downgrade migration: a cold restart and temporary
uncached operation are the accepted cost.

### Write transactions

Every write below runs in one `BEGIN IMMEDIATE` transaction on the
ordinary writer connection. Parameters are named `:name`.

#### Claiming a capture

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

A `links` claim also sets `declarations_capture_id` to the declarations
head it resolves against. The claim token is 16 random bytes; the capture
ID is returned to the caller with the database UUID.

#### Staging declarations

Declarations are staged in transactions of at most 32 files, library root
files first, the order that published the first useful names after
484 ms. Each transaction first proves the claim is still live:

```sql
-- The claim is still live; no row means superseded or cleared: ROLLBACK and stop.
SELECT 1 FROM capture WHERE capture_id = :capture AND state = 'staging' AND claim = :claim;
-- Facts once per (analysis, fact revision); skipped entirely while a marker exists.
-- Without a marker, rows left by an interrupted or damaged write go first.
DELETE FROM symbol_fact WHERE analysis_key = :analysis AND revision = :fact_revision;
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
-- A repair capture of a version a read reported damaged restages its instances.
DELETE FROM symbol_instance WHERE file_version_id = (SELECT file_version_id FROM file_version
    WHERE scope_id = :scope AND path_key = :path AND version_key = :version);
-- Instances only when the version insert above added a row (changes() = 1), or when repairing.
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
`symbol_fact_marker` is absent at this fact revision, after deleting any
fact rows that analysis already has at that revision (an interrupted
write, or a row a read found damaged, would otherwise survive
`ON CONFLICT DO NOTHING`). Instances are written only when the
`file_version` insert added a row, or when a foreground repair recaptures
a version that a read reported as a damaged unit: the repair deletes and
restages that version's instances, whose delete trigger withdraws the
markers of every capture that listed the damaged version. A version found in state
`evicted` (same bytes, analysis evicted earlier) is revived in the same
batch with `UPDATE file_version SET analysis_key = :analysis, read_state =
'analyzed' WHERE file_version_id = …`; its instances were kept, and its
facts are restaged. If the claim check returns no row, the writer rolls
back and stops: a newer claim superseded it, or `clear` removed it.
Because capture IDs are never reused, a stale worker can never attach
rows to a recreated capture.

Link sites (only if a link kind is ever persisted) are staged the same
way in transactions of at most 4,096 site rows.

#### Early advisory batches

While a scope has no complete head, a staging batch can expose what it has
so far to advisory readers (editor suggestions). The batch transaction
ends with:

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

An advisory reader reads `advisory_capture_id` only when
`head_capture_id` is `NULL`, and only with a `partial` marker present;
every committed batch is a coherent unit because it is one transaction. A
complete head is never replaced by an advisory capture; the last complete
snapshot stays the head until the new one activates.

#### Publishing declarations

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

The writer checks `changes()` after the last statement; anything but 1
means the head moved (another publication, an eviction, `clear`) or an
observed change bumped the scope's invalidation serial after the claim. It
rolls back, which also restores the previous head's `published` state. A
foreground request retries once, then reports `Publication::InputsChanged`
with an `invalidated_inputs` limitation; an editor worker discards the
capture and waits for the next demand.

A capture that found nothing still publishes: a `complete` marker with
`rows = 0` is a **verified empty** result, reusable and counted as last
use like any other. A capture whose inventory was incomplete publishes
`inventory = 'incomplete'` with `partial` markers and its typed limits.

#### Publishing an area or checkout

An area or checkout capture witnesses the current heads of the member
scopes its own inventory recorded. An area's members are its packages
and its residual scope; a checkout's members are its areas, the packages
outside every area, and its residual scope. The inventory passes them as
`:members`, a JSON array of scope IDs; membership is never derived from
`scope.area_scope_id`, which cannot name a checkout's members and keeps
the row of a package that no longer exists until maintenance removes it.

The aggregate is `complete` only when its own inventory is complete and
every member has a complete marker of the same profile and revision. A
member with no head, or a partial member, makes it `partial`, so an
aggregate read never certifies a missing package. A complete inventory
that recorded **no** members is a verified empty aggregate: `complete`,
with zero files and rows. Its own typed limits (for example
`missing_inventory`) are written before the marker and counted with the
members' limits.

```sql
SELECT 1 FROM capture WHERE capture_id = :capture AND state = 'staging' AND claim = :claim;
-- Every member scope the aggregate's inventory recorded, with the head it witnessed (NULL: none yet).
INSERT INTO capture_scope (capture_id, member_scope_id, witnessed_capture_id, witnessed_head_serial)
SELECT :capture, s.scope_id, h.head_capture_id, coalesce(h.head_serial, 0)
FROM json_each(:members) AS m
JOIN scope AS s ON s.scope_id = m.value
LEFT JOIN scope_head AS h
  ON h.scope_id = s.scope_id AND h.family = 'declarations' AND h.profile_id = :profile;
-- Complete only for a complete inventory whose members (possibly none) all have a
-- complete marker of this profile and revision.
INSERT INTO index_coverage (capture_id, family, profile_id, revision, state, files, rows, limits, written_at)
SELECT :capture, 'declarations', :profile, :revision,
       CASE WHEN :inventory = 'complete' AND count(cs.member_scope_id) = count(CASE WHEN v.state = 'complete' THEN 1 END)
            THEN 'complete' ELSE 'partial' END,
       coalesce(sum(v.files), 0), coalesce(sum(v.rows), 0),
       coalesce(sum(v.limits), 0)
           + (SELECT count(*) FROM coverage_limit WHERE capture_id = :capture AND family = 'declarations'),
       :now
FROM (SELECT 1) AS one
LEFT JOIN capture_scope AS cs ON cs.capture_id = :capture
LEFT JOIN index_coverage AS v
  ON v.capture_id = cs.witnessed_capture_id AND v.family = 'declarations'
 AND v.profile_id = :profile AND v.revision = :revision;
-- The previous aggregate head is retired exactly like a package's (readable by ID until evicted).
UPDATE capture SET state = 'retired'
WHERE capture_id = (SELECT head_capture_id FROM scope_head
                    WHERE scope_id = :scope AND family = 'declarations' AND profile_id = :profile);
UPDATE capture SET state = 'published', claim = NULL, inventory = :inventory, published_at = :now, last_use = :now
WHERE capture_id = :capture AND state = 'staging' AND claim = :claim;
-- Compare-and-swap, the same guard as a package, plus: no witnessed member is stale
-- (its scope's serial moved past the serial it was published at). changes() must be 1,
-- otherwise ROLLBACK.
UPDATE scope_head SET head_capture_id = :capture, advisory_capture_id = NULL, head_serial = head_serial + 1
WHERE scope_id = :scope AND family = 'declarations' AND profile_id = :profile
  AND head_serial = :base_head_serial
  AND (SELECT invalidation_serial FROM scope WHERE scope_id = :scope) = :base_invalidation_serial
  AND NOT EXISTS (SELECT 1 FROM capture_scope AS cs
                  JOIN capture AS m ON m.capture_id = cs.witnessed_capture_id
                  JOIN scope AS ms ON ms.scope_id = m.scope_id
                  WHERE cs.capture_id = :capture AND ms.invalidation_serial <> m.base_invalidation_serial);
```

The writer checks `changes()` and rolls back exactly as for a package,
keeping the earlier head (or none). Two kinds of change refuse the
publication:

- a change to a listing or other input the aggregate's own capture
  recorded, observed after its claim;
- a change to an input of a member it is about to witness. A member
  head is published only while its scope's `invalidation_serial` still
  equals the serial it claimed at, so a serial past the member's
  `base_invalidation_serial` means a change was observed after the
  member was captured: the member reads `stale`, and the aggregate must
  not certify it.

The second check matters most for an aggregate's first publication. Its
`capture_scope` rows are written only in this transaction, so before it a
change to a member cannot reach the aggregate's own serial. For example:
package `P` publishes, area `A` claims for the first time, then a source
file of `P` changes. `P`'s serial moves to 1 while its head was published
at 0, so `A`'s head update changes no row. The worker refreshes `P` (a
new claim at serial 1 publishes a fresh head) and retries `A` with a new
claim under the same one-retry contract as a package. Once an aggregate
has published, a member change also reaches it through
[Recording an observed change](#recording-an-observed-change).

If a witnessed member's marker is later withdrawn, the `index_coverage`
delete trigger withdraws the aggregate's marker in the same transaction,
and the marker of every aggregate that reads that aggregate.

#### Publishing links (dormant)

The same as declarations, including the invalidation-serial guard, plus
two conditions in the head update: the declarations head must still be
the capture the links were resolved against, and that capture must not
have been stale when the links were claimed (it was published at the
serial the links claim observed). Otherwise links resolved against
declarations that a change already outdated would publish with a fresh
serial of their own.

```sql
UPDATE scope_head SET head_capture_id = :capture, head_serial = head_serial + 1
WHERE scope_id = :scope AND family = 'links' AND profile_id = :profile
  AND head_serial = :base_head_serial
  AND (SELECT invalidation_serial FROM scope WHERE scope_id = :scope) = :base_invalidation_serial
  AND (SELECT head_capture_id FROM scope_head
       WHERE scope_id = :scope AND family = 'declarations' AND profile_id = :profile)
      = :declarations_capture_id
  AND (SELECT base_invalidation_serial FROM capture WHERE capture_id = :declarations_capture_id)
      = :base_invalidation_serial;
```

#### Retaining a candidate result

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

A result with more than 4,096 rows is answered but not retained, so
writing and removing one result each stays within one bounded
transaction.

#### Recording an observed change

When the editor's watcher or a foreground check sees a change to a
recorded input, it bumps the invalidation serial of every scope that read
it. That makes in-flight publications for those scopes fail their
compare-and-swap. Already published captures stay readable: a named or
advisory read of one reports `stale`, and a `Current` read does not use
it, because the request's own observations no longer match its
`capture_input` rows, and answers on demand instead.

A recorded input has two identities, and the change is routed by both:

- `:path` is the changed path's key relative to the checkout that
  reported it (`:checkout`), or `NULL` when the path lies outside that
  checkout. It matches `checkout`-anchored inputs of that checkout only,
  because the same relative path in another checkout is another file.
- `:absolute_path` is the native absolute key of the same path, always
  supplied. It matches `absolute`-anchored inputs, such as a global ignore
  file, in **every** checkout: one such file can be read by captures of
  several checkouts, and all of them observed it.

An area or checkout capture reads its members' rows, so every published
aggregate that witnessed an affected capture, directly or through another
aggregate, is invalidated with it; its advisory and named reads then
report `stale`.

A witnessed member can already be `retired`: when package `P` publishes
a replacement `P2`, area `A1` keeps reading the `P1` it witnessed until
`A` publishes again. The routing therefore also starts from, and passes
through, `retired` captures, but bumps only the scopes of captures that
still read as their scope's work (`staging` and `published`; the
`reader` column). A retired capture's own scope is not bumped for it:
`P2` may never have read the changed path, and a read of `P1` by ID is
already `stale` because a newer head exists.

```mermaid
flowchart RL
    X["changed input"] --> P1["P1 (retired)"]
    P1 -- "witnessed by" --> A1["A1 (published): A's serial + 1"]
    A1 -- "witnessed by" --> C1["C1 (published): C's serial + 1"]
```

```sql
UPDATE scope SET invalidation_serial = invalidation_serial + 1
WHERE scope_id IN (
    WITH RECURSIVE affected (capture_id, scope_id, reader) AS (
        SELECT c.capture_id, c.scope_id, c.state <> 'retired'
        FROM capture_input AS i JOIN capture AS c ON c.capture_id = i.capture_id
        JOIN scope AS s ON s.scope_id = c.scope_id
        WHERE i.path_key = :path AND i.anchor = 'checkout' AND s.checkout_id = :checkout
          AND c.state IN ('staging', 'published', 'retired')
        UNION
        SELECT c.capture_id, c.scope_id, c.state <> 'retired'
        FROM capture_input AS i JOIN capture AS c ON c.capture_id = i.capture_id
        WHERE i.path_key = :absolute_path AND i.anchor = 'absolute'
          AND c.state IN ('staging', 'published', 'retired')
        UNION
        SELECT a.capture_id, a.scope_id, a.state = 'published'
        FROM affected AS o JOIN capture_scope AS w ON w.witnessed_capture_id = o.capture_id
        JOIN capture AS a ON a.capture_id = w.capture_id
        WHERE a.state IN ('published', 'retired'))
    SELECT scope_id FROM affected WHERE reader);
```

```text
SEARCH scope USING INTEGER PRIMARY KEY (rowid=?)
LIST SUBQUERY 4
MATERIALIZE affected
SETUP
COMPOUND QUERY
LEFT-MOST SUBQUERY
SEARCH i USING COVERING INDEX capture_input_path (path_key=? AND anchor=?)
SEARCH c USING INTEGER PRIMARY KEY (rowid=?)
SEARCH s USING INTEGER PRIMARY KEY (rowid=?)
UNION USING TEMP B-TREE
SEARCH i USING COVERING INDEX capture_input_path (path_key=? AND anchor=?)
SEARCH c USING INTEGER PRIMARY KEY (rowid=?)
RECURSIVE STEP
SCAN o
SEARCH w USING COVERING INDEX capture_scope_witnessed (witnessed_capture_id=?)
SEARCH a USING INTEGER PRIMARY KEY (rowid=?)
SCAN affected
```

Both identities reach `capture_input` through its
`(path_key, anchor, capture_id)` index, and each witnessing aggregate
through `capture_scope_witnessed`; `SCAN o` and `SCAN affected` read only
the captures already found.

#### Touching at request finish

Stored reads never write. The finishing request batches its last-use
touches, in chunks of 256 keys, in one writer transaction (queued off the
read path in the editor), together with the layout-1 analysis touches:

```sql
UPDATE capture SET last_use = max(last_use, :now) WHERE capture_id IN (SELECT value FROM json_each(:captures));
UPDATE scope SET last_use = max(last_use, :now) WHERE scope_id IN (SELECT value FROM json_each(:scopes));
UPDATE checkout SET last_use = max(last_use, :now) WHERE checkout_id = :checkout;
UPDATE candidate_result SET last_use = max(last_use, :now) WHERE candidate_id IN (SELECT value FROM json_each(:candidates));
```

A verified empty answer touches the capture that certified it, exactly
like a non-empty one.

### Locks, maintenance and recovery

Layout 2 extends the cache's planned maintenance (automatic removal of
idle analyses, see
[Maintaining the database](tree-hugger/docs/cache-design.md#maintaining-the-database))
to the index tables, and keeps its locking rules where they already
decide something.

#### Shared rules

- Destructive work uses a fresh no-create, read-write connection with a
  zero busy timeout, `PRAGMA locking_mode=EXCLUSIVE` read back before the
  first read, identity verified, then `BEGIN EXCLUSIVE`; close-time and
  automatic checkpoints are disabled on it. Automatic eligibility is
  decided first on a separate zero-timeout read-only connection, which is
  closed before exclusive access is attempted. Busy at any point defers
  automatic work silently and fails a manual command with a busy error.
- The maintenance claim is `meta.collection_claim` plus
  `meta.maintenance_claim_serial`, with a one-hour lease, checked inside
  every destructive transaction; `meta.last_collection` is the last
  completed automatic age pass, due again 24 hours after completion.
- Age uses a fixed cutoff `start − 30 days`, inclusive. Size uses
  `page_size × (page_count − freelist_count)` measured in the same
  transaction as selection and deletion, against a 2,000,000,000-byte
  target; WAL bytes are reported separately and never counted.
  Publication never measures size and may exceed the target temporarily.
- An automatic pass runs at most **eight deletion batches**, closing the
  exclusive connection after each so ordinary work can run, then at most
  **four reclaim batches** of `PRAGMA incremental_vacuum(64)` (each on its
  own exclusive connection, every result row consumed), then **one**
  zero-timeout `PRAGMA wal_checkpoint(TRUNCATE)` attempt on a freshly
  acquired exclusive connection. A depleted deletion budget does not
  consume the reclaim budget.
- Manual `prune` keeps one exclusive connection through claim, all
  batches, compaction (`PRAGMA auto_vacuum=INCREMENTAL`, in-place
  `VACUUM`, verify mode 2) and checkpoint, without the automatic batch
  cap. Manual `clear` deletes everything in the claim's transaction,
  preserves the maintenance rows of `meta`, compacts after commit, and
  returns `Cleared::Absent`, `Cleared::Cleared` or
  `Cleared::CompactionDeferred`.

#### Eviction units and order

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

Because `retired` captures go at the next pass, `--at ID` for a replaced
head works only until then. The finishing request's active inputs are
protected: the analysis keys, captures and candidate results it read,
**including those behind a verified negative answer**, are excluded in
Rust while the indexed cursor is consumed. Evicting an analysis that a
surviving capture still lists is allowed (live inventories must not pin
analyses forever); its trigger withdraws that capture's markers in the
same transaction, and the path stays recorded with no trusted version
until a refresh.

#### Deleting rows

Deleting a derived unit is two steps, so a reader can never see half a
unit:

1. **Visibility, atomically.** One transaction per batch, for up to 32
   units: unhook any head or advisory pointer (incrementing
   `head_serial`), set the capture `invalidated` (its trigger deletes its
   markers and, through the coverage trigger, the marker of every area or
   checkout that reads it at any depth and every candidate result that
   relied on one of them), and delete pinned candidate
   results. Until this commits, the old snapshot is fully readable and
   reusable.
2. **Rows, in chunks of at most 4,096.** Each chunk is its own
   transaction and deletes from one table, children first. When no row is
   left the capture becomes an `evicted` tombstone.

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
instances are shared by captures of the same scope, so they are not part
of the capture's unit; a file version that no `capture_file` row
references is its own orphan unit (instances deleted in 4,096-row chunks
through the unique `(file_version_id, …)` index, then the version).

A batch is one exclusive connection: one visibility transaction for at
most 32 units followed by at most 32 chunk transactions. Rows left over
are resumed first by the next batch (their captures are already
`invalidated`, so they are invisible meanwhile). On the sample each
4,096-row chunk took about 64 ms, so a batch holds exclusive access for
about two seconds at most; deleting a full stored link capture of
`darkmatter/lib` (435,208 sites, 136,667 route steps) would take 143
chunks, more than one automatic pass, which is acceptable because no link
kind is stored. An analysis is deleted as before, at most 32 per batch
transaction; layout 2 adds about 150 fact rows per analysis to each
cascade.

#### Clearing a layout-2 database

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

On the `darkmatter/lib` sample (layout 1 plus a full index), the clear
transaction took 5.0 s.

#### Recovery after a vanished provider

- **No lock outlives a process.** SQLite releases a dead process's locks;
  nothing in the file records a lock.
- **Stale claims.** A `staging` capture whose `progress_at` is older than
  one hour is eligible as a stale unit. A newer claim never waits for it:
  claiming supersedes any existing staging capture of the same scope,
  family and profile.
- **Stale maintenance lease.** The one-hour lease and its
  compare-and-release apply unchanged.
- **Advisory pointers** to an abandoned capture are cleared in that
  capture's visibility transaction.
- **Interrupted deletion.** A capture left `invalidated` is invisible and
  is finished first by the next batch.
- **Long-lived providers** (DMLS, a future Rendezvous daemon) release
  their connections between work units; otherwise maintenance and the
  layout upgrade cannot acquire exclusive access, which is refused even
  for an idle open connection.

### Maintenance charge

Every table and index, with its eviction unit and size. "Sample" is
occupied `dbstat` bytes of the layout-2 schema populated with the
`darkmatter/lib` rows (1,178 files, 176,262 declarations, 8,250 public
names, 5,000 suggestions, 435,208 sites); "Repository" scales
per-analysis and per-path rows by 7,156 / 1,178, links by Rust paths
(6,539 / 1,177), and public rows per package. "Measured layout" is the
same data in the layout the size measurement used, where the table
differs.

| Table or index | Eviction unit | Sample | Repository estimate | Measured layout |
| --- | --- | ---: | ---: | ---: |
| layout 1 (`analysis`, `section`, name indexes, `projection`, `meta`) | analysis | 133.5 MB | 811.1 MB | 133.5 MB |
| `symbol_fact` | analysis (cascade) | 22.5 MB | 136.6 MB | 31.6 MB |
| (measured layout's `name`, `flags` fact indexes) | removed | 0 | 0 | 53.1 MB |
| `symbol_fact_marker` | analysis (cascade) | 0.1 MB | 0.6 MB | — |
| `symbol_instance` | orphan file version | 17.9 MB | 108.7 MB | 23.8 MB |
| unique locator index of `symbol_instance` | orphan file version | 10.9 MB | 66.4 MB | 11.0 MB |
| `symbol_instance_qualified` (scope, qualified name, file version) | orphan file version | 11.0 MB | 67.0 MB | 10.4 MB |
| `symbol_instance_kind` (scope, kind, file version) | orphan file version | 2.7 MB | 16.4 MB | — |
| (measured layout's `symbol_instance_name`) | removed | 0 | 0 | 3.8 MB |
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
(declarations) + 5.2 (per-file rows) + about 1 (public rows) + 0.1
(fixed) ≈ **1,213 MB**, plus at most about 9.5 MB of candidate results per
active checkout, against 1,630 MB without links in the measured layout. A
staged declaration edit keeps the old and new versions of one file (the
measured layout's heavier rows needed 2.2 MB), so the declarations-only
peak stays far under 2,000,000,000 bytes. If all four link kinds were
ever stored, they would add about 268 MB.

### Lookups and their plans

Each lookup runs in one dedicated read-only, zero-timeout, deferred read
transaction: first the coverage witness, then the rows, so the witness
and rows come from one snapshot. Stored reads do no source work, path
projection, touch or repair. The plans below are real
`EXPLAIN QUERY PLAN` output on the populated `darkmatter/lib` sample
without `ANALYZE` statistics (production never runs `ANALYZE`); medians
are five warm runs through Python's `sqlite3` (SQLite 3.46.1), shown only
to compare access paths. The bundled SQLite 3.45.0 prints the same plan
for every lookup below. Without statistics SQLite chose weak index
prefixes on the measured layout, so the name, kind and link lookups pin
their index with `INDEXED BY`, which also turns a missing index into an
error (a damaged schema) instead of a silent full scan.

#### When an answer is trusted

An answer from a capture is trusted only if, in the same read
transaction:

1. the database identity and exact layout-2 schema were verified when the
   connection opened (a foreign or unknown file, or a schema mismatch, is
   a typed refusal; layout 1 is pending; a missing file is absent and is
   not created; busy is unavailable coverage);
2. the capture is the head of its scope for the reader's profile (current
   and advisory views), or is the named capture with state `published` or
   `retired` (a named view; `evicted` or absent is unavailable);
3. the `index_coverage` row for every family the query needs exists with
   **the reader's profile and revision**; `complete` permits positives and
   negatives, `partial` permits only positives plus the typed limits from
   `coverage_limit`, and a missing row is pending, never empty;
4. every row decodes: known `kind` and evidence codes, a path key of this
   platform's tag, lengths within bounds, and for each instance its
   `symbol_fact` row present (the `LEFT JOIN` below returns `has_fact = 0`
   otherwise). One bad row makes its file version a damaged unit: that
   unit's positives and negatives are withheld, coverage becomes partial
   with an `index_damaged` limitation, and a foreground request can
   recapture it as a separate operation. No read repairs anything;
5. for a whole-scope selection (`*`), the number of rows equals the
   marker's `rows`. Selective reads trust the marker without counting.

**Freshness is separate from trust.** Trust says the stored rows are
exactly what the capture saw. Whether the capture is still current is
decided by comparing the request's admitted observations with the
capture's `observation` and `capture_input` rows (`Current` view), or, for
advisory and named reads, by whether a newer head exists or the scope's
`invalidation_serial` moved past the capture's `base_invalidation_serial`
(`stale`; otherwise `unknown`). **A zero-row answer is verified empty**
only with a `complete` marker of the right profile and revision for the
capture and every family the predicate uses; for an area or checkout,
that is the aggregate capture's marker, which is `complete` only if its
inventory was complete and every member it recorded was complete. A
complete inventory that recorded no members is therefore a verified
empty aggregate, while a member without a head keeps it `partial`.

#### Coverage witness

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

#### Exact name

The selection body is shared by every name and kind lookup. Its columns
carry every field of a [record](#records): the ID (`symbol_id`), the
simple `name`, `qualified_name`, `kind`, the path, and the whole span
(`start_byte`, `end_byte`, and both line/column points), all from stored
rows, with no source read.

```sql
SELECT i.instance_id, i.kind, i.qualified_name, i.symbol_id,
       fv.path_key, fv.portable, fv.display, fv.read_state,
       f.analysis_key IS NOT NULL AS has_fact, f.authored_struct, f.docblocked, f.commented,
       f.name, f.start_byte, f.end_byte, f.start_line, f.start_column, f.end_line, f.end_column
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

Every lookup that first finds instance IDs (an alias or other public
spelling, a whole-scope name scan filtered by `glob_match`, a path-glob
narrowing, either direction of a relationship, and the `match` rows of a
retained candidate result) materializes its records through the same
body, keyed by instance ID, so every answer carries the same complete
record:

```sql
SELECT i.instance_id, i.kind, i.qualified_name, i.symbol_id,
       fv.path_key, fv.portable, fv.display, fv.read_state,
       f.analysis_key IS NOT NULL AS has_fact, f.authored_struct, f.docblocked, f.commented,
       f.name, f.start_byte, f.end_byte, f.start_line, f.start_column, f.end_line, f.end_column
FROM json_each(:instances) AS m
CROSS JOIN symbol_instance AS i ON i.instance_id = m.value
CROSS JOIN capture_file AS cf ON cf.capture_id = :capture AND cf.file_version_id = i.file_version_id
CROSS JOIN file_version AS fv ON fv.file_version_id = i.file_version_id
LEFT JOIN symbol_fact AS f ON f.analysis_key = fv.analysis_key AND f.revision = fv.fact_revision
     AND f.kind = i.kind AND f.qualified_name = i.qualified_name AND f.ordinal = i.ordinal
```

```text
SCAN m VIRTUAL TABLE INDEX 1:
SEARCH i USING INTEGER PRIMARY KEY (rowid=?)
SEARCH cf USING PRIMARY KEY (capture_id=? AND file_version_id=?)
SEARCH fv USING INTEGER PRIMARY KEY (rowid=?)
SEARCH f USING PRIMARY KEY (analysis_key=? AND revision=? AND kind=? AND qualified_name=? AND ordinal=?) LEFT-JOIN
```

The `CROSS JOIN`s fix the join order: without them, SQLite chose to scan
every `capture_file` row of the capture first. The `capture_file` join keeps an instance ID only when its file version
belongs to the capture being read: an ID retained from another capture
returns no row, which the reader reports as a damaged row rather than
answering from another snapshot.

#### Name glob

A glob with a literal prefix (`Config*`, `config::load::*`) becomes a
range over the qualified-name index: `:prefix` is the text before the
first `*`, and `:prefix_end` is the prefix with its last character
incremented (computed in Rust; with an empty prefix the range is dropped).
The full pattern is then applied with `file/pattern.rs::glob_match`,
because SQLite's `GLOB` treats `?` and `[` as wildcards.

```sql
SELECT i.instance_id, i.kind, i.qualified_name, i.symbol_id,
       fv.path_key, fv.portable, fv.display, fv.read_state,
       f.analysis_key IS NOT NULL AS has_fact, f.authored_struct, f.docblocked, f.commented,
       f.name, f.start_byte, f.end_byte, f.start_line, f.start_column, f.end_line, f.end_column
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

`Config*`: 412 rows in range, median 0.69 ms (the measured layout's plan
ignored the qualified-name index for globs). The alias side uses the same
range:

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
symbol_instance_qualified`, membership joined; 76 ms through Python for
the whole scope) and then materializing only the matches through the
[record projection by instance ID](#exact-name) is the intended order.

A path glob (`src/markdown/**#*`) with a literal directory prefix narrows
by the native path range of the file-version unique index, then the
captured-path matcher filters, and the surviving instance IDs are
materialized through the record projection by instance ID:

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

The native prefix bytes come from the same `PathKey` encoding (on
Windows, UTF-16LE). Results are sorted in Rust by native
repository-relative path in Rust path order, declaration start byte and
`SymbolId`, because SQL byte order of `path_key` differs from `Path`
component order.

#### Kinds and flags

`{ kinds: ["struct", "enum"], docblocked: false }` narrows by the kind
index and checks flags through the fact primary key. A row whose fact is
missing is kept (`f.analysis_key IS NULL`) so the reader can report it as
damaged instead of silently dropping it. `NULL` flags match neither
Boolean.

```sql
SELECT i.instance_id, i.kind, i.qualified_name, i.symbol_id,
       fv.path_key, fv.portable, fv.display, fv.read_state,
       f.analysis_key IS NOT NULL AS has_fact, f.authored_struct, f.docblocked, f.commented,
       f.name, f.start_byte, f.end_byte, f.start_line, f.start_column, f.end_line, f.end_column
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
       f.name, f.start_byte, f.end_byte, f.start_line, f.start_column, f.end_line, f.end_column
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

This replaces the measured layout's two fact indexes (27.2 MB name,
25.8 MB flags on the sample, about 320 MB repository-wide): the kind index
costs 2.7 MB, and the flags are read only for rows already selected.

#### Public query and suggestions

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
LEFT JOIN symbol_instance AS i ON i.instance_id = s.instance_id
LEFT JOIN file_version AS fv ON fv.file_version_id = i.file_version_id
WHERE s.capture_id = :capture ORDER BY s.rank
```

```text
SEARCH s USING PRIMARY KEY (capture_id=?)
SEARCH i USING INTEGER PRIMARY KEY (rowid=?) LEFT-JOIN
SEARCH fv USING INTEGER PRIMARY KEY (rowid=?) LEFT-JOIN
```

5,000 rows in 5.2 ms (6.6 ms median through the Rust reader). The joins
are `LEFT JOIN`s because `public_suggestion.instance_id` has no declared
foreign key: a row whose instance or file version is gone comes back with
`NULL` path columns and is reported as a damaged row, where an inner join
would drop it silently. The reader
applies admission per row (the target's file and every route step's
input), deduplicates by spelling, and applies the cap after admission, so
denied rows never consume slots. The route of a spelling:

```sql
SELECT r.instance_id, r.ordinal, r.kind, r.placement, fv.path_key, r.line
FROM public_route_step AS r JOIN file_version AS fv ON fv.file_version_id = r.file_version_id
WHERE r.capture_id = :capture AND r.spelling = :spelling ORDER BY r.instance_id, r.ordinal
```

```text
SEARCH r USING PRIMARY KEY (capture_id=? AND spelling=?)
SEARCH fv USING INTEGER PRIMARY KEY (rowid=?)
```

#### Relationships: both directions of the reference join

Only used if a link kind is stored. `depends_on: "parse"` returns the
owners of sites whose target is a selected `parse`; `dependants: "run"`
returns the targets of sites owned by a selected `run`. The selected
instance IDs are bound as one JSON array. Without `INDEXED BY`, SQLite
chose `reference_site_owner (capture_id=? AND owner_instance_id>?)` for
`depends_on` and only `capture_id` for `dependants` (17.7 ms and
20.4 ms); with it, both are seeks on the composite covering indexes
(0.42 ms for 1,976 owners, 0.12 ms for 438 targets):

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

#### Candidate results

A relationship query first looks for a retained answer for the same
normalized query and the same observed inputs; it is usable only while
its endpoint capture still has its complete marker:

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

When the exact inputs differ, the refresh looks for the most recent
retained answer to the same query whose `support_digest` still matches,
as the starting point for the body-guard revalidation:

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

## Related pages

- [Tree Hugger's Persistent Symbol Cache](tree-hugger/docs/cache-design.md):
  the per-file cache this index builds on, its location and maintenance.
- [Stored Analyses and Their Key](./entry-format.md): the layout-1
  database file, the analysis key and the name indexes layout 2 keeps.
- [How a Lookup Is Decided](./lookup.md): how one file's stored analysis
  is used, widened and written.
- [Damaged Stored Analyses](./robustness.md): which damaged, foreign or
  outdated data is refused.
- [Scope-Aware References](tree-hugger/docs/references.md): the reference
  search that relationship answers reuse.
- [Blast Radius](tree-hugger/docs/blast-radius.md): the traversal API for
  transitive dependents and removed declarations.
- [Darkmatter permissions](darkmatter/docs/topics/permissions.md): the
  read policy the Darkmatter functions apply.
