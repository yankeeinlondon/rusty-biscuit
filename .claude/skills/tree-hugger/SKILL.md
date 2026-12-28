---
name: tree-hugger
description: Expert knowledge for multi-language symbol extraction using Tree-sitter. Use when working with the tree-hugger library or tree-hugger-cli (hug), extracting symbols/imports/exports, symbol records and schema, scope-aware references (`hug refs`), the persistent symbol cache, declaration reports and export formats (JSON, TSV, Markdown, ctags), implementing lint diagnostics, adding new language support, writing tree-sitter queries, or troubleshooting the underlying tree-sitter runtime (grammar versions, ABI mismatches, query debugging).
---

## Purpose

Tree Hugger provides Tree-sitter-based symbol extraction, scope-aware
references and diagnostics across 16 languages. The library package is
`tree-hugger` (`tree-hugger/lib/`); the CLI is `hug` (`tree-hugger/cli/`).

**Languages:** Rust, TypeScript, JavaScript, Go, Python, Java, C#, C, C++,
Swift, Scala, PHP, Perl, Bash, Zsh, Lua.

## Read next, by task

| Task | Read |
|------|------|
| Change how kinds, visibility, `static`, headers, modifiers, generics, relations or metrics are extracted | [extraction.md](./extraction.md) |
| Change the query planner, `SymbolQuery`, scanner identity, parent index, occurrences or name matching | [analysis-pipeline.md](./analysis-pipeline.md) |
| Change the persistent cache (SQLite store, key, sections, validation, `hug cache`) | [cache.md](./cache.md) |
| Change a `hug` command, flag, output mode, `--changed-files`/`--changed`, `blast-radius` or `--stats` grouping | [cli-architecture.md](./cli-architecture.md) |
| Write or fix tests: fixtures, goldens, cache tests and stored-data damage, L2 terminal checks | [testing.md](./testing.md) |
| Look up a type or method signature | [api-reference.md](./api-reference.md) |
| Edit `.scm` queries, add a language, Neovim query reuse | [query-system.md](./query-system.md) |
| Lint rules, policy flags, ignore directives, external adapters, corpus gates | [diagnostics.md](./diagnostics.md) |
| Tree-sitter runtime, AST debugging, grammar/ABI versions | [tree-sitter-internals.md](./tree-sitter-internals.md) |

User-facing behavior is documented in `tree-hugger/docs/`; the skill files
describe implementation. When they disagree, the code wins and both get fixed.

- [Tree Hugger Overview](../../../tree-hugger/docs/overview.md): the entry page and map of every doc
- [Using the `hug` CLI](../../../tree-hugger/docs/cli.md): **the canonical CLI usage document**: every command, option, output format and exit status. `cli/README.md` is only an overview that links here
- [Symbol Reports](../../../tree-hugger/docs/symbol-reports.md): the declaration commands end to end, JSON envelopes, `--json-full`, `--sort`, `--changed-files`, `--stats`, exit status
- [Symbol Kinds, Visibility and `static`](../../../tree-hugger/docs/symbol-kinds-and-visibility.md): per-language kinds, containers, visibility, grammar limits
- [Re-exports](../../../tree-hugger/docs/reexports.md): the forwarding report per language, evidence, coverage states and limit reasons
- [Declared Type Relations](../../../tree-hugger/docs/type-relations.md): `extends`/`implements`/`unclassified_bases` per language
- [Scope-Aware References](../../../tree-hugger/docs/references.md): occurrences, confidence, coverage reasons, recursion, `hug refs`
- [Blast Radius](../../../tree-hugger/docs/blast-radius.md): `hug blast-radius` and `blast_radius`: package scope, change filters, dependent tiers, evidence, exclusions, the tests a change reaches (recognized test macros, Cargo placement, nextest filters, unplaced reasons, discovery limits), JSON (report version 2), exit status
- [Cyclomatic Complexity](../../../tree-hugger/docs/cyclomatic-complexity.md): counting rules, when the value is `null`
- [Cache Design](../../../tree-hugger/docs/cache-design.md): how the cache is used and maintained, with detail pages for the key and database layout, the lookup, and damaged stored data
- [Grammar Tiers](../../../tree-hugger/docs/grammar-tiers.md): one optional `lang-<name>` feature per grammar, `core`/`extended` (the default) as lists of them, `hug` on `extended` and Darkmatter on `core`; recognition is never gated, a missing grammar is `GrammarUnavailable` (`TreeHuggerError::GrammarUnavailable`, `hug` error kind `grammar_unavailable`), and direct grammar users in `package/references/` must go through `ProgrammingLanguage::tree_sitter_language()` rather than naming a `tree_sitter_*` crate, which a build without its feature cannot resolve
- [Using the Library](../../../tree-hugger/docs/library.md): the Rust API guide (canonical; `lib/README.md` is only an overview)
- [Symbol Records](../../../tree-hugger/docs/symbol-records.md): the record format, field by field
- [Tree-sitter Queries](../../../tree-hugger/docs/queries.md) and [Testing](../../../tree-hugger/docs/testing.md)

