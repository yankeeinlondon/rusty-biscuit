# Blast Radius: Changed Declarations and What Depends on Them

`hug blast-radius` answers the question a reviewer asks first: "what did
this change touch, and what else might it break?" It compares your package
with a Git base, lists every declaration that was added, removed or
modified, and, for each one, the declarations and code regions in the same
package that refer to it. For Rust, it also lists the tests those references
lead to, each with a [nextest](https://nexte.st/) filter that runs it.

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
    Tests (depth 1)
      (no tests found)
      Limits: 2 helpers at the depth bound not expanded.

1 change (1 declaration, 0 file-level); 2 dependents listed, 3 files searched.
```

Here the signature of `parse` changed. `run`, in the same file, calls it,
and the file's scope rules prove that call names this `parse`
(`established`). `main` in `src/cli.rs` imports it with
`use crate::parse::parse;` and calls it; the package's import resolution
proves that call names this `parse` too (`resolved`). Each dependent shows
its file and owning declaration (`src/parse.rs#run`), where that
declaration starts, and each piece of evidence (`Call parse 6:5`). Neither
`run` nor `main` is a test, and the search stopped at them, so the `Tests`
block finds none and says so; `--depth 2` would follow their callers to the
tests ([Tests a change reaches](#tests-a-change-reaches)).

Use it:

- **before you commit or push**, to see which callers a signature change
  reaches;
- **when reviewing a branch** (`--base default`), to read the changes
  together with the code they affect;
- **from scripts and agents** (`--json`, `--jsonl`, `--count`), for example
  to decide which files deserve a closer look, or to run just the tests a
  change reaches ([Tests a change reaches](#tests-a-change-reaches)).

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

For a report over a whole checkout rather than one package, run
`claudine blast-radius` (see `claudine/docs/topics/blast-radius.md`). It
compares every changed file, including documents, manifests and files
whose grammar this build leaves out (see
[Grammar Tiers](./grammar-tiers.md)), searches every package of the
checkout, proposes test runs in three brackets, lists the documents that
may need an edit, and records for each stage which scopes it searched in
full and which it could not. The facts behind it are described in
[Repository Facts](./repository-facts.md).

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
    E -- no --> T
    W --> T[Follow references to runnable tests and place them in Cargo targets]
    T --> O
```

1. **Scope.** The command works on one package: the nearest one enclosing
   the directory you run it from. See [The scope](#the-scope).
2. **Comparison.** Git is read once and pinned. Each changed source of the
   scope is read from disk (the current side) and from the base commit, and
   their declarations are compared. A changed path in a nested package or
   another checkout is set aside before either side is read. This is the
   same comparison as
   `hug functions --changed`, described in
   [Changed declarations](./symbol-reports/changed-files.md#changed-declarations).
3. **Filters.** Your filters decide which changes are reported. They never
   narrow the files searched for dependents.
4. **Dependent search.** When there is something to search for, every
   eligible source of the scope is read once, and those exact bytes answer
   every lookup in the report. A changed source is not read a second time:
   the search takes the bytes the comparison read, exactly as they are on
   disk, even when the comparison reported nothing for that file (an edit
   that was only staged, a comment-only edit, a file your filters leave
   out, or a file that could not be compared). A file the comparison could
   not read is listed as [unreadable](#what-is-not-covered-yet) with the same
   reason, without a second attempt. A file that is both a source and the
   package's configuration (`Package.swift`) is read once too: the Swift
   resolver interprets the same bytes the search analyzes, so both see one
   version of it, and a manifest that is not UTF-8 still limits the
   resolver's proof. Configuration that is not a source of the scope (a
   `package.json`, or a `Package.swift` your ignore files leave out) is
   read once on its own. A package resolver for the declaration's
   language follows imports, includes, written paths, re-exports and
   written receiver types across files; see [Tiers](#tiers).
5. **Removed declarations.** When a searched change is a removal, the base
   package is rebuilt from the pinned base commit (reusing the base files the
   comparison already read) and each surviving use is
   looked up there. Each Cargo snapshot selects its own crate roots, build
   script, and editions. For example, adding a custom `[[bin]]` path can
   leave the old file on disk and remove its crate entry. A call in that
   file needs a supported current module route and a proven pinned binding
   to qualify as dangling. A switch from Rust 2018 to 2021 can also make
   the implicit `TryInto` trait available with identical caller bytes. See
   [Dangling uses](#dangling-uses-of-a-removed-declaration).
6. **Depth.** With `--depth N`, proven dependents are followed further,
   up to `N` steps; see [Following dependents further](#following-dependents-further).
7. **Tests.** The same references are followed, within the same depth, to
   the runnable tests they reach, and each test is named for nextest; see
   [Tests a change reaches](#tests-a-change-reaches).
8. **Output.** One listing, JSON document, JSON Lines stream or count.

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
  `build.gradle.kts`, `composer.json`, `Package.swift`) count by their
  presence, which is checked without reading them; `setup.py` and
  `Package.swift` are also sources, read only when the comparison or the
  dependent search needs them. A Swift manifest the Swift resolver cannot follow still makes
  its directory the package, and only limits that resolver's proof. The
  package name is the manifest's declared name, else the directory's name.
- **A directory.** With no package on the way up, the scope is the
  directory you ran `hug` in.

Inside the scope, two kinds of directory are left out of both the changes
and the dependent search:

- a **nested package**: any directory below the scope root that holds one of
  the manifests above (a workspace root included);
- an **independent checkout**: any directory with a `.git` entry, such as a
  submodule or a cloned repository.

A deleted file is placed by the directories the base commit held. There, a
manifest or `.git` entry marks its directory by its name alone, so its
contents are never read: `nested/Cargo.toml` excludes a deleted
`nested/src/lib.rs` even when Git can no longer read that manifest's
contents. A base directory that Git cannot read stops the run as a Git
failure (exit 1, nothing on stdout). It is never treated as having no
nested package, because that would add another package's removals to this
report.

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
- **Each side is a test by its own tree's layout.** A Rust file in `tests/`
  is test code when a `Cargo.toml` above it makes `tests/` an
  integration-test directory: the base commit's manifests decide that for a
  removed declaration, today's checkout for an added or modified one. After
  deleting a committed `Cargo.toml` and `tests/old.rs`, `--tests-only` still
  reports the removed declarations of `tests/old.rs`; after deleting
  `tests/old.rs` from a commit with no manifest and adding a `Cargo.toml`,
  `--exclude-tests` reports them.
- **Any declaration selector drops file-level entries**, even one that
  matches nothing. So do `--change` and `--class`: a file-level entry has
  no classes, so even `--class formatting` omits a comment-only edit outside
  every declaration. `--include formatting-changes` alone still lists it.
- **A moved file is recognized before the file filters apply.** A file
  deleted at one path whose exact bytes reappear at exactly one new path is
  one `Moved` file-level entry with both paths, and it changes no
  declaration. A file filter naming either path keeps that entry:
  `hug blast-radius src/parse.rs` after `git mv src/parse.rs src/parsing.rs`
  reports the move, not two removed functions. An edited move is a removal
  and an addition, each kept or dropped by its own path. The new path's
  bytes are compared after Git's line-ending conversion, so moving a file in
  a CRLF checkout of LF commits (`core.autocrlf=true`, `text eol=crlf`) is
  still a move. A moved file with a syntax error is not a move: both paths
  are reported as errors and the run exits `1`, as for any unanalyzable
  change.
- **Moves across the scope's edge are not moves.** Only paths in the scope
  pair: a current path by today's nested packages and checkouts, a base
  path by the ones the base commit held. Moving a file out of a nested
  package into the scope reports its declarations as added; moving one
  from the scope into a nested package reports them as removed. A file in a
  nested package is never read, so its syntax errors are not this report's
  errors and do not change the exit status.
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
(`outer::inner`).

A reference written inside a declaration that has no body is that
declaration's too: the innermost item or member whose declaration encloses
it. A field's or enum variant's type, a property's type annotation, a type
alias's right-hand side, a static's initializer, a bodiless trait or
interface method's signature and a base written in a class header all
belong to the declaration that writes them, so `--depth 2` goes on to its
users:

```rust
pub struct Held(pub Box<dyn Shape>);    // dependent: Held
pub struct Named { pub s: Box<dyn Shape> } // dependent: Named::s
pub enum Choice { One(Box<dyn Shape>) } // dependent: Choice::One
```

A module or namespace body is not such a declaration; code in it is
file-level code. Variables and constants (a Rust `const`, a TypeScript
`const` or `let`, a Go `var` or `const`, a Python assignment) are recorded
at their name alone, so their initializers and annotations are file-level
code as well.

[`hug refs`](references/hug-refs.md) groups its rows under these same
owners, in the declaration's own file as in the package's other files, so
both commands name one owner for each site.

Code with no declaration owner, such as a top-level statement, an `impl`
header, an initializer outside any declaration or an anonymous callable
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

Every supported language has a package resolver. Each one proves a
binding only when the language's rules allow exactly one; anything it
cannot prove stays `name_only` and says why (see [Evidence](#evidence)).
How much each one proves differs: Rust, TypeScript, JavaScript and Python
follow the most forms, while a Bash script, for example, proves a function
only through an earlier `source` of a literal absolute or script-anchored
path. The forms each language proves, with one proven and one limited
example, and the forms it reports as limited, are listed in
[Language Support](./references/language-support.md#package-resolution).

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

A relation stays a relation however its base is spelled. After
`import { Shape as GeoShape } from "./api"`, `class Kid extends GeoShape {}`
is `extends` evidence written `GeoShape`, owned by `Kid`, and so is
`extends Geo.Shape` after `import * as Geo from "./api"`. Because `Kid` is
the owner, `--depth 2` goes on to the users of `Kid`:

```text
- src/kid.ts#Kid 3:8 — Extends GeoShape 3:26
- src/build.ts#build 3:8 (2 steps) — Usage Kid 3:26, Call Kid 4:14
```

A relation sits at the **name of the base it writes**: the last name of the
written path, so the `Shape` in `Shape<string>`, in `Geo.Shape<T>`, in
`Geo /* docs */ . Shape` and in `geo::Shape<Item = u8>`. That name decides
which declaration the clause can be, and its token is the evidence site,
while the evidence keeps the whole clause as written. Another token of the
header spelled the same way is not the relation:

| Header | Evidence for `Shape` |
| --- | --- |
| `class Kid<T extends Shape> extends Shape {}` | `Usage Shape` at the constraint, `Extends Shape` at the base |
| `class Kid extends Shape implements Shape {}` | `Extends Shape` at the first, `Implements Shape` at the second |
| `class Kid extends Shape.Shape {}` (`import * as Shape`) | `Extends Shape.Shape` at the second `Shape` only |
| `template <class T = Shape> class Kid : public Shape {}` | `Usage Shape` (the default), `Extends Shape` |

A generic constraint (`T extends Shape`, `T: Shape`, `T <: Shape`) or a
template default that names the type is an ordinary `usage`. A qualifier
spelled like the type (the namespace `Shape` in `Shape.Shape`, `Shape::Shape`
or `\Shape\Shape`) is evidence only when its own binding is proven to be
the declaration; once the clause's last name is proven to be the
declaration, the qualifier names its namespace, package or module and is
not listed. A clause whose binding cannot be proven keeps its kind and its
site, as `name_only` evidence with the limit: C++'s
`class Kid : public Shape<int> {}` is `Extends Shape<int>` with
`unsupported_form`.

A relation is evidence only where the source writes its base, never at the
name of the declaration that carries it. Rust writes a type's traits apart
from the type, in `impl` blocks, and records the trait on the type and on
each member of the impl (see
[Rust Impls](./type-relations/rust-impls.md)). The evidence is the trait the
impl header writes, once, owned by the type:

```rust
use crate::api::Shape;

pub struct Kid;

impl Shape for Kid {
    fn area(&self) -> u32 { 1 }
}
```

```text
- src/child.rs#Kid 3:1 — Implements Shape 5:6
```

Each positive impl contributes a site at the terminal trait name and keeps
the whole authored trait, including its arguments. For example, the two
sites from `impl Shape<u8> for Kid {}` and `impl Shape<u16> for Kid {}`
display `Shape<u8>` and `Shape<u16>`. The same rule applies to two
instantiations of the self type.

Each header resolves its trait and self type from its own position.
`use self::Kid as Alias;` lets `impl Shape for Alias {}` name the local
`Kid`. An inline module can import that same type with
`use super::Kid as Alias;`. Two modules importing distinct traits named
`Shape` produce separate bindings.

```rust
use crate::api::Shape;
pub struct Kid;
pub mod other { pub struct Kid; }
impl Shape for other::Kid {}   // other::Kid's site
impl Shape for Kid {}          // Kid's site
mod inner {
    use crate::alt::Shape;     // another trait named Shape
    impl Shape for super::Kid {} // Kid's impl, but not of the changed trait
}
```

```text
- src/holder.rs#Kid 2:1 — Implements Shape 5:6
- src/holder.rs#other::Kid 3:17 — Implements Shape 4:6
```

A proved relation owned by `Kid` lets `--depth 2` reach its users. A Swift
`extension Kid: Shape {}` likewise places its relation at `Shape` and
attributes it to `Kid`.

An empty impl or an impl with members keeps the written `implements` site.
The site is ownerless when the self type is a generic parameter, is declared
in another file, or cannot be established. A missing module route can
limit the trait binding while leaving a same-file owner provable by local
lookup. Negative impls can contribute an ordinary trait use. Only positive
impls contribute implementation evidence.

Where a language has no rule of its own for its base lists (Go, Swift and
Scala), the binding proven for the written name is the relation's. A C#
first base whose kind its file cannot tell (`class Solo : GeoShape`)
is listed in the record's `unclassified_bases`, not as a relation, so it is
`usage` evidence.

Two more fields explain a site:

- **`route`** (resolved and dangling evidence): the imports, re-exports and
  glob imports the resolver followed, in order, each with its file and
  position. For `use crate::geo::*;` reaching `pub use point::Point;`, the
  route is a `glob` step in the importing file and a `reexport` step in
  `src/geo/mod.rs`.
- **`field_access`** (field uses only: Rust, Go, C and C++): `read`, `write`
  (`p.x = 1`, `p.x += 1`, `p->x++`), `initializer` (`Point { x: 1 }`, Go
  `Point{X: 1}`) or `pattern` (Rust `let Point { x, .. } = p;`). A changed
  field's `p.x` read and `p.x = 2` write are both `usage` evidence written
  `p.x`; this field tells them apart. Rust literal and pattern fields are
  written `Point { x`, a Go literal key `Point{X`. A called C
  function-pointer field (`o->cb()`) is `call` evidence with no
  `field_access`.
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

In Rust, a surviving re-export into another crate can limit a historical
match with `outside_scope`, even when the call is unchanged. For example,
switching the package's `min` re-export to `std::cmp::min` leaves the
caller valid. Its site cannot be dangling or lead to dependents at the
next distance.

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
resolves each type where it is written. For example, a constructor defined
as `fn make<Kid: Default>() -> Kid` in `impl Kid` returns the type parameter.
A caller's later field and method uses through this result stay
`name_only`. A constructor returning `Self` supplies the impl's type, and
an annotation like `crate::model::Kid` can name a concrete type even within
the scope of a parameter named `Kid`.

Receiver evidence follows the binding visible at the use. In
`let p: New = New { x: p.x };`, the field label belongs to `New` and
the initializer's `p.x` uses the preceding `p`. Later uses of `p.x`
use the new binding. A pattern can also shadow an outer receiver in a
successful branch. When that pattern has no supported written type,
its member uses stay `name_only` in both current and historical lookup.

Rust follows references and identified standard pointers to resolve
fields. For method calls it checks the inherent member's visibility or
the implemented trait's identity in the caller's scope. It also checks
which impl applies to the written type. For example, a method in
`impl Value<u8>` can be proven for `&Value<u8>`, and calls on a written
`&Value<u16>` use their own applicable candidates. With
`struct Packet<const N: usize = 16>`, `impl Packet` applies to
the defaulted type and to `Packet<16>`. A written `Packet<32>`
rules that impl out. Different impls can declare methods with the same
qualified name, so the report follows the specific declaration selected
by lookup.

A feature gate on a module or enclosing block can make its impl available
only in some builds. If a trait method can win when the inherent member
is unavailable, the call stays `name_only`, including when checking a
removed declaration in the pinned base. A field read through
`let v = Value::make(); v.datum` also stays limited when the constructor
selection cannot establish the type of `v`.

For a dot call, Rust also checks for methods that can win before the
borrow or dereference used by the package method. For example,
`p.value` on `Rc<Point>` can prove the field on `Point`, while
`p.clone()` can reach an earlier candidate and stays `name_only` for
`Point::clone`. An external type merely imported as `Rc` supplies no
evidence about the type it contains.
[Supported Rust receiver forms](references/language-support.md#rust-1)

The earlier candidate can implement the same trait. For example, when both
`Value` and `&Value` implement `Picks`, a dot call on `&&Value` can
use the reference impl. The report keeps the call at distance one when it
cannot prove which impl supplies the method. A qualified `Value::pick(v)`
uses the written owner, which can still prove the nominal impl.

The standard library can supply the earlier impl. When `Value`
implements `Iterator`, `v.count()` on `&mut Value` or `Box<Value>`
stays `name_only` for `Value::count`. The call stays at distance one
after removal, too. A qualified `Value::count(v)` can still prove its
binding to the original override and become dangling if the whole impl
is removed.

In Rust, a gated import may supply a different receiver type from an
unconditional fallback. A use that depends on that choice is
`name_only` with `conditional_declaration`. It contributes no proven
dependency, dangling site, or edge to the next distance. The same rule
applies to different written receiver types of gated locals, parameters,
and chained fields. [Rust resolution rules](references/language-support.md#rust-1)

In a nested block,
`use crate::second::*;` can supply a new `Kid` for the annotations and
constructors written there. The report then follows those uses to
`second::Kid`. The same rule applies when checking a surviving use after
a declaration is removed.

Field reads and writes, struct-literal fields and (Rust) struct-pattern fields are
evidence too, in Rust, Go, C and C++: each is a
[field-use occurrence](references.md#field-uses),
proven from the written type in the field's own file as in any other (an
own-file use is `established`), and its evidence carries `field_access`
(below). Everything else, such as a call chain or an unannotated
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
| a call, when the declaration is a module, namespace, interface or trait | `Shape()` for a changed `trait Shape` |
| an explicit uppercase `Type::` qualifier naming another type, when the package resolver gave no limit for the use | `Other::parse("q")` |
| a module-path segment that only qualifies a longer path | the `parse` in `demo::parse::parse()` is the module, not the function |
| in Rust, C and C++, a method-call form for a free function | `p.parse()`, `p->parse()` |

An import in the declaration's own file is judged by the package resolver
like an import anywhere else: a use through it is `established` when the
import binds the declaration, `name_only` when the resolver cannot tell,
and excluded when it names something else (`use other::parse;` in
`src/parse.rs`). In `src/lib.rs`, a `mod tests { use super::helper; … }`
whose test `t` calls `helper` is an `established` dependent of a change to
`helper`, and `tests::t` is among the tests the change reaches;
`use crate::helper;`, `use super::helper as h;` and
`use super::{helper};` are the same. `use crate::other::helper;` in that
module names a different `helper` and is excluded.

A lowercase qualifier is a module path that may lead to the declaration,
so the resolver follows it: in Rust `other::parse("m")` is proven when the
path reaches the declaration, and a first segment that names nothing in the
package (another crate, `std`) excludes it; where the resolver cannot
follow the path, the use is kept as `name_only` with its limit. The same
holds for an uppercase qualifier: when the resolver reports a limit for
the use, the qualifier may be an alias it cannot follow (PHP's
`class_alias`, a C++ `namespace G = geo;`, a C# `G::` alias, a Perl
`My::Kid->f()` inherited through `@ISA`), so the use is kept as `name_only`
with that limit instead of being excluded by its spelling. In the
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
a replacement now binds is not a dependent at all.

Rust looks up a child of an inline module in the directory its literal
`#[path]` specifies. If `mod scope { mod inner; }` redirects to
`wiring`, an unused `scope/inner.rs` cannot supply a pinned binding
for a dangling call. A conditional directory choice limits the sites
that depend on it, including in the pinned snapshot.

When a Rust source has several module placements, the resolver compares
the written use across those placements separately in each snapshot. For
example, two parents can mount one file whose `super::pick()` call reaches
a different `pick` under each parent. That disagreement limits the evidence
and ends traversal through the site. A surviving member alternative also
prevents dangling proof, including an authored `Deref` impl in a shared
module.

An implicit dereference can compete with a conditional direct Rust
member in either snapshot. For example, if `Wrapper::pick` is
feature-gated and `Wrapper` dereferences to a type with another `pick`,
the written `value.pick()` is `name_only` for both changed declarations.
The report keeps that call at distance one, including when the current
lookup misses and the pinned binding was uncertain. An ambiguous field
in a receiver chain limits uses that depend on its declared type.

When a Rust impl uses a type alias in its header, such as
`impl Deref for Access` with `type Access = Wrapper`, the resolver
retains it as a possible implementation. If it could change lookup for a written
use, the report keeps that use as `name_only`. The same rule applies to
associated calls and constructor results when an implementation through
an alias could supply the selected member for the written owner. The
outer reference or standard pointer can rule out a nominal owner even
when the full aliased type remains unresolved. Both snapshots apply the rule
before marking a use dangling or traversing to another dependent.

When a recursive placement, competing module files, or an unknown module
directory can hide a Rust trait impl, a member lookup that depends on trait fallback reports
`ambiguous_module_route`.

"Binds nothing" is a proof only when the resolver saw every source that
could carry the binding. If a source of the language could not be read
(for example it is not UTF-8) or could not be analyzed, the use stays
`name_only` with the limit `incomplete_sources` instead of being marked
dangling. So does a source that parsed only with recovery (it has a
syntax error anywhere) and could change the answer: in TypeScript,
JavaScript and Python, any module the lookup read on the way (a
redirected forwarder, either branch of an `export *` barrel); in every
other language, any file of the language, because the binding is decided
by a package, namespace, crate, include or source set the lookup does not
enumerate. The same holds for
the base package: a base source that cannot be read leaves the base binding
unproven, and a base route through a base file that parsed only with
recovery proves no dangling use. That includes the base version of the
using file itself, even when the working tree has fixed it: a caller
committed with an unfinished `function writing(` after its call proves no
dangling use of the `gone` the working tree removed (see
[What is not covered yet](#what-is-not-covered-yet) for which routes that
is). Deleting the forwarding module as well is still a proof:

```text
src/entry.ts unreadable   → src/caller.ts#main  name_only (incomplete_sources)
src/entry.ts deleted      → src/caller.ts#main  resolved, dangling
```

The base package is read only when a removal is searched: no base work runs for `--count`,
`--no-dependents`, or a selection without removals. JSON marks the
dependent with `"dangling": true`.

## Dependents in other packages of a workspace

`hug blast-radius` reports one package, so it does not list these. The
repository-wide [`repository_facts`](./repository-facts.md#tests-and-dependents-of-each-changed-declaration)
does: each changed declaration lists its dependents in other packages and
the consumer tests they lead to, at their total distance. The repository
blast-radius report built on those facts (`claudine blast-radius`, or
Darkmatter's `blast_radius()`) proposes them as bracket 3 runs; see
`darkmatter/docs/topics/blast-radius-report.md`. `hug blast-radius` stays a
one-package report.

In a Cargo workspace, a change to one package (the **provider**) can break
code in another package that depends on it (a **consumer**). A consumer's
use is proven only through a dependency the consumer's `Cargo.toml`
declares, never because a name looks the same:

```toml
# app/Cargo.toml
[dependencies]
p = { path = "../prov", package = "prov" }   # app's code writes `p::…`
shared = { workspace = true }                # path from the root's [workspace.dependencies]
```

```rust
// app/src/lib.rs
pub fn run() -> u8 { p::helper() }   // resolved: prov's `pub fn helper`
```

How a use is followed:

```mermaid
flowchart LR
    use["p::helper() in app"] --> edge{"app's Cargo.toml:<br/>a path dependency named p<br/>usable from this target?"}
    edge -- no --> none["not a dependent"]
    edge -- "yes, but optional or [target.…]" --> lead["name_only lead"]
    edge -- yes --> lib["prov's library:<br/>is helper pub and reachable<br/>from its lib root?"]
    lib -- "pub use of another package" --> edge2["repeat with prov's<br/>own dependencies"]
    lib -- yes --> proven["resolved"]
    lib -- no --> none
```

- **The edge.** The first segment of the path (`p`) must be the extern
  crate name of a `path` dependency that stays inside the checkout and
  names a captured package whose `package.name` matches. The name is the
  dependency's key when `package = "…"` renames it, else the provider's
  library name (`[lib] name`, else the package name), with `-` written
  `_`. An inherited `workspace = true` entry takes its `path` from the
  workspace manifest's `[workspace.dependencies]`, relative to the
  workspace root.
- **The target kind.** Normal dependencies serve library and binary code;
  dev dependencies serve integration tests, examples, benches and test-only
  code (`#[cfg(test)]` modules); build dependencies serve only the build
  script. A dev dependency used from library code proves nothing.
- **The provider's exports.** The rest of the path is looked up below the
  provider's library root as another crate sees it: only `pub` items and
  `pub use` re-exports, and only `pub` inherent members (`p::Thing::new`).
  A `pub(crate)` item is not a dependent's target.
- **Re-exports across packages.** When the provider re-exports another
  package's item (`pub use prov::helper as assist;` in `mid`), the lookup
  continues in that package with the provider's own dependencies, so a
  use of `mid::assist()` in `top` is a dependent of `prov`'s `helper`.
  The search also looks for every name such a renaming import gives the
  declaration. A chain that returns to a package and path it already
  visited stops.
- **Deeper levels.** A consumer's use is always one step from what it
  uses. To go further, the consumer package is searched again from the
  declaration that holds the use, for the remaining depth, so a consumer
  test that calls a consumer helper that calls the change is at distance 2.
- **Evidence.** A proven use is `resolved` at distance 1, in the
  consumer's file and owner. Its route lists the consumer's imports and
  each provider's re-export statements in order, and each package
  boundary records the consumer, the dependency name, its declaration in
  the consumer's `Cargo.toml` (a JSON Pointer such as
  `/dependencies/p`), and the provider.
- **Removed exports.** A current use of a removed declaration is
  `dangling` when nothing in the current provider binds its path and the
  base commit's manifests and provider bound it to the removed
  declaration. A use the current provider now binds to something else is
  not a dependent.
  [Repository facts](./repository-facts.md#rust-packages-and-their-export-delta)
  also trace the exported path itself, so a use that a changed `pub use` now
  sends elsewhere is listed there, under the export.
- **Items that are not `pub`.** Another package cannot name them, so they
  have no dependents there, not even a same-named method call that could not
  be resolved.

What stays a `name_only` lead, with its reason:

| Situation | Limit on the evidence | Dependency limitation |
| --- | --- | --- |
| an `optional = true` dependency (it exists only under a feature) | `conditional_declaration` | `optional` |
| a `[target.'cfg(…)'.dependencies]` entry | `conditional_declaration` | `target_conditional` |
| `workspace = true` with no matching `[workspace.dependencies]` entry | `unsupported_config` | `missing_workspace_entry` |
| a method call on a value (`thing.go()`), or another form the package resolver cannot prove | the resolver's own limit | |
| a consumer or provider with an unreadable or damaged Rust source | `incomplete_sources` | |

Dependencies that never lead to a captured package are reported as
limitations of the search, located in their manifest, and prove nothing:
registry versions (`registry`), Git repositories (`git`), a table naming
no source (`unspecified_source`), a `path` leaving the checkout
(`path_outside_checkout`) or naming no captured package
(`path_not_captured`), a `package` the manifest at `path` does not
declare (`package_mismatch`), `[patch]` and `[replace]` overrides (`patch`,
`replace`), the legacy `dev_dependencies` spelling (`unmodeled_config`),
and a manifest that does not load (`invalid_manifest`). A package with no
dependency path to the provider is not searched at all, so a same-named
function there, or a registry dependency that happens to share the
provider's name, is never a dependent.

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
- The test search has the same bound: a test further than `N` steps away is
  not listed, and the change's `Tests` block counts the helpers left
  unexpanded (see [Tests a change reaches](#tests-a-change-reaches)).

## Tests a change reaches

After the dependents, each searched change lists the **tests** its
references lead to, and how to run each one with
[nextest](https://nexte.st/). Take a package `demo` whose `helper` is
called by a unit test, and by a helper `wrap` that an integration test
calls. `src/lib.rs`:

```rust
pub fn helper(x: u32) -> u32 { x + 1 }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn helper_adds() { assert_eq!(helper(1), 2); }
}
```

`tests/it.rs`:

```rust
use demo::helper;
fn wrap() -> u32 { helper(2) }
#[test]
fn integration() { assert_eq!(wrap(), 3); }
```

After an edit to `helper`'s body:

```text
$ hug blast-radius --plain --depth 2
Base: HEAD at 9ea58ce
Scope: package demo (.); references from other packages are not searched.

Modified (body)
  public function helper(x: u32) -> u32  src/lib.rs:1:1
    established
      - src/lib.rs#tests::helper_adds 7:5 — Usage helper 7:35
    resolved
      - tests/it.rs#wrap 2:1 — Call helper 2:20
      - tests/it.rs#integration 4:1 (2 steps) — Usage wrap 4:31
    Tests (depth 2)
      - src/lib.rs#tests::helper_adds 7:5 reference path, 1 step, established
        via src/lib.rs#tests::helper_adds Usage helper 7:35
        nextest: package(=demo) & kind(lib) & binary(=demo) & test(=tests::helper_adds)
      - tests/it.rs#integration 4:1 reference path, 2 steps, resolved
        via tests/it.rs#wrap Call helper 2:20 → tests/it.rs#integration Usage wrap 4:31
        nextest: package(=demo) & kind(test) & binary(=it) & test(=integration)

1 change (1 declaration, 0 file-level); 3 dependents listed, 2 files searched.
```

Each test shows how it was selected, its distance and tier, the **witness**
(`via`: the chain of references, from the change to the test, that selected
it) and its nextest **filter**: a
[filterset](https://nexte.st/docs/filtersets/reference/) naming the Cargo
package, the target kind, the test binary and the test's name inside that
binary. The test's name is its module path from the crate root
(`tests::helper_adds`), the way the test harness prints it, never derived
from the file's path.

At the default `--depth 1`, `integration` is not listed, because it is two
references away. The block says why the list may be incomplete instead:

```text
    Tests (depth 1)
      - src/lib.rs#tests::helper_adds 7:5 reference path, 1 step, established
        …
      Limits: 1 helper at the depth bound not expanded.
```

A listed test is a **candidate**: a source declaration the change's
references reach. Tree Hugger never compiles your code, expands macros,
evaluates features or runs nextest, so it cannot promise that a build
contains the test, nor that no other test can fail. Dynamic calls,
generated tests, unreadable sources and the depth bound can all hide a
test. [Running the selected tests](#running-the-selected-tests) shows how to
check the filters against a real build, and
[Reading an empty list](#reading-an-empty-list) when to run more than the
list.

Only Rust tests are recognized so far. A change in another language is
searched the same way, but no declaration in it is a test entry point, so
its list is empty; for such a change an empty list says nothing about which
tests to run.

### What counts as a test

A test is a declaration whose record has
[`visibility.is_runnable_test`](./symbol-kinds-and-visibility/documentation-flags-and-metrics.md#deprecation-and-test-flags):
a **test entry point**, which the test harness calls as a test. That is
narrower than `is_test` (test-only code): a fixture helper inside
`#[cfg(test)] mod tests` is test-only, but it is not run as a test, so the
search goes through it to the tests that use it.

In Rust, a test entry point is a free function at module level (in the file
itself or in an inline `mod`, at any depth) whose outer attributes include
one of these paths, with or without arguments:

| Attribute | Selects |
| --- | --- |
| `#[test]`, `#[tokio::test]` | the one test of the function's name (`name_match: exact`) |
| `#[rstest]`, `#[rstest::rstest]` | the function's name and every test below it (`name_match: prefix`): `rstest` adds a test per `#[case]` or value |

```rust
#[test]
fn plain() {}                               // test

#[tokio::test(flavor = "multi_thread")]
async fn connects() {}                      // test

#[rstest::rstest]
#[case(1)]
#[case(2)]
fn parses(#[case] n: u8) {}                 // test family: parses, parses::case_1, parses::case_2

#[cfg_attr(feature = "net", test)]
fn online() {}                              // test: the condition is not evaluated

#[test]
#[ignore]
fn slow() {}                                // test: ignored tests stay candidates

#[rstest::fixture]
fn value() -> u8 { 1 }                      // not a test: a fixture

#[test_log::test]
fn logged() {}                              // not a test: only the paths above are recognized

fn outer() {
    #[test]
    fn nested() {}                          // not a test: nested in a function
}

impl Point {
    #[test]
    fn method() {}                          // not a test: a method
}
```

An `rstest` family's filter matches the name and its `::` descendants and
nothing else, so `test(/^tests::parses($|::)/)` selects `tests::parses` and
`tests::parses::case_1`, never `tests::parses_more`. Case names are never
guessed. Whether to run an ignored test (`--run-ignored`) is your choice;
the report lists it like any other. Attribute aliases (`use tokio::test as
t;`), other test generators, and the absolute spelling `#[::tokio::test]`
are not recognized.

### How tests are found

The search starts from the changed declaration and follows the same
evidence as the dependents. When a reference's owner is a test, that test
is selected; when it is a helper, the helper's own references are searched
next, one step further, until `--depth` is reached:

```mermaid
flowchart TD
    C[Changed declaration] --> S{"An added or modified test?"}
    S -- yes --> CT["Select it: changed_test, distance 0"]
    C --> R["Search its references, one step further"]
    R --> O{"Who owns the reference?"}
    O -- a test --> T["Select the test: reference_path"]
    O -- a helper --> D{"Below --depth?"}
    T --> D
    D -- yes --> R
    D -- "no, a helper" --> L1["Limit: helper at the depth bound"]
    O -- no declaration --> E{"Inside a function body?"}
    E -- yes --> O2["The enclosing function owns it"] --> O
    E -- "no, an import" --> X[Not followed]
    E -- "no, other code" --> F["Select every test in the same file and target: file_fallback"]
```

- **Distance.** A direct reference is distance 1, and each helper on the
  way adds one. `--depth N` bounds the whole path; the default is 1. A test
  can itself be referenced by another test, so a test below the bound is
  followed too.
- **Tier.** A test's tier is the weakest tier along its path. When several
  equally short paths reach it, the one with the strongest weakest tier is
  kept, and the report shows one witness for it, not every path.
- **One entry per test and placement.** A test is listed once for each
  place it runs (a file mounted in two targets is two places), with its
  shortest path. The same test can appear under several changes; when you
  run the tests of a whole report, deduplicate the filters.
- **Changed tests.** An added or modified test selects itself, at distance
  0 and with no witness, even when nothing calls it. After editing
  `integration`'s body:

  ```text
  Modified (body)
    private function integration()  tests/it.rs:4:1
      (no dependents found)
      Tests (depth 1)
        - tests/it.rs#integration 4:1 changed test
          nextest: package(=demo) & kind(test) & binary(=it) & test(=integration)
  ```

- **Removed declarations.** A removed test is never listed, since there is
  nothing left to run. A surviving use of a removed declaration
  ([dangling](#dangling-uses-of-a-removed-declaration)) is the first step of
  a path, marked `dangling` in the witness, and the search goes on through
  today's code from there. After deleting `wrap` from `tests/it.rs`:

  ```text
  Removed
    private function wrap() -> u32  tests/it.rs (base 2:1)
      established
        - tests/it.rs#integration 3:1 dangling — Usage wrap 3:31
      Tests (depth 1)
        - tests/it.rs#integration 3:1 reference path, 1 step, established
          via tests/it.rs#integration Usage wrap 3:31 dangling
          nextest: package(=demo) & kind(test) & binary(=it) & test(=integration)
  ```

- **A removed declaration is proven per placement.** A file mounted by
  two targets is checked in each placement on its own. A surviving use
  starts a path in a placement only when nothing binds it there today
  *and* the pinned base bound it to the removed declaration in the same
  placement: the same target (kind, name and root file) and the same chain
  of declared modules and files from that root. In this package
  `tests/common/mod.rs` is mounted by `tests/a.rs` and `tests/b.rs`, and
  each target declares its own `a_value`:

  ```rust
  // tests/common/mod.rs
  pub fn shared() -> u32 { crate::a_value() }
  #[test]
  fn in_common() { shared(); }
  ```

  Deleting `a_value` from `tests/a.rs` only, `shared`'s call is dangling in
  target `a` and still binds `b`'s own `a_value` in target `b`. The
  dependent list cannot tell the two placements apart, so it shows the
  call as `name_only` (`ambiguous_module_route`), but the tests are proven
  for `a` alone, each witness starting with the dangling call in
  `shared`. With `--depth 2` the change selects exactly

  ```text
  package(=demo) & kind(test) & binary(=a) & test(=a_test)
  package(=demo) & kind(test) & binary(=a) & test(=common::in_common)
  ```

  and nothing in target `b`, with or without
  `--include name-only-test-paths`.

  Proof made in a placement that no longer exists is never moved to
  another one. Say a change removes the library's `value` and, in the
  same change, moves the `mod shared;` whose `#[test] fn t()` calls
  `demo::value()` from `tests/a.rs` to `tests/b.rs` (or renames that
  `mod old;` to `mod new;`). The call is still dangling in the dependent
  list, but the base proved it only in the old placement, so `t` gets no
  selector: it is listed unplaced with `unproven_module_route`, and the
  site is counted under `unresolved_placement_sites`. An ownerless use
  moved the same way selects no file fallback.

  A placement is the same in both checkouts when its Cargo target and its
  route of `mod` names from the crate root (with the file each one is in)
  are the same. Adding, removing, reordering or nesting other modules
  does not change it: inserting `mod unrelated {}` before
  `mod checks { #[path = "../common/mod.rs"] mod common; }` still selects
  `test(=checks::common::t)` for a use in `tests/common/mod.rs`. Where one
  module declares the same name more than once (`#[cfg(unix)] mod imp`
  and `#[cfg(not(unix))] mod imp`), each declaration is told apart by its
  written attributes, so reordering the two keeps each one's own history,
  and changing a twin's attributes makes its route a different one.
- **Paths follow module placement.** A file mounted by two targets, or
  twice in one target, is two placements, and a path never joins a helper
  in one placement to a test in another unless the resolver proves the
  reference crosses (an integration test calling the library, for example).
  A reference whose placement cannot be proved is not followed; it is
  counted under `unresolved_placement_sites`, and a test it names directly
  is listed as unplaced. A proven reference is never widened to every
  placement of its file's targets: without a proven placement it is
  unplaced (`unproven_module_route`).

  One placement can be proven while another of the same reference cannot
  be decided. Say `tests/common/mod.rs` is mounted by `tests/a.rs` and
  `tests/b.rs`, and its `shared` calls `crate::a_value()`. Target `a`
  declares `a_value`; target `b` declares none, but glob-imports two
  modules that each do:

  ```rust
  // tests/b.rs
  mod common;
  mod x { pub fn a_value() -> u32 { 7 } }
  mod y { pub fn a_value() -> u32 { 8 } }
  pub use x::*;
  pub use y::*;
  ```

  Changing (or removing) `a_value` in `tests/a.rs` still selects the
  tests of target `a` through `shared`, as proven. In target `b` the call
  is uncertain, exactly as if target `a` did not exist: it is a
  `name_only` reference in that placement, and target `a`'s proof never
  makes it stronger. By default the call is not followed into target `b`
  and counts once under `name_only_helper_sites_unfollowed`; with
  `--include name-only-test-paths` it is followed, so the change also
  selects

  ```text
  package(=demo) & kind(test) & binary(=b) & test(=b_test)
  package(=demo) & kind(test) & binary(=b) & test(=common::in_common)
  ```

  with tier `name_only`. A test that makes such a reference directly is
  listed with both selectors in either mode: target `a`'s with the proven
  tier and target `b`'s with `name_only`. The same holds when target `b`
  imports the declaration only under a feature
  (`#[cfg(feature = "x")] pub use demo::value;`) and declares its own
  otherwise. A removed declaration's dangling proof stays with target
  `a`: the steps into target `b` are never marked dangling.

  Uncertainty about the module tree itself is not counted against a
  reference that is followed. Say `src/lib.rs` contains a
  `thread_local! {}` call, which might declare a module, and its
  `tests::unit` calls the changed `parse`. `unit` is listed with its
  selector and with the package-wide unplaced entry
  (`incomplete_module_graph`, see [Unplaced tests](#unplaced-tests)), and
  `unresolved_placement_sites` stays 0. A reference that is followed
  nowhere is counted whatever the reason.

#### Code without a declaration owner

A reference in a closure or other anonymous code has no declaration owner
in the dependent list. For the test search alone, it belongs to the
function whose body contains it, so a closure inside a test selects that
test, and a closure inside a helper continues through the helper's users.
In `tests/amb.rs`:

```rust
use demo::*;
use demo::alt::*;
fn go() -> u32 { helper(1) }
#[test] fn amb() { go(); }
#[test] fn closure() { let f = |x| demo::helper(x); f(1); }
```

The closure inside `closure` is code without a declaration owner in the
dependent list, yet it selects the test:

```text
    resolved
      - tests/amb.rs code without a declaration owner [5:32–5:51] — Call demo::helper 5:42
    Tests (depth 1)
      - tests/amb.rs#closure 5:9 reference path, 1 step, resolved
        via tests/amb.rs#closure Call demo::helper 5:42
```

A reference outside every function, such as a `const` or `static`
initializer, cannot be tied to one test. Rather than miss its tests, the
search selects **every test in the same file and placement**, as a
`file fallback`. The witness ends at the ownerless site, and no tier is
claimed, because no test is proven to use it. `tests/table.rs`:

```rust
const START: fn(u32) -> u32 = demo::helper;
#[test] fn uses_table() { assert_eq!(START(1), 2); }
#[test] fn unrelated() {}
```

```text
      - tests/table.rs#uses_table 2:9 file fallback, 1 step
        via tests/table.rs (no declaration owner) Usage demo::helper 1:37
        nextest: package(=demo) & kind(test) & binary(=table) & test(=uses_table)
      - tests/table.rs#unrelated 3:9 file fallback, 1 step
        via tests/table.rs (no declaration owner) Usage demo::helper 1:37
        nextest: package(=demo) & kind(test) & binary(=table) & test(=unrelated)
```

A fallback adds no step: its distance is the ownerless site's. An ownerless
`use` line selects nothing (it only imports the name). An ownerless site in
a file with no tests, such as a shared support file, selects nothing and is
counted as a limit (`1 site without a declaration owner with no test in its
file`), so the empty list does not look complete. When a precise path and a
fallback reach the same test, the precise path is reported, even when it is
longer.

#### Uncertain references: `--include name-only-test-paths`

By default the search follows only proven (`established` and `resolved`)
references, like `--depth` does for dependents. A `name_only` reference is
used only when its owner is a test the change reaches directly; that test is
listed with tier `name_only`. (A direct `name_only` site with no declaration
owner still selects its file's tests as a fallback.) A `name_only` reference
whose owner is a helper is not followed, and is counted. In the
`tests/amb.rs` above, two glob imports bring a `helper` (the library's and
`demo::alt`'s), so `go`'s call is `name_only`, and `amb` is not found by
default:

```text
$ hug --plain blast-radius
…
      Limits: 1 name_only helper site not followed (follow with --include name-only-test-paths); …
```

`--include name-only-test-paths` follows those references through helpers
too, within `--depth`. Every test reached that way has tier `name_only`, and
the heading says the mode is on. A reference that is proven in one Cargo
target and uncertain in another (see "Paths follow module placement" in
[How tests are found](#how-tests-are-found)) is `name_only` in the
uncertain one, so it is counted and followed the same way there:

```text
$ hug --plain blast-radius --depth 2 --include name-only-test-paths
…
    Tests (depth 2, name-only paths followed)
      …
      - tests/amb.rs#amb 4:9 reference path, 2 steps, name_only
        via tests/amb.rs#go Call helper 3:18 → tests/amb.rs#amb Call go 4:20
        nextest: package(=demo) & kind(test) & binary(=amb) & test(=amb)
```

The option changes only the test lists. The dependents stay exactly as they
are, and `--include name-only` (which lists more `name_only` dependents) has
no effect on which tests are found. A common name can connect unrelated
helpers, so expect more, and less certain, tests with the option on.

### Where a test runs: Cargo targets

To run a test, nextest needs to know which compiled binary holds it. Tree
Hugger reads the package's `Cargo.toml` and follows the `mod` declarations
from each target's crate root (`src/lib.rs`, `src/main.rs`, each file in
`tests/`, …) to the test. The test's name is the chain of declared module
names from the crate root, never the file's name: a `mod checks;` in
`tests/suite/main.rs` puts `tests/suite/checks.rs`'s `parses` at
`checks::parses` in binary `suite`. A literal `#[path = "…"]` changes the
file a module loads, not its name. Names are spelled the way the harness
prints them for the target's edition: a raw identifier that needs its
prefix keeps it (`mod r#type` gives `r#type::…`), and one that does not
loses it (`fn r#ordinary` is `ordinary`).

Every placed test carries its target's settings, with Cargo's defaults
filled in for anything the manifest omits:

| Target | `kind` | Binary name | `test` default | `harness` default |
| --- | --- | --- | --- | --- |
| `[lib]` | `lib`, or `proc-macro` for a procedural-macro crate | the library name, with `-` written `_` | `true` | `true` |
| `[[bin]]`, `src/main.rs` | `bin` | the binary name | `true` | `true` |
| `[[test]]`, `tests/*.rs` | `test` | the test name | `true` | `true` |
| `[[example]]`, `examples/*.rs` | `example` | the example name | `false` | `true` |
| `[[bench]]`, `benches/*.rs` | `bench` | the bench name | `false` | `true` |

A library and a binary may share a name (`demo`); `kind(lib)` and
`kind(bin)` keep their tests apart. Explicit paths, `autotests = false` and
the other automatic-discovery switches are respected. A build script is
never a test target.

**Gating is reported, not decided.** A target that only some builds
contain keeps its filter, with the setting that gates it, so you decide
whether your run includes it:

```toml
[[test]]
name = "heavy"
path = "tests/heavy.rs"
required-features = ["slow"]   # still placed; "required_features": ["slow"]

[[test]]
name = "custom"
path = "tests/custom.rs"
harness = false                # unplaced: unsupported_harness
```

```text
      - tests/custom.rs#custom 1:9 reference path, 1 step, resolved
        via tests/custom.rs#custom Call demo::helper 1:37
        unplaced: unsupported_harness in test custom
      - tests/heavy.rs#heavy 1:9 reference path, 1 step, resolved
        via tests/heavy.rs#heavy Usage demo::helper 1:39
        nextest: package(=demo) & kind(test) & binary(=heavy) & test(=heavy)
```

- `required-features` lists the features the target needs; without them
  Cargo does not build it (a library's `required-features` is ignored, as
  Cargo ignores it, and reported as `[]`).
- `test = false` (the default for examples and benches) means `cargo test`
  and `cargo nextest` skip the target unless asked (`--examples`,
  `--all-targets`). The test is still placed, with `"test": false`.
- `harness = false` means the target writes its own `main`, so its tests
  have no harness names to filter on. The test is listed **unplaced**, with
  its package and target, and no filter.
- A `#[cfg(…)]` on a module or test, for a feature or a platform, never
  removes a placement: the name is still definite, and your build decides
  whether it exists.

#### Unplaced tests

A test whose placement cannot be proved is still listed, as **unplaced**,
with a typed reason and no filter. Tree Hugger never guesses a name. Where
the target is known, the listing names it (`unplaced: conditional_module_path
in lib demo`) and JSON keeps its facts.

| Reason | Meaning, by example |
| --- | --- |
| `no_cargo_package` | no Cargo package encloses the file: no `Cargo.toml`, a workspace-only manifest with no `[package]`, or a manifest the resolver could not use |
| `no_crate_root` | no crate root reaches the file: `src/orphan.rs` with no `mod orphan;` anywhere |
| `conditional_module_path` | a conditional `#[cfg_attr(unix, path = "gated.rs")]` decides which file a module loads |
| `ambiguous_module_route` | competing module declarations could each load the file, or a module mounts itself recursively |
| `incomplete_module_graph` | the module tree could not be fully followed: an item-level macro call that might declare a module, an unreadable module file, or the graph's size limit |
| `unproven_module_route` | the reference is proven, but not in this placement: a removed declaration's use whose pinned-base proof was made in a placement the working tree no longer has (the module moved to another target, or was renamed or remounted), or a proven use whose placement the resolver cannot name |
| `missing_package_name` | the manifest names no package, so `package(=…)` (and a library's binary name) cannot be written |
| `build_script` | the file is compiled into the build script (`build.rs`), which never runs tests |
| `unsupported_harness` | the target sets `harness = false` |
| `unsupported_language` | the test's language has no runner placement yet; no language but Rust recognizes tests today, so it does not occur yet |

An unplaced entry sits beside any placements that could be proved, so one
test can have both. `incomplete_module_graph` is package-wide: one
item-level macro call anywhere in the package, such as `thread_local! {}`,
might declare a module the graph cannot see, so every test in that package
gets an extra unplaced entry beside its known placements.

### Running the selected tests

A filter is data, not a shell command. Pass it to nextest as one argument
(`-E`), and **check it against the build you mean to run**, with the same
features, target platform and target selection:

```bash
# Collect the distinct filters of every placed test.
hug blast-radius --base main --depth 2 --json \
  | jq -r '[.changes[] | (.tests // [])[] | .placement.nextest.filter // empty] | unique | .[]' \
  > filters.txt

# For each filter, count the tests it selects in this build.
while IFS= read -r filter; do
  matches=$(cargo nextest list --features slow --run-ignored all -E "$filter" --message-format json \
    | jq '[."rust-suites"[].testcases[] | select(."filter-match".status == "matches")] | length')
  [ "${matches:-0}" -gt 0 ] || echo "unresolved: $filter"
done < filters.txt
```

The listing has every test of the build, each with a `filter-match` status,
so count the matches rather than the rows. `--run-ignored all` counts
`#[ignore]` tests as matches; leave it out if you do not run them.

A filter that selects **no test** in your listing is an **unresolved**
selection, never a passing one. It means the test is not in that build: a
target whose `required-features` you did not enable, a `test = false` target
you did not select, a test compiled out by a `#[cfg]` for another platform
or feature, or code that changed since the report was made. Report it, and
decide whether to widen the run; do not count it as tested. When every
filter matches, run them together:

```bash
cargo nextest run --features slow -E 'package(=demo) & kind(test) & binary(=heavy) & test(=heavy)' \
  -E 'package(=demo) & kind(lib) & binary(=demo) & test(/^tests::helper_cases($|::)/)'
```

Several `-E` options select the union of their tests.

### Reading an empty list

An empty list is good news only when the search ran and nothing limited it.
Each change says which:

| Listing | JSON `tests` | `test_discovery.status` | Meaning |
| --- | --- | --- | --- |
| `Tests (depth N)` with entries | `[ … ]` | `searched` | tests were found |
| `Tests (depth N)` then `(no tests found)` | `[]` | `searched` | searched, and nothing found within the limits below |
| no `Tests` block | `null` | `skipped` | `--no-dependents` or `--count`: nothing was searched |
| `(formatting only; dependents not searched)` | `null` | `formatting_only` | a formatting-only edit cannot change behavior |
| a `File-level` or `Moved` entry | `null` | `file_level` | changes outside every declaration have no declaration to search from |

`null` never means "no tests". For a file-level change (an edited `use`
line, for example) run the tests of the affected target yourself.

A searched list then states its limits. Each counter is also a reason to
widen the run:

| Counter (JSON) | Listing | Meaning |
| --- | --- | --- |
| `name_only_helper_sites_unfollowed` | `N name_only helper sites not followed (follow with --include name-only-test-paths)` | uncertain references through helpers were not followed |
| `unexpanded_helpers` | `N helpers at the depth bound not expanded` | helpers reached at `--depth` whose users were not searched; raise `--depth` |
| `ownerless_sites_without_tests` | `N sites without a declaration owner with no test in its file` | code with no owner, in a file whose placement has no test |
| `unresolved_placement_sites` | `N reference sites with an unproved module placement` | references with a module placement that could not be proved: followed nowhere, or with a placement of their own whose proof was made in a placement that no longer exists beside a proven one, whose path stops there |

The listing prints only nonzero counters, on one `Limits:` line. Sources
and configuration that limited the test search, and that the dependent
search did not already list, are printed once after every change, under
`Test search (also limited by)`. A recovered parse, an unreadable file or
unusable configuration there can hide a test just as it hides a dependent
(see [What is not covered yet](#what-is-not-covered-yet)).

## What is not covered yet

Each searched declaration reports its known gaps as **limits**:

| Limit | Applies to | Meaning |
| --- | --- | --- |
| `member_access_unresolved` | methods, fields and properties | a use through a value is tied to the member only where the value's type is written; the rest are at best `name_only` |
| `resolver_config_limited` | declarations whose resolver met unusable package configuration | see `coverage.config_limits`; uses that depend on that configuration are `name_only` |

The listing states `member_access_unresolved` as one dim line under the
member:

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
  its changes. The repository-wide facts follow Cargo workspace edges (see
  [Dependents in other packages of a workspace](#dependents-in-other-packages-of-a-workspace)).
- **A dependent file that parsed only with recovery** (it has a syntax
  error) contributes no evidence, because its references cannot be trusted.
  It is listed under `limited_files` in JSON and in the listing:

  ```text
  1 file parsed only with recovery; its references were not searched:
    - src/broken.rs
  ```

- **An unreadable file** in the scope is listed under `inaccessible`
  (`… could not be read and was not searched:`). It is not an error, and
  the run still exits `0`. Because it might declare or forward any name,
  no use in another file of its language is proven while it is
  unreadable: such uses are `name_only` with the limit
  `incomplete_sources`, and none is marked dangling. Uses within a
  declaration's own file are still `established`.
- **Any file of a searched language that parsed only with recovery** is
  listed under `limited_files` too, even when it does not mention the
  changed name, because its recovered tree may have dropped a declaration,
  import or re-export. Which lookups it limits depends on the language.
  In TypeScript, JavaScript and Python a lookup records each module whose
  declarations or forwarding it read, so a damaged module limits exactly
  the lookups that read it: a use whose forwarder now points at a module
  ending in an unfinished declaration, or whose `export *` barrel has a
  damaged second branch, is `name_only` with `incomplete_sources`, never
  dangling, while a named route that never opens the damaged module is
  still proven, dangling included. In every other language the damaged
  file withholds every "binds nothing" answer of its language, so no use
  is proven dangling, or excluded as binding nothing, while it is
  damaged. A damaged file may also hide a competing binding: a recovered forwarder
  that re-exports `gone` validly and then breaks off in a second
  `export { gone } from` proves neither route. So a use is `name_only`
  with `incomplete_sources` when the route that found its declaration
  passes through a recovered file: the using file, a forwarding hop, or
  the declaration's own file. That holds for calls, usages, `extends` and
  `implements`, field uses, the base package's routes (no dangling proof)
  and `hug refs --callees` targets alike.

  The using file, a forwarding hop and the declaration's own file are
  also checked for damage anywhere, not only in import or re-export
  syntax. An unfinished local after a call (`return gone(); const gone =`)
  may be the shadow that binds the call locally, and an unfinished
  duplicate (`export function gone() {` appended after the complete one)
  may be the declaration the call binds, so neither route proves its
  target. A damaged file that no route reaches still leaves the routes
  around it proven. Every check reads the parse fact the package model
  stored with each file's declarations, so judging a route file loads no
  reference detail for it.

  ```text
  src/use.ts:  return gone(); const gone =       → hug refs --callees: no resolved_target
  src/api.ts:  export function gone() {  (twice) → hug refs --callees: no resolved_target
  base src/use.ts: … function writing(           → src/use.ts#run  name_only (incomplete_sources)
  ```

  In TypeScript, JavaScript, Python and Rust a route names each module it
  passed through, so damage in a file the route never reaches leaves the
  use proven. Three kinds of route do not name everything they depend on
  and count as passing through every recovered file of the language: a
  glob or wildcard import or re-export, a route that records no hop (a
  Rust field or method found from a receiver's written type, such as
  `p.x` or `p.norm()`), and a Rust associated item (an `impl` block in any
  file may add a competing one). In every other
  language a binding is decided by a package, namespace, include or
  source set the route does not list, so any recovered file of the
  language withholds every proof in another file:

  ```text
  src/entry.ts: export { gone } from './api';  export { gone } from
                              → src/use.ts#run  name_only (incomplete_sources)
  src/other.ts: import { a, from './x';
                              → src/use.ts#run  resolved (route never reaches other.ts)
  geo/more.go:  const ( Add =  → geo/twice.go#geo.Twice  name_only (incomplete_sources)
  src/entry.ts: export * from './api'; export * from './replacement';
  src/replacement.ts: … function writing(
                              → src/use.ts#run  name_only (incomplete_sources), not dangling
  ```

## Output

Choose at most one of the listing (the default), `--json`, `--jsonl` and
`--count`.

### The listing

The listing starts with the base (the commit abbreviated to seven
characters, with `(merge base with HEAD)` for `upstream` and `default`),
the scope and, when dependents were searched, the cross-file limit. Then
comes one block per change (its dependents, then its `Tests` block when it
was searched; see [Tests a change reaches](#tests-a-change-reaches)), and a
summary line:

```text
File-level
  src/cli.rs  lines 6

Modified (signature)
  public function parse(text: &str, strict: bool, limit: usize) -> usize  src/parse.rs:1:1
    …

Added
  private function more()  tools/a.rs:2:1
    (no dependents found)
    Tests (depth 1)
      (no tests found)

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
  "report_schema_version": 2,
  "schema_version": { "major": 5, "minor": 4 },
  "root_dir": "/home/me/demo",
  "base": { "requested": "head", "selected_ref": "HEAD",
            "commit_id": "4def73f2c1…", "merge_base": false },
  "scope": { "kind": "package", "name": "demo", "path": "." },
  "coverage": { "dependents_searched": true, "files_searched": 3,
                "limited_files": [], "inaccessible": [], "config_limits": [],
                "test_search": { "limited_files": [], "inaccessible": [], "config_limits": [] } },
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
          "owner": { "id": "0c41d2…", "name": "run", "qualified_name": "run", "kind": "Function",
                     "is_test": false, "is_runnable_test": false },
          "span": { … },
          "evidence": [ { "kind": "call", "written": "parse", "span": { … } } ]
        },
        {
          "tier": "resolved",
          "distance": 1,
          "dangling": false,
          "file": "src/cli.rs",
          "owner": { "id": "e7e7cb…", "name": "main", "qualified_name": "main", "kind": "Function",
                     "is_test": false, "is_runnable_test": false },
          "span": { … },
          "evidence": [ { "kind": "call", "written": "parse", "span": { … },
                          "route": [ { "kind": "import", "file": "src/cli.rs", "span": { … } } ] } ]
        }
      ],
      "tests": [],
      "test_discovery": {
        "status": "searched", "depth": 1, "include_name_only_test_paths": false,
        "name_only_helper_sites_unfollowed": 0, "unexpanded_helpers": 0,
        "ownerless_sites_without_tests": 0, "unresolved_placement_sites": 0
      }
    }
  ],
  "errors": []
}
```

- `report_schema_version` is this report's own version (`2`, which added
  `tests`, `test_discovery`, `coverage.test_search` and the owner flags),
  independent of the declaration reports' versions; `schema_version` is the
  symbol-record schema.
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
  declaration owner; otherwise it names the declaration and copies its
  record's `is_test` (test-only code) and `is_runnable_test` (a test entry
  point) flags. `distance` is `1` for direct dependents and grows
  with `--depth`; `dangling` is `true` for a surviving use of a removed
  declaration.
- An evidence site carries `route` (resolved and dangling evidence, each
  step `{"kind": "import" | "reexport" | "glob" | "module", "file", "span"}`)
  and `limit` (a name-only site the resolver could not prove) only when
  they apply.
- `coverage.config_limits` lists package configuration that limited a
  resolver: `{"file", "pointer", "line", "column", "reason"}`.
- `coverage.test_search` holds the same three lists for the searches only
  the test search ran (declarations the dependent search did not search); it
  is `null` when nothing was searched.
- `tests` and `test_discovery` sit beside `dependents` in every symbol
  change; `tests` is `null` unless `test_discovery.status` is `searched`
  (see [Reading an empty list](#reading-an-empty-list)), and
  `test_discovery.depth` is `null` when the search was skipped. Each test
  is shaped as below.
- A file-level change is
  `{"entry": "file_level", "base_path", "current_path", "base_ranges",
  "current_ranges", "moved", "formatting", "tests": null,
  "test_discovery"}`, its status `file_level`.

A test entry, for the `rstest` family `tests::helper_cases` (spans elided):

```json
{
  "file": "src/lib.rs",
  "owner": { "id": "3fa070…", "name": "helper_cases", "qualified_name": "tests::helper_cases",
             "kind": "Function", "is_test": true, "is_runnable_test": true },
  "span": { … },
  "selection": "reference_path",
  "distance": 1,
  "tier": "established",
  "evidence": [
    { "file": "src/lib.rs", "owner": { … }, "span": { … },
      "site": { "kind": "usage", "written": "helper", "span": { … },
                "route": [ { "kind": "glob", "file": "src/lib.rs", "span": { … } } ] },
      "dangling": false }
  ],
  "placement": {
    "state": "placed",
    "reason": null,
    "nextest": {
      "package": "demo",
      "target": { "kind": "lib", "name": "demo", "root": "src/lib.rs", "test": true,
                  "harness": true, "required_features": [], "proc_macro": false },
      "test_name": "tests::helper_cases",
      "name_match": "prefix",
      "filter": "package(=demo) & kind(lib) & binary(=demo) & test(/^tests::helper_cases($|::)/)"
    }
  }
}
```

| Field | Meaning |
| --- | --- |
| `file`, `owner`, `span` | the test's file, declaration and declaration span |
| `selection` | `changed_test` (the change is the test), `reference_path` (a chain of references) or `file_fallback` (an ownerless site in the test's file) |
| `distance` | references from the change: `0` for a changed test; a fallback has its ownerless site's distance |
| `tier` | the weakest tier along the path; `null` for a changed test and a file fallback |
| `evidence` | the witness, from the change toward the test: each step's `file`, `owner` (`null` for an ownerless site), `span`, `site` (shaped like dependent evidence) and `dangling`; empty for a changed test |
| `placement.state` | `placed` (a filter exists) or `unplaced` |
| `placement.reason` | `null` when placed; else one of the [unplaced reasons](#unplaced-tests) |
| `placement.nextest` | the Cargo and nextest facts, or `null` when none is known; in an unplaced test any unknown fact is `null` (a `harness = false` test keeps `package` and `target`) |
| `nextest.target` | `kind` (`lib`, `proc-macro`, `bin`, `test`, `example`, `bench`), `name` (the binary; `null` when it would come from a missing package name), `root` (the crate root file), `test`, `harness`, `required_features` and `proc_macro` |
| `nextest.test_name`, `name_match`, `filter` | the test's name from the crate root, `exact` or `prefix` (an `rstest` family), and the filterset |

Runner facts sit under the runner's own key (`nextest`), so another runner
can be added beside it for another language.
- `errors` is always last. Each names a `file`, a `kind`
  (`base_unanalyzable` or `current_unanalyzable`) and a `message`.

### JSON Lines and count

`--jsonl` writes one self-contained object per change: the two versions,
`root_dir`, `base`, `scope`, the package `coverage` (the same object as
in `--json`, `test_search` included, repeated on every line so a line read
alone still names the configuration and files that limited its dependents
and tests), and the change under `change`. An empty
comparison writes nothing, and file errors go to stderr.

`--count` prints the number of entries, symbol and file-level together,
followed by a newline. It never searches dependents or tests, so it is
cheap.

### When nothing is searched

The package is not captured at all for `--no-dependents`, for `--count`,
when no change is selected, and when every selected change is
formatting-only. JSON then reports `"dependents_searched": false`,
`"files_searched": 0` and `"test_search": null`, each change has
`"tests": null` with its `test_discovery.status` (`skipped` or
`formatting_only`), and the listing leaves out the cross-file line, the
`Tests` blocks and the "dependents listed" part of the summary.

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
- **Tests** are ordered by distance, selection (`changed_test`,
  `reference_path`, `file_fallback`), tier (`established`, `resolved`,
  `name_only`, then none), path, the test's position, then the target's
  kind (`lib`, `proc-macro`, `bin`, `test`, `example`, `bench`), the
  target's name and the test's name, each missing fact last, then the
  target's root and the unplaced reason (in the order of the
  [reason table](#unplaced-tests)).
- **Evidence** is ordered by position.

## Exit status

| Status | Meaning |
| --- | --- |
| `0` | The report was written, including an empty one and one with `inaccessible` or `limited_files` |
| `1` | A Git, base or manifest failure (nothing on stdout), a changed source that could not be analyzed (the other entries are still written, with errors last in JSON and on stderr otherwise), or stdout could not be written |
| `2` | An argument error: `--json-full`; two output modes; `--class formatting` without `--include formatting-changes`; `--include name-only`, `--include name-only-test-paths` or `--depth` with `--count` or `--no-dependents`; a `--depth` that is not a positive integer; an empty `--base=` |

`--count --no-dependents` is allowed. Argument errors are found before any
repository or file is read.

## Cache

The search reads the persistent database (`~/.tree-hugger.db`, or the path
in `TREE_HUGGER_DB`). Each stored analysis keeps an index of the names its
file uses and an index of the names it imports. The database answers which
files can mention a changed name, and only those files are analyzed for
their uses.

The search runs once for the changed declarations and once more for each
deeper level of `--depth`. The test search reuses those results; a
declaration only the test search needs is searched once per level, however
many changes reach it. Each run asks the database one question for all
of its files and all of their names together: the names come from every
declaration being searched at that level, normalized the way each file's
language compares identifiers. The database reads both indexes from one
consistent snapshot, so a concurrent writer cannot make the two indexes of
one file disagree. Each file gets one of two answers:

- **Known.** Both of the file's indexes are complete, and the answer lists
  the requested names they hold, possibly none. A file whose known answer
  holds none of its language's searched names is skipped without analyzing
  its uses, unless the loader rule below applies. When every file is
  skipped this way, the level analyzes no file at all.
- **Unknown.** The file has no stored analysis, or one of its indexes is
  missing or incomplete. The file takes the full-analysis path: a stored
  analysis that covers its uses is read, and repairs a damaged index on the
  way; otherwise the file is analyzed and stored with fresh indexes for the
  next run. Either way the result is judged by the same name rule as a
  known answer.

Searching for more names only makes the question longer; names that no
file holds add no work per file.

**The loader exception.** A JavaScript or TypeScript file can bind a
changed declaration without importing or using its name. In

```js
const { read: parse } = require("./api");
```

the file's indexes hold `require` and `parse`, never `read`. So a file
whose known answer holds `require`, or whose text writes a dynamic
`import(` (which no index records), is analyzed whenever its text spells a
searched name, here `read`. The resolver then decides whether `parse` is
`read`, exactly as without the cache.

An index that was damaged while its analysis stayed sound therefore costs
one run its shortcut, not its correctness: the next run can rely on the
rebuilt index again. With
`--no-cache`, every file is analyzed and judged by the same rule, so the
report is identical. See
[The Persistent Symbol Cache](./cache-design.md).

A database that cannot be used (corrupt, of another application or an
unknown layout, or locked past a short timeout) does not change the report:
every file is analyzed in memory, as with `--no-cache`, and stdout and the
exit status are the same. With `--verbose`, one line on stderr says why, in
every output mode:

```text
$ TREE_HUGGER_DB=broken.db hug --verbose blast-radius --count
cache: uncached fallback: corrupt database: file is not a database
1
```

Without `--verbose` nothing is printed.

Only facts read from one file's source are stored, such as a declaration's
`is_runnable_test` flag. Test placements, names and paths depend on the
manifest and on other files, so they are worked out again on every run from
the sources the run captured; Cargo is never invoked.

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
    dependents: DependentSearch::Search {
        depth: NonZeroUsize::MIN,
        include_name_only: false,
        include_name_only_test_paths: false,
    },
})?;
for entry in &report.entries {
    if let BlastEntry::Symbol(symbol) = entry {
        let found = symbol.dependents.as_ref().map_or(0, |found| found.dependents.len());
        println!("{:?} {}: {found} dependents", symbol.change.kind, symbol.change.qualified_name);
        for test in symbol.tests.iter().flatten() {
            println!("  test {} ({:?})", test.owner.qualified_name, test.selection);
        }
    }
}
```

`blast_radius` fails with a `ChangeRequestError` for a request failure and
reports unanalyzable sources in `report.errors`. Each `SymbolBlast` carries
`tests` (`Option<Vec<TestDependent>>`) and `test_discovery`
(`TestDiscoveryCoverage`), and a file-level entry is a `FileBlast`. The
dependent search alone is `tree_hugger::package_references`, over a
`PackageInventory` captured from a `PackageScope` (both in
`tree_hugger::package::references`); pass a base `PackageInventory`
(`PackageInventory::capture_base`) to trace removed declarations, and a
`depth` above one to follow dependents further. It finds no tests: test
discovery is available only through `blast_radius` and `analyze`, below.
[Using the Library](./library.md#blast-radius) has more.

### Analyzing two committed revisions

`blast_radius` compares the checkout on disk with a base commit, so its answer
depends on that checkout: an untracked file or an ignore rule can change it. A
tool that must give every machine the same answer, such as a CI planner, can
compare two committed revisions instead with
`tree_hugger::blast_radius::snapshot::analyze`. It covers one Rust package and
answers one question: which tests does each change reach?

You supply both revisions by implementing `SnapshotView`, which lists and reads
files. Everything comes from those two views. `analyze` reads no file on disk,
ignore rule, configuration, environment variable or cache.

This example keeps each revision in a map. A real view would read Git objects.

```rust
use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use tree_hugger::blast_radius::snapshot::{SnapshotRequest, SnapshotView, analyze};

struct Revision(BTreeMap<String, Vec<u8>>);

impl SnapshotView for Revision {
    fn files_under(&self, directory: &str) -> Vec<String> {
        let prefix = if directory.is_empty() { String::new() } else { format!("{directory}/") };
        self.0.keys().filter(|path| path.starts_with(&prefix)).cloned().collect()
    }

    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.0.get(path).cloned())
    }
}

let manifest = "[package]\nname = \"demo\"\nedition = \"2024\"\n";
let revision = |test: &str| Revision(BTreeMap::from([
    ("demo/Cargo.toml".to_string(), manifest.into()),
    ("demo/tests/api.rs".to_string(), test.into()),
]));
let base = revision("#[test]\nfn adds() { assert_eq!(1 + 1, 2); }\n");
let head = revision("#[test]\nfn adds() { assert_eq!(2 + 2, 4); }\n");

let report = analyze(SnapshotRequest {
    directory: "demo",
    base: &base,
    head: &head,
    changed: &["demo/tests/api.rs".to_string()],
    depth: NonZeroUsize::new(3).unwrap(),
})?;
let test = &report.changes[0].tests[0];
assert_eq!(test.name.as_deref(), Some("adds"));
assert_eq!(test.target.as_ref().map(|target| target.name.as_str()), Some("api"));
```

Pass every changed path in `changed`. Paths outside the package, in a package
nested inside it, or not Rust are ignored.

The report has four parts:

| Field | What it holds |
| --- | --- |
| `changes` | One entry per changed declaration, file-level edit or moved file, with the tests it reaches and why that list may be incomplete |
| `limits` | What limited every search: a file with a syntax error, an unreadable file, configuration that could not be used |
| `errors` | Changed files that could not be read or analyzed; their declarations are in no entry of `changes` |
| `tests` | Every test found in the head revision, once per test binary that compiles it |

Three things differ from `blast_radius`:

- A test selects itself even when only its formatting changed, and a
  formatting-only edit outside every declaration is a file-level change.
- An unreadable file is an error or a limit. It is never treated as deleted.
- Ignore files have no effect, because every committed file counts.

#### Deciding whether to trust a test list

Judge each change on its own. Its test list is complete only when all of these
hold:

- The report has no `errors` and no `limits`.
- The change's `uncertainties` is empty.
- The change is a declaration. File-level edits and moves have no name to
  search for, so their test lists are always empty.
- The list is not empty. A changed `#[test_log::test]` function, for example,
  reaches nothing because its attribute is
  [not a recognized test marker](#what-counts-as-a-test).

`uncertainties` holds reasons such as `NameOnly` (a test matched by name
alone) and `UnexpandedHelper` (the search stopped at the requested depth). Three
of them cover uses that the search for names cannot follow:

- `FileFallback`: the change is used outside every declaration, for example in
  a macro that may write tests. Every recognized test of that file is
  selected, but the ones the macro writes are not in the list.
- `UncertainCaller`: a declaration on the way may be used without its name (a
  `Drop` implementation) or be rewritten by an attribute macro (a fixture).
- `TextUse`: an attribute or a format string may use the declaration, or a
  helper that uses it. The reason gives that declaration's name and the first
  place, by path and line.

`TextUse` is needed because the search follows names written in code, and a
macro can use a function that is named only in text. Here `default_count` has one
caller the search can see, `direct`. The other test calls it through `serde`:

```rust
fn default_count() -> u32 { 3 }

#[derive(serde::Deserialize)]
struct Config {
    #[serde(default = "default_count")]   // TextUse: this line
    count: u32,
}

#[test]
fn direct() { assert_eq!(default_count(), 3); }

#[test]
fn through_serde() { assert_eq!(toml::from_str::<Config>("").unwrap().count, 3); }
```

A change to `default_count` lists `direct` and reports a `TextUse`, so you know to
run more than `direct`. These forms are read, in every file of the package:

| Written | What it may use |
| --- | --- |
| a key whose value is code in a string: `default = "helper"`, `from = "Wire"`, `default = "Config::made"` | the last name of the path. A type is also matched before the last name, and a change to one of a type's fields or variants counts as a change to the type |
| `with = "codec"` | also every function of the module or type `codec` |
| names outside strings: `default_value_t = helper(1)`, `#[case(helper(1))]`, `value_parser = parse` | the same names |
| a name inside a format string in a macro call: `"{LIMIT}"`, `"{:>LIMIT$}"` | a constant or a static |

A name also matches through a `use … as` rename, a re-export, a type alias, and
`cfg_attr`. Text that names no code is left out: comments, `doc`, `cfg`, lints,
`derive`, `serde`'s `rename` and `tag`, `clap`'s names and help text, a string
without a key such as `#[case("main")]`, and prose of several words. The arguments
of an attribute macro that Tree Hugger does not know are read in full.

A match compares names and proves nothing, so an unrelated declaration of the
same name gives a `TextUse` too. Some uses still go unreported:

- a name that a macro puts together from pieces, as `paste!` does with
  `[<make_ $kind>]`;
- a function an attribute macro calls by a convention of its own, without its
  name in the attribute;
- a name built inside a string without a key, such as `#[case("helper")]` when the
  test looks the function up by that text.

`hug blast-radius` does not report attribute or format-string uses, in text or in
JSON. Only `analyze` does.

Each test also says how certain its name is:

- `condition` is the `cfg` it depends on other than `test`, on the test itself
  or on a module or file around it: `#[cfg(unix)] mod sockets;` gives `unix` to
  every test in that module. The test may not exist on the machine you plan
  for.
- `ignored` is set by `#[ignore]`, also inside a `cfg_attr`.
- `expands` is set when the function may run under other names, as an `rstest`
  does with one name per case.
- `unplaced` gives the [reason](#unplaced-tests) no test binary is known; `name`
  is then `None`.

`tests` lists only functions written in the package's own files. Tests a
`macro_rules!` or `proptest!` call writes are missing from it, and so are tests in a
module file outside the package directory. Do not read a name's absence as
proof that a binary has no such test.

## Related pages

- [Using the `hug` CLI](./cli.md#blast-radius): the option table
- [Changed Files and Changed Declarations](./symbol-reports/changed-files.md):
  bases, eligible files and how declarations are compared
- [Scope-Aware References](./references.md): occurrences and confidence,
  the evidence behind `established` and `name_only`
- [Declared Type Relations](./type-relations.md): the `extends` and
  `implements` lists
