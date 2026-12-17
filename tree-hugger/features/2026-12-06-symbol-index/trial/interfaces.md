# Symbol index consumer interfaces (scratch draft)

> **Scratch draft for integration.** This file is the Phase 3 "Specify
> consumer interfaces" draft of the symbol index design, written on
> 2026-12-16 beside `storage.md`. The integration step merges both into
> `tree-hugger/docs/cache-design/symbol-index.md` and then removes this file.
> Everything here is **planned**: no type, flag, function, or error code below
> exists yet unless a section says it does. The storage layout, DDL,
> transactions and maintenance belong to `storage.md`; this draft names
> storage concepts (capture, scope head, coverage marker, candidate result)
> only as far as a caller can see them.

## What a caller can do

The symbol index answers "which declarations in this checkout match this
selector?" for three kinds of caller, through one Tree Hugger library query:

| Caller | Entry | What it gets |
| --- | --- | --- |
| A developer at a terminal | `hug index query [SELECTOR]`, `hug index refresh` | Matching declarations with their path and span, plus how fresh and how complete the answer is |
| A Markdown document | `get_symbols(selector)`, `find_symbol(selector)`, `get_public_symbols()` | Records, one record or `null`, or a list of selector spellings for editor suggestions |
| A Rust program | `query_symbols`, `refresh_symbol_index` | The same result type the CLI and Darkmatter render |

Every answer carries four independent facts besides its matches:

- **freshness**: was the answer checked against the files on disk now
  (`current`), is it known to be out of date (`stale`), or was it not checked
  (`unknown`)?
- **coverage**: could every requested fact be established (`complete`), only
  some (`partial`), not yet (`pending`), or not at all (`unavailable`)?
- **source**: was it read from the database (`stored`), or worked out from
  the sources captured for this request (`resolved_on_demand`)? Absent when
  neither produced an answer.
- **limitations**: typed reasons for anything short of complete, such as an
  unreadable file or a macro the resolver cannot expand.

An empty answer means "nothing matches" **only** when it is `current` and
`complete`. Any other empty answer means "not known".

### What the trial decided for this interface

The Phase 2 measurements ([spikes.md](../spikes.md)) fix three things a
caller sees:

- Declarations, public names and a ranked suggestion list of at most 5,000
  spellings are **stored**. A stored suggestion read took a median 6.6 ms
  with no source work, so editor suggestions come from storage.
- **No relationship (link) kind is stored.** Rebuilding the shared link
  graph for `darkmatter/lib` took 222–230 s, far over the 30 s background
  budget. `depends_on` and `dependants` are therefore always answered from
  one admitted capture of the current sources, and the result says
  `source: resolved_on_demand`. A finished relationship answer may be
  retained as a bounded **candidate result** (at most 64 per checkout,
  least recently used removed first) and read back as `stored` while its
  inputs are unchanged.
- First useful editor names appeared after 484 ms when the library root was
  captured first, in 32-file batches. The editor therefore receives names
  batch by batch while a first capture is still running.

## The selector

A selector says which declarations a query returns. The same grammar and the
same matching rules apply on the CLI, in the Rust API and in Darkmatter
expressions; nothing is case-folded or substring-matched on any surface.

### Name and path

```text
[path-glob#]name-glob
```

The selector splits at its **last** `#`. Everything after it is the name glob;
everything before it, when present, is a path glob.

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

- `*` is the only wildcard and matches any run of characters, including `::`
  and `.`, so `run*` matches `run::input`.
- Matching is case-sensitive and covers the whole name: `parse` does not match
  `parse_text` or `Parse`.
- The name is tested against the declaration's in-file **qualified name**
  (`Point::norm`, `geo.Point.norm`). A declaration without a qualification is
  tested against its simple name.
- A **proven public alias** is one more qualified name of the declaration it
  names. In the control fixture `pub use alpha::parse as parse_text;` makes
  `parse_text` select `src/alpha.rs#parse`. The alias is not a second record:
  `parse_text` and `src/alpha.rs#parse` return the same record. Only
  re-export spellings that public-route proof records (rule 6) count; a
  private `use x as y` does not.
- `#` cannot occur in a name glob (the split consumed it). To match an
  authored name that contains `#`, write `*` in its place.

