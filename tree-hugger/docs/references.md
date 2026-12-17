# Scope-Aware References

Tree Hugger can tell you where a declaration is used, which calls a function
makes, and whether a function calls itself. It answers from the syntax of
one file and the scoping rules of its language, and it never claims more than
that evidence proves: a name that could mean several things is reported as
uncertain, never guessed.

This page explains the ideas you need to read those answers. The rules for
each language, the full `hug refs` contract and other details are on the
[detail pages](#detail-pages).

## A first look

Take this Rust file, `src/lib.rs`:

```rust
use std::fs::read_to_string as slurp;

fn parse(text: &str) -> usize {
    text.len()
}

fn run(path: &str, other: &Parser) -> usize {
    let text = slurp(path).unwrap_or_default();
    let total = parse(&text);
    let parse = |s: &str| s.len();      // a local closure that shadows `fn parse`
    total + parse("x") + other.parse()
}

fn countdown(n: u32) -> u32 {
    if n == 0 { 0 } else { countdown(n - 1) }
}

struct Parser;
impl Parser {
    fn parse(&self) -> usize { 0 }
}
```

Three things in the file are called `parse`: the function, the closure in
`run`, and the method on `Parser`. A plain text search cannot tell them
apart. `hug refs` can, and it refuses to guess which one you mean:

```text
$ hug refs parse 'src/**'
error: `parse` names 3 declarations; select one with `--id` or a file-prefixed qualified name:
  src/lib.rs:3:1  function src/lib.rs#parse  ac4bb622…
  src/lib.rs:10:9  let src/lib.rs#run::parse  b51163dc…
  src/lib.rs:20:5  method src/lib.rs#Parser::parse  61c62346…
```

Asking for the function by its qualified name finds only the first call in
`run`. The second, `parse("x")`, calls the closure:

```text
$ hug refs 'src/lib.rs#parse' 'src/**'
References to private function parse(text: &str) -> usize src/lib.rs:3:1
References are resolved within the declaration's package: its own file by file-local lookup, written types and its own imports, and the package's other files by its language's import, include and path rules. A same-named use another file does not prove is never listed.
Directory searched: . (no enclosing package).

Established (Scoped to this declaration)
  src/lib.rs#run 7:1
    - Call parse 9:17

3 regions of this file have limited coverage; a reference there may be uncertain and is then not listed as established.
```

The method is called once, through `other.parse()`. Nothing in the file
proves what type `other` is at run time, so that call is listed as a
suggestion, not as an established reference:

```text
$ hug refs 'src/lib.rs#Parser::parse' 'src/**'
References to private method parse(self) -> usize [in type Parser] src/lib.rs:20:5
...
Name-only suggestions (same name, not proven to refer to this declaration)
  src/lib.rs#run 7:1
    - Call other.parse 11:32 — NameOnly, candidates: src/lib.rs#Parser::parse
```

`--callees` turns the question around and lists the calls `run` makes, with
a reason beside every call that is not bound to a declaration in this file:

```text
$ hug refs 'src/lib.rs#run' --callees 'src/**'
Callees of private function run(path: &str, other: &Parser) -> usize src/lib.rs:7:1
...
coverage: limited (indirect_dispatch)

  - Call slurp 8:16 — Scoped to an import (outside this file, no ID)
  - Call slurp(path).unwrap_or_default 8:28 — Unresolved (no binding or same-named declaration in this file)
  - Call parse 9:17
  - Call parse 11:13
  - Call other.parse 11:32 — NameOnly, candidates: src/lib.rs#Parser::parse
```

The rest of this page explains the terms in that output: occurrences,
owners, confidence, coverage, and the summaries built from them.

## Occurrences

An **occurrence** is one place where a name is used: a call, any other
read of a name, or (in Rust) a use of a field. Tree Hugger records each one with where it is written, the
code that contains it, and how sure the analysis is about what it refers to.

| Field | Meaning |
|---|---|
| `span` | The name token: one-based line and byte column, and half-open byte offsets, like every other span. |
| `kind` | `Call` when the name is what gets invoked (`f()`, a method name, `new X()`, a decorator, a shell command); `Usage` for every other read, macro invocations included. See [Invocation forms](references/invocation-forms.md). |
| `target` | The name as written. `target.qualified_name` is the written path or receiver through the name (`other.parse`, `Self::new`), absent for a name written alone; `target.id` is set only when the name is bound to a declaration record in the file. See [Identity and written names](references/identity-and-written-names.md). |
| `confidence` | `Scoped`, `NameOnly` or `Unresolved`; see [Confidence](#confidence). |
| `candidates` | For `NameOnly` only: the same-named declarations that might be meant, in declaration order. |
| `import_span` | For a name bound to an import only: the name token of that import. |
| `owner`, `owner_span` | The code the occurrence belongs to; see [Owners](#owners). |
| `field_use` | For a field use only (Rust, Go, C and C++): its `access` and its `receiver` as written, with the receiver's `receiver_span`; see [Field uses](#field-uses). |

Only reads and field uses are occurrences. The name in a declaration, everything an import
statement writes, comments, strings and attributes are not, and neither is a
keyword that only looks like a name (Java's inferred-type `var`, Rust's
`Self`). [Language support](references/language-support.md#what-is-not-an-occurrence)
lists the exact rules per language.

Two captures of the same token are one occurrence, and two calls on one line
are two. The one exception is a token that is both a value and a field (a
Rust shorthand field, a Go literal key under a named type; below). Occurrences are sorted by position, so the result
never depends on the order in which the analysis found them.

### Field uses

In Rust, Go, C and C++, each use of a struct field is an occurrence of the
field's name, with a `field_use` saying how it is used and what it is used
through. Other languages record no field uses. Given, in Rust:

```rust
pub struct Point { pub x: u8 }

fn demo(p: &mut Point, x: u8) -> u8 {
    p.x = 2;                       // Write, receiver `p`
    let q = Point { x: p.x };      // Initializer, receiver `Point`; then Read, receiver `p`
    let Point { x: got } = q;      // Pattern, receiver `Point`
    let r = Point { x };           // Initializer, and a read of the parameter `x`
    got + r.x                      // Read, receiver `r`
}
```

| `access` | Written as | `receiver` |
|---|---|---|
| `Read` | `p.x` anywhere but an assignment's left side, `&mut p.x` included | the value before the `.` (`p`, `self.a`) |
| `Write` | `p.x = …` and `p.x += …` | the value before the `.` |
| `Initializer` | `Point { x: 1 }` and the shorthand `Point { x }` | the struct path (`Point`, `geo::Point`, `Self`) |
| `Pattern` | `Point { x: px }`, `Point { x }` and `Point { x, .. }` in a pattern | the struct path |

A field use is always a `Usage`. A read or write has the written path
(`target.qualified_name` is `p.x`); an initializer or pattern field has
none. Its confidence is `NameOnly`, with the file's same-named fields as
candidates, or `Unresolved` when the file declares none: which field it is
depends on the receiver's type, which only the
[package resolution](references/language-support.md#package-resolution)
proves, from a written type. `hug refs` and `hug blast-radius` list a proven
field use as `resolved` (in the field's own file too) and carry its access
as `field_access`.

A shorthand keeps its own meaning as a value. In `Point { x }` the token
`x` is two occurrences at one span, in this order: the read of the local
`x` (bound like any other use) and the field use. In the pattern
`let Point { x } = q;` it binds a new local, which is no occurrence, so only
the field use is listed; a later `x` reads that local. A method call
(`p.x()`), a tuple index (`p.0`), a field's own declaration and anything
inside a macro's token tree or an attribute are not field uses.

Go, C and C++ write a field use through a selector or field access, and Go
also as a composite literal's key:

```go
func demo(p *Point, c *geo.Circle) int {
	p.X = 1                // Write, receiver `p`; so are `p.X++` and `p.X += 1`
	q := Point{X: 2}       // Initializer, receiver `Point`; also a value read of `X`
	a := struct{ X int }{X: 3} // Initializer, receiver `struct{ X int }`
	return q.X + a.X + c.Center.X + geo.Max // Read `q`, `a`, `c.Center`; `geo.Max` is no field use
}
```

```c
int demo(struct Point *p, struct Box *b) {
    p->x = 1;        /* Write, receiver `p`; so are `p->x++` and `(*p).x += 1` */
    b->origin.x = 2; /* Read of `origin` (receiver `b`), Write of `x` (receiver `b->origin`) */
    return p->cb();  /* a call occurrence, no field use */
}
```

| `access` | Go | C and C++ |
|---|---|---|
| `Read` | `p.X` anywhere but an assignment's left side or an increment | `p.x`, `p->x`, `(*p).x` anywhere but an assignment's left side or an increment |
| `Write` | `p.X = …`, `p.X += …`, `p.X++`, `p.X--` | `p->x = …`, `p->x += …`, `p->x++`, `--p->x` |
| `Initializer` | the key of `T{X: 1}`, where `T` is written as a named, package-qualified, generic or `struct{…}` type | none |

The receiver is the operand before the `.` or `->`, as written, or the
literal's type. Syntax alone cannot tell everything apart, so:

- a Go selector whose operand is a name the file imports (`geo.Max`) is a
  package member, an ordinary occurrence with no `field_use`;
- a Go selector that is not called is a `Read` even when it names a method
  (`f := p.Norm`); a called one (`p.Norm()`, `((p.Norm))()`) is a call;
- a Go key under a named type (`Point{X: 1}`) may as well be a map key or an
  index expression, so the token is both a value read and a field use, in
  that order; package resolution reads the literal's type and keeps only the
  one that applies. A key under `struct{…}` is a field use alone, and a key
  under a `map[…]`, slice or array type, or of an elided type
  (`[]Point{{X: 1}}`), is no field use;
- a C or C++ function-pointer field that is called (`o->cb()`,
  `((o->cb))()`) is a call occurrence and no field use. A designated
  initializer (`{ .x = 1 }`) is not a field use.

In `hug refs` and `hug blast-radius` evidence, a Go, C or C++ field use's
`written` text is its path with each run of whitespace as one space
(`((struct Point *)v)->x`), and a Go initializer is written with its type
(`Point{X`, where Rust writes `Point { x`).

## Owners

An occurrence's **owner** is the nearest enclosing named function, method or
constructor. Code that has no such declaration still keeps its occurrences;
`owner` is then absent and `owner_span` says which region the code belongs
to:

- File-level code: `owner_span` covers the whole file.
- Anonymous callables (closures, arrow functions, lambdas): `owner_span` is
  the callable itself, so two closures never merge.
- Rust `const` and `static` initializers inside a function: `owner_span` is
  the item, so they never count as calls the function makes.
- TypeScript and JavaScript class field initializers and static blocks:
  `owner_span` is the field or block, and its coverage is
  `Limited (ownership_unknown)` (see [Coverage](#coverage)).
- A parameter default belongs to its function, and a decorator to the code
  around the class (the file, for a top-level class).

```ts
function make(n = seed()) {}   // `seed()` is owned by `make`
class Widget {
  size = compute();            // owner absent, ownership_unknown
  @track run() {}              // `track` is owned by the file
}
```

Ownership is what makes "who calls this?" answerable without inventing
callers: a call inside a closure belongs to the closure, never to the
function that defines it.

## Confidence

Every occurrence carries one of three confidence levels:

| Confidence | Meaning | Has a target ID? |
|---|---|---|
| `Scoped` | The syntax and the language's visibility rules establish exactly one binding. | Yes for a declaration in the file; no for a name bound to an import (it names something outside the file) or to a local that has no declaration record. |
| `NameOnly` | Declarations with this name exist in the file, but the evidence cannot pick one. They are listed as `candidates`. | No. The candidates are suggestions. |
| `Unresolved` | No binding the analysis supports, and no candidate in the file. | No. |

To decide, Tree Hugger looks a name up the way the language does: from the
innermost scope (block, function body, closure) outward, and the first scope
that declares the name wins. A local `let parse` therefore hides
`fn parse`, as in the example above. Lookup never falls back to "any
declaration with this name". [Name lookup](references/name-lookup.md)
describes the walk, the scopes a name cannot cross, and the cases that make
a name uncertain.

`Scoped` describes the binding in the source, not which code runs. A call
through a trait object or a virtual method can still dispatch elsewhere,
which is why a method call on a receiver (`other.parse()`) stays `NameOnly`
unless the language's rules prove one declaration.

## Coverage

Some code cannot be analyzed with certainty: a call through a variable, a
macro whose expansion is unknown, or a language Tree Hugger has no lookup
rules for. Rather than return an empty answer that looks complete, Tree
Hugger reports **coverage** for every owning region (the whole file, and
each function body, closure or initializer that owns code; see
[Owners](#owners)): `Complete`, or `Limited` with one or more reasons
such as `indirect_dispatch` or `unexpanded_macro`.

In the example, `run` is `Limited (indirect_dispatch)` because of
`other.parse()`, and so is `fn parse`, because of `text.len()`. `countdown`
is `Complete`. `Complete` is never inferred from "nothing was found".
[Coverage and limitation reasons](references/coverage.md) lists every
reason.

### Occurrences are file-local; `hug refs` is package-wide

An occurrence is resolved from one file's syntax alone. A name bound to an
import is `Scoped` to that import, with no ID, because following the import
into another file means resolving modules, packages and build configuration,
which one file cannot settle.

`hug refs` and [`hug blast-radius`](blast-radius.md) go one step further.
They find the declaration's package (the nearest package manifest above
its file, such as `Cargo.toml`, `package.json`, `go.mod` or `pom.xml`) and
follow each import, include, re-export and module path of the package's
other files to the declaration it names, by that language's rules. A use in
another file is listed only when that route proves it; a same-named use
that the route does not prove is never listed. A [field use](#field-uses)
needs the package too, in the field's own file as well: its receiver's
written type, resolved the same way, proves which field it is. A method
called through a typed receiver (`p.norm()` with `p: P`) is proven the
same way in its own file, so `hug refs --callers` lists it. Every
`hug refs` report states this boundary, even an empty one.
[Package resolution](references/language-support.md#package-resolution)
lists the forms each language follows.

### Which languages resolve

Rust, TypeScript and JavaScript have full lookup rules and can produce
`Scoped` results. Every other supported language reports its occurrences
conservatively: never `Scoped`, and every region `Limited` with the reason
`unsupported_language`. [Language support](references/language-support.md)
has the rules for each language.

## Relationship summaries

Each declaration record carries three lists in `relations`, read from the
occurrences in the order they appear in the file, each target once:

- `references`: what the record's own code refers to: the `Scoped` targets
  with an in-file ID, plus the imports a `Scoped` occurrence is bound to.
- `dependencies`: only those imports.
- `referenced_by`: the owners of `Scoped` occurrences that target the
  record.

`NameOnly` and `Unresolved` occurrences make no edge, and neither does an
occurrence without an owner, so nothing invents a caller:

```rust
fn a() {}
fn main() { a(); a(); }           // main.references = [a]; a.referenced_by = [main]
fn shadow() { let a = 1; a; }      // the local `a`, never an edge to `fn a`
fn go(x: Widget) { x.a(); }        // NameOnly: no edge to any `a`
const TOP: () = a();               // owner absent: no edge
fn wrap() { let c = || a(); }      // the closure owns the call: no edge for `wrap`
```

A language without lookup rules establishes nothing, so its records have no
summary edges, though its occurrences are still reported.

## Direct recursion

`semantics.is_recursive` says whether a function, method or constructor
calls itself directly. Only the calls its own region owns count: a nested
closure or function has its own region.

```mermaid
flowchart TD
    A[Semantics requested] --> B{A Scoped call to its own ID?}
    B -->|yes| Y[Yes]
    B -->|no| C{Region Complete, and no call that might be to itself?}
    C -->|yes| N[No]
    C -->|no| U[Unknown]
```

A call "might be to itself" when it is `NameOnly` with the callable among
its candidates, `Unresolved` with the callable's name, bound to an import
whose original name is the callable's name (`use crate::f as g;` inside
`f`), or, in a constructor, a call of its own class. A declaration without a
body is `Unknown`. A proven self-call is `Yes` even when the rest of the
body is uncertain.

```rust
fn countdown(n: u32) -> u32 { if n == 0 { 0 } else { countdown(n - 1) } } // Yes
fn leaf() -> u32 { 1 }                                                    // No
fn keep() { let _f = keep; }          // No: a value, not a call
fn call(cb: fn()) { cb(); }           // Unknown: indirect_dispatch
impl S { const C: fn() = Self::f; fn f() { Self::C(); } } // f: Unknown: indirect_dispatch, the call is to C
impl W { fn m(&self) { self.m(); } }  // Unknown: NameOnly receiver call
fn log() { println!("x"); }           // Unknown: unexpanded_macro
fn a() { b() } fn b() { a() }         // No, No: mutual recursion is not direct
```

Mutual recursion is not detected: `is_recursive` covers direct self-calls
only.

## Using the library

Occurrences are computed only when a query asks for them:

```rust
let query = SymbolQuery::new()
    .kinds([SymbolKindV2::Function])
    .capabilities([Capability::Occurrences]);
let index = file.query(&query)?.index;
// index.occurrences and index.reference_coverage describe the whole file
```

- `Capability::Occurrences` requires `References`, and `Semantics` requires
  `Occurrences`, so recursion always reads the same evidence the occurrences
  show. `SymbolQuery::complete_index()` (and `hug --json-full`) includes
  all three.
- The evidence describes the **whole file**, whatever kinds the query
  selects: a functions-only query still reports occurrences inside types and
  at file level, and a target or owner may be a record that is not in
  `symbols`.
- `References` without `Occurrences` builds the summaries and then drops the
  evidence; `occurrences` and `reference_coverage` are then empty, meaning
  "not computed".
- Declaration-only queries do no reference work at all.
- `TreeFile::reference_evidence()` is a shortcut for an `Occurrences` query
  that selects no declarations:

```rust
let file = TreeFile::new("src/lib.rs")?;
let evidence = file.reference_evidence()?;
for occurrence in &evidence.occurrences {
    println!("{} {:?} {:?}", occurrence.target.name, occurrence.kind, occurrence.confidence);
}
```

The persistent cache stores the evidence with each file's analysis and checks
it against the source before serving it; damaged or contradictory evidence
is recomputed, never read as "no references" (see
[Cache Design](./cache-design/robustness.md#reference-evidence)). These fields are part
of record schema 5.1; [Upgrading from schema 4.x](references/upgrading-from-schema-4.md)
explains what changed for older consumers.

## `hug refs`

`hug refs` shows this evidence for one declaration: where it is referenced
(the default), only its incoming calls (`--callers`), or the calls its own
body makes (`--callees`).

```sh
hug refs parse 'src/**'                                   # references to `parse`
hug refs 'src/parser.rs#Parser::parse' --callers 'src/**' # incoming calls only
hug refs --id <ID> --callees 'src/**'                     # calls the declaration makes
```

Give one selector, a name or `--id`; a name that matches more than one
declaration is an error that lists each match. Incoming rows are split into
**Established** (`Scoped` to the declaration), **Resolved** (proven by
package resolution: uses in other files, and in its own the uses only a
written type or path proves, such as field uses and typed method calls) and
**Name-only suggestions**, and `--json` writes the same report as one
envelope.
[`hug refs` in full](references/hug-refs.md) covers selection, every row
type, the JSON shape and the cache behavior.

## Detail pages

- [Invocation forms](references/invocation-forms.md): when an occurrence is
  a `Call` and when a `Usage`, language by language.
- [Name lookup](references/name-lookup.md): the scope walk and the scopes a
  name cannot cross.
- [Language support](references/language-support.md): the Rust and
  TypeScript/JavaScript rule tables, the other languages, what imports
  bind, and which names are never occurrences.
- [Coverage and limitation reasons](references/coverage.md): every region
  and every reason.
- [`hug refs` in full](references/hug-refs.md): the command's complete
  contract.
- [Identity and written names](references/identity-and-written-names.md):
  written paths, raw and escaped identifiers, and import provenance.
- [Upgrading from schema 4.x](references/upgrading-from-schema-4.md): what
  changed in the meaning of the relationship fields.

## Related pages

- [Symbol Reports](./symbol-reports.md): the declaration commands and their
  output formats.
- [Using the `hug` CLI](./cli.md): every command and flag.
- [Symbol Records](./symbol-records.md): the record schema these
  fields belong to.
- [Declared Type Relations](./type-relations.md): declared bases and implemented
  interfaces, which follow the same lookup boundaries.
- [Cache Design](./cache-design.md): how reference evidence is stored and
  validated.
