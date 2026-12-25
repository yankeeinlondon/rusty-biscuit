# Using the Tree Hugger Library

The `tree-hugger` crate reads source files in 16 languages and tells you what
they declare: functions, types, fields, constants and the rest, each with its
kind, location, container, visibility and signature. It also lists a file's
imports, exports and references, reports lint and syntax diagnostics, and
finds files that have grown too large. The [`hug` CLI](./cli.md) is built on
it; anything `hug` shows, a Rust program can compute with this library.

This page shows how to add the crate, read a file and list its symbols, and
then introduces each part of the API. Detail pages go deeper:

- [Diagnostics](./library/diagnostics.md): lint rules, rule policy, ignore
  comments, builtins and dead code.
- [The `SymbolInfo` Model](./library/symbol-info.md): the simpler symbol
  type returned by `TreeFile::symbols()` and how it relates to records.

## Quick start

The crate is not published to crates.io. Depend on it from Git (or by path
inside this repository); it uses the 2024 edition, so it needs Rust 1.85 or
later:

```toml
[dependencies]
tree-hugger = { git = "https://github.com/yankeeinlondon/rusty-biscuit" }
# inside this repository: tree-hugger = { path = "../tree-hugger/lib" }
```

The library is imported as `tree_hugger`. Given this file:

```rust
// src/shapes.rs
use std::fmt;

/// A point on a plane.
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    /// Distance from the origin.
    pub fn norm(&self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

pub fn origin() -> Point {
    Point { x: 0.0, y: 0.0 }
}
```

this program lists every symbol it declares:

```rust
use tree_hugger::{TreeFile, TreeHuggerError};

fn main() -> Result<(), TreeHuggerError> {
    let file = TreeFile::new("src/shapes.rs")?; // reads, detects Rust, parses
    for symbol in file.symbols()? {
        println!("line {:<3} {} {}", symbol.range.start_line, symbol.kind, symbol.qualified_name);
    }
    Ok(())
}
```

```text
line 4   type Point
line 5   field Point::x
line 6   field Point::y
line 11  method Point::norm
line 11  parameter Point::norm::self
line 17  method Point::fmt
line 17  parameter Point::fmt::self
line 17  parameter Point::fmt::f
line 22  function origin
```

Symbols come back in source order. Lines are 1-based. `qualified_name`
joins the enclosing declarations with the language's own separator (`::`
here, `.` in Java or Python). Parameters and anything inside a function body
are symbols too, with the `Local` scope; the next sections show how to leave
them out.

## Two views of a symbol

The library describes a symbol in one of two shapes:

| Type | What it is | Returned by |
|------|------------|-------------|
| `SymbolInfo` | A flat struct: name, kind, range, container, visibility, signature, type metadata | `TreeFile::symbols()`, `exported_symbols()`, `local_symbols()` |
| `SymbolRecord` | The full schema record, with a stable ID, relations, docs, attributes, modifiers, flags and metrics | `TreeFile::symbol_records()`, every `SymbolQuery` result |

