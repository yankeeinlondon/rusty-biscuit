# Repository Facts: Every Change in a Checkout, Captured Once

`tree_hugger::blast_radius::repository_facts` is the first stage of a
repository-wide blast-radius report. Where `hug blast-radius` looks at one
package's source files, this function looks at **every file Git reports as
changed** in a checkout and records, for each one, what kind of change it is,
which package owns it on each side, and which declarations changed. It then
gathers the code evidence a report decides from: for every changed Rust
package its export delta, for every changed declaration the tests and
other-package dependents it reaches, and for every changed path the code that
reads it. Later stages (the report's brackets and documents) build on the
result and read the bytes it captured rather than the disk.

Use it when you need one list of changes that leaves nothing out: a document,
a fixture, a lockfile or a Java file in a build without the Java grammar each
keeps its row, with a status that says why its declarations were or were not
compared.

```rust
use std::num::NonZeroUsize;
use sniff::filesystem::repo::detect_repo;
use tree_hugger::blast_radius::{AdmitAll, RepositoryRequest, repository_facts};
use tree_hugger::change::CachePolicy;
use tree_hugger::package::checkout::ChangedBase;

let root = std::path::Path::new(".");
let catalog = detect_repo(root)?.unwrap_or_default(); // Sniff's package catalog of this checkout
let facts = repository_facts(RepositoryRequest {
    root,
    base: ChangedBase::from_token("main"),
    depth: NonZeroUsize::new(2).unwrap(),
    catalog: &catalog,
    observer: &AdmitAll,
    cache: CachePolicy::Disabled,
    transclusions: None,
})?;
for row in &facts.changes {
    println!("{:?} {} ({:?})", row.kind, row.path().escaped(), row.analysis);
}
for seed in &facts.seeds {
    for test in &seed.tests {
        println!("{} reaches {} at distance {} ({:?})", seed.name, test.owner.name, test.distance, test.proof);
    }
}
```

## How the facts are built

```mermaid
flowchart TD
    pin["Pin the base once<br/>(base, HEAD, index, working tree, rename edges)"]
    capture["Capture both sides of every changed path once<br/>(asking the read observer first)"]
    pair["Join moves: Git's renames, then unique exact-content pairs"]
    ledger["One ledger row per logical change, with owners"]
    compare["Compare declarations where a grammar exists"]
    inputs["Attribute changed Cargo.lock and workspace manifests"]
    packages["Capture each Cargo package once<br/>(changed bytes reused, reads observed)<br/>and build both sides' dependency edges"]
    exports["Compare each changed package's exports"]
    walk["Walk from each changed declaration, each reader of a<br/>changed path and each lost export to tests, across packages"]
    pin --> capture --> pair --> ledger --> compare --> inputs --> packages
    packages --> exports --> walk
```

1. **Pin once.** Git is observed a single time: the base commit is resolved,
   `HEAD` is pinned, and one status walk reports staged, unstaged and
   nonignored untracked paths, with Git's rename detection on. An ignored
   untracked file is never reported, so it never enters the ledger. Content
   filters configured in the repository do not run.
2. **Capture once.** Each changed path is read on both sides once: the blob
   in the base commit and the file on disk. A file reached through several
   paths is read from disk once. Nothing is filtered by language or by the
   source scanner's rules.
3. **Join moves.** First, the moves Git's rename detection reports (at least
   50% similar, across committed, staged and unstaged changes). Then, among
   the remaining deletions and additions, a deleted file and an added file
   with identical bytes in the same language are joined when they are the
   only such pair. This second step catches what Git skips, such as an empty
   file moved to a new name, and it covers non-code files and untracked
   destinations too.
4. **Compare.** Each row whose language has a grammar in this build goes
   through the same declaration matcher `hug changed` uses. A move is
   compared as one file, so a moved file that was also edited reports its
   added, removed and modified declarations.
5. **Capture packages.** Every Cargo package of the catalog is captured once
   (its sources and configuration), taking the bytes step 2 read for
   changed files. The base commit's packages are captured only where needed:
   a package that changed, the base consumers of a removed declaration or of
   an exported path whose old binding is gone, and the base owner of a path the working tree no longer
   has. Both sides' Cargo dependency edges come from these manifests.
