# Files a Package's Rust Code Reads

Some Rust code reads repository files by a path it writes out: a library
embeds its README with `include_str!`, and a test opens
`tests/fixtures/input.json` under its package or `docs/guide.md` under the
repository root. When such a file changes, the code that reads it should be
rebuilt or re-tested even though no Rust source changed. Tree Hugger finds
these **input reads** from the source alone, says where each one points in
the repository, which declaration holds it, and whether it is part of the
shipped product or of a test.

This page covers which spellings count, how a read resolves to a repository
path, how it is classified, and how the facts are cached. The spellings are
the same ones the repository's CI planner recognizes
(`docs/cicd/test-inputs.md`); the two implementations share no code.

## Finding the reads of a package

`package_input_reads` takes the package's inventory (its sources, read
once), the repository root of the checkout and a cache policy:

```rust
use tree_hugger::change::CachePolicy;
use tree_hugger::package::references::input_reads::{ReadRole, package_input_reads};
use tree_hugger::package::references::{PackageInventory, PackageScope};

let repo = std::path::Path::new("/work/repo");
let scope = PackageScope::discover(&repo.join("pkg"), repo)?;
let inventory = PackageInventory::capture(scope, Default::default())?;
let report = package_input_reads(&inventory, repo, CachePolicy::Disabled);
for read in &report.reads {
    if read.role == ReadRole::TestRead && read.matches("docs/guide.md") {
        println!("{} reads docs/guide.md", read.reader.display());
    }
}
# Ok::<(), Box<dyn std::error::Error>>(())
```

Each `InputRead` holds:

| Field | Meaning |
|---|---|
| `reader` | the file that spells the path |
| `owner` | the innermost declaration around it (in-file qualified name, ID, kind, span, test flags), or `None` |
| `fact` | the spelling: its exact span, the path relative to its anchor, the anchor, embed or read, and whether the file itself marks it as test code |
| `paths` | the repository-relative paths it names, `/`-separated |
| `directory_prefix` | whether it also reads everything below those paths |
| `targets` | the Cargo targets that compile the code, each marked test code or not |
| `role` | what the read means for testing (see [Shipped embeds and test reads](#shipped-embeds-and-test-reads)) |

`InputRead::matches(path)` answers whether a changed repository path is one
the read names. `report.failed` lists the Rust sources that could not be
analyzed, whose reads are therefore unknown.

## Which spellings count

A path counts only when it is written as a string literal in one of these
forms. Each form has an **anchor**, the directory the path is relative to.

| Form | Example | Anchor |
|---|---|---|
| an embed | `include_str!("../README.md")`, `include_bytes!("../logo.png")` | the declaring file's directory |
| an embed under the manifest | `include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/schemas/s.json"))` | the package directory |
| a join onto the package | `manifest_dir!().join("tests/fixtures")`, `Path::new(env!("CARGO_MANIFEST_DIR")).join("x.toml")` | the package directory |
| a join onto the repository | `repo_root().join("docs/guide.md")` (also `repository_root()`, `workspace_root()`) | the repository root |
| a listed path | `const CASES: &[&str] = &["docs/cases/a.md"];` in a file that reads through a root | both (see below) |

Joins may be chained, and `.parent()` climbs one directory:

```rust
let guide = repo_root().join("docs").join("guide.md");          // docs/guide.md
let shared = manifest_dir!().parent().unwrap().join("docs/x.md"); // one level above the package
```

A name bound to a root counts as that root, within the block that binds it:

```rust
#[test]
fn reads_fixtures() {
    let fixtures = manifest_dir!().join("tests/fixtures"); // a read of the directory
    let input = fixtures.join("input.json");               // tests/fixtures/input.json
}
```

A zero-argument function returning `PathBuf` from a root
(`fn docs() -> PathBuf { repo_root().join("docs") }`) counts everywhere in
its file. The forms are recognized inside macro arguments too, so
`assert!(manifest_dir!().join("schemas/v1").exists())` is a read.

A **listed path** is a literal of two or more components (`docs/cases/a.md`,
not `a.md`) anywhere in a file that also reads through a root, such as an
entry in a table of documents a test walks and joins onto a root at run
time. Because such a table may be written from either place, a listed path
names both the repository path and the package path
(`["docs/cases/a.md", "pkg/docs/cases/a.md"]`).

### What does not count

These are left out on purpose:

- **Scratch files.** A join onto anything that is not a root, such as
  `tempdir().path().join(".claude/skills/x/SKILL.md")`, names a file the
  test writes, not one it reads. A name bound to a scratch directory hides
  an outer binding of the same name.
- **Paths built at run time.** `repo_root().join(format!("docs/{name}.md"))`
  names nothing until the program runs.
- **Process launches and working-directory paths.** The first argument of
  `Command::new(…)`, `.arg(…)`, `Path::new(…)` and `PathBuf::from(…)`.
- **Attributes and comments.** `#[path = "…"]` and `#[doc = "…"]` configure
  an item; they are not reads.
- **Byte strings and strings with escapes**, which never name a path here.
- `include!`, which includes Rust source rather than reading data.

A join onto a root that names a single top-level directory
(`repo_root().join("docs")`), or a directory that holds the package itself
(`manifest_dir!().parent()`), is kept as a read of that exact path only, not
of everything below it. Such a directory says nothing about which file is
read, so `docs/guide.md` does not match it.

## How a read resolves

The cached fact holds the path relative to its anchor, never the checkout
location. Resolution happens when the reads are asked for, using the
reader's path and the package directory relative to the repository root:

| Anchor | Fact path | Reader | Package | Resolves to |
|---|---|---|---|---|
| declaring file | `../README.md` | `pkg/src/lib.rs` | `pkg` | `pkg/README.md` |
| package | `tests/fixtures/input.json` | any | `pkg` | `pkg/tests/fixtures/input.json` |
| package | `../docs/shared.md` | any | `pkg` | `docs/shared.md` |
| repository | `docs/helper.md` | any | any | `docs/helper.md` |

A path that climbs above the repository root names nothing and is dropped.
A join onto a root reads its path and, by whole components, everything below
it: `pkg/tests/fixtures` matches `pkg/tests/fixtures/deep/x.json` but not
`pkg/tests/fixtures-old/x.json`.

## Shipped embeds and test reads

Each read is placed in the Cargo targets that compile its code, using the
same module routes as [test placement in Blast Radius](./blast-radius.md).
Code is **test code** in a target when the target is an integration test
(`tests/`), when its module route passes through a `mod` declared with
`#[cfg(test)]`, or when the file itself puts it under `#[cfg(test)]` or in a
test function.

```mermaid
flowchart TD
    R[read] --> E{embed in a library,<br/>proc-macro or binary,<br/>outside test code?}
    E -- yes --> SE[ShippedEmbed]
    E -- no --> T{test code in<br/>some target?}
    T -- yes --> TR[TestRead]
    T -- no --> P{any target?}
    P -- yes --> NT[NonTestRead]
    P -- no --> U["Unplaced(reason)"]
```

| Role | Meaning | Example |
|---|---|---|
| `ShippedEmbed` | the file is compiled into the product: a change to it is a change to the package | `pub const GUIDE: &str = include_str!("../README.md");` in `src/lib.rs` |
| `TestRead` | test code reads or embeds the file | a join in `tests/reads.rs`, or in `mod tests` under `#[cfg(test)]` |
| `NonTestRead` | only non-test code of a library or binary reads it, or only an example or benchmark compiles it | `manifest_dir!().join("config/default.toml")` in a library function |
| `Unplaced(reason)` | no target is known for the code; the reason is one of the [unplaced reasons](./blast-radius.md) (`no_cargo_package`, `no_crate_root`, …) | a file no crate root reaches |

**An embed that may ship.** `InputRead::may_ship` is `true` for an embed
outside test code that is not a `ShippedEmbed`, when a library, proc-macro or
binary may compile its file but the module route could not be proved:

| Route to the file | `may_ship` |
|---|---|
| `#[cfg_attr(unix, path = "unix.rs")] mod page;`: the path depends on a condition | `true` for `unix.rs`, even when a test target also loads it |
| `mod page;` with both `page.rs` and `page/mod.rs` present | `true` for both |
| no module names the file, but an item macro of the package could generate one that does | `true` |
| no module names the file, and nothing could generate one | `false` |
| the conditional module is under `#[cfg(test)]` | `false` |

The role stays what the proven routes give (`Unplaced` or `TestRead`), so
check `may_ship` as well before treating a changed file as no part of the
product.

A `NonTestRead` in a helper may still be reached by a test that calls the
helper. The owner (`owner.is_runnable_test`, `owner.is_test`) says whether
the read sits in a test itself. `package_input_reads` does not follow
callers; [Repository Facts](./repository-facts.md#readers-of-changed-paths)
does, as described next.

## From a changed file to the tests that read it

When a repository report matches a changed path against the reads
(`InputRead::matches`), it follows each read to tests:

```mermaid
flowchart TD
    read["read matching a changed path"] --> owner{"in a declaration?"}
    owner -- "a test" --> self["that test, distance 0"]
    owner -- "a helper or constant" --> walk["callers followed to tests<br/>(same depth and evidence rules<br/>as a changed declaration)"]
    owner -- no --> none["no test to follow"]
    self --> lead{"a proved test target<br/>with no test narrowed?"}
    walk --> lead
    none --> lead
    lead -- yes --> binary["whole-binary lead:<br/>run every test of that target"]
```

- **Helpers are followed.** `fn load() -> String { read(manifest_dir!().join("tests/fixtures/sample.txt")) }`
  called by `#[test] fn reads_sample()` puts `reads_sample` on the read at
  distance 1, with the call as its witness. A test that reads the file
  itself is at distance 0.
- **Whole-binary leads.** When the read's code is test code of a target the
  placement proves (an integration test file, or a `#[cfg(test)]` module of
  a library or binary) and no test in that target could be narrowed, the
  report proposes the whole target, with a nextest filterset such as
  `package(=kernel) & kind(test) & binary(=leads)`. For example,
  `const DATA: &str = include_str!("data/lead.txt");` in `tests/leads.rs`
  that no test uses gives that lead. A read with no proved target stays
  unplaced.
- **Role.** A read reached by a test, or with a whole-binary lead, is
  reported as `TestRead`; a `ShippedEmbed` stays one.
- **Deleted files.** A read of a path the working tree no longer has is
  looked up in the current sources first (a reader that still names it),
  then in the base commit's sources of the package that owned the path. A
  base reader is placed through the same declaration in the working tree
  when exactly one declaration there has its name. When none has, it is
  reported with `reader_removed` and no test; when several `#[cfg]` variants
  have, with neither.

## Reading the facts of one file

The per-file facts are an analysis capability, so any query can ask for
them, from the cache or not:

```rust
use tree_hugger::{Capability, SourceFile, SymbolQuery};

let query = SymbolQuery::new().capabilities([Capability::InputReads]);
let index = SourceFile::read("tests/reads.rs")?.query(&query)?.index;
for fact in index.input_reads.expect("computed under the capability") {
    println!("{}:{} {:?} {}", fact.span.start.line, fact.span.start.column, fact.anchor, fact.path);
}
# Ok::<(), tree_hugger::TreeHuggerError>(())
```

`index.input_reads` is `None` when the capability was not requested, and an
empty list for a file in another language. The facts cover the whole file
whatever kinds the query selects, and are never part of the serialized
index (`SymbolQuery::complete_index()` leaves the capability out).

## Caching

The facts are stored in the analysis's `InputReads` section
([Cache Key and Database Layout](./cache-design/entry-format.md#sections)).
Because they hold only anchor-relative paths, the analysis of a file in one
checkout serves every other checkout of the same bytes: the second checkout
reads the stored facts without parsing, and only the resolution to
repository paths differs.

The section also stores an **input reads revision**. A section made by an
earlier revision of the extraction is refused and recomputed, so a change to
which spellings count never serves stale facts.

## Limits

- Only Rust sources are read. Other languages always have an empty list.
- A path assembled at run time, or a root under any other helper name, is
  not seen. Bind it in the same file (`let root = repo_root();`) or write the
  full literal.
- Whether a read is reached from a test through a helper is not decided
  by `package_input_reads`; [Repository Facts](./repository-facts.md#readers-of-changed-paths)
  decides it.