## CLI at a glance (`hug`)

| Command | Purpose |
|---------|---------|
| `functions`, `types`, `symbols`, `classes` | Declaration reports (`classes` splits static/instance members) |
| `refs <symbol>` / `refs --id <id>` | References to one declaration: its own file, plus uses the package resolvers prove from the package's other files and in its own file (field uses, typed method calls) (`--callers` / `--callees`) |
| `blast-radius [FILTER...]` | Changed declarations of the invocation's package against `--base` (default `head`), with dependents (`established`/`resolved`/`name_only`, `dangling` for removals) to `--depth N`, and the Rust tests they reach with nextest filters (`--include name-only-test-paths` follows uncertain helper paths); `--change`, `--class`, `--include`, `--no-dependents`, `--jsonl`, `--count` |
| `imports` | Imported symbols |
| `lint` | Lint and syntax diagnostics (`--deny`/`--warn`/`--allow <rule>`, `--strict`, `--experimental-semantics`) |
| `god-files [DIR]` | Oversized files ripe for refactoring (`--high-risk`) |
| `cache path\|clear\|dump <file>` | Locate, empty or inspect the cache database (`TREE_HUGGER_DB`, else `~/.tree-hugger.db`) |
| `completions` | Shell completions |

Declaration commands share:

- **Selectors** (AND across, OR within, smart-case names): `--file`, `--name`, `--exact`, `--kind`, `--scope`/`--all-scopes`, `--visibility`, `--exported`, `--in`, `--exclude-tests`/`--tests-only`, `--undocumented`, `--deprecated`, `--async`, `--returns`, `--param-type`, `--min-params`, `--changed-files[=<base>]` (changed files) and `--changed[=<base>]` (only declarations added or modified against the base)
- **Exactly one output mode**: default listing, `--json`, `--json-full`, `--jsonl`, `--count`, `--stats` (grouped by package), `--tree`, `--format plain|table|tsv|markdown|prose|ctags`
- **Ordering and detail**: `--sort file|name|kind`, `--signatures full|short|none`
- **Discovery**: `--exclude-files`, `--language`, `--no-cache`
- **Global** (any position): `--json`, `--json-full`, `--plain`, `--verbose` (cache stats and failures on stderr)