6. **Compare exports, then walk.** See the sections below.

No row is dropped because a later read or parse failed: the row keeps its
paths and owners, and the failure becomes its analysis status and a
coverage entry.

## The change ledger

`RepositoryFacts::changes` holds one `LedgerRow` per logical file change,
sorted by current path (the base path for a deletion).

| Field | Meaning |
| --- | --- |
| `kind` | `Added`, `Deleted`, `Modified`, `MovedExact` (same bytes at a new path) or `MovedEdited` (joined paths whose bytes differ, or could not both be read) |
| `base`, `current` | Each side's path and owning package; `None` for the side that does not exist |
| `language` | From the current path (base path for a deletion); `None` when no language claims the file |
| `analysis` | See below |
| `declarations`, `file_level` | The changed declarations and the changed code outside any declaration, when compared |

Paths are kept as `GitPath`, the exact bytes Git stores. `LedgerSide::portable_path`
gives the `/`-separated text for a report, or `None` for a name that is not
UTF-8 and cannot be written as text without loss.

The `analysis` field says why declarations were or were not compared:

| Status | When |
| --- | --- |
| `Compared` | Every existing side was read and parsed |
| `NotSource` | No language claims the file (`notes.md`, `data.txt`, `Cargo.lock`) |
| `GrammarUnavailable` | The language is known but this build omits its grammar (Java in a Core build) |
| `Unreadable` | A side was refused by the read observer, could not be read, or is a symbolic link |
| `ParseFailed` | A side could not be decoded or parsed reliably |

### Owners on each side

The **current** owner comes from Sniff's package catalog: the deepest catalog
package whose directory contains the path. The **base** owner comes from the
base commit's own manifests: the deepest directory above the path that held a
package manifest, where a `Cargo.toml` without `[package]` (a workspace root)
owns nothing. A file in a package that was deleted entirely therefore still
names that package as its base owner, even though the catalog no longer lists
it.

A `PackageOwner` carries the package directory, its manifest path, its name
and its area (the directory above the package, such as `sniff` for
`sniff/lib`; `None` for a top-level package).

## Workspace build inputs

A `Cargo.lock` or workspace `Cargo.toml` changes the build of many packages
at once. `RepositoryFacts::build_inputs` lists each changed one with the
members it affects and the members that need a reviewer's judgment.

For a **`Cargo.lock`**, both versions are parsed with Sniff's strict
lockfile reader and their package records are compared by name, version and
source; a record whose dependency list changed counts as changed too. Each
workspace member (a Cargo package of the catalog under the lockfile's
directory) is matched to its local record by name, and by its catalog version
when two local records share the name. A member is **affected** when its
record changed or reaches a changed record through either version's
dependency graph.

Members land in **`needs_review`** when:

- two members share a name, or a member's name matches several local records
  its version cannot separate;
- the lockfile could not be read or parsed on either side;
- no record changed (for example, only a comment was edited), or a changed
  record is reached by no matched member, so the evidence clears nobody.

For example, bumping a registry dependency that only `alpha` uses marks
`alpha` affected and clears `beta`; two members both named `dup` stay in
review.

For a **`Cargo.toml` with `[workspace]`** on either side, the package that
owns the manifest (if the root is also a package) is affected. When the only
difference between the two versions is in `[workspace.dependencies]`, the
changed entries are traced: a member whose manifest (on either side) inherits
a changed entry with `workspace = true` is affected, a member that inherits
none of them is cleared, and a member whose current manifest could not be
read needs review unless its base manifest inherits one. Any other edit (members, `[workspace.package]`,
profiles, `[patch]`) leaves every other member under it in review.

```toml
# Cargo.toml: only this line changed
[workspace.dependencies]
serde = "1.0.200"   # was "1"
itoa = "1"
```

Here `a` (with `serde = { workspace = true }`) is affected and `b` (which
inherits only `itoa`) is cleared.

## Rust packages and their export delta

