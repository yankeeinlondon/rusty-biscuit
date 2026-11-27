# Blast Radius: Changed Declarations and What Depends on Them

`hug blast-radius` answers the question a reviewer asks first: "what did
this change touch, and what else might it break?" It compares your package
with a Git base, lists every declaration that was added, removed or
modified, and, for each one, the declarations and code regions in the same
package that refer to it.

```text
$ hug --plain blast-radius
Base: HEAD at 4def73f
Scope: package demo (.); references from other packages are not searched.

Modified (signature)
  public function parse(text: &str, strict: bool) -> usize  src/parse.rs:1:1
    established
      - src/parse.rs#run 5:1 — Call parse 6:5
    resolved
      - src/cli.rs#main 3:1 — Call parse 4:5

1 change (1 declaration, 0 file-level); 2 dependents listed, 3 files searched.
```

Here the signature of `parse` changed. `run`, in the same file, calls it,
and the file's scope rules prove that call names this `parse`
(`established`). `main` in `src/cli.rs` imports it with
`use crate::parse::parse;` and calls it; the package's import resolution
proves that call names this `parse` too (`resolved`). Each dependent shows
its file and owning declaration (`src/parse.rs#run`), where that
declaration starts, and each piece of evidence (`Call parse 6:5`).

Use it:

- **before you commit or push**, to see which callers a signature change
  reaches;
- **when reviewing a branch** (`--base default`), to read the changes
  together with the code they affect;
- **from scripts and agents** (`--json`, `--jsonl`, `--count`), for example
  to decide which tests or files deserve a closer look.

```bash
hug blast-radius                                    # uncommitted changes and their dependents
hug blast-radius --base default                     # this branch's work against the remote's default branch
hug blast-radius --base main --change modified --class signature   # only signature edits since main
hug blast-radius --base upstream 'src/**' --json    # changes under src/, as one JSON document
hug blast-radius --no-dependents --count            # how many changes, without searching
```

