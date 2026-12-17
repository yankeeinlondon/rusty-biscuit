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
| an import in the declaration's own file (it names something elsewhere) | `use other::parse;` in `src/parse.rs` |
| a call, when the declaration is a module, namespace, interface or trait | `Shape()` for a changed `trait Shape` |
| an explicit uppercase `Type::` qualifier naming another type, when the package resolver gave no limit for the use | `Other::parse("q")` |
| a module-path segment that only qualifies a longer path | the `parse` in `demo::parse::parse()` is the module, not the function |
| in Rust, C and C++, a method-call form for a free function | `p.parse()`, `p->parse()` |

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
``` The base package is read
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
  its changes.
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
  "schema_version": { "major": 5, "minor": 3 },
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
`root_dir`, `base`, `scope`, the package `coverage` (the same object as
in `--json`, repeated on every line so a line read alone still names the
configuration and files that limited its dependents), and the change
under `change`. An empty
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
file uses and an index of the names it imports. The database answers which
files can mention a changed name, and only those files are analyzed for
their uses.

The search runs once for the changed declarations and once more for each
deeper level of `--depth`. Each run asks the database one question for all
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
