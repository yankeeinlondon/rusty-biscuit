# `hug refs`

Part of [Scope-Aware References](../references.md).

`hug refs` shows the [occurrence](../references.md#occurrences) evidence
for one declaration: where it is referenced, or which calls it makes, with
each row's confidence. Its own file is read with that file's scope rules;
the other files of its **package** are then searched for uses an import,
include, re-export or module path proves (see [The package boundary](#the-package-boundary)).

```sh
hug refs parse 'src/**'                                   # references to `parse`
hug refs 'src/parser.rs#Parser::parse' --callers 'src/**' # incoming calls only
hug refs --id <ID> --callees 'src/**'                     # calls the declaration makes
```

Given this `src/a.rs`:

```rust
fn parse() -> u32 {
    1
}

fn run() -> u32 {
    let f = parse;
    parse() + f()
}

const TOP: u32 = 0;
static LAZY: fn() -> u32 = parse;
```

the first command reports both reads in `run` (the value read and the call)
and the read in the `static`, which belongs to `LAZY`:

```text
$ hug refs parse 'src/**'
References to private function parse() -> u32 src/a.rs:1:1
References are resolved within the declaration's package: its own file by file-local lookup, written types and its own imports, and the package's other files by its language's import, include and path rules. A same-named use another file does not prove is never listed.
Directory searched: . (no enclosing package).

Established (Scoped to this declaration)
  src/a.rs#run 5:1
    - Usage parse 6:13
    - Call parse 7:5
  src/a.rs#LAZY 11:1
    - Usage parse 11:28

1 region of this file has limited coverage; a reference there may be uncertain and is then not listed as established.
```

The limited region is `run`: `f()` calls a value, which is
`indirect_dispatch` (see [Coverage](coverage.md)).

## Selecting the declaration

Give exactly one selector: a name, or `--id <ID>`. The first value after
`refs` is the name, and the rest are file filters (`--id` makes every value
a file filter). Discovery works as for the declaration commands: `.gitignore`,
the default test-data exclusions, `--exclude-files`, `--language` and
`--no-cache` all apply.

| Selector | Matches |
|---|---|
| `parse` | Every declaration named exactly `parse`, of any kind and scope (locals and parameters included). All-lowercase ignores case, so `parse` also matches `Parse`. |
| `Parse` | Only `Parse`: an uppercase letter makes the name case-sensitive. |
| `Parser::parse`, `src/parser.rs#Parser::parse` | The qualified name, with the language's separator; the `file#` prefix is the scan-root-relative path. |
| `--id 3f…` | The record with that ID, compared case-sensitively (IDs come from any `--json` report). |

The selector is checked across every scanned file before anything is
printed. Only the declarations of most files are needed for that, so the
occurrences are analyzed for one file only, the one that declares the match:

```mermaid
flowchart TD
    A[Read every scanned file's declarations, every kind and scope] --> B{How many declarations match?}
    B -->|none| E[Empty report, exit 0]
    B -->|one| O[Analyze that file's occurrences, from the same bytes]
    O --> R[Report from that declaration's file]
    B -->|more than one| X[Error on stderr listing each location and ID, nothing on stdout, exit 1]
```

A name that matches nothing is not an error: the report says so and the
exit status is 0. A name that matches several declarations is:

```text
$ hug refs shared
error: `shared` names 2 declarations; select one with `--id` or a file-prefixed qualified name:
  src/one.ts:1:8  function src/one.ts#shared  f7744c57…
  src/two.ts:1:8  function src/two.ts#shared  ce7fe0fd…
```

### Cost and caching

Selecting costs memory per matching file, not per match: a file declaring
forty same-named methods is kept once, its exact bytes (or, in a one-file
scan, its analysis), and each match adds only what the ambiguity error lists.
A file without a match keeps nothing.

A scan of a single file has nothing to choose between, so it asks for that
file's occurrences straight away and analyzes it once. Each analysis is one
lookup in `--verbose`'s cache counts: a cold `hug refs parse 'src/**'` over
three files, with `parse` declared in one, reports

```text
cache: 0 hits, 1 partial hits, 3 misses; parsed 4 files, 4 definition captures, 0 diagnostics runs
```

(three declaration lookups, then the declaring file's stored analysis
widened to its occurrences), and the same run warm reports `4 hits` and
`parsed 0 files`.

The package search reports its own work on a second line:

```text
package search: 3 files searched; parsed 5 files, 3 definition captures
```

It analyzes, through the same cache, the files of the declaration's
language family and the occurrences of only the files that can mention the
declaration (an import or use of its name), so a scanned file that cannot
keeps only its declarations. The resolvers also parse each file of the
family once per run for the import and module facts they derive, which are
never stored: a warm run still reports `parsed 2 files` here for two
TypeScript files.

## What is listed

| Flag | Lists |
|---|---|
| (none) | Incoming `Call` and `Usage` occurrences. |
| `--callers` | Incoming `Call` occurrences only. |
| `--callees` | The `Call` occurrences the declaration's own body owns, whatever their confidence. Calls inside a nested closure belong to the closure, not to the declaration. |

`--callers` and `--callees` cannot be combined.

Incoming rows come in three separate groups:

- **Established**: `Scoped` occurrences in the declaration's own file whose
  target ID is the declaration's. Each is grouped under the owner the
  package search gives it, which is the owner
  [`hug blast-radius`](../blast-radius.md#dependents) lists for the same
  site: a type written in `struct Same(Box<dyn Tr>)` is a row of `Same`,
  and the `Tr` of `impl Tr for Q` beside `struct Q` a row of `Q`, though
  the occurrence alone records file-level code for both.
- **Name-only suggestions**: `NameOnly` occurrences in the declaration's own
  file that list the declaration among their candidates. They are not proven
  to refer to it. An `Unresolved` occurrence with the same name is never
  attached, and selecting by `--id` never makes a suggestion established.
- **Resolved**: uses that a package resolver proves bind to the
  declaration, grouped by file and owner: any use in the package's other
  files, and a use in the declaration's own file that file-local lookup
  leaves name-only but a written type, path or import proves. In its own file that
  is a Rust, Go, C or C++ [field use](../references.md#field-uses), a
  method call on a receiver whose type is written (`p.norm()` with
  `p: P`), a qualified path the file-local lookup does not bind (Python's
  `A.norm(self)`), a base written in a type's header (Python's
  `class B(A)`), and a use through an import of the declaration (Rust's
  `use super::helper;` in an inline `mod tests`). A proven use is listed
  here instead of among the suggestions, and a site already listed as established is not repeated.
  Every row is where its file writes the reference: for Rust's
  `impl Tr for Q` contributes one row at the written trait name. The
  row keeps the complete trait expression, so `impl Tr<u8> for Q` and
  `impl Tr<u16> for Q` display different text. A proved self type declared
  in the same file owns the row, including through a renamed import. A
  closer block import can change which trait and self type the header
  refers to. An empty impl for a type declared elsewhere still has a row
  for code without a declaration owner. A use written inside a
  declaration with no body is owned by the innermost such declaration: the type in `struct Held(Box<dyn Tr>)` is a
  row of `Held`, and in `struct Named { t: Box<dyn Tr> }` a row of
  `Named::t`. A base written in a type's header is owned by
  that type however the base is spelled: `GeoShape` in
  `class Kid extends GeoShape` after `import { Shape as GeoShape }` is a
  `Usage` row of `src/kid.ts#Kid`, and `--callers` leaves it out. The row
  is at the base's last name (the second `Shape` of `extends Shape.Shape`
  or of `class Kid<T extends Shape> extends Shape`; the constraint is a
  row of its own). A use the
  resolver cannot prove is never
  listed here (`hug blast-radius` lists those as `name_only`).

For example, with `src/app.ts` exporting `parse` and `src/other.ts`:

```ts
import { parse } from './app';
function main() { parse(); }
```

`hug refs parse --callers` adds:

```text
Resolved (proven by package resolution)
  other.ts#main 2:1
    - Call parse 2:19
```

For a Rust field, the field's own file is listed first. With this
`src/lib.rs` in a crate `demo`:

```rust
pub mod other;

pub struct Point {
    pub x: u8,
}

pub fn write(p: &mut Point) {
    p.x = 2;
}
```

and `src/other.rs` reading `p.x` in `far(p: &Point)`:

```text
$ hug refs 'src/lib.rs#Point::x' 'src/**'
References to public field x [in type Point] src/lib.rs:4:5
…
Package searched: demo (.).

Resolved (proven by package resolution)
  src/lib.rs#write 7:1
    - Usage p.x 8:7
  src/other.rs#far 3:1
    - Usage p.x 4:7
```

A field use is never a call, so `--callers` lists none and `--callees`
leaves them out.

A method called through a typed receiver in its own file is proven the
same way, and so it is a caller. With this `src/lib.rs`:

```rust
pub struct P;
impl P {
    pub fn norm(&self) -> u32 {
        1
    }
}
pub fn run(p: P) -> u32 {
    p.norm()
}
```

```text
$ hug refs 'src/lib.rs#P::norm' --callers 'src/**'
…
Resolved (proven by package resolution)
  src/lib.rs#run 7:1
    - Call p.norm 8:7
```

The call is no longer a name-only suggestion, and `--callees` of `run`
names the same method as its `resolved_target`.

Every call site is its own row (two calls on one line are two rows), grouped
under its owner: a declaration by its qualified name, file-level
code as `file-level code [span]`, and an anonymous callable or an initializer
as `code without a declaration owner [span]`. Incoming rows take the owner
the package search gives the site, as `hug blast-radius` does, so a use
inside a declaration with no body is under that declaration; `--callees`
rows are the selected declaration's own calls. When regions of the file have
`Limited` coverage, the report says how many, since a reference there may be
uncertain and so not established.

`--callees` explains every row without a target ID. For `run` in the
[example on the entry page](../references.md#a-first-look):

```text
$ hug refs 'src/lib.rs#run' --callees 'src/**'
Callees of private function run(path: &str, other: &Parser) -> usize src/lib.rs:7:1
References are resolved within the declaration's package: its own file by file-local lookup, written types and its own imports, and the package's other files by its language's import, include and path rules. A same-named use another file does not prove is never listed.
Directory searched: . (no enclosing package).
coverage: limited (indirect_dispatch)

  - Call slurp 8:16 — Scoped to an import (outside this file, no ID)
  - Call slurp(path).unwrap_or_default 8:28 — Unresolved (no binding or same-named declaration in this file)
  - Call parse 9:17
  - Call parse 11:13
  - Call other.parse 11:32 — NameOnly, candidates: src/lib.rs#Parser::parse
```

The two `parse` rows have target IDs, so they carry no explanation: the
first calls `fn parse`, the second the local closure `run::parse`. A row
whose call a package resolver proves names that declaration instead of an
explanation, in this file or another:

```text
  - Call helper 4:5 → src/a.rs#helper
``` The
`--json` row carries the reason as `absent_id`:

| `absent_id` | Text | Meaning |
|---|---|---|
| `import` | Scoped to an import | Bound to the particular import identified by the occurrence's `import_span`: it names something outside the file. A local binding that reuses its name is not an import. |
| `binding_without_record` | Scoped to a binding that is not a declaration record | Bound to a local such as a `for…of` or `catch` binding that has no record. |
| `name_only` | NameOnly, candidates: … | The candidates are suggestions, not a target. |
| `unresolved` | Unresolved | No supported binding and no same-named declaration in the file. |

## The package boundary

Occurrences are resolved within one file (see
[why](../references.md#occurrences-are-file-local-hug-refs-is-package-wide)),
so the declaration's own file supplies the established rows and the
suggestions. The other files come from the declaration's package:

- the nearest directory above the declaring file with a package manifest
  (`Cargo.toml`, `package.json`, `go.mod`, `pyproject.toml`, `pom.xml`,
  `composer.json` and the others listed in
  [The scope](../blast-radius.md#the-scope)), whatever directory `hug` runs
  in and whatever the file filters select;
- without one, the whole checkout (or, outside Git, the scanned directory).

A nested package or checkout below that root is not part of it. Only a use
the resolver proves is listed: in `other.ts` above, the import of `./app`
proves the call, while a file that calls a same-named `parse` it never
imports is not listed at all. Every report states this boundary and the
scope searched, even an empty one:

```text
Package searched: demo (.).
Directory searched: . (no enclosing package).
```

[Package resolution](language-support.md#package-resolution) lists the
forms each language follows.

### What the package search could not use

A Rust call through competing gated and fallback bindings has no package
target annotation. Incoming references and callers include only the
bindings the package proves. An uncertain in-file occurrence can remain
a name-only suggestion. [Rust reference resolution](language-support.md#rust)

Every direction, `--callees` included, ends with what limited the package
search, even when nothing was found. Each list is printed only when it has
entries:

- files of the package's searched languages that parsed only with
  recovery, wherever the damage is;
- package configuration a resolver could not use, located by file, line,
  column and JSON pointer;
- files of the package that could not be read.

With `tsconfig.json` holding `"paths": null` and `src/caller.ts` calling
`serve` through the `@api` alias, the call is not proven and the report
says why:

```text
$ hug refs caller --callees 'src/**'
Callees of public function caller() src/caller.ts:2:8
References are resolved within the declaration's package: …
Package searched: demo (.).
coverage: complete

  - Call serve 2:35 — Scoped to an import (outside this file, no ID)

Package configuration limited import resolution; uses depending on it are name_only:
  - tsconfig.json:1:43 /compilerOptions/paths — must be an object
```

`hug refs serve 'src/**'` prints the same configuration lines after
`(no references)`. The lists are those of
[`hug blast-radius`](../blast-radius.md#the-listing), worded the same way.

## JSON

`--json` writes one envelope. The declaration's file is the first entry in
`files`, followed by each other file of the package with resolved rows (or,
for `--callees`, holding a resolved target); `errors` comes last. For
`src/app.ts` declaring `parse` and `src/other.ts` above:

```json
{"report_schema_version":2,"schema_version":{"major":5,"minor":4},
 "root_dir":"/work/repo",
 "boundary":"References are resolved within the declaration's package: …",
 "selector":{"name":"parse"},"direction":"references",
 "declaration":{"id":"a992…","kind":"Function","identity":{"qualified_name":"src/app.ts#parse"}},
 "scope":{"kind":"directory","name":null,"path":"."},
 "files":[
  {"file":"src/app.ts","language":"TypeScript",
   "completed_capabilities":["declarations","containment","references","occurrences","flags","documentation","imports"],
   "occurrences":[{"owner":{"id":"b73a…","name":"run","qualified_name":"src/app.ts#run",
       "is_test":false,"is_runnable_test":false},
     "owner_span":{…},"target":{"id":"a992…","name":"parse"},"span":{…},
     "kind":"Call","confidence":"Scoped"}],
   "name_only_suggestions":[],"resolved":[],
   "coverage":[{"owner":{…},"span":{…},"state":"Complete","reasons":[]}],
   "limited_regions":0},
  {"file":"src/other.ts","language":"TypeScript","completed_capabilities":[],
   "occurrences":[],"name_only_suggestions":[],
   "resolved":[{"kind":"Call","written":"parse","span":{…},
     "owner":{"id":"250f…","name":"main","qualified_name":"src/other.ts#main",
       "is_test":false,"is_runnable_test":false},"owner_span":{…},
     "route":[{"kind":"import","file":"src/other.ts","span":{…}}]}],
   "coverage":[]}],
 "coverage":{"files_searched":2,"limits":[],"limited_files":[],"inaccessible":[],"config_limits":[]},
 "errors":[]}
```

- `selector` is `{"name": …}` or `{"id": …}`; `direction` is `references`,
  `callers` or `callees`.
- `declaration` is the selected record, trimmed and scan-root-relative like
  `--json` records, or `null` when nothing matched (then `files` is `[]` and
  `scope` and `coverage` are absent).
- `scope` is the package searched, shaped as in
  [`hug blast-radius`](../blast-radius.md#json): `kind` (`package`
  or `directory`), the manifest's `name` or `null`, and its `path` from
  `root_dir`.
- Each row of `occurrences` and `name_only_suggestions` is an
  [occurrence](../references.md#occurrences) of the declaration's own file,
  plus `absent_id` when it has no target ID. Owner and candidate
  `qualified_name`s carry the `file#` prefix, like record names; the target
  keeps the name as written. For a proven same-file relation,
  `target.qualified_name` carries the whole authored target when it adds
  detail to the terminal name. Where the package search gives an incoming
  site another owner than the occurrence records (a use inside a
  declaration with no body, a base in an `impl` header), the row's `owner`
  and `owner_span` are the search's, `owner_span` being that owner's
  declaration span as in `resolved`; `coverage` still lists the region
  the site lies in.
- Every `owner` (of a row in `occurrences`, `name_only_suggestions` or
  `resolved`, and of a region in `coverage`) carries the owning record's
  `is_test` (test-only code) and `is_runnable_test` (a test entry point)
  beside its `id`, `name` and `qualified_name`, as
  [`hug blast-radius`](../blast-radius.md#json) owners do; targets and
  candidates do not. In a Rust file with `#[test] fn local() { helper(); }`
  and `#[cfg(test)] fn fixture() -> u32 { helper() }`, `hug refs helper`
  lists `local` with both `true` and `fixture` with `is_test` alone:

  ```json
  "owner":{"id":"d459…","name":"local","qualified_name":"src/lib.rs#local",
    "is_test":true,"is_runnable_test":true}
  ```

  The top-level `declaration` carries the same computed flags in its
  `visibility`.
- A `--callees` row whose call a package resolver proves carries
  `resolved_target`: the declaration's `file`, `id`, `qualified_name`,
  `kind`, `span` and the `route` that proved it (empty for a declaration
  of the same file):

  ```json
  "resolved_target":{"file":"src/a.rs","id":"33bb…","qualified_name":"src/a.rs#helper",
    "kind":"Function","span":{…},"route":[{"kind":"import","file":"src/b.rs","span":{…}}]}
  ```

  While a source of the call's language in the package cannot be read, it
  might hold a competing declaration, so no target in another file is
  proven and those rows carry no `resolved_target`. A source that parsed
  only with recovery withholds the target of every route through it: the
  selected file itself (an unfinished local after a call may be its
  shadow), a forwarding hop, or the target's file (an unfinished
  duplicate may be the declaration the call binds). In TypeScript,
  JavaScript and Python so does a damaged module the lookup read on the
  way, such as the other branch of an `export *` barrel. Every file of the
  call's language that parsed with recovery is listed under the limited
  files (see
  [Blast Radius](../blast-radius.md#what-is-not-covered-yet) for which routes that is).

- `resolved` lists the proven uses of another file: `kind` (`Call` or
  `Usage`), `written`, `span`, `owner` (or `null` for code without a
  declaration owner), `owner_span` and `route`, each step a statement
  followed (`import`, `reexport`, `glob` or `module`) with its file and
  span, plus `field_access` (`Read`, `Write`, `Initializer` or `Pattern`)
  on a field use. The declaration's own file lists there only the uses
  that a resolver proves and its file-local lookup does not (see
  **Resolved** above); a site already in its `occurrences` is not repeated.
- `coverage` in a file entry holds the region of every listed row, and for
  `--callees` the declaration's own region; another file's entry has none.
  `limited_regions` (declaration's file, incoming only) counts the file's
  `Limited` regions.
- The top-level `coverage` describes the package search: `files_searched`,
  `limits` (as in
  [Blast Radius](../blast-radius.md#what-is-not-covered-yet), for example
  `member_access_unresolved`), `limited_files` (`{"file", "reasons"}`),
  `inaccessible` (`{"file", "message"}`) and `config_limits`
  (`{"file", "pointer", "line", "column", "reason"}`, package configuration
  the resolver could not use), shaped as in `hug blast-radius`. Every
  direction fills it: for `--callees`, `limits` holds
  `resolver_config_limited` when the file's resolver reported a
  configuration limit, and `limited_files` and `inaccessible` list the
  package's sources the target lookup could not fully use. An unreadable
  file is both in `errors` (when the scan selected it) and in
  `inaccessible`.
- A file that cannot be analyzed is listed in `errors` and makes the exit
  status 1. `--json-full`, `--jsonl`, `--format`, `--count`, `--stats` and
  the declaration selectors (`--kind`, `--name`, …) are rejected.

## Related pages

- [Using the `hug` CLI](../cli.md): the other commands and the shared flags.
- [Cache Design](../cache-design.md): what the `--verbose` cache counts mean.
