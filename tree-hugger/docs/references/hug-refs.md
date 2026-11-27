# `hug refs`

Part of [Scope-Aware References](../references.md).

`hug refs` shows the [occurrence](../references.md#occurrences) evidence
for one declaration: where it is referenced, or which calls it makes, with
each row's confidence. Its own file is read with that file's scope rules;
for Rust, TypeScript, JavaScript and Python, the other files of its
**package** are then searched for uses an import, re-export or module path
proves (see [The package boundary](#the-package-boundary)).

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
and the read in the `static`, which belongs to file-level code:

```text
$ hug refs parse 'src/**'
References to private function parse() -> u32 src/a.rs:1:1
References are resolved within the declaration's package: its own file by file-local lookup, and the package's other files by import and path resolution for Rust, TypeScript, JavaScript and Python. A same-named use another file does not prove is never listed.
Directory searched: . (no enclosing package).

Established (Scoped to this declaration)
  src/a.rs#run 5:1
    - Usage parse 6:13
    - Call parse 7:5
  file-level code [1:1–12:1]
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
TypeScript files. A declaration in a language without a package resolver
searches nothing (`0 files searched`).

## What is listed

| Flag | Lists |
|---|---|
| (none) | Incoming `Call` and `Usage` occurrences. |
| `--callers` | Incoming `Call` occurrences only. |
| `--callees` | The `Call` occurrences the declaration's own body owns, whatever their confidence. Calls inside a nested closure belong to the closure, not to the declaration. |

`--callers` and `--callees` cannot be combined.

Incoming rows come in three separate groups:

- **Established**: `Scoped` occurrences in the declaration's own file whose
  target ID is the declaration's.
- **Name-only suggestions**: `NameOnly` occurrences in the declaration's own
  file that list the declaration among their candidates. They are not proven
  to refer to it. An `Unresolved` occurrence with the same name is never
  attached, and selecting by `--id` never makes a suggestion established.
- **Resolved**: uses in the package's other files that a resolver proves
  bind to the declaration, grouped by file and owner. A use the resolver
  cannot prove is never listed here (`hug blast-radius` lists those as
  `name_only`).

For example, with `src/app.ts` exporting `parse` and `src/other.ts`:

```ts
import { parse } from './app';
function main() { parse(); }
```

`hug refs parse --callers` adds:

```text
Resolved (proven from other files of the package)
  other.ts#main 2:1
    - Call parse 2:19
```

Every call site is its own row (two calls on one line are two rows), grouped
under the region that owns it: a declaration by its qualified name, file-level
code as `file-level code [span]`, and an anonymous callable or an initializer
as `code without a declaration owner [span]`. When regions of the file have
`Limited` coverage, the report says how many, since a reference there may be
uncertain and so not established.

`--callees` explains every row without a target ID. For `run` in the
[example on the entry page](../references.md#a-first-look):

```text
$ hug refs 'src/lib.rs#run' --callees 'src/**'
Callees of private function run(path: &str, other: &Parser) -> usize src/lib.rs:7:1
References are resolved within the declaration's package: its own file by file-local lookup, and the package's other files by import and path resolution for Rust, TypeScript, JavaScript and Python. A same-named use another file does not prove is never listed.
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

- the nearest directory above the declaring file with a `Cargo.toml`,
  `package.json` or `pyproject.toml`, whatever directory `hug` runs in and
  whatever the file filters select;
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

## JSON

`--json` writes one envelope. The declaration's file is the first entry in
`files`, followed by each other file of the package with resolved rows (or,
for `--callees`, holding a resolved target); `errors` comes last. For
`src/app.ts` declaring `parse` and `src/other.ts` above:

```json
{"report_schema_version":2,"schema_version":{"major":5,"minor":2},
 "root_dir":"/work/repo",
 "boundary":"References are resolved within the declaration's package: …",
 "selector":{"name":"parse"},"direction":"references",
 "declaration":{"id":"a992…","kind":"Function","identity":{"qualified_name":"src/app.ts#parse"}},
 "scope":{"kind":"directory","name":null,"path":"."},
 "files":[
  {"file":"src/app.ts","language":"TypeScript",
   "completed_capabilities":["declarations","containment","references","occurrences"],
   "occurrences":[{"owner":{"id":"b73a…","name":"run","qualified_name":"src/app.ts#run"},
     "owner_span":{…},"target":{"id":"a992…","name":"parse"},"span":{…},
     "kind":"Call","confidence":"Scoped"}],
   "name_only_suggestions":[],"resolved":[],
   "coverage":[{"owner":{…},"span":{…},"state":"Complete","reasons":[]}],
   "limited_regions":0},
  {"file":"src/other.ts","language":"TypeScript","completed_capabilities":[],
   "occurrences":[],"name_only_suggestions":[],
   "resolved":[{"kind":"Call","written":"parse","span":{…},
     "owner":{"id":"250f…","name":"main","qualified_name":"src/other.ts#main"},"owner_span":{…},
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
  keeps the name as written.
- A `--callees` row whose call a package resolver proves carries
  `resolved_target`: the declaration's `file`, `id`, `qualified_name`,
  `kind`, `span` and the `route` that proved it (empty for a declaration
  of the same file):

  ```json
  "resolved_target":{"file":"src/a.rs","id":"33bb…","qualified_name":"src/a.rs#helper",
    "kind":"Function","span":{…},"route":[{"kind":"import","file":"src/b.rs","span":{…}}]}
  ```

- `resolved` lists the proven uses of another file: `kind` (`Call` or
  `Usage`), `written`, `span`, `owner` (or `null` for code without a
  declaration owner), `owner_span` and `route`, each step a statement
  followed (`import`, `reexport`, `glob` or `module`) with its file and
  span. The declaration's own file always has `resolved: []`.
- `coverage` in a file entry holds the region of every listed row, and for
  `--callees` the declaration's own region; another file's entry has none.
  `limited_regions` (declaration's file, incoming only) counts the file's
  `Limited` regions.
- The top-level `coverage` describes the package search: `files_searched`
  (`0` for a language without a package resolver), `limits` (as in
  [Blast Radius](../blast-radius.md#what-is-not-covered-yet), for example
  `cross_file_resolver_unavailable`), `limited_files`, `inaccessible`
  (`[file, message]` pairs) and `config_limits` (located package
  configuration the resolver could not use).
- A file that cannot be analyzed is listed in `errors` and makes the exit
  status 1. `--json-full`, `--jsonl`, `--format`, `--count`, `--stats` and
  the declaration selectors (`--kind`, `--name`, …) are rejected.

## Related pages

- [Using the `hug` CLI](../cli.md): the other commands and the shared flags.
- [Cache Design](../cache-design.md): what the `--verbose` cache counts mean.