Tree Hugger works from syntax alone. It never compiles your code or infers
types, so a dependent is never claimed with more certainty than the source
proves. [What is not covered yet](#what-is-not-covered-yet) lists the known
gaps.

## How a report is built

```mermaid
flowchart TD
    A[Invocation directory] --> S[Decide the scope: nearest package, else the directory]
    S --> G[Pin the Git base and read both sides of each changed source]
    G --> X[Git, base or manifest failure: stderr, exit 1, empty stdout]
    G --> C[Compare declarations: added, removed, modified]
    C --> F[Apply file, change, class and declaration filters]
    F --> Q{Search dependents?}
    Q -- "--no-dependents, --count, nothing selected, formatting only" --> O[Write the report]
    Q -- yes --> P[Capture every eligible source of the scope once]
    P --> R[Build the package resolvers: modules, imports, re-exports, configuration]
    R --> D[Find established, resolved and name-only dependents]
    D --> B{A removal searched?}
    B -- yes --> H[Rebuild the base package from the pinned tree and trace surviving uses]
    B -- no --> E
    H --> E{--depth above 1?}
    E -- yes --> W[Follow proven dependents breadth first]
    E -- no --> O
    W --> O
```

1. **Scope.** The command works on one package: the nearest one enclosing
   the directory you run it from. See [The scope](#the-scope).
2. **Comparison.** Git is read once and pinned. Each changed source of the
   scope is read from disk (the current side) and from the base commit, and
   their declarations are compared. This is the same comparison as
   `hug functions --changed`, described in
   [Changed declarations](./symbol-reports/changed-files.md#changed-declarations).
3. **Filters.** Your filters decide which changes are reported. They never
   narrow the files searched for dependents.
4. **Dependent search.** When there is something to search for, every
   eligible source of the scope is read once, and those exact bytes answer
   every lookup in the report. For Rust, TypeScript, JavaScript and Python
   a package resolver follows imports, written paths, re-exports and
   written receiver types across files; see [Tiers](#tiers).
5. **Removed declarations.** When a searched change is a removal, the base
   package is rebuilt from the pinned base commit and each surviving use is
   looked up there; see [Dangling uses](#dangling-uses-of-a-removed-declaration).
6. **Depth.** With `--depth N`, proven dependents are followed further,
   up to `N` steps; see [Following dependents further](#following-dependents-further).
7. **Output.** One listing, JSON document, JSON Lines stream or count.

## Choosing a base

The base is the commit your work is compared against. `--base` takes the
same values as `--changed` and `--changed-files`; write it with a space or
with `=` (`--base main`, `--base=main`).

| Base | Compares against | Use it for |
| --- | --- | --- |
| omitted, or `head` | `HEAD` | uncommitted changes only (staged, unstaged and nonignored untracked) |
| `upstream` | the merge base of `HEAD` and the branch's upstream | a branch's work before you push it |
| `default` | the merge base of `HEAD` and `origin/HEAD`'s target | a branch's work against the remote's default branch |
| any local branch, tag or commit | that commit, compared directly | anything else |

A *merge base* is the commit where your branch forked, so commits that
landed on the other branch afterwards are not reported as your changes.
Nothing is fetched. Keywords are lowercase: `HEAD` in capitals is an
ordinary Git ref. The full rules and every failure case are in
[Choosing the base](./symbol-reports/changed-files.md#choosing-the-base).

A base that cannot be resolved stops the run before anything is written:

```text
$ hug blast-radius --base nope
error: --base=nope failed: reference 'nope' does not resolve to any object in /repo
```

## The scope

The scope is the set of files whose changes are reported and whose code is
searched for dependents. It is chosen from the directory you run `hug` in:

- **A package.** Walking up from that directory, but never above the Git
  checkout's root, the first directory with a package manifest is the scope.
  `Cargo.toml` and `package.json` are read strictly: a workspace-only
  manifest (a Cargo `[workspace]` without `[package]`, for example) is
  skipped, and a malformed one stops the run. Other manifests (`go.mod`,
  `pyproject.toml`, `setup.py`, `pom.xml`, `build.gradle`,
  `build.gradle.kts`, `composer.json`) count by their presence. The package
  name is the manifest's declared name, else the directory's name.
- **A directory.** With no package on the way up, the scope is the
  directory you ran `hug` in.

Inside the scope, two kinds of directory are left out of both the changes
and the dependent search:

- a **nested package**: any directory below the scope root that holds one of
  the manifests above (a workspace root included);
- an **independent checkout**: any directory with a `.git` entry, such as a
  submodule or a cloned repository.

For example, run from `app/src/` in this checkout:

```text
repo/
├── app/
│   ├── Cargo.toml          ← the scope: package "app" (app)
│   ├── src/                ← changes and dependents
│   ├── tests/              ← changes and dependents (tests are searched too)
│   ├── vendor/other/
│   │   └── Cargo.toml      ← nested package: left out
│   └── third_party/lib/
│       └── .git            ← independent checkout: left out
└── tools/                  ← outside the scope
```

The listing names the scope on its second line:

```text
Scope: package app (app); references from other packages are not searched.
Scope: directory scripts (no enclosing package); references from outside it are not searched.
```

A malformed manifest on the way up is a request failure: the run exits `1`,
writes nothing to stdout, and the error names the manifest and the line.

## Choosing which changes are reported

With no filters, every added, removed and modified declaration of the scope
is reported, plus a **file-level** entry for each file with changes outside
every declaration (an edited `use` line, a top-level statement, a moved
file). Local declarations (nested functions, local variables) are never
entries.

| Filter | Keeps |
| --- | --- |
| `FILTER...`, `--file`, `--exclude-files`, `--language` | changes in the files they select, as for `hug symbols` |
| `--change added\|removed\|modified` (repeatable) | only those kinds of symbol change; file-level entries are dropped |
| `--class signature\|body\|docs\|formatting` (repeatable) | only modified declarations with one of those classes |
| declaration selectors (`--name`, `--kind`, `--scope`, `--visibility`, `--in`, `--exported`, `--exclude-symbols`, `--exclude-tests`, `--tests-only`, `--undocumented`, `--deprecated`, `--async`, `--returns`, `--param-type`, `--min-params`, positional name filters) | only declarations they select; file-level entries are dropped |
| `--include formatting-changes` | adds edits that change only whitespace or ordinary comments |

The classes are the ones `--changed` reports: `signature` (the header:
parameters, return type, visibility and the like), `body` (the
implementation) and `docs` (attached documentation). `formatting` is an
edit that changes only layout or ordinary comments. Formatting-only edits
are left out unless you ask for them with `--include formatting-changes`,
and `--class formatting` needs that include. A formatting-only change is
listed without dependents, because it cannot change behavior.

Some rules that are easy to miss:

- **A removed declaration is matched on its base side**: its path in the
  base commit and its base record. An added or modified one is matched on
  its current path and record. `hug blast-radius --kind function src/parse.rs`
  after deleting `src/parse.rs` reports each removed function.
- **Any declaration selector drops file-level entries**, even one that
  matches nothing. So does `--change`. `--class` keeps a file-level entry
  only for `--class formatting` on a file whose change is formatting-only.
- **Filters never narrow the search.** `hug blast-radius 'src/parse.rs'`
  reports only the changes in `src/parse.rs`, but its dependents are still
  found anywhere in the scope, in every related language, tests included.

## Dependents

A **dependent** is a place in the scope whose code refers to a changed
declaration. It is the innermost item or member that owns the reference:

```rust
pub fn outer() {
    let total = parse("q");             // dependent: outer
    fn inner() { parse("z"); }          // dependent: outer::inner
    let check = |s: &str| parse(s) > 0; // dependent: the closure's region
}
```

A reference inside a local declaration, such as the initializer of
`let total`, rolls up to the item or member that encloses it (`outer`). A
nested Rust `fn` is an item of its own, so it is its own dependent
(`outer::inner`). Code with no declaration owner, such as a top-level
statement, an initializer outside any declaration or an anonymous callable
like the closure, is reported as its region, with the region's range:

```text
      - src/lib.rs code without a declaration owner [4:17–4:39] — Call parse 4:27
      - src/main.ts code without a declaration owner [1:1–4:1] — Call parse 3:1
```

### Tiers

Each dependent has a **tier**: how strongly its evidence ties it to the
changed declaration. Tiers are listed strongest first.

| Tier | Meaning | Example |
| --- | --- | --- |
| `established` | the file's own scope rules, or the package resolver, bind the reference to the declaration, in the declaration's own file | `run` calling `parse` in `src/parse.rs` |
| `resolved` | the package resolver proves that an import, a written path or a written receiver type binds the reference to the declaration from another file | `use crate::parse::parse;` then `parse()` in `src/cli.rs` |
| `name_only` | the same name, after normalizing it the way the language compares names, but not proven | `parse()` where two glob imports (`use a::*; use b::*;`) both bring a `parse` |

A `name_only` dependent is a lead to check, not a fact. A tier describes
the source-level binding, not which code runs: a call through an interface
method is `resolved` to the interface's declaration even though another
implementation may run.

The package resolvers cover Rust, TypeScript, JavaScript and Python. Each
one proves a binding only when the language's rules allow exactly one;
anything it cannot prove stays `name_only` and says why (see
[Evidence](#evidence)). The forms each one proves, and the forms it reports
as limited, are listed in
[Language Support](./references/language-support.md#package-resolution). In
the other languages a reference from another file is at best `name_only`.

### Evidence

Each dependent carries one or more pieces of **evidence**, in source order:

| Kind | Written as | Example |
| --- | --- | --- |
| `call` | a call of the declaration | `parse("x")` |
| `usage` | any other use of the name | `let f = parse;` |
| `extends` | a base class or base interface in a type's header | `class B extends A {}` |
| `implements` | an implemented interface | `class C implements Shape {}` |

The evidence keeps the reference as it is written, for example
`demo::parse::parse` or `p.norm`. A relation and an occurrence at the same
place (the `A` in `class B extends A`) count once, as the relation.

Two more fields explain a site:

- **`route`** (resolved and dangling evidence): the imports, re-exports and
  glob imports the resolver followed, in order, each with its file and
  position. For `use crate::geo::*;` reaching `pub use point::Point;`, the
  route is a `glob` step in the importing file and a `reexport` step in
  `src/geo/mod.rs`.
- **`limit`** (name-only evidence): why the resolver could not prove the
  site, as a stable code such as `ambiguous_binding` (two glob imports
  bring the name), `unwritten_receiver_type` (`make().x`, whose receiver's
  type is not written), `multiple_member_candidates` (several trait impls
  declare the method) or `outside_scope`. The codes are listed in
  [Language Support](./references/language-support.md#resolution-limits).

An import that renames the declaration is followed. After
`use crate::parse::parse as p;` (Rust) or `import { parse as p } from "./parse"`
(TypeScript), each use of `p` in that file is evidence written as `p`. A
re-export under another name is followed too: after
`export { add as plus } from "./math"`, a use `m.plus()` is a dependent of
`add`.

### Member uses

A use of a field or method through a value (`p.x`, `p.norm()`) names the
member only through the value's type. Tree Hugger does not infer types, but
it reads a type that is **written**:

```rust
pub fn area(p: &Point) -> f64 {   // `p` has a written type
    p.x * p.y                     // resolved: Point::x, Point::y
}
pub fn later() -> f64 {
    let q = make();               // no written type
    q.x                           // name_only (unwritten_receiver_type)
}
```

`self`/`this` in a method, a parameter or local with a written type, a
struct literal or a constructor whose declared return type is the type
itself, and a chain of declared field types (`a.b.x`) are all read. Rust
field reads and writes, struct-literal fields and struct-pattern fields are
evidence too. Everything else, such as a call chain or an unannotated
local, stays `name_only`, and a changed method, field or property says so
in one line.

### Which languages are searched

A declaration's dependents are searched in files of its own language and of
any language that shares declarations with it: JavaScript and TypeScript, C
and C++, Bash and Zsh. A Rust change is never searched for in a Python file.

### What is excluded

A same-named reference is dropped when the source proves it means something
else:

| Excluded | Example, for a changed free function `parse` |
| --- | --- |
| the file binds the name to another declaration, or to a local binding | `let parse = 3; let _ = parse;` and `fn parse() {}` nested in a body |
| the package resolver proves the reference binds to another declaration, or to nothing in the package | `use other_mod::parse;` naming a different `parse`; `std::fs::read` for a changed `read` |
| an import in the declaration's own file (it names something elsewhere) | `use other::parse;` in `src/parse.rs` |
| a call, when the declaration is a module, namespace, interface or trait | `Shape()` for a changed `trait Shape` |
| an explicit uppercase `Type::` qualifier naming another type | `Other::parse("q")` |
| a module-path segment that only qualifies a longer path | the `parse` in `demo::parse::parse()` is the module, not the function |
| in Rust, C and C++, a method-call form for a free function | `p.parse()`, `p->parse()` |

In a language without a package resolver, a lowercase qualifier is a
module path that may lead to the declaration, so `other::parse("m")` is kept
as `name_only`; in Rust the resolver follows the path, and a first segment
that names nothing in the package (another crate, `std`) excludes it. In the
declaration's own file, a
reference the scope rules leave unproven counts only when the file's lookup
lists this declaration among its candidates.

## How many name-only dependents are listed

A common name can match dozens of unrelated places. Name-only dependents are
listed when they span **at most five files**. Above that, the listing prints
one count line instead:

```text
Modified (signature)
  public function parse(text: &str, strict: bool, limit: usize) -> usize  src/parse.rs:1:1
    established
      - src/parse.rs#run 5:1 — Call parse 6:5
    name_only: 7 occurrences in 7 files (list with --include name-only)
```

`--include name-only` lists them all. JSON always carries the counts, as
`name_only_counts`, for every declaration that was searched, and says
whether they are listed (`name_only_listed`). `established` dependents are
always listed.

## Dangling uses of a removed declaration

A removed declaration has no current target, so a use that survives it is
the most likely breakage. When a searched change is a removal, the base
package is rebuilt from the pinned base commit (its files, modules,
configuration and re-exports) and each surviving use is looked up twice:

```mermaid
flowchart LR
    U[A current use of the removed name] --> C{Current lookup}
    C -- binds something --> X[Not a dependent: a replacement binds it]
    C -- limited --> N[name_only]
    C -- binds nothing --> B{Lookup in the base package}
    B -- binds the removed declaration --> D[dangling]
    B -- limited --> N
    B -- anything else --> X
```

A use is **dangling** when nothing binds it now and its written import or
path bound uniquely to the removed declaration in the base package. This
holds when the declaring file, a module on the way, or a re-export the use
went through was deleted or moved too. A dangling dependent keeps its tier
(`established` for a use in the declaration's old file, `resolved` for
another file) and is marked:

```text
Removed
  public function parse(text: &str) -> usize  src/parse.rs (base 1:1)
    resolved
      - src/cli.rs#main 3:1 dangling — Call parse 4:5
```

A use in a file the base package did not have is never dangling, and a use
a replacement now binds is not a dependent at all. The base package is read
only when a removal is searched: no base work runs for `--count`,
`--no-dependents`, or a selection without removals. JSON marks the
dependent with `"dangling": true`.

## Following dependents further

`--depth N` follows dependents of dependents, up to `N` steps; the default
is `1`. Only proven edges (`established` and `resolved`) are followed, and
the walk is breadth first, so each owner appears once, at its shortest
distance:

```text
$ hug --plain blast-radius --depth 2
Modified (signature)
  public function root(n: u32, _strict: bool) -> u32  src/a.rs:1:1
    established
      - src/a.rs#root 1:1 — Call root 2:28
      - src/a.rs#first 5:1 — Call root 6:5, Call root 6:15
      - src/a.rs#second 9:1 (2 steps) — Call first 10:5
```

- A dependent's tier is the weakest tier along its path; among equally
  short paths, the strongest of those wins.
- `name_only` evidence is reported only for direct uses and is never
  followed. Code without a declaration owner ends its path.
- A recursive call is reported once, at distance 1, and not followed
  again; cycles end because an owner already reached is never expanded
  twice.
- Owners are compared by file and declaration ID (or file and span for
  code without an owner), and each keeps every distinct site that reaches
  it.

## What is not covered yet

Each searched declaration reports its known gaps as **limits**:

| Limit | Applies to | Meaning |
| --- | --- | --- |
| `cross_file_resolver_unavailable` | declarations in a language without a package resolver (all but Rust, TypeScript, JavaScript and Python) | imports and paths are not resolved, so references from other files are at best `name_only` |
| `member_access_unresolved` | methods, fields and properties | a use through a value is tied to the member only where the value's type is written; the rest are at best `name_only` |
| `resolver_config_limited` | declarations whose resolver met unusable package configuration | see `coverage.config_limits`; uses that depend on that configuration are `name_only` |

The listing states the first limit once, under the scope line, and the
second as one dim line under the member:

```text
Modified (body)
  public method norm(self) -> f64 [in type Point]  src/point.rs:6:5
    Uses through a value (p.member) are tied to this member only where the value's type is written; the rest are name_only.
    (no dependents found)
```

**Package configuration** that a resolver cannot use (a malformed
`tsconfig.json`, an unsupported `extends`, an `exports` form it does not
model) never fails the run. It is listed once, with its file, location and
reason, and every proof that would depend on it is withheld:

```text
Package configuration limited import resolution; uses depending on it are name_only:
  - tsconfig.json:2:14 /extends — extends another configuration, which is not supported
```

Other boundaries:

- **Other packages are not searched.** A caller in a sibling crate or a
  nested package is not a dependent; run the command in that package to see
  its changes.
- **A dependent file that parsed only with recovery** (it has a syntax
  error) contributes no evidence, because its references cannot be trusted.
  It is listed under `limited_files` in JSON and in the listing:

  ```text
  1 file parsed only with recovery; their references were not searched:
    - src/broken.rs
  ```

- **An unreadable file** in the scope is listed under `inaccessible`
  (`… could not be read and were not searched:`). It is not an error, and
  the run still exits `0`.

## Output

Choose at most one of the listing (the default), `--json`, `--jsonl` and
`--count`.

### The listing

The listing starts with the base (the commit abbreviated to seven
characters, with `(merge base with HEAD)` for `upstream` and `default`),
the scope and, when dependents were searched, the cross-file limit. Then
comes one block per change, and a summary line:

```text
File-level
  src/cli.rs  lines 6

Modified (signature)
  public function parse(text: &str, strict: bool, limit: usize) -> usize  src/parse.rs:1:1
    …

Added
  private function more()  tools/a.rs:2:1
    (no dependents found)

3 changes (2 declarations, 1 file-level); 1 dependent listed, 10 files searched.
```

A removed declaration shows its base location, `src/parse.rs (base 1:1)`.
A file-level entry is headed `File-level`, `File-level (formatting)` or
`Moved`. An empty comparison prints `(no changes)`. The listing is styled
and hyperlinked in a terminal and wraps at its width; `--plain` turns off
styles, links and wrapping. File errors go to stderr.

### JSON

`--json` writes one document. The trimmed example below is the report shown
at the top of this page; `record` holds the full
[symbol record](./symbol-records.md) and is elided here:

```json
{
  "report_schema_version": 1,
  "schema_version": { "major": 5, "minor": 2 },
  "root_dir": "/home/me/demo",
  "base": { "requested": "head", "selected_ref": "HEAD",
            "commit_id": "4def73f2c1…", "merge_base": false },
  "scope": { "kind": "package", "name": "demo", "path": "." },
  "coverage": { "dependents_searched": true, "files_searched": 3,
                "limited_files": [], "inaccessible": [], "config_limits": [] },
  "changes": [
    {
      "entry": "symbol",
      "change": "modified",
      "classes": ["signature"],
      "kind": "Function",
      "scope": "Item",
      "name": "parse",
      "qualified_name": "parse",
      "base": { "path": "src/parse.rs", "id": "a73f31…", "span": { … } },
      "current": { "path": "src/parse.rs", "id": "a73f31…", "span": { … } },
      "record": { … },
      "likely_rename": null,
      "coverage": {
        "dependents_searched": true,
        "name_only_counts": { "occurrences": 0, "files": 0 },
        "name_only_listed": true,
        "limits": []
      },
      "dependents": [
        {
          "tier": "established",
          "distance": 1,
          "dangling": false,
          "file": "src/parse.rs",
          "owner": { "id": "0c41d2…", "name": "run", "qualified_name": "run", "kind": "Function" },
          "span": { … },
          "evidence": [ { "kind": "call", "written": "parse", "span": { … } } ]
        },
        {
          "tier": "resolved",
          "distance": 1,
          "dangling": false,
          "file": "src/cli.rs",
          "owner": { "id": "e7e7cb…", "name": "main", "qualified_name": "main", "kind": "Function" },
          "span": { … },
          "evidence": [ { "kind": "call", "written": "parse", "span": { … },
                          "route": [ { "kind": "import", "file": "src/cli.rs", "span": { … } } ] } ]
        }
      ]
    }
  ],
  "errors": []
}
```

- `report_schema_version` is this report's own version, independent of the
  declaration reports' versions; `schema_version` is the symbol-record
  schema.
- `root_dir` is the checkout root. Every other path is relative to it and
  uses `/`. `scope.path` is the scope root relative to it (`.` for the
  root itself); `scope.name` is `null` for a directory scope.
- `base.commit_id` is the full commit ID, `null` for the empty tree of a
  repository with no commit yet.
- A symbol change has `base` and `current` sides (`null` where the
  declaration does not exist). `record` is the current record, or the base
  record for a removal; its qualified name starts with the scope-relative
  path (`src/parse.rs#parse`). `likely_rename` names the other half of a
  probable rename, as for `--changed`.
- `coverage.name_only_counts` and `name_only_listed` are present only when
  the declaration was searched. `owner` is `null` for code without a
  declaration owner. `distance` is `1` for direct dependents and grows
  with `--depth`; `dangling` is `true` for a surviving use of a removed
  declaration.
- An evidence site carries `route` (resolved and dangling evidence, each
  step `{"kind": "import" | "reexport" | "glob" | "module", "file", "span"}`)
  and `limit` (a name-only site the resolver could not prove) only when
  they apply.
- `coverage.config_limits` lists package configuration that limited a
  resolver: `{"file", "pointer", "line", "column", "reason"}`.
- A file-level change is
  `{"entry": "file_level", "base_path", "current_path", "base_ranges",
  "current_ranges", "moved", "formatting"}`.
- `errors` is always last. Each names a `file`, a `kind`
  (`base_unanalyzable` or `current_unanalyzable`) and a `message`.

### JSON Lines and count

`--jsonl` writes one self-contained object per change: the two versions,
`root_dir`, `base`, `scope`, and the change under `change`. An empty
comparison writes nothing, and file errors go to stderr.

`--count` prints the number of entries, symbol and file-level together,
followed by a newline. It never searches dependents, so it is cheap.

### When nothing is searched

The package is not captured at all for `--no-dependents`, for `--count`,
when no change is selected, and when every selected change is
formatting-only. JSON then reports `"dependents_searched": false` and
`"files_searched": 0`, and the listing leaves out the cross-file line and
the "dependents listed" part of the summary.

## Ordering

The output is deterministic: the same inputs give the same bytes, whatever
the number of worker threads and whether the cache is cold, warm or
disabled.

- **Entries** are ordered by file (the current path, else the base path).
  Within a file, symbol changes come in the comparison's order (current
  position for additions and modifications, base position for removals),
  then the file-level entry.
- **Dependents** are ordered by distance, tier (`established`, `resolved`,
  `name_only`), path, the owner's position, then the owner's ID.
- **Evidence** is ordered by position.

## Exit status

| Status | Meaning |
| --- | --- |
| `0` | The report was written, including an empty one and one with `inaccessible` or `limited_files` |
| `1` | A Git, base or manifest failure (nothing on stdout), a changed source that could not be analyzed (the other entries are still written, with errors last in JSON and on stderr otherwise), or stdout could not be written |
| `2` | An argument error: `--json-full`; two output modes; `--class formatting` without `--include formatting-changes`; `--include name-only` or `--depth` with `--count` or `--no-dependents`; a `--depth` that is not a positive integer; an empty `--base=` |

`--count --no-dependents` is allowed. Argument errors are found before any
repository or file is read.

## Cache

The search reads the persistent database (`~/.tree-hugger.db`, or the path
in `TREE_HUGGER_DB`). Each stored analysis keeps an index of the names its
file uses and imports. Those indexes, looked up for the exact bytes the
report captured, tell which files can mention a changed name, and only
those files are decoded. A file the database cannot answer for is analyzed,
which fills its indexes for the next run. With `--no-cache`, every file is
analyzed and judged by the same rule, so the report is identical. See
[The Persistent Symbol Cache](./cache-design.md).

## From Rust

The command is a thin layer over `tree_hugger::blast_radius`:

```rust
use std::collections::BTreeSet;
use std::num::NonZeroUsize;
use std::path::Path;
use tree_hugger::change::CachePolicy;
use tree_hugger::package::checkout::ChangedBase;
use tree_hugger::scanner::SourceSelection;
use tree_hugger::{BlastEntry, BlastRadiusRequest, DependentSearch, SymbolQuery, SymbolScope, blast_radius};

let report = blast_radius(BlastRadiusRequest {
    start: Path::new("."),
    base: ChangedBase::from_token("main"),
    selection: SourceSelection::default(), // its root is replaced by the scope's
    cache: CachePolicy::Disabled,
    query: SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member]),
    has_declaration_selectors: false,
    changes: BTreeSet::new(),
    classes: BTreeSet::new(),
    include_formatting: false,
    dependents: DependentSearch::Search { depth: NonZeroUsize::MIN, include_name_only: false },
})?;
for entry in &report.entries {
    if let BlastEntry::Symbol(symbol) = entry {
        let found = symbol.dependents.as_ref().map_or(0, |found| found.dependents.len());
        println!("{:?} {}: {found} dependents", symbol.change.kind, symbol.change.qualified_name);
    }
}
```

`blast_radius` fails with a `ChangeRequestError` for a request failure and
reports unanalyzable sources in `report.errors`. The search alone is
`tree_hugger::package_references`, over a `PackageInventory` captured from a
`PackageScope` (both in `tree_hugger::package::references`); pass a base
`PackageInventory` (`PackageInventory::capture_base`) to trace removed
declarations, and a `depth` above one to follow dependents further.
[Using the Library](./library.md#blast-radius) has more.

## Related pages

- [Using the `hug` CLI](./cli.md#blast-radius): the option table
- [Changed Files and Changed Declarations](./symbol-reports/changed-files.md):
  bases, eligible files and how declarations are compared
- [Scope-Aware References](./references.md): occurrences and confidence,
  the evidence behind `established` and `name_only`
- [Declared Type Relations](./type-relations.md): the `extends` and
  `implements` lists