**The path glob** is matched against the declaration's checkout-relative path
(see [Paths](#paths-in-results)) with Biscuit File's glob rules
(`biscuit-file/lib/src/file_reference/glob/parse.rs::compile`): `/` is the
only separator on every OS, `*` and `?` never cross `/`, `**` crosses any
number of directories, `[…]` and `{a,b}` work as in `globset`, matching is
case-sensitive, and `\` is never an escape. To match a path segment that
contains a glob character literally, escape it with
`GlobReference::escape` (`[id].rs` is written `[[]id[]].rs`).

A path glob is refused (see [Invalid selectors](#invalid-selectors)) when:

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

`\` is refused rather than read literally so that a Windows author who types a
native separator gets an error instead of a verified empty answer. A Unix file
whose name really contains `\` is reached with `?` in that position.

### Scope

A query runs inside one admitted checkout (Sniff's repository root) and one
**scope** within it:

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

How the scope is chosen, in order:

1. **An explicit scope** (`--package`, `--area`, `--checkout`, or the
   `scope` field of the Rust request) is used.
2. **Otherwise a path-qualified selector** uses `Checkout`.
3. **Otherwise the location decides**: the deepest package containing the
   document (or the CLI's launch directory), else the deepest package area
   containing it, else `Empty`. A single-package repository counts as an
   enclosing package. Darkmatter takes the package and area from the
   repository observation in its `RequestSnapshot`, through a revised
   `current_package_context` that picks the deepest match and supports a
   single-package repository (today it takes the first monorepo row and
   returns nothing for a single-package repository).

An explicit scope and a path glob **intersect**:
`hug index query --package darkmatter/lib 'claudine/**#run'` is a verified
empty answer, not an error. A path-qualified selector evaluated where there is
no checkout (a document outside any repository) is an invalid selector
(`outside_checkout`). Every selector in a query, including each relation
selector, follows these same rules.

### Fields and how they combine

| Field | Type | Meaning when present |
| --- | --- | --- |
| `name` | selector string | the name/path selector above |
| `kinds` | array of kind names | the declaration's kind is one of these |
| `public` | Boolean | `true`: only declarations a caller can reach from the package's public entry points (rule 6); `false` is refused in the first release (see below) |
| `commented` | Boolean | the declaration has (`true`) or lacks (`false`) attached documentation or a leading ordinary comment |
| `docblocked` | Boolean | the declaration has (`true`) or lacks (`false`) documentation, by `MetricsFacet::has_docs` |
| `depends_on` | selector string or array of them | the returned declaration **uses** one of the selected declarations |
| `dependants` | selector string or array of them | the returned declaration **is used by** one of the selected declarations |

- **Omitted** fields have no predicate. A library query with no fields
  returns every declaration in scope; the CLI's omitted `SELECTOR` means `*`.
- Fields combine with **AND**. Values within `kinds`, `depends_on` and
  `dependants` combine with **OR**.
- An explicit **empty array** (`kinds: []`, `depends_on: []`) matches no
  declaration. It is not the same as omitting the field.
- A relation selector first selects every declaration it matches (with
  aliases), then all of them are searched; a declaration found through two
  targets, or two spellings of one target, is returned once.
- A Boolean fact that a language cannot establish is **unknown** and matches
  neither `true` nor `false` (Lua, Perl, Bash and Zsh `docblocked`; any
  language other than Rust and Python for ordinary-comment `commented`, which
  falls back to recognized documentation as positive evidence). The result
  carries an `unsupported_fact` limitation for that language and field.
- `kinds` uses the snake_case names of `SymbolKindV2` that `hug --kind`
  already accepts (`function`, `method`, `type`, `enum`, `trait`,
  `type_alias`, `enum_variant`, …) plus **`struct`**, which matches a `type`
  record whose authored keyword is `struct` (Rust `IdentityFacet::keyword`, Go
  `type_spec` with a `struct_type`). The record's `kind` stays `type`.
- `public: false` is refused with `unsupported_value` in the first release:
  "not publicly reachable" is only a verified answer once every route
  language in scope proves routes, which the first release does not. Write
  no `public` field for "either".

### Matching relations

The two relation fields describe the **returned** declaration. With the
control fixture, where `run` calls `parse`:

| Query | Returns | Because |
| --- | --- | --- |
| `depends_on: "parse"` | `src/caller.rs#run`, `src/caller.rs#run_text` | both use a `parse` (the name selects `src/alpha.rs#parse` and `src/beta.rs#parse`) |
| `dependants: "run"` | `src/alpha.rs#parse`, `src/caller.rs#run::input`, `src/caller.rs#run::total` | `run` uses each of them |
| `dependants: "run"`, `kinds: [function]` | `src/alpha.rs#parse` | as above, functions only |

Proof follows the existing package search
(`tree-hugger/lib/src/package/references/`):

- Only `EvidenceKind::{Call, Usage, Extends, Implements}` evidence at
  `Tier::Established` or `Tier::Resolved` matches. `Tier::NameOnly` leads,
  ambiguous bindings and evidence inside unexpanded macros never match; they
  become limitations.
- A site must have an **owner** (the innermost item or member, found by
  `search.rs::owned_by` and grouped by `attribute`) to return a declaration.
  An ownerless site, such as file-level code or an initializer, is kept as
  evidence in `ownerless` and matches nothing.
- Local references use the occurrence's bound target, except the
  resolver-bound module-local case `file_targets` handles; cross-file proof
  uses the resolver's ordered route steps.
- Only direct links are answered. A caller that needs transitive dependents
  (`depth > 1`) or uses of a removed declaration stays on the traversal API,
  `package_references` with `PackageReferenceRequest::{depth, base}`, where
  pinned-base dangling evidence is resolved from the base tree and the current
  surviving uses.

**How a relation is answered without stored links.** Because no link kind is
persisted, a relation predicate is answered in one of two ways:

1. From a **retained candidate result** for the same normalized query whose
   recorded input versions match the request's capture (`source: stored`).
   After a single Rust file's edit confined to ordinary callable bodies, the
   file-only body guard (rule 10, enabled for `call`, `usage` and
   `implements`) lets the refresh recompute that file's outgoing evidence and
   rebind incoming rows instead of discarding the result. `extends` had no
   sampled site and always recomputes.
2. **On demand** from the request's capture (`source: resolved_on_demand`),
   for the **whole** query, never mixing stored and live link facts:
   - `depends_on` (incoming evidence to the selected targets) narrows the
     files to search with the same candidate rules as
     `search.rs::search_level`: the store's use-name and import indexes,
     every exposed alias spelling of each target, files with dynamic loaders,
     and every file whose index cannot answer (analyzed and indexed on the
     way).
   - `dependants` (outgoing evidence) starts at the selected owners, resolves
     the sites inside their declaration spans through the shared one-side
     evidence projection, and keeps the targets.
   - Both reuse the captured bytes; nothing is read twice.

## Rust API

Planned module: `tree-hugger/lib/src/symbol_index/` with `query.rs` (the
selector and validator), `host.rs` (the capture adapter), `result.rs` and
`mod.rs` (the two entry points). The existing file-level
`tree-hugger/lib/src/file/query.rs::SymbolQuery` is unchanged and unrelated.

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

The two calls split the blocking work from the read. A foreground caller that
needs a `current` answer refreshes first and hands the returned capture to the
query:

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
capture only hashed sources) and the query reads storage. When they differ,
the refresh publishes the new declarations if the capture is publishable, and
the query answers from storage or, failing that, on demand from the same
capture.

### Requests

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
    /// Public selector spellings in `suggestions` (rule 6), at most `cap`.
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
    /// Link coverage for the scope. Under the measured policy no link kind
    /// is persisted, so this verifies link inputs and records the
    /// `on_demand` link marker; it stages no sites. Kept so a later
    /// persisted kind needs no API change.
    Links,
    /// Resolve `query` against the capture and retain it as a candidate result.
    QueryCandidates(&'a SymbolIndexQuery),
}
```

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

- `kind` is snake_case in the index envelope, matching `--kind` (unlike the
  PascalCase `SymbolKindV2` serde form in today's record JSON).
- A `Native` path serializes `path` as its display spelling and adds
  `"path_encoding": { "os": "unix", "bytes": "<hex>" }` (UTF-16LE code units on
  Windows). Darkmatter records carry the display spelling only, so such a
  record's `path` does not round-trip into a selector; public suggestions
  never use those paths.
- The ID survives a span shift and can change on a rename, a kind change or a
  reorder of same-named siblings. Two worktrees with identical bytes give
  different paths and IDs (the ID hashes the path) while sharing analyses.

#### Ordering and deduplication

Matches are sorted by the native checkout-relative path in Rust `Path`
component order, then declaration start byte, then `SymbolId`. Two matches
with the same internal key (checkout file key and `Locator`) are one match,
whatever spellings or relation targets selected them. The display spelling
is never the sort key, so the order is the same on every OS.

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

`EvidenceSite`, `EvidenceKind`, `Tier`, `RouteStep` and `RouteKind` are the
existing public types in `package/references/{mod.rs,resolver.rs}`; the index
adds none of its own.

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

`LimitationReason` tokens (snake_case on every surface):

| Token | Meaning |
| --- | --- |
| `missing_inventory` | the scope has no complete inventory to answer from |
| `invalidated_inputs` | inputs kept changing during capture; the one foreground retry also saw a change |
| `unreadable_file` | a source in scope could not be read or analyzed (`InaccessibleSource`) |
| `recovered_parse` | a source parsed only with recovery; facts it could change are withheld |
| `unsupported_language` | a language in scope has no support for the requested fact |
| `unsupported_fact` | the fact is unknown for that language (`docblocked` in Lua, ordinary `commented` outside Rust and Python) |
| `unexpanded_macro` | declarations or links inside an unexpanded macro are not known |
| `conditional_route` | a public route or binding depends on `#[cfg]` or a conditional import |
| `unfollowed_reexport` | a re-export could not be followed to a unique declaration |
| `resolver_config` | package configuration the resolver could not use (`ConfigLimit`) |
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
`pending`, `unavailable` or `partial` coverage (rule 11). A foreign or
unsupported layout is a `CacheRefused` error at the read API, and every
shipped caller retries uncached, as ordinary reports do.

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

The validator reports the **first** invalid shape in canonical field order
(`name`, `kinds`, `public`, `commented`, `docblocked`, `depends_on`,
`dependants`, then unknown members in written order), and within an array the
lowest index. It never looks anything up.

### Public-name suggestions (rule 6)

`SymbolIndexProjection::PublicSuggestions { cap }` with `View::Advisory`
returns author-facing spellings, built at publication and stored ranked:

1. Collect public routes from the package's Rust library roots
   (`package/references/rust/crates.rs::build` and its Cargo target
   selection): reachable public module segments, declared visibility, and
   uniquely resolved public re-export chains, including a public forwarding
   route through a private module. Methods count only on reachable types with
   proven visibility. Bin, test, example and bench targets, locals and
   test-only declarations supply no route. Unsupported languages, conditional
   routes and macro expansion become limitations.
2. For each route, try in order: the simple spelling (`parse`), the exposed
   qualification (`shapes::Kind::Round`, `parse_text`), then
   `path#qualification` with the path escaped by `GlobReference::escape`.
   Test each with the ordinary selector against admitted declarations and keep
   the first that selects **only** its target. A route with no such spelling
   is omitted.
3. Deduplicate spellings, sort Rust public functions, structs and enums first,
   then by spelling, and cut to `cap` (5,000) last.
4. At read time keep only rows whose supporting inputs the host admits, then
   apply the cap, so a withheld row never takes a slot.

Control fixture order: `Kind`, `Plain`, `parse_text`, `reparse`, `run`,
`run_text`, `Measure`, `Weigh`, `caller`, `generated`, `shapes`,
`shapes::Kind::Round`, `shapes::Kind::Square`, `shapes::Measure::size`,
`shapes::Weigh::size`. `parse` is absent: it names two declarations, and the
public route to `src/alpha.rs#parse` is spelled through its aliases.

The trial harness escapes path metacharacters as `\*`
(`symbol_index_trial/model.rs::escape_glob`); Biscuit File's compiler never
reads `\` as an escape, so production must use `GlobReference::escape`, which
writes `[*]`.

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

## Host adapter

The capture adapter is the one place where index capture touches the
filesystem. The CLI passes an admit-all host; Darkmatter passes a host backed
by the document's captured read policy, so a shared cache never reveals names,
paths or links the document could not read.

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

- **Walk top-down with admitted listings.** Index capture uses a new admitted
  walker that lists each directory through `list_dir`, reads ignore files
  through `read_config`, and applies the ignore precedence and matcher shared
  with `scanner.rs::{walk_overrides, compile_ignore, HistoricalIgnores}`.
  `ignore::WalkBuilder` opens ignore files on its own, so it cannot be used
  here. With an admit-all host the walker must equal
  `SourceSelection::collect_identities` for ignore precedence, symlinks,
  nested packages, separate checkouts and alternate spellings
  (`inventory.rs`'s `BoundaryCache`). The legacy scanner and pinned traversal
  keep their own entry points.
- **Check before touching.** `admits_lexically` comes before any probe or
  metadata read; `admits_target` comes before any content read and before any
  fact is returned, covering the target and every supporting source, listing,
  configuration and forwarding input.
- **Refused inputs leave no trace.** Data and errors derived from a refused
  input are kept out of results. For an exact request a denial is a
  `ReadRefused` error; for an advisory read the affected rows are withheld and
  an `input_withheld` limitation is added only where the withheld input could
  change the answer.
- **Stored reads never probe.** An advisory or named-capture read checks each
  row's stored canonical inputs with `admits_target` and withholds any row it
  cannot admit from captured evidence. No path is canonicalized, listed or
  stat-ed on a stored read.
- **Publish only admit-all captures.** A capture whose inputs were all
  admitted and that holds no editor buffer is publishable. Any other capture
  is request-local (`Publication::RequestLocal`): it answers its own request
  and is never written to the shared scope. Buffer overlays enrich only the
  request that captured them.
- **Recheck before publishing.** At the end of capture the inventory and
  configuration observations are checked again. A difference cancels
  publication; a foreground refresh retries once and then reports
  `InputsChanged` with an `invalidated_inputs` limitation; the editor worker
  discards the capture and waits for the next demand.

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

1. **Passive requests never wait.** Completion, hover and validation read the
   suggestions DMLS already installed for the document
   (`providers/frontmatter.rs::suggestion_completions`). They never execute a
   function and never start source discovery on the request thread.
2. **Demand runs on the worker.** An explicit slot demand
   (`slot_jobs.rs::demand_with`) runs `get_public_symbols()` on the
   `dmls-slots` worker (`spawn_slot_worker`). It returns the permitted stored
   names (6.6 ms measured) or an empty advisory list immediately.
3. **Refresh is coalesced.** When that read reports `pending` or `stale`, the
   worker queues one `refresh_symbol_index(Declarations)` for the key
   `(checkout root, scope, policy identity, source context, buffer versions,
   observation)`. Overlapping demands with the same key share it; a demand
   for another key cancels and replaces it through the `cancel` flag.
4. **Publication invalidates the memo.** Each published batch calls
   `SlotSnapshots::invalidate_paths(&[scope_root])`. The advisory read
   recorded a new `ObservationKind::IndexHead` entry for the scope root, so
   every document whose installed suggestions came from that scope goes stale
   and its next demand reads the newer list. `install_checked` already rejects
   a result whose inputs changed after dispatch.
5. **Watching.** `workspace/watch.rs` events for captured sources, rule and
   manifest files, directory listings and absent probes mark the scope
   invalid and, when the scope was demanded, queue a refresh. The stat
   fallback (`SlotSnapshots::recheck_stats`), startup, an event gap, a
   timestamp or a `HEAD`-only check can schedule work and mark answers
   stale; they never certify an answer as `current`.

## CLI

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
| `--area NAME` | the package area with this Sniff name |
| `--checkout` | the whole checkout |
| `--public` | only declarations reachable from the package's public entry points |
| `--kind KIND` | repeatable; `function`, `struct`, `enum`, `type_alias`, … |
| `--depends-on SELECTOR` | repeatable; declarations that use a selected declaration |
| `--dependants SELECTOR` | repeatable; declarations used by a selected declaration |
| `--commented`, `--docblocked` | `true` or `false` |
| `--at ID` | read a named capture without scanning |
| `--no-cache` | storage disabled: capture and answer on demand, write nothing |
| `--json` (global) | one result envelope on stdout |

The three scope flags are mutually exclusive. `--at` conflicts with the scope
flags (the capture names its scope) and with `--no-cache`.

**What the command does.** Without `--at` it runs synchronously in the
foreground: it captures the scope through an admit-all host, publishes
declarations when the stored ones are out of date (the same
`refresh_symbol_index(Declarations)` that `hug index refresh` runs, adding
`QueryCandidates` when a relation flag is given), then queries with
`View::Current`. The answer is always `current`. No background process or
watcher is started. With `--at ID` it reads the named capture and scans
nothing.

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

IDs, byte offsets and end positions above are illustrative; the declarations
and start lines exist at the time of writing. Each match with relation
evidence gains `"evidence": [{ "relation": "depends_on", "counterpart": "…",
"tier": "resolved", "site_path": "src/caller.rs", "site": { "kind": "call",
"written": "parse", "span": {…}, "route": [{ "kind": "import", "path":
"src/caller.rs", "span": {…} }] } }]`.

### `hug index refresh`

```text
hug index refresh [--package PATH | --area NAME | --checkout] [--json]
```

Prewarms the index: captures the scope and publishes its declarations, public
names and suggestions (`Declarations` and `Links` work). Plain output names
the publication outcome and each coverage marker; `--json` writes the refresh
report (committed token, coverage markers, invalidated scopes).

```text
$ hug index refresh --area claudine
Published claudine: capture 0d6f…/1843 (5 packages, 1 residual scope)
  declarations  complete  stored
  public names  partial   stored     80 route limits, 258 unfollowed re-exports in claudine/lib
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

### Catalog signatures

Planned entries in `darkmatter/registration/partials/functions.yaml`, under a
new `Symbols` category:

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

The exact `object(...)` spelling of `symbol-span`'s points is to be checked
against the SimplifiedSchema catalog reader when the entry is written.

### Registration

The three built-ins are context handlers in
`markdown/compose/expression/functions/mod.rs` with
`SlotClass::InputReading`. Today the registry refuses an input-reading
binding whose `ReadFact` does not describe its first argument
(`RegistryError::InconsistentReadFact`), and none of these functions takes a
path. The binding needs a new read fact, planned as
`FunctionBinding::reads_scope()` setting `ReadKind::Scope`: "reads the inputs
of the document's symbol scope", with the registry check extended to accept
it without a path argument.

### Behavior

| Request | `get_symbols` / `find_symbol` | `get_public_symbols` |
| --- | --- | --- |
| Passive (completion, hover, validation) | the existing deferred/pending channel; never executed on the request thread | installed suggestions only |
| Schema slot, explicitly resolved | `View::Current` through the document's host | `View::Advisory` + `PublicSuggestions { cap: 5000 }`; never fails for incompleteness |
| Effectful (`md compose`, Claudine) | refresh through the document's host, then `View::Current`; complete → value, anything else → `expression/symbol-index/incomplete` | as for a slot |

- A verified empty answer returns `[]` or `null`; any other non-complete
  answer is never turned into `[]` or `null`.
- `find_symbol` returns the first record in result order.
- Within one command, `get_public_symbols()` is evaluated at most once per
  (scope, policy identity) and shared across documents with the same key.
- A denied input in an exact lookup is reported with the existing slot
  refusal and file-read classifications (`SlotReadRefused`,
  `FileReference`), never as `incomplete`.
- `CacheRefused` is retried with storage disabled; it never reaches the
  author.

### Error codes

Both are registered through `expression/error.rs` (new `ExpressionError`
variants), mapped in `compose/report_diagnostics.rs::expression_code`, given
user-event templates under `darkmatter/user-events/expression/symbol-index/`,
listed in the lifecycle `err` catalog (`just user-event-catalog --write`),
and projected by DMLS `overlay/error_codes.rs` so `err.detail.` completes and
checks in handlers.

**`expression/symbol-index/incomplete`**: the index could not give a complete,
current answer.

| `detail` field | Type | Meaning |
| --- | --- | --- |
| `function` | `enum(get_symbols, find_symbol)` | the call |
| `selector` | string | the selector as written (`name` for an object) |
| `scope` | `enum(package, area, checkout, empty)` | the scope searched |
| `freshness` | `enum(current, stale, unknown)` | |
| `coverage` | `enum(partial, pending, unavailable)` | |
| `reasons` | array of limitation tokens | sorted, deduplicated `LimitationReason` tokens |

**`expression/symbol-index/invalid-selector`**: the argument is not a valid
selector.

| `detail` field | Type | Meaning |
| --- | --- | --- |
| `function` | `enum(get_symbols, find_symbol)` | the call |
| `field` | string | `selector`, `name`, or the unknown member as written |
| `element` | `number(integer)` or absent | array index, for array fields |
| `reason` | `InvalidSelectorReason` token | `empty`, `empty_path`, `empty_name`, `empty_segment`, `absolute_path`, `lookup_prefix`, `dot_segment`, `backslash_separator`, `malformed_path_glob`, `wrong_type`, `missing_name`, `unknown_member`, `outside_checkout` |
| `value` | string | the offending value as written |
| `glob_error` | string | the glob parser's words, for `malformed_path_glob` |
| `expected`, `found` | string | the shapes, for `wrong_type` |

A lifecycle handler (`failed:` under `md`; Claudine calls it `failure:`)
branches on the code and its typed details:

```yaml
failed:
    - when: "err.code == 'expression/symbol-index/incomplete' && err.detail.coverage == 'pending'"
      warn: "The {{ err.detail.scope }} symbol index is not built yet; run `hug index refresh` and compose again."
    - when: "err.code == 'expression/symbol-index/incomplete' && contains(err.detail.reasons, 'unreadable_file')"
      warn: "{{ err.detail.function }}('{{ err.detail.selector }}') skipped a file it could not read; the answer may be missing matches."
    - when: "err.code == 'expression/symbol-index/invalid-selector' && err.detail.reason == 'malformed_path_glob'"
      warn: "Fix the path glob in {{ err.detail.value }}: {{ err.detail.glob_error }}"
```

A registered schema offers suggestions and lets a failed lookup degrade to an
open text field:

```yaml
kind: schema
types:
    symbol: string(suggest({{ try(get_public_symbols(), []) }}))
```

## Examples

All use the control fixture from [fixtures.md](./fixtures.md): a Rust package
where `src/caller.rs#run` calls `parse` through an import,
`src/caller.rs#run_text` calls it through the re-export `crate::parse_text`,
`src/lib.rs` re-exports `alpha::parse` as `parse_text` and `reparse` (the
second through `src/forward.rs`), `src/beta.rs` declares a second `parse`,
and `src/generated.rs` holds an unexpanded item macro.

| Query (library or expression form) | Matches | Coverage and source |
| --- | --- | --- |
| `"parse"` | `src/alpha.rs#parse`, `src/beta.rs#parse` | complete, stored |
| `"parse_text"` (alias) | `src/alpha.rs#parse` | complete, stored |
| `"reparse"` (forwarded alias) | `src/alpha.rs#parse` | complete, stored |
| `"src/beta.rs#parse"` | `src/beta.rs#parse` | complete, stored |
| `"missing"` | none (verified empty) | complete, stored |
| `{ depends_on: "parse" }` | `run`, `run_text` | partial (`unexpanded_macro`, `name_only_evidence`), resolved on demand |
| `{ depends_on: "parse_text" }` | `run`, `run_text` | as above: the alias selects the declaration, so `run`'s import-based call matches too |
| `{ depends_on: "src/alpha.rs#parse" }` | `run`, `run_text` | as above |
| `{ dependants: "run" }` | `src/alpha.rs#parse`, `run::input`, `run::total` | complete, resolved on demand |
| `{ dependants: "parse" }` | `parse::input` (both files) | partial (`region_limit`: `indirect_dispatch` on `input.len()`) |
| `{ depends_on: "Weigh" }` | none (verified empty) | complete, resolved on demand |
| `{ kinds: ["struct", "enum"], docblocked: false }` | `src/shapes.rs#Plain` | complete, stored |
| `{ kinds: ["function"], commented: true }` | `src/alpha.rs#parse` | complete, stored |
| `{ name: "src/*.rs#run*", kinds: ["function"], depends_on: ["parse", "Measure"] }` | `run`, `run_text` | partial, resolved on demand |
| `{ depends_on: [] }` | none (explicit empty list) | complete |

**Partial because of an unreadable file.** If `src/beta.rs` cannot be read,
`"parse"` returns `src/alpha.rs#parse` with coverage `partial` and an
`unreadable_file` limitation on `src/beta.rs`. In an effectful expression,
`get_symbols("parse")` fails with `expression/symbol-index/incomplete`,
`reasons: [unreadable_file]`, rather than returning the one known match.

**Captured view.** After the alias is retargeted to `beta::parse` and the
scope refreshed, `hug index query --at <old id> parse_text` still returns
`src/alpha.rs#parse` from the old capture, with freshness `stale` because a
newer capture of the scope exists. Once that capture leaves retention, the
same command returns no matches with coverage `unavailable` and
`capture_not_retained`.

**Advisory read before the first publication.** `get_public_symbols()` in a
fresh checkout returns `[]` in about 0.1 ms with coverage `pending`; the
worker's first published batch makes the next demand return the library
root's names.

## Lifecycle of an answer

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

## Phase 4 public-entry validation (draft)

Every invalid shape yields one located, typed refusal, runs no lookup or
refresh against the rejected input, and publishes nothing for it. Each cell is
one edit from a valid control.

### Selector shapes at the shared validator

Run through `SymbolIndexQuery::from_value` (both surfaces) and the CLI
builder; the same reason must appear on each surface that accepts the field.

**String patterns** (the positional or string selector, `name`, each relation
element):

| Input | Expected |
| --- | --- |
| `"parse"`, `"src/*.rs#run*"`, `"darkmatter/lib/src/**#*Event"`, `"docs/#1 notes.md#*"` | valid controls |
| `""` | `empty` |
| `"#parse"` | `empty_path` |
| `"src/a.rs#"` | `empty_name` |
| `"src//a.rs#x"` | `empty_segment` |
| `"/abs/a.rs#x"`, `"C:/a.rs#x"` | `absolute_path` |
| `"^docs/*.md#x"`, `"&src#x"`, `"~/x#y"` | `lookup_prefix` |
| `"./src/a.rs#x"`, `"src/../a.rs#x"` | `dot_segment` |
| `"src\\a.rs#x"` | `backslash_separator` |
| `"src/[ab#x"` | `malformed_path_glob` with `glob_error` |
| `null`, `5`, `true` | `wrong_type` (`found`: `null`, `number`, `boolean`) |
| path-qualified pattern with no checkout | `outside_checkout` |

**Booleans** (`commented`, `docblocked`, `public`): `true` and `false` valid;
`null`, `"true"`, `1` → `wrong_type`; `public: false` → `unsupported_value`.
On the CLI, `--commented yes` is refused by argument parsing (exit 2).

**Kind enums** (`kinds`): `["struct", "enum"]` valid; `[]` valid and matches
nothing; `["struct", "struct"]` valid, deduplicated; `"function"` (scalar) →
`wrong_type` (`expected`: `array`); `["structure"]` → `unknown_kind` at
element 0; `["Function"]` → `unknown_kind` (snake_case only);
`["function", 3]` (mixed) → `wrong_type` at element 1; `[3, null]` (wholly
invalid) → `wrong_type` at element 0; `null` → `wrong_type`.

**Relation selectors** (`depends_on`, `dependants`): `"parse"` and
`["parse", "run"]` valid; `[]` valid and matches nothing; `""` → `empty`;
`[""]` → `empty` at element 0; `["parse", 5]` → `wrong_type` at element 1;
`[5, null]` → `wrong_type` at element 0; `["parse", "#x"]` → `empty_path` at
element 1; `null`, `{}` → `wrong_type`.

**Object members**: `{ name: "x", nmae: "y" }` → `unknown_member`
(`field`: `nmae`); expression surface `{}` → `missing_name`; expression
surface `{ name: "x", kinds: ["enum"] }` → `unknown_member` (`kinds`, not in
the first release); library surface `{}` → valid, unconstrained. A top-level
array or number → `wrong_type` at `selector`.

**Omission**: an omitted field is unconstrained (library `{}` returns every
declaration in scope); the CLI's omitted `SELECTOR` equals `*`; an explicit
`[]` matches nothing. The same selector text gives the same matches on the CLI
and through `get_symbols`.

### Storage shapes behind the public read

Owned by `storage.md`; checked through `query_symbols`, never by reading
tables directly. Headlines: an absent database is `pending` and is not
created; an absent or obsolete coverage marker is untrusted (`pending`); a
zero-row complete marker is a verified empty answer; a damaged stored unit
gives `partial` or `unavailable` coverage and withholds both its positives and
its trusted negatives; a busy database is `unavailable`; a foreign, unknown
or malformed layout is `CacheRefused`; no read repairs what it reads; a
later independent foreground capture recovers.

### CLI control

In the production CLI stage, against the control fixture with a test-owned
`TREE_HUGGER_DB`:

| Case | Command | Expected |
| --- | --- | --- |
| Positive wiring | `hug index query parse --package . --json` | exit 0; two matches; `complete`, `current` |
| Invalid glob | `hug index query 'src/[ab#parse'` | exit 2; `error: index query: SELECTOR: malformed_path_glob: …`; database file not created; zero source reads |
| Conflicting scopes | `hug index query parse --package . --checkout` | exit 2; the flag conflict named; database file not created; zero source reads |

## Findings while verifying the named code

- `SymbolId` is defined in `shared/schema_v2/types.rs` (re-exported);
  `stable_symbol_key` and `symbol_id_from_stable_key` are in
  `shared/schema_v2/mod.rs`; `SymbolKindV2` is in `shared/schema_v2/kinds.rs`
  and has no `Struct` variant, hence the `struct` predicate.
- `search.rs::{search_level, file_targets, owner_key}` are `pub(super)`;
  `collect_sites`, `attribute` and `owned_by` are private. The shared one-side
  evidence projection has to be extracted inside `package/references`.
- `biscuit-file`'s `glob/parse.rs::{compile, escape}` are `pub(crate)`. The
  pure captured-path matcher needs a new public Biscuit File entry (for
  example `GlobReference::matcher_for_relative`); `GlobReference::escape` is
  already public.
- `slot_reads` lives in DMLS (`darkmatter/dmls/src/slot_jobs.rs`), not in the
  Darkmatter library; `demand_with`, `install_checked`, `invalidate_paths`,
  `recheck_stats` and `spawn_slot_worker` are in the same file.
- `PackageConfig::read_live_with` is `pub(crate)` and reads through supplied
  bytes, which suits the host's `read_config`.
- The Darkmatter registry requires every `InputReading` binding to declare a
  path-argument `ReadFact` (see [Registration](#registration)).

## Reversible choices

1. **Capture lives in `refresh_symbol_index`; `query_symbols` takes the
   capture.** Keeps refresh the only blocking entry. Alternative:
   `query_symbols(Current)` captures by itself, which spares the caller one
   call but adds a second blocking entry.
2. **Suggestions are a projection of the query request**
   (`SymbolIndexProjection::PublicSuggestions`). Alternative: a separate
   `public_suggestions(...)` function with its own result type.
3. **The CLI defaults to `Empty` when the launch directory is in no package
   or area.** Alternative: default to `Checkout` there, which is friendlier at
   a repository root but diverges from the document rule.
4. **`--package PATH` takes the deepest package containing `PATH`.**
   Alternative: require the exact package root.
5. **`kinds` accepts arrays only.** Alternative: string-or-array like the
   relation fields.
6. **`\` in a path glob is refused.** Alternative: treat it as a literal
   character, as Biscuit File's compiler does.
7. **The validator reports the first invalid shape only.** Alternative: return
   every refusal.
8. **Records keep `kind: type` for structs; `struct` is a predicate only.**
   Alternative: emit `struct` as the record kind.
9. **A non-lossless path appears as its display spelling in Darkmatter
   records.** Alternatives: omit those records, or add a field.
10. **Capture IDs are written `{database_uuid}/{sequence}`.** Alternative: a
    bare sequence number resolved against the configured database.
11. **`--no-cache` is offered on `hug index query`** for disabled storage,
    matching other commands; it is not in rule 14's list. Alternative: omit it
    and expose disabled storage only through the library.
12. **`--at` conflicts with the scope flags.** Alternative: allow a scope flag
    to narrow a wider capture.
13. **Darkmatter registration gains `ReadKind::Scope`.** Alternative: register
    the functions `Captured`, which would wrongly reuse results across file
    changes.
14. **The editor memo is invalidated by a new `ObservationKind::IndexHead` on
    the scope root plus `invalidate_paths`.** Alternative: a dedicated
    `SlotSnapshots::invalidate_index(scope)`.
15. **Relation selectors follow the same scope rule as `name`.**
    Alternative: always resolve relation targets in the whole checkout.
16. **`incomplete` carries a `reasons` array, not one `reason` token.**
    Alternative: a single most-severe `reason` plus the array.
17. **Only proven public re-export spellings are alias qualifications.**
    Alternative: include private `use … as …` aliases.
18. **`public: false` is refused in the first release.** Alternative: accept
    it and mark the answer `partial` wherever routes are unproven.