`RepositoryFacts::packages` lists every Cargo package the change is in, and
every in-checkout package that depends on one of them through the current or
base edges. The change is in a package that owns a changed row on either
side (`changed: true`), that compiles a changed file of another owner into
its shipped code (`include_str!("../../shared/page.txt")`) or
[may do so](./input-reads.md#shipped-embeds-and-test-reads), or that a changed
[build input](#workspace-build-inputs) affects. Each `PackageEvidence`
names the indexes of its changed declarations in `seeds`, the packages whose
manifests depend on it directly, and, for a package with a changed Rust
source, its **export delta**: how the paths another crate can write below
its library changed.

The library's export view lists every path made of `pub mod`s ending in a
`pub` item or a `pub use`, each with the declaration (or other crate's item)
it binds. Public members of an exported type or trait (methods, fields,
enum variants, associated items) are compared too, under the type's path
(`geo::Point::norm`). The base and current views are compared path by path:

| Kind | When | Example |
| --- | --- | --- |
| `added` / `removed` | an exported non-test declaration appears or disappears | `pub fn added_fn() {}` |
| `signature_changed` | the same declaration, with a `signature` change in the ledger | a new parameter of a function or public method, a public field's new type |
| `visibility_changed` | the declaration exists on both sides but is exported on one | `fn x` became `pub fn x` |
| `alias_added` / `alias_removed` | a path reached through `pub use` appears or disappears | `pub use api::parse as read_input;` |
| `alias_redirected` | the path binds another item | `read_input` now re-exports `api::other` |

A body-only edit changes nothing here.

When a path loses its base binding (it was removed, is no longer public, or
was redirected), the `ExportChange` also lists who wrote it:

- `dependents`: the current uses in other packages that the base led through
  the path. They are `dangling` when the path binds nothing now, and not when
  it was redirected, since the code still compiles against something.
- `tests`: the tests those uses lead to.

```rust
// kit/src/lib.rs                    // app/src/lib.rs
pub use imp::second as exposed;      pub fn used() -> u8 { kit::exposed() }
//      ^^^^^^ was `first`
```

Here `kit::exposed` is `alias_redirected` with the dependent `used`, although
`first` itself did not change and has no use of its own. Both lists are empty
for every other kind of change: the uses of a declaration that is still there
are in its `SeedEvidence`. `export_limits` says what could hide a
change: a `pub use path::*` glob (`glob_reexport`), an item macro
(`item_macro`), an unresolved exported path (`unresolved_path`), an
unreadable or damaged source (`incomplete_sources`), an incomplete module
graph, unusable configuration, or no library on one side (`no_library`). A
limited view also adds an `ExportsLimited` coverage entry for the package.

## Tests and dependents of each changed declaration

`RepositoryFacts::seeds` has one `SeedEvidence` per changed declaration of a
Rust package (formatting-only and local changes are not searched). Each
lists the tests it reaches up to `depth` steps and its dependents in other
packages.

```mermaid
flowchart LR
    change["kernel: api::parse (changed)"] -->|1| unit["kernel: parses_directly"]
    change -->|1| helper["kernel: helper"] -->|2| t2["kernel: through_helper"]
    change -->|"1, crossing alias engine"| run["app: run"] -->|2| t3["app: app_runs"]
    change -->|"1, crossing alias engine"| t4["app: app_parses"]
```

- **Within the package**, the search and test walk are the ones
  [`hug blast-radius`](./blast-radius.md#tests-a-change-reaches) uses. A
  changed test is its own test at distance 0 with proof `changed_test`.
- **Across packages**, a use in another package is followed through the
  consumer's dependency edge
  ([Dependents in other packages](./blast-radius.md#dependents-in-other-packages-of-a-workspace)),
  at one more step. The consumer package is then searched again from the
  declaration that holds the use, for the remaining depth, so a consumer
  test is reached at its total distance.
- **One witness per kind.** A test is listed once per placement and kind of
  evidence (`changed_test`, `reference`, `file_fallback`, `input_read`), with
  its shortest witness; at equal distance the stronger proof wins. Each
  witness step names the file, owner and site, and any package crossing
  (consumer and provider manifests, the alias the consumer wrote, and the
  dependency declaration's pointer).
- **Proof** is the weakest tier along the witness: `changed_test`,
  `established`, `resolved` or `name_only`.
- **Order:** distance, proof, package manifest, path, span, then the
  target's kind and name and the runtime name.
- **Placement** is always the current one, `Placed` with a nextest filter or
  `Unplaced` with its reason.
- `dependents` lists the other-package dependents with their distance,
  proof, sites and the witness leading to them.
- `gaps` counts helpers left unexpanded at the depth bound and the other
  test-search limits of [Reading an empty list](./blast-radius.md#reading-an-empty-list).
  A use in another package that sits in no declaration (an `impl` header, for
  example) is counted in `ownerless_sites_without_tests`, because the tests
  that reach it cannot be searched for.

## Readers of changed paths

`RepositoryFacts::reads` lists every [input read](./input-reads.md) naming
a changed path: added, modified, the new path of a move, and, for a deleted
or moved-away path, the old one. Each `ReadEvidence` names the reader and
its package, the read's role, the tests reached from the reading
declaration (kind `input_read`), and the whole-binary leads where a test
target is proved but no test in it could be narrowed. See
[From a changed file to the tests that read it](./input-reads.md#from-a-changed-file-to-the-tests-that-read-it).

The tests may be in another package than the reader: if `kit::render()`
embeds the changed file, a test of `app` that calls it is listed with
`package` `app`. A whole-binary lead is always a target of the reader's own
package, and only that package's tests replace it. `dependents` lists the
uses of the reading declaration in other packages, as a changed declaration's
does.

`followed` says whether those lists were searched for. It is `false` when the
read is in no declaration (an argument of an item macro, for example), when
the declaration is gone from the working tree (`reader_removed`), or when the
read is only in the base and several `#[cfg]` variants of its declaration
remain, so nothing says which one to follow; the empty lists then mean "not
searched".

`callers_uncertain` says that the declaration was followed, but `dependents`
may still miss other packages. A package that calls a public function which
passes the text on is found only if each step from the reader to that function
is proved. `callers_uncertain` is `true` when a step in the reader's own
package is not:

| Case | Example |
| --- | --- |
| the reader, or a helper that uses it, is used by name only | `page.text()`, where nothing writes the type of `page` |
| it is used outside any declaration | `lazy_static! { static ref PAGE: &str = text(); }` |
| it can be used without its name | a method of a trait implementation (`format!("{page}")` calls `fmt`), a module, or a `#[macro_export]` macro |

```rust
fn text() -> &'static str { include_str!("page.txt") }  // the reader
pub fn render() -> &'static str { text() }              // proved: false
```

Uses in tests and imports (`pub use inner::text;`) do not count. Neither do
helpers beyond `depth`, which the `DepthTruncated` coverage reports.

`may_ship` marks an embed whose file a library or binary may compile, though
that could not be proved (see
[Shipped embeds and test reads](./input-reads.md#shipped-embeds-and-test-reads)).

A deleted file is attributed through base ownership: its row's base owner
is the package that owned it, and a reader found only in the base commit
(`side: Base`) is placed through the same declaration in the working tree.

### Reads through a transcluding document

A test often reads a Markdown document that itself pulls in other files
(`::file ./part.md`). Tree Hugger does not parse those documents; the caller
supplies `RepositoryRequest::transclusions`, a lookup that is called once,
after the ledger is built, with every changed path on either side. It
returns a `Transclusion` for each document that includes one of them:

```rust
let lookup = |changed: &[GitPath]| -> Vec<Transclusion> {
    // `guide.md` includes `part.md` directly.
    vec![Transclusion { document: guide.clone(), target: part.clone(), chain: vec![guide.clone()] }]
};
let facts = repository_facts(RepositoryRequest { transclusions: Some(&lookup), ..request })?;
```

Each returned document is watched by the reader scan as if it had changed.
A read of it becomes a `ReadEvidence` for the changed `target` (its `path`),
with `through` holding the chain: the documents from the one the test reads
(first) to the one that includes the target directly (last). A direct read
has an empty `through`. `None` follows no transclusion.

## Module routes

A Rust declaration's qualified name is only its name inside its own file:
the `run` of `src/api.rs` is `run`, whatever module the file is. To know
which modules a file belongs to, ask for its routes:

```rust
use tree_hugger::blast_radius::ReadSide;

// kit/src/lib.rs holds `pub mod outer { pub mod api; }`
for route in facts.rust_module_routes(ReadSide::Current, "kit/src/outer/api.rs") {
    for step in route {
        println!("{}#{}", step.path, step.qualified_name);
    }
}
// kit/src/lib.rs#outer
// kit/src/lib.rs#outer::api
```

A route is the list of `mod` items from a crate root to the file, outermost
first. Each `RustModuleStep` gives the file that writes the item and the
item's qualified name there, without `r#`. A file that two crates mount
(`lib.rs` and `main.rs` both writing `mod api;`) has two routes, and a file
below it can be on only one of them.

`ReadSide::Base` answers from the base commit's `mod` items, so a deleted
file still has the routes it had. `Base` and `Current` are the same for a
package with no changed file.

The list is empty for a crate root, a file no `mod` item mounts, and a path
outside every captured Cargo package. It also leaves out a mount that is not
certain: a file chosen by `#[cfg_attr(…, path = "…")]`, a module name with
both `api.rs` and `api/mod.rs`, or a module that would contain itself. A
plain `#[cfg(test)] mod tests;` does count. Routes are worked out from the
sources already captured, one package at a time when first asked for.

## Read admission

`RepositoryRequest::observer` is a `LocalReadObserver`. Its `admit` method is
asked before a changed path is probed on disk at all. A refused path is never
touched: its row stays, with `Unreadable` analysis, a `Denied` entry in
`current_reads`, and a `limited` coverage entry with reason `ReadDenied`. Its
`observe` method hears what each admitted probe found (`Read`, `Missing`, or
`Failed`). `AdmitAll` admits everything. Git's own status walk, which reads
the working tree to detect changes, is part of pinning the base and is not
asked about.

Package captures ask too: once before listing each package directory, and
before reading each source and root configuration file that is not already
among the changed paths, so no file is read twice. A refused source is left
out of the package, with a `ReadDenied` coverage entry for the package's
reference search. Directory probes of Cargo's conventional target layout
and the upward search for a `go.work` or inherited workspace manifest are not
asked about.

## Captured bytes and coverage

- `current_reads` holds the one read of each changed current path: its bytes,
  `Missing`, `Denied`, or why it could not be read. `current_bytes(path)`
  returns the bytes.
- `base_blobs` holds each base blob read, and `base_tree()` keeps the pinned
  base tree open for later stages.
- `coverage` lists, by stage and scope, what was searched, skipped and
  limited, with a typed reason. Every stage (`Changes`, `Declarations`,
  `References`, `InputReads`, `Dependents`) always reports a `Searched` entry
  for the repository, so an empty result still says what was checked; the
  later stages add one entry per package.

| Reason | Stage | Meaning |
| --- | --- | --- |
| `ReadDenied`, `ReadFailed` | any | a path or source was refused or unreadable |
| `ParseFailed` | `Declarations`, `References` | a source parsed only with recovery |
| `GrammarUnavailable` | `Declarations` | the build omits the language's grammar |
| `ManifestInvalid` | `Changes` | a manifest or lockfile is malformed |
| `DepthTruncated` | `References` | helpers at the depth bound have callers nobody searched |
| `ConfigLimited` | `References` | package configuration limited the resolver |
| `DependencyEdgeLimited` | `Dependents` | a dependency declaration proves no edge; the detail is its code (`optional`, `registry`, …) and pointer |
| `IncompleteSources`, `ProviderNotCaptured` | `Dependents` | a package on a cross-package route was damaged or not captured; the detail is its manifest path |
| `UnsupportedPackage` | `References` | the owner is not a Cargo package (or nothing owns the path), so no search runs |
| `ExportsLimited` | `Declarations` | the package's export view is incomplete |

## Errors

`repository_facts` fails with a `ChangeRequestError` only when the
repository itself cannot be observed: no repository at the root, an
unresolved base, unmerged index entries, or an unreadable index or
configuration. Everything about individual files is reported in the facts.