A positional directory (`src/`) selects no files; inputs are globs, so use
`'src/**'`. The full flag table is in
[cli-architecture.md](./cli-architecture.md#command-and-flag-reference).

## Library at a glance

```rust
let file = TreeFile::new("src/lib.rs")?;
file.symbols()?;            // All symbols
file.symbol_records()?;     // v2 records
file.symbol_index_v2()?;    // complete index: every pass, diagnostics included
file.query(&SymbolQuery::new().kinds([..]).capabilities([..]))?; // selective
SourceFile::read(path)?.query(&query)?; // read+hash once, parse on demand
file.imported_symbols()?;   // also exported_symbols, local_symbols, referenced_symbols
file.reference_evidence()?; // occurrences + region coverage
file.lint_diagnostics();    // also syntax_diagnostics, dead_code
```

**SymbolKind:** Function, Method, Constructor, Type, TypeAlias, Class,
Interface, Enum, EnumVariant, Trait, Module, Namespace, Variable, Parameter,
Field, Property, Macro, Constant, Unknown.

## Architecture in brief

- **Runtime**: Built on the tree-sitter Rust runtime (`tree-sitter = "0.26.3"`) plus one `tree-sitter-<lang>` grammar crate per language, all at independent versions — see [Tree-sitter Internals](./tree-sitter-internals.md)
- **Query vendoring**: Uses nvim-treesitter `locals.scm` in `lib/queries/vendor/<lang>/`
- **Custom queries**: `lint.scm`, `references.scm`, `comments.scm` per language
- **Capture naming**: `@local.definition.<kind>` for symbols, `@diagnostic.<rule-id>` for lint
- **Query caching**: Global `OnceLock<QueryCache>` for thread-safe caching
- **Builtin database**: Per-language builtin lists to avoid false positive undefined-symbol/undefined-module errors
- **Records**: facet-based `SymbolRecord` in `shared/schema_v2`, at `SchemaVersion::CURRENT` (see [analysis-pipeline.md](./analysis-pipeline.md#schema))
- **Extraction** (`lib/src/file/extract/`): kinds, containers, visibility and `static` flags are decided once, from each declaration node
- **Analysis** (`lib/src/analysis/`, `lib/src/file/query.rs`): one planner runs only the passes a `SymbolQuery` needs
- **Cache** (`lib/src/cache/`): one SQLite database of content-addressed, sectioned, strictly validated analyses, shared by every scan root and checkout
- **Test discovery** (`lib/src/package/references/test_walk.rs`, after the ordinary dependent walk): a breadth-first walk over (declaration, Cargo module placement) states that selects `is_runnable_test` owners, reusing the ordinary walk's searches through a per-invocation memo; placement and nextest names come from `rust/placement.rs` over the resolver's module graph, never from the cache. Public report types are in `lib/src/blast_radius/tests_report.rs` (see [cli-architecture.md](./cli-architecture.md))
- **Package reference search** (`lib/src/package/references/search.rs::search_level`, shared by `hug blast-radius` and incoming `hug refs`): per level, `LevelNames` maps each inventory language to its compatible seeds' normalized names; one `SymbolCache::indexed_name_matches` lookup answers every file; a coverage pass in inventory order applies one eligibility rule (`LanguageSeeds::eligible`, with the JS/TS `require`/`import(` loader exception) to stored and analyzed names, and records failures and recovered parses, before any site is resolved; each eligible clean file is then indexed once by name (`FileEvidence`) and only the seeds it names are dispatched to `collect_sites`, in ordinal order, so absent seeds add no per-file work (see [cache.md](./cache.md), [cli-architecture.md](./cli-architecture.md))
- **Cross-package Rust references** (`lib/src/package/references/rust/{dependencies,workspace}.rs`, crate-internal, used by `repository_facts`, not by `hug blast-radius`): `dependencies.rs` builds a manifest-keyed edge map from `CargoManifest::dependencies` (path deps and `workspace = true` only; everything else is a typed `EdgeLimitation`); `Res::Extern` carries an `ExternTrail` (always compares equal, so in-package answers are unchanged) that `capturing_extern` reads, and `workspace.rs` follows that crate path through the consumer's edge for its target kind into the provider's `exported_path` (foreign `pub` visibility via `lookup::FOREIGN`), hop by hop through `pub use` of other packages
- **Committed snapshots** (`blast_radius::snapshot::analyze`, `lib/src/blast_radius/snapshot.rs`; the CI planner's entry point): the tests each change of one Rust package reaches, from two caller-supplied `SnapshotView`s. Nothing on this path may read disk, ignore files, environment or cache: paths sit under a root no host can hold, `ComparedSides::Committed` (`change/compare.rs`) skips end-of-line conversion and takes package layout from the views, and `PackageInventory::capture_committed` (`package/references/inventory.rs`) lists sources. The inventory of tests with their `cfg` conditions, `#[ignore]` and attribute macros is `rust/listing.rs`, one pass per file; `package_references_listing_tests` runs it beside the ordinary test walk. A search gap must become an `Uncertainty`, a limit or an error, never a shorter list. Attributes and format strings hold no occurrences, so `rust/text_uses.rs` records the names in them while `facts::extract` runs, and `PackageResolver::text_use` matches them by name for the change and every helper on the way, in listing mode only (`Uncertainty::TextUse`; `hug` output never shows it). An attribute macro whose text keys are not listed there is read in full. Tests: `lib/tests/l1/snapshot.rs`
- **Repository facts** (`blast_radius::repository_facts`, `lib/src/blast_radius/repository.rs`): the ledger, owners and build inputs there; the code stage in `repository/code.rs` (Cargo packages captured once through the read observer, both sides' edge maps, workspace-dependency attribution, export deltas from `rust/exports.rs` (exported paths plus the public members of exported types), computed before the walk because a path whose base binding is gone (`ExportChange` removed, narrowed or redirected) is itself an origin: `CrossPackageSeed::export`, traced by the path the base side led through, never by declaration, reads from `input_reads.rs` with whole-binary leads and two uncertainty facts computed after the cache (`ReadEvidence::callers_uncertain`, decided in `package/references/mod.rs` from the ordinary walk's raw sites, and `may_ship`, from `RustResolver::rust_may_ship_unproven`); the optional `RepositoryRequest::transclusions` lookup, called once with every changed path, adds each transcluding document as a reader-scan target in `read_targets`, reported against the changed target with the chain in `ReadEvidence::through`); the cross-package test walk in `package/references/evidence.rs` (in-package `package_references_with_tests` per level, `cross_package_references` for each crossing, consumer re-seeded at the total distance); public evidence types in `blast_radius/witnesses.rs`. `RepositoryFacts::rust_module_routes(side, path)` (`repository/modules.rs` over `references/rust/modules.rs`) gives the chain of `mod` items mounting a Rust file, from the same `rust.rs::module_graph` the resolver builds; the captured inventories are kept in the facts and a package's routes are computed on the first question about it (never eagerly), the base side taking its own inventory, or the current one for a package with no changed row. Cost: on this monorepo a two-file `--base head` report takes about 18 s warm (release, 2026-12-17), most of it in `package_input_reads` scanning every Cargo package's Rust files and building its Rust placements before anything filters reads against the changed paths, and in the darkmatter-side document walk for `::file` chains, which runs even with `--no-documents`; the hermetic three-package fixture takes about 55 ms
- **CLI** (`cli/src/`): parallel scan with an ordered sliding window; workers analyze and render, one thread writes

## Rules that are easy to miss

- **Bump `EXTRACTOR_REVISION`** (`lib/src/file/mod.rs`) with any change to extracted records, including repairs on an unreleased branch, and add the matching stale-revision test ([testing.md](./testing.md#cache-tests)).
- **A cache result must equal the uncached result.** Every wider stored analysis is narrowed by `analysis::coverage::project`; a damaged one is refused and recomputed, never served as empty ([cache.md](./cache.md)).
- **Nothing path-dependent** may enter a stored section or the cache key (links are locators, rebound on read), and display paths are never inputs to identity.
- **CLI tests set `TREE_HUGGER_DB`** to a test-owned path; otherwise `hug` uses the developer's `~/.tree-hugger.db`.
- **`hug` will not scan the repo's `fixtures/` directories**, so CLI tests copy fixtures into a scratch Git repo (`Scratch`).
- **Every styled view needs an L2 check** in the real-terminal targets, called from all three backends ([testing.md](./testing.md#real-terminal-l2-tests)).
- **Run checks from `tree-hugger/`**: `just test`, `just test-l2`, `just lint`.
- Known extraction limits and grammar gaps are listed in [extraction.md](./extraction.md#known-limitations).