Use `SymbolInfo` for a quick listing. Use `SymbolRecord` for anything else:
it is what `hug --json` prints, it carries every fact Tree Hugger extracts,
and it is what the [cache](#the-persistent-cache) gives back. Records are
described field by field in [Symbol Records](./symbol-records.md); the
`SymbolInfo` fields and the conversion between the two are in
[The `SymbolInfo` Model](./library/symbol-info.md).

Both use the same 19 kinds (`SymbolKind` and `SymbolKindV2` have identical
variants): `Function`, `Method`, `Constructor`, `Type`, `TypeAlias`, `Class`,
`Interface`, `Enum`, `EnumVariant`, `Trait`, `Module`, `Namespace`,
`Variable`, `Parameter`, `Field`, `Property`, `Macro`, `Constant` and
`Unknown`. Which declaration becomes which kind in each language is in
[Symbol Kinds, Visibility and `static`](./symbol-kinds-and-visibility.md).

## `TreeFile` and `SourceFile`

There are two ways in, and they differ in when the file is parsed:

- **`TreeFile`** is a parsed file. `TreeFile::new(path)` reads, detects the
  language and parses in one step, then offers every analysis as a method.
  It is the simplest choice when you will analyze the file anyway.
- **`SourceFile`** is a file that has been read and hashed but not parsed.
  `SourceFile::read(path)` gives you the text, language and content hash;
  `parse()` turns it into a `TreeFile`, and `query()` parses and runs a
  [`SymbolQuery`](#selective-analysis-with-symbolquery). The cache takes a
  `SourceFile`, so it can answer from a stored entry without parsing at all.

```rust
use tree_hugger::{ProgrammingLanguage, SourceFile, TreeFile};

let source = SourceFile::read("src/lib.rs")?;
println!("{} {}", source.language(), source.hash());
let file: TreeFile = source.parse()?;          // consumes the SourceFile

// Force a language instead of detecting it from the extension:
let header = TreeFile::with_language("include/api.h", Some(ProgrammingLanguage::Cpp))?;
```

A file's path is its **identity**: the absolute path with `.`, `..` and
symlinks resolved. Every spelling of one file (`src/lib.rs`,
`./src/../src/lib.rs`, a symlink to it) gives the same `path()`, the same
records and the same symbol IDs. Errors still name the path you passed.

Source that is not on disk, such as a file as it was committed, comes in
through `SourceFile::from_historical_bytes(path, bytes, language,
holds_cargo_manifest)`. The path is used exactly as given and never looked
up, so it may name a file that has since been deleted; give it the absolute
path the file had. The records and IDs are those a read of the same text at
that path gives. Bytes that are not UTF-8 are an `Io` error (kind
`InvalidData`) naming the path.

The last argument describes the tree the bytes come from:
`holds_cargo_manifest(dir)` says whether `dir` held a `Cargo.toml` there. It
decides whether a Rust file sits in a package's `tests/` directory, and so
whether its declarations are test code (`is_test_file()`, read by `is_test`,
`--tests-only` and `--exclude-tests`); other languages are classified by
file name and never ask. The filesystem is not consulted, so a file from an
old commit is classified by that commit's layout, not today's.
`package::capture::BaseTree::holds_cargo_manifest` (a comparison's
`ChangeReport::base_tree`) answers from the pinned base commit. It reads
only the commit's directory listings, never the manifest's contents, and
returns a `Result`: a directory Git cannot read is a
`ChangeRequestError::BaseRead`, not "no manifest". Decide what such an error
means before you pass the answer on, since a wrong `false` would classify a
test file as ordinary code. Pass `|_| false` for text with no package around
it.

```rust
use std::path::PathBuf;
use tree_hugger::SourceFile;

let committed: Vec<u8> = b"pub fn removed() {}\n".to_vec();
let path = PathBuf::from("/repo/tests/old.rs"); // no longer exists
// The commit held /repo/Cargo.toml, so tests/ was an integration-test directory.
let source = SourceFile::from_historical_bytes(path, committed, None, |dir| dir == std::path::Path::new("/repo"))?;
assert!(source.is_test_file());
```

A file read from disk (`SourceFile::read`, `TreeFile::new`) is classified by
today's checkout when it is read. Every query of one `SourceFile`, through
the cache or not, uses that one value.

Methods on `TreeFile`:

| Method | Returns |
|--------|---------|
| `symbols()` | Every declaration as `SymbolInfo` |
| `exported_symbols()` / `local_symbols()` | The declarations the file exports, and the rest |
| `imported_symbols()` | The file's imports |
| `referenced_symbols()` | Every identifier use, by name only |
| `reference_evidence()` | Scope-aware reference occurrences and their coverage |
| `symbol_records()` | Every declaration as a `SymbolRecord` (declarations only) |
| `symbol_index_v2()` | The complete `FileSymbolIndex`: every pass, diagnostics included |
| `query(&SymbolQuery)` | Only what the query asks for |
| `diagnostics()`, `lint_diagnostics()`, `syntax_diagnostics()`, `dead_code()` | See [Diagnostics](#diagnostics) |
| `captured_rust_module_declarations()` | Rust only. Out-of-line module syntax from an existing tree |
| `captured_rust_analysis()` | Rust only: facts about text that is not a file on disk (see below) |

### Analyzing text that is not on disk

Analyze text from an old commit or the Git index without reading the
working tree. Parse the captured text once, then choose a projection from
the resulting tree.

- `SourceFile::from_identified_source(identity, language, source)` builds a
  `SourceFile` from text you already hold. Records refer to the supplied
  `identity`, which can be a path that has never existed.
- `TreeFile::captured_rust_module_declarations()` returns the out-of-line
  `mod name;` declarations in source order, with enclosing inline modules,
  written `#[path]` attributes, and conditional and literal `cfg(test)`
  gates. Use this projection for module placement. It walks the existing
  tree without running symbol or reference queries and includes modules
  recovered after a syntax error.
- `TreeFile::captured_rust_analysis()` returns a `CapturedRustAnalysis` for a
  Rust file: the file's `FileSymbolIndex` with occurrences, semantics,
  structured docs, reexports and flags, plus the spans of syntax errors,
  attributes, doc comments, ordinary comments and macro invocations, every
  `impl` block with its header and whether it implements a trait, and every
  out-of-line `mod name;` declaration with its enclosing inline modules,
  literal or uncertain `#[path]`, and the conditional and literal
  `cfg(test)` context of the import. It also locates inner conditional
  attributes and the syntax regions they govern, such as a file or an
  inline module body. It returns `UnsupportedLanguage` for other languages.
- `CapturedRustAnalysis::declaration_spans` maps every record's ID to its
  whole declaration item. A record's own `source.declaration_span` is only
  the name for a `const`, a `macro_rules!` definition, a struct or union
  field, or an enum variant; use `declaration_spans` when you compare
  declaration text, so an edited initializer, rule, field type or
  discriminant falls inside the span. Outer attributes and doc comments are
  never included.

Compare single Rust identifier segments with `rust_identifier_key`. It
removes an `r#` prefix and normalizes Unicode to NFC. For example,
`rust_identifier_key("r#helper")` and `rust_identifier_key("helper")` compare
equal. Keep the captured name when showing the written spelling. The
`is_rust_test_attribute` and `is_rust_conditional_attribute` helpers also
recognize raw spellings, such as `r#test` and `r#cfg`.

```rust
use std::path::PathBuf;
use tree_hugger::{ProgrammingLanguage, SourceFile};

let text = String::from("pub fn parse() {}\n#[cfg(test)]\nmod helpers;\n");
let file = SourceFile::from_identified_source(PathBuf::from("captured.rs"), ProgrammingLanguage::Rust, text)
    .parse()?;
let modules = file.captured_rust_module_declarations()?;
assert_eq!(modules[0].name, "helpers");
assert!(modules[0].test_only);

let analysis = file.captured_rust_analysis()?;
let parse = &analysis.index.symbols[0];
let whole = &analysis.declaration_spans[&parse.id];
assert_eq!((whole.start_byte, whole.end_byte), (0, 17)); // `pub fn parse() {}`
```

The index is **unfinished**: names are in-file qualified names and no
file-wide test rule is applied, because that rule looks for the nearest
`Cargo.toml` on disk. Decide test roles from your own package facts instead.

## Selective analysis with `SymbolQuery`

Most callers need a few kinds and a little analysis, not everything. A
`SymbolQuery` says which kinds you want and which **capabilities** (units of
analysis work) must run, and Tree Hugger does no more than that:

```rust
use tree_hugger::{Capability, SourceFile, SymbolKindV2, SymbolQuery};

let query = SymbolQuery::new()
    .kinds([SymbolKindV2::Function, SymbolKindV2::Method])
    .capabilities([Capability::Containment]);   // also fill parent/container/members
let result = SourceFile::read("src/shapes.rs")?.query(&query)?;

for record in &result.index.symbols {
    println!("{:?} {}", record.kind, record.identity.qualified_name);
}
// Method shapes.rs#Point::norm
// Method shapes.rs#Point::fmt
// Function shapes.rs#origin
```

A query result's qualified names start with a file prefix (`shapes.rs#`),
so names from different files stay distinct. By default it is the path from
the file's own directory. `scan_root` (shown below) makes it relative to
another directory, and `naming_context` replaces it with a module path such
as `crate::shapes::`.

`SymbolQuery::new()` selects every kind with only `Declarations`, the cheap
parse that every query includes. Adding a capability adds its prerequisites:

```mermaid
flowchart LR
    D[Declarations] --> C[Containment] --> R[References] --> O[Occurrences] --> S[Semantics]
    D --> SD[StructuredDocs]
    D --> F[Flags]
    D --> M[Metrics]
    D --> RX[Reexports] --> DG[Diagnostics]
    D --> CMP[Comparison]
    D --> IR[InputReads]
```

The query can also filter and name the records it returns. These
**predicates** run after analysis, so they never change what is computed or
cached:

```rust
use tree_hugger::{NamePattern, SymbolQuery, SymbolScope, VisibilityLevel};

let query = SymbolQuery::new()
    .scopes([SymbolScope::Item, SymbolScope::Member]) // drop parameters and locals
    .visibility(VisibilityLevel::Public)
    .exclude_tests(true)                               // turns on Capability::Flags
    .name(NamePattern::new("parse"))                   // smart case: parseWidth, ParseError
    .scan_root(".");                                   // names read `src/lib.rs#Parser::parse`
```

With no `scopes` call every scope is kept, so unlike `hug symbols` a query
returns parameters and locals unless you ask for `Item` and `Member` only.
A predicate asks for the work it reads: `exclude_tests`, `tests_only` and
`deprecated` add `Capability::Flags`, `undocumented` and `min_params` add
`Capability::Metrics`, and the signature predicates (`returns`,
`param_type`, `min_params`, `is_async`) narrow the kinds to functions,
methods and constructors.

A result says what it holds: `completed_capabilities` lists what ran, and
`selected_kinds` is `None` when every kind was selected. A field filled by a
capability you did not request keeps its default, which means **not
computed**: without `Flags`, `is_test` is `false` everywhere; without
`Metrics`, `metrics` is `None`; without `Documentation`, every record's
`docs` and the `doc` of its parameters, fields and variants are empty;
without `Imports`, `index.imports` and `index.exports` are empty; without
`Diagnostics`, `index.diagnostics` is empty even for a file full of
problems. `result.narrowed(&narrower)`
answers a narrower query from a result you already have, without parsing
again, or returns `None` when it cannot. The `_retaining` forms
(`SourceFile::query_retaining`, `SymbolCache::query_retaining`) also hand
the `SourceFile` back, for a caller that needs the exact source text only
for some results.

[The File Index](./symbol-records/file-index.md#querying-from-the-library)
is the complete reference for queries: every capability and the pass it
runs, kind selection, every predicate, name patterns, naming contexts and
result reuse.

Every result also says whether the file parsed cleanly:
`index.parsed_with_recovery` is `true` when Tree-sitter met a syntax error
or a missing token anywhere in the file and recovered, so declarations,
imports and re-exports read from it may be incomplete. It is set whatever
the query selects, served from the cache like the declarations, and never
part of the serialized index.

```rust
use tree_hugger::{SourceFile, SymbolQuery};

let index = SourceFile::read("src/broken.ts")?.query(&SymbolQuery::new())?.index;
if index.parsed_with_recovery {
    eprintln!("src/broken.ts has a syntax error; its declarations may be incomplete");
}
```

## Comparing two versions of a file

`Capability::Comparison` fills `index.comparison` with the file's
**comparison facts**: what comparing this version of the file with another
needs, reduced to fingerprints so neither syntax tree has to be kept. The
facts cover every declaration of the file, whatever kinds the query
selects, and are never part of the serialized index.

```rust
use tree_hugger::change::ComparisonFacts;
use tree_hugger::{Capability, SourceFile, SymbolQuery};

let query = SymbolQuery::new().capabilities([Capability::Comparison]);
let index = SourceFile::read("src/shapes.rs")?.query(&query)?.index;
match index.comparison.expect("computed under the capability") {
    ComparisonFacts::Analyzable(facts) => {
        for declaration in &facts.declarations {
            println!("{} {:?}", declaration.qualified_name, declaration.header);
        }
    }
    // A parse with any syntax error is never compared.
    ComparisonFacts::Unanalyzable { reason, byte } => eprintln!("{reason} at byte {byte}"),
}
```

Each `DeclarationFacts` matches the record at the same position (kind,
scope, in-file qualified name and ordinal) and holds four fingerprints.
Comparing them between two versions tells which part changed:

| Fingerprint | Changes when | Does not change when |
|---|---|---|
| `header` | parameters, return or field type, generics, modifiers, attributes, declared relations, an enum variant's payload or discriminant | the name alone is edited, or the body |
| `body` | a callable's body (nested closures and functions included), a field's or variable's initializer | comments or layout change, members of the type are edited, added, removed or reordered |
| `docs` | the attached documentation, Rust `#[doc = …]` included | ordinary comments change |
| `text` | anything in the declaration's own text, comments and layout included | members of a type change |

A type, enum, module or class owns only its own syntax: its members are
separate declarations, so a member edit leaves the container's fingerprints
unchanged. A Rust impl member also has `impl_trait` (the written trait,
`fmt::Display`) and `context` (a fingerprint of the rest of the impl
header), and both are part of its `header`, so `fmt` in `impl Display for
A` and in `impl Display for B` differ. Layout counts only where it changes
the parse: moving a Python statement out of a block, or a line break after
`return` in JavaScript, changes the body; reformatting an argument list
does not. Outside every item and member, `file_atoms` (one per significant
token) and `file_text` describe imports and other file-level code.

The persistent cache stores the facts as their own section, read only by a
query that asks for them.

## Files a Rust source reads

`Capability::InputReads` fills `index.input_reads` with the repository files
a Rust source reads by a path it spells (`include_str!("../README.md")`,
`repo_root().join("docs/guide.md")`), each relative to its anchor so the
cached facts serve every checkout.
`package::references::input_reads::package_input_reads` resolves a whole
package's reads to repository paths and says whether each is a shipped embed
or a test read. See [Files a Package's Rust Code Reads](./input-reads.md).

## The persistent cache

`SymbolCache` stores each file's analysis in the Tree Hugger database and
answers a query from it without parsing when the stored analysis already
holds the requested kinds and capabilities. A narrower query is served from
a wider analysis, and a wider query widens it. It is the cache `hug` uses.

```rust
use tree_hugger::cache::{CacheLookup, SymbolCache};
use tree_hugger::{SourceFile, SymbolQuery};

let cache = SymbolCache::configured()?;
let cached = cache.query(SourceFile::read("src/lib.rs")?, &SymbolQuery::new())?;
if cached.lookup == CacheLookup::Hit {
    // nothing was parsed or analyzed
}
let records = cached.result.index.symbols;
```

`SymbolCache::configured()` uses the database `hug` uses: the path in
`TREE_HUGGER_DB` (relative to the current directory when relative), or
`.tree-hugger.db` in the home directory. It fails with `CacheError::Path`
only when there is no usable path (the variable is empty, or there is no home
directory). `SymbolCache::open(path)` uses a database at a path you choose,
which is how tests isolate it. Either way the database is opened, and
created when absent, on first use. A host that captured its environment and
home once (a composition request, say) uses
`SymbolCache::configured_from(variable, current_dir, home)` instead: the same
rule over the captured `TREE_HUGGER_DB` value, launch directory, and home, so
nothing is read from the process (`database::configured_db_path_from` gives
just the path).

A caller that must not wait on analysis, or even on reading the files (an
editor), can keep a list of a directory's files and their analyses in the
database and read every declaration back from it:
`cache.begin_scope`, `cache.publish_scope`, and `cache.stored_scope`. See
[Scope inventories](./cache-design.md#scope-inventories) for a full example.
`cached.analysis` identifies a query's stored analysis for that list.

`cached.result` is exactly what `SourceFile::query` returns for the same
query, so the cache never changes an answer. Cache trouble is never an
error: an unusable stored analysis is a `CacheLookup::Miss` with its
`CacheMiss` reason, a database that cannot be used at all makes every query
a `Miss(CacheMiss::Unavailable(reason))` analyzed in memory (the cache
keeps the first such reason in `cache.unavailable_reason()`, which also
covers the lookups `blast_radius` and `compare_changes` make internally), and a failed
write is reported in `cached.write_error` while the result is still
complete. Analyses are addressed by content, so the same bytes in another
checkout reuse one analysis, with paths and IDs rebuilt for the file you
passed.

`tree_hugger::cache::database` holds the maintenance API behind
`hug cache`:

```rust
use tree_hugger::SourceFile;
use tree_hugger::cache::database::{self, Cleared};

let path = database::configured_db_path()?;            // never opens the file
let dump = database::dump(&path, &SourceFile::read("src/lib.rs")?)?; // read-only
println!("{} sections", dump.sections.len());           // CacheDump is Serialize
match database::clear(&path)? {
    Cleared::Absent => {}  // no database: nothing created
    Cleared::Cleared => {} // every row deleted, the file kept
}
```

`dump` returns a `DumpError` (`Miss`, `Damaged`, `Store` or `Source`) when
there is nothing to show, and `clear` a `CacheError::Store` for a database it
refuses. Keys, invalidation and the database layout are in
[Tree Hugger's Persistent Symbol Cache](./cache-design.md).

## Imports, exports and references

```rust
let file = TreeFile::new("src/shapes.rs")?;

for import in file.imported_symbols()? {
    // `use std::fmt;` -> name "fmt", source Some("std")
    println!("{} from {:?}", import.name, import.source);
}
let exported = file.exported_symbols()?;     // here: `Point` and `origin`
```

An `ImportSymbol` has the local `name`, the `original_name` and `alias` when
the import renames, and the `source` module. Its `is_reexport` flag is
`true` for an import that a `syntax` or `declared` entry of the file's
re-export report forwards (Rust `pub use`, `pub(crate) use`, a TypeScript
`export { x }` of an import, a Python `from m import a as a`), in every
language the report covers. Rust `pub(self)` and `pub(in self)` keep the
import private. A Python import exposed at runtime by the absence of
`__all__` has separate evidence in `TreeFile::reexports()`. Exports come from export
syntax (Rust `pub` at module level, JavaScript `export`, and so on), not
from a `Public` visibility level: `Point::norm` above is public but not
exported. The same imports and exports are on every query result as
`index.imports` and `index.exports`.

For references, prefer **reference evidence** over the older name-only
`referenced_symbols()`. Each occurrence names its owner (the enclosing
function), whether it is a `Call` or a `Usage`, and a confidence: `Scoped`
(one proven declaration), `NameOnly` (same-named candidates, none proven) or
`Unresolved`. Rust, TypeScript and JavaScript resolve through lexical scopes;
other languages report occurrences with `Limited` coverage.

```rust
use tree_hugger::{Capability, Confidence, SymbolQuery};

let evidence = file.reference_evidence()?;
let scoped = evidence.occurrences.iter().filter(|o| o.confidence == Confidence::Scoped).count();

// The same lists, kept in a query result:
let query = SymbolQuery::new().capabilities([Capability::Occurrences]);
let index = SourceFile::read("src/shapes.rs")?.query(&query)?.index;
// index.occurrences, index.reference_coverage
```

With `Capability::References` the occurrences become edges on each record
(`relations.references`, `dependencies`, `referenced_by`). The rules,
coverage reasons and per-language support are in
[Scope-Aware References](./references.md); declared base types
(`relations.extends`, `relations.implements`) are in
[Declared Type Relations](./type-relations.md).

## Diagnostics

```rust
use tree_hugger::TreeFile;

let file = TreeFile::new("src/main.rs")?;
for d in file.try_diagnostics()? {
    println!("{}:{} {:?} {:?} {}", d.range.start_line, d.range.start_column,
             d.kind, d.rule, d.message);
}
```

`diagnostics()` combines lint (pattern rules such as `dbg-macro`), semantic
(such as `unused-import` and `dead-code`) and syntax diagnostics. Each
infallible method has a `try_` form: the plain form returns an empty list
when an analysis stage fails, the `try_` form returns the error, so use it
when "no diagnostics" must mean the file is clean.

The library reports every rule it can find. Deciding which rules are on, and
at what severity, is the caller's job; `hug` does it with `RuleRegistry` and
`rule_registry::apply_policy`. The rule list, policy, ignore comments
(`// tree-hugger-ignore: unwrap-call`), builtins and dead-code detection are
in [Diagnostics](./library/diagnostics.md).

## God files

`god_files::GodFiles` finds files large enough to be worth splitting, the
analysis behind [`hug god-files`](./cli.md#god-files):

```rust
use tree_hugger::god_files::{GodFiles, RiskBand};

let scan = GodFiles::new("src");               // no I/O yet
for analysis in scan.analysis() {              // parses only the candidates
    if analysis.risk == RiskBand::High {
        println!("{} ({} effective lines)", analysis.relative_path.display(), analysis.effective_sloc);
        for hint in &analysis.refactor_hints {
            println!("  {hint:?}");
        }
    }
}
```

Size is **effective SLOC**: physical lines minus blank and comment-only
lines. A file is a `Moderate` candidate from 400 and `High` from 1,000;
results come high-risk first, then largest first. `candidates()` returns
just the files with at least 400 physical lines, found by counting newlines
without parsing. Both are computed once and kept. Each `GodAnalysis` also
holds the largest symbol blocks, top-level symbol count, a kind histogram,
nesting depth, import fan-out, TODO/FIXME count and comment density. A scan
that cannot list the directory returns no candidates rather than an error.

## Packages

`TreePackage` collects the supported source files under a package root:

```rust
use tree_hugger::TreePackage;

let mut package = TreePackage::new(".")?;      // must be inside a Git repository
println!("{} files, mostly {}", package.source_files.len(), package.language);
let modules = package.modules();               // Rust module names; empty for other languages
```

The root is the nearest directory with a package manifest (`Cargo.toml`,
`package.json` and the like) below the Git root. Without a language
override the package is polyglot and `language` is the most common one;
`TreePackageConfig { language, ignores }` with `TreePackage::with_config`
restricts it to one language or adds exclusion globs.

### Changed files in a Git checkout

`tree_hugger::package::checkout::ChangedCheckout` pins one Git observation
of the checkout containing a directory: the repository (a linked worktree
uses its own root and index), the base commit, and every path Git reports
as changed against it (staged, unstaged, nonignored untracked, and base
versus `HEAD` differences). `preflight` runs before anything is scanned, so
a missing repository, a bare repository, an unresolved base or index
conflicts fail early.

```rust
use std::path::Path;
use tree_hugger::package::capture::capture_changed_sources;
use tree_hugger::package::checkout::{ChangedBase, ChangedCheckout, StatusPolicy};
use tree_hugger::scanner::SourceSelection;

// File selection: today's on-disk changed files this checkout owns.
let checkout = ChangedCheckout::preflight(Path::new("."), ChangedBase::Omitted, StatusPolicy::FileOnly)?;
let changed = checkout.present_owned_files()?; // file_identity keys

// Both sides of each eligible changed source, against `main`.
let base = ChangedBase::from_token("main");
let checkout = ChangedCheckout::preflight(Path::new("."), base, StatusPolicy::Symbols)?;
let selection = SourceSelection { root: ".".into(), ..SourceSelection::default() };
for source in capture_changed_sources(&checkout, &selection)? {
    println!("{}: {:?} / {:?}", source.git_path, source.current, source.base);
}
```

The two policies differ in one way that matters to a caller:

| Policy | Content filters | `base()` | Use |
|---|---|---|---|
| `StatusPolicy::FileOnly` | run, as `git status` does | `None` | narrowing a file selection |
| `StatusPolicy::Symbols` | disabled; no repository command runs | the pinned `ResolvedChangedBase` | reading both sides |

`capture_changed_sources` decides eligibility with the same rules a scan
uses, so a changed path is captured only when the scan would list it:

- a path present on disk is captured when `SourceSelection::collect` lists
  it today; an excluded present file (a fixture, an ignored file) is
  dropped, never reported as a deletion;
- a path deleted from disk is judged by
  `SourceSelection::admits_deleted`: the same default exclusions, inputs,
  excludes and language rules, with the base commit's own `.gitignore` and
  `.ignore` files (read from the commit, not from disk) plus the
  repository's `info/exclude` and the global excludes file. An explicit file
  naming the deleted path is admitted;
- a path inside a nested repository, and a submodule (gitlink), are out of
  scope and dropped.

Each entry carries `current` and `base` sides. A side is `Absent` when it
holds no file, the raw bytes when it holds a regular file, or a located
`Error` when it should have supplied source and could not: an unreadable
file, an explicit link that resolves outside the checkout, a symbolic link
replacing a source file (or committed in its place), or a name this host
cannot spell. Only candidate blobs are read from the base, and each on-disk
file once, however many changed paths name it (the `base_source_reads` and
`current_comparison_captures` work counters). A failure to read a base
object is fatal (`ChangeRequestError::BaseRead`). Bytes are returned as
stored; deciding what malformed UTF-8 means is the caller's job.

`ChangeRequestError` is the typed failure of both calls. Its variants carry
what a caller needs to word its own message, such as
`BaseSuggestion::DefaultBranch` when the branch has no upstream.

### Changed declarations

`tree_hugger::change::compare_changes` goes one step further. It captures
both sides of every eligible changed source, as above, and compares their
declarations. The result says which declarations were added, removed or
modified against the base, and how each modified one changed.

```rust
use std::path::Path;
use tree_hugger::change::{CachePolicy, ChangeKind, ChangeRequest, compare_changes};
use tree_hugger::package::checkout::ChangedBase;
use tree_hugger::scanner::SourceSelection;

let report = compare_changes(ChangeRequest {
    start: Path::new("."),
    base: ChangedBase::from_token("main"),
    selection: SourceSelection { root: ".".into(), ..SourceSelection::default() },
    cache: CachePolicy::Disabled,
    include_formatting: false, // report comment- or layout-only edits too?
    include_locals: false,     // compare nested functions and local variables?
    scope: None,               // or Some(PackageScope): keep only that package's paths
})?;
for change in report.changes() {
    // e.g. `Modified scale [Body]`
    println!("{:?} {} {:?}", change.kind, change.qualified_name, change.classes);
}
for error in &report.errors {
    eprintln!("{}: {}", error.path.display(), error.message);
}
```

The current side is the file's bytes on disk. Staged edits that were later
undone on disk therefore report nothing.

A deleted file whose exact bytes and language reappear at exactly one new
path is an exact move: one `FileComparison` whose `file_level` has
`moved: true` and both paths, and no symbol changes. The new path's bytes
are compared after Git's end-of-line conversion, as every current side is.
A move whose source has a syntax error is no comparison: `errors` holds one
entry for each side, base path and current path. Moves are paired
among every changed path under `selection.root` (and, with `scope`, inside
that package on each side) before the selection's file filters apply; a
move is then kept when the filters select either of its paths. With
`scope`, a side outside the package is dropped first, so a move across the
package's edge is an addition or a removal, and nothing outside it is read
or reported as an error.

Declarations are paired by kind, in-file qualified name and, for a Rust
impl member, the written trait. Several candidates can share those keys,
such as overloads, `#[cfg]` twins, or `fmt` in two impls of one trait. They
are paired by equal fingerprints first and by source order last, so
inserting a same-named twin is one addition, not a cascade of
modifications. Each `SymbolChange` carries:

| Field | Meaning |
|---|---|
| `kind` | `Added`, `Removed` or `Modified` |
| `classes` | for a modification, the parts that changed, in the order `Signature`, `Body`, `Docs`; `Formatting` (alone) when only comments or layout changed, reported only under `include_formatting` |
| `base`, `current` | path, symbol ID and span on each side that has the declaration |
| `record` | the current record, or the base record for a removal |
| `likely_rename` | on a removal and an addition that share kind, parent, trait and a significant body, each other's ID; still reported as a removal and an addition |

A container never changes because of its members. Editing, adding,
removing or reordering a field leaves its struct unchanged and reports the
field. Changes are ordered by position: the current position for additions
and modifications, the base position for removals.

Each `FileComparison` also has `file_level`, the line ranges of changes
outside every declaration, such as imports or top-level statements. A
deleted file and an added file whose bytes are identical are one exact
move: a single `file_level` entry with `moved: true` and no symbol changes.
A move with edits, or bytes that match several candidates, is reported as
removals and additions.

A side that cannot be compared becomes a `ChangeFileError` naming the path
and side, and that file reports no symbol changes. This covers any syntax
error, malformed UTF-8 and an unreadable file. Other files are unaffected.

Before comparing, the current bytes are converted the way Git would store
them (`core.autocrlf`, `text`, `eol`), so a checkout with CRLF line endings
does not report every declaration as changed. Reported spans are still
offsets into the bytes on disk.

`CachePolicy::Use(&cache)` reads and stores both sides' analyses in the
persistent cache; the report is identical to `CachePolicy::Disabled`.

### Blast radius

`tree_hugger::blast_radius` runs the comparison above for the package
enclosing `start`, narrows the changes with the request's filters, and
searches the same package for the dependents of each selected declaration
and the runnable tests they reach. It is the engine of `hug blast-radius`:

```rust
use std::collections::BTreeSet;
use std::num::NonZeroUsize;
use std::path::Path;
use tree_hugger::change::CachePolicy;
use tree_hugger::package::checkout::ChangedBase;
use tree_hugger::scanner::SourceSelection;
use tree_hugger::{
    BlastEntry, BlastRadiusRequest, DependentSearch, RunnerPlacement, SymbolQuery, SymbolScope, TestPlacement,
    blast_radius,
};

let report = blast_radius(BlastRadiusRequest {
    start: Path::new("."),
    base: ChangedBase::from_token("main"),
    selection: SourceSelection::default(), // its root is replaced by the scope's
    cache: CachePolicy::Disabled,
    query: SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member]),
    has_declaration_selectors: false, // true drops file-level entries
    changes: BTreeSet::new(),         // empty keeps every ChangeKind
    classes: BTreeSet::new(),         // empty keeps every ChangeClass
    include_formatting: false,
    dependents: DependentSearch::Search {
        depth: NonZeroUsize::MIN,
        include_name_only: false,
        include_name_only_test_paths: false,
    },
})?;
for entry in &report.entries {
    if let BlastEntry::Symbol(symbol) = entry {
        for dependent in symbol.dependents.iter().flat_map(|found| &found.dependents) {
            println!("{} <- {:?} {}", symbol.change.name, dependent.tier, dependent.path.display());
        }
        for test in symbol.tests.iter().flatten() {
            if let TestPlacement::Placed(RunnerPlacement::Nextest(nextest)) = &test.placement {
                println!("{} test {}", symbol.change.name, nextest.filter.as_deref().unwrap_or_default());
            }
        }
    }
}
```

`report.scope` is the `PackageScope` that was searched, `report.coverage`
says whether and how widely, and each `SymbolBlast::dependents` is `None`
when the search was skipped (`DependentSearch::Skip`) or the change is
formatting-only. `depth` above one follows proven dependents breadth
first. When a searched change is a removal, the base package is rebuilt
from the pinned base tree the comparison opened and surviving uses are
traced through it (`Dependent::dangling`). A request failure (Git, base,
manifest) is a `ChangeRequestError`; unanalyzable sources are
`report.errors`; package configuration a resolver could not use is
`report.coverage.config_limits`.

Each `SymbolBlast` also carries `tests: Option<Vec<TestDependent>>` and
`test_discovery: TestDiscoveryCoverage`. `tests` is `Some` exactly when
`test_discovery.status` is `TestDiscoveryStatus::Searched`, and an empty
list means searched and found nothing within the counted limits
(`name_only_helper_sites_unfollowed`, `unexpanded_helpers`,
`ownerless_sites_without_tests`, `unresolved_placement_sites`). A
`TestDependent` has the test's `file`, `owner` (a `DependentOwner`, whose
`is_test` and `is_runnable_test` copy the record's flags), `span`,
`selection` (`TestSelection::{ChangedTest, ReferencePath, FileFallback}`),
`distance`, `tier` (`None` for a changed test or a file fallback), its
witness `evidence` (`TestEvidenceStep`s from the change toward the test)
and its `placement`: `TestPlacement::Placed(RunnerPlacement::Nextest(_))`,
where every `NextestPlacement` field is `Some`, or
`TestPlacement::Unplaced { reason: UnplacedReason, nextest }`. A file-level
entry is `BlastEntry::FileLevel(FileBlast)`, whose `test_discovery` status
is `FileLevel`. `include_name_only_test_paths` follows name-only references
through helpers for the test lists only, and `report.coverage.test_search`
(`TestSearchCoverage`) lists what limited the searches only the test search
ran. The work counter `WorkCounters::package_search_seeds` (read with
`tree_hugger::work_counters()`) counts each declaration a package search
looked up, once per search level, so it shows that a helper several changes
reach is searched once.

The search on its own is `tree_hugger::package_references`: capture a
`PackageInventory` from a `PackageScope` (`PackageScope::discover`, then
`PackageInventory::capture`, both in `tree_hugger::package::references`)
and pass it with one `ReferenceSeed` per declaration, a `depth`, and
optionally a base inventory (`PackageInventory::capture_base` over the
comparison's `BaseTree`) for removed seeds. Both captures take what you
already read, so no file is read twice: `capture` a map from file identity
to `CapturedSource` (an analyzed `SourceFile`, the raw bytes, or the
message of a failed read, which makes the file `inaccessible` without
another attempt), and `capture_base` a map from base path to blob bytes.
A configuration file at the scope root that is also a source
(`Package.swift`) takes its `PackageConfig` entry from that same outcome,
on both sides, so the resolver and the analysis see one version of it.
`ChangeReport::captured` (`CapturedSides`) holds both for every changed
source the comparison read, including those it reported nothing for;
`blast_radius` passes them on. With `ChangeRequest::scope`, a side outside
the scope is never read. Each seed's `SeedDependents`
lists `Dependent`s with a `Tier` (`Established`, `Resolved`, `NameOnly`),
a distance, a `dangling` flag, their evidence (each `EvidenceSite` with
its `route` of `RouteStep`s or its `ResolutionLimit`), the name-only counts
and the `DependentLimit`s that apply. `package::references::package_targets(inventory, path,
cache)` gives the declaration each occurrence of one file is proven to
bind to (`ResolvedTarget`), with the same coverage fields as
`PackageReferenceReport` (`files_searched`, `limits`, `limited_files`,
`inaccessible`, `config_limits`) in one `PackageTargets`, which
`hug refs --callees` reads.
[Blast Radius](./blast-radius.md) is the contract for scope, tiers,
exclusions and ordering; the per-language forms are in
[Language Support](./references/language-support.md#package-resolution).

### Package manifests

`tree_hugger::package::manifest::classify_package_root(dir)` says whether a
directory is a package root, a workspace-only root, or neither, and fails
with a located `ManifestError` (path, JSON Pointer, line and column) when
the deciding manifest is malformed. It reads only a `Cargo.toml` or
`package.json`; any other manifest (`setup.py`, `Package.swift`, `go.mod`,
...) decides by its presence, from file metadata, without a content read. `has_package_manifest` and
`find_package_root` keep treating a malformed manifest as "not a package".
`load_cargo_manifest` and `load_node_manifest` read the facts a
package-scoped resolver needs (Cargo targets and `auto*` flags; Node
`name`, `workspaces` and `exports`). Each `CargoTarget` carries its `kind`
(`CargoTargetKind::{Lib, ProcMacro, Bin, Test, Example, Bench}`), `name`,
`path`, `edition`, and its `test`, `harness`, `required_features` and
`proc_macro` settings, with Cargo's defaults applied where the manifest
omits them (`effective_required_features()` is empty for a library, where
Cargo ignores the setting); a setting of the wrong type is a located
`ManifestError`.

`CargoManifest::dependencies` lists every declaration of
`[dependencies]`, `[dev-dependencies]`, `[build-dependencies]` and their
`[target.<spec>]` forms (each table's entries by key), and
`workspace_dependencies` those of `[workspace.dependencies]`. Each
`CargoDependency` carries the key, the provider `package` (the key unless
`package = "…"` renames it, with `renamed` set), its `kind`
(`CargoDependencyKind::{Normal, Dev, Build}`), the `target` spec, its
`source` (`CargoDependencySource::{Path, Registry, Git, Workspace,
Other}`), `optional` (`false` when omitted), `features` (none when omitted
or `[]`), and the declaration's JSON Pointer and location:

```toml
[dependencies]
p = { path = "../prov", package = "prov" }  # key "p", package "prov", Path("../prov")
serde = "1"                                  # Registry { version: "1" }
shared = { workspace = true }                # Workspace: the root's [workspace.dependencies] entry
```

Absent and empty tables declare nothing. A table or entry of the wrong
type, an empty or non-string `path`, `package`, `version`, `git` or
`registry`, a `workspace` or `optional` that is not a boolean,
`workspace = false`, a feature that is not a nonempty string, a `path`
together with a `git`, and `workspace` or `optional` inside
`[workspace.dependencies]` are located `ManifestError`s. `[patch]`,
`[replace]` and the legacy `dev_dependencies`/`build_dependencies`
spellings are valid but not modeled: they are listed in
`dependency_limits` with their location. The Node loader accepts standard JSON
only: comments, trailing commas, duplicate keys and trailing text are
errors. `blast_radius` decides its package scope with
`classify_package_root`, and the package resolvers read the Cargo targets,
Node `name`/`exports`, `tsconfig.json` and `pyproject.toml` from the
`PackageConfig` captured once per side (the current files, or the base
tree's).

## Error handling

Every fallible call returns `Result<_, TreeHuggerError>`. The variants a
caller usually meets:

| Variant | When |
|---------|------|
| `Io { path, source }` | The file cannot be read or is not UTF-8 |
| `UnsupportedLanguage { path }` | No supported language matches the path |
| `ParseFailed { path }` | Tree-sitter produced no tree at all |
| `GitRootNotFound { path }` / `NoSourceFiles { path }` | `TreePackage` found no repository, or no source files |
| `TooManyGenericParameters { path, symbol, count }` | A declaration writes more than 65,536 generic parameters |
| `MissingQuery`, `QueryError`, … | An internal query failed to load or compile; a bug, not a property of your file |

A syntax error in the file is **not** an error: Tree-sitter recovers, the
rest of the file is still analyzed, and the problem appears as a syntax
diagnostic. `TreeHuggerError` implements `std::error::Error` (via
`thiserror`), so it works with `?`, `anyhow` and `miette`.

## Related pages

- [The File Index](./symbol-records/file-index.md): passes, capabilities and the full `SymbolQuery` reference
- [Diagnostics](./library/diagnostics.md): rules, policy and ignore comments
- [The `SymbolInfo` Model](./library/symbol-info.md): the simpler symbol type
- [Symbol Records](./symbol-records.md): every field of a `SymbolRecord`
- [Symbol Kinds, Visibility and `static`](./symbol-kinds-and-visibility.md): per-language rules
- [Scope-Aware References](./references.md): occurrences and confidence
- [Blast Radius](./blast-radius.md): changed declarations and their dependents
- [Files a Package's Rust Code Reads](./input-reads.md): embeds and path reads, resolved and classified
- [Tree Hugger's Persistent Symbol Cache](./cache-design.md): the database, keys and invalidation
- [Using the `hug` CLI](./cli.md): the command-line interface built on this library
