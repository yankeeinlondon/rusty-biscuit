# Language Support

Part of [Scope-Aware References](../references.md).

This page holds the per-language rules: what each language resolves within
one file, what an import binds, which names are never occurrences, and how
the package resolvers follow a use into the package's other files
([Package resolution](#package-resolution)).

Rust, TypeScript and JavaScript resolve the forms marked **Resolved** below.
JavaScript shares TypeScript's query and lookup rules but has no type names.
Every other language reports occurrences conservatively. Their targets are
never `Scoped`, and every region they own has `Limited` coverage with the
reason `unsupported_language`. A limited language never yields an empty
result that looks complete.

## Rust

| Rule | Behavior | State |
|---|---|---|
| Block vs function scope | Each `block`, function body, closure, `match` arm, `if`/`while`/`for`/`loop` body, inline `mod` body, trait, `const` and `static` is a scope; so is every item with generic parameters, so they never leak out. | Resolved |
| Item and module boundaries | Code inside a nested item (`fn`, `const`, `static`, type, trait, `impl`) sees the items of the blocks around it but not their `let`s, parameters, pattern bindings or generic parameters; an `impl` or trait member still sees its `impl`'s or trait's generic parameters. An inline `mod` sees only what it declares or imports, plus earlier `macro_rules!` macros. | Resolved |
| Declaration order | `let` is visible only after its statement, so `let f = f();` reads the *outer* `f` in its initializer. Items (`fn`, `struct`, `const`, `static`, `mod`, `use`) are visible throughout their block, before or after; a `macro_rules!` macro only after its definition. | Resolved |
| Shadowing | The latest preceding `let` of a name in a block wins; an inner scope's binding hides every outer one. | Resolved |
| Parameters and patterns | Function and closure parameters, including destructured ones, bind in the body; `while let`/`match` arm/`for` pattern bindings bind in their arm or body; an `if let` binding (and each `let` of a chain) only from its `let` to the end of the consequence, never in `else`; a `let … else` binding after the statement, never in its `else` block. A struct-pattern field shorthand (`S { x }`) is a pattern name like any other. | Resolved |
| Pattern names: binding or constant | Spelling decides nothing: Rust's naming conventions are lints. A pattern name written with `mut`, `ref` or `name @ …` always binds. A bare name, in any pattern (`let`, `let … else`, parameters, closure parameters, `for`, `match` arms, `if let`, `while let`, nested in tuple, struct, slice, or `&` patterns), is looked up where it is written, as rustc does: when it reaches a `const`, a unit struct or a `const` generic parameter, the pattern **reads** that declaration (a `Usage`, `Scoped` to it), and so does every use of the name in the arm or body; when it reaches a function, a local or nothing, it **binds** a new local, so `fn F(x: fn()) { if let F = x { F(); } }` calls the local (a call through a value) and is not recursive. `None` (the prelude's unit variant) and `Self` never bind. When an import or glob `use` is reached first, the file cannot tell whether it supplies a constant: in a refutable pattern (`match`, `if let`, `while let`, `let … else`) the name is then a `NameOnly`/`Unresolved` usage and every use of it is uncertain; in an irrefutable one it binds, because only a unit struct or a single-valued constant could be matched there. Declarations follow the same rule: a pattern name that reads a declaration, or whose identity is unknown in a refutable pattern, is never listed as a variable by `hug symbols` (no declaration is proved), and neither is the path of a tuple-struct pattern (`Some` in `Some(x)`), a range bound or path pattern in `if let` (`MAX` in `1..=MAX`, `E::A`) or a TypeScript/JavaScript parameter default (`a` in `b = a`). A binding nested in a pattern with `mut`, `ref` or `@` (`Some(mut x)`), or a bare `match` arm name, binds but has no declaration record either (the declaration query does not capture those forms); `let mut x` and a `mut x` parameter are listed. | Resolved; unknown identity through an import or glob |
| Name categories | Types (`struct`, `enum`, `trait`, `type`, `mod`, generic type parameters) and values (`fn`, `const`, `static`, `let`, parameters) are separate. A tuple or unit struct is in both, and macros are their own category. A `use` binding enters every category, because the file alone cannot tell which one it names. | Resolved |
| Imports and aliases | `use a::b as c;` binds `c` locally (`Scoped`, no target ID), and so does every name a `use` brings in: `use a;` binds `a`, `h` in `use a::{g::h};`, `a` for the `self` in `use a::{self, b};`, and `z` in `extern crate y as z;` (never `y`). The import record keeps the source path and the original name `b`. A glob `use a::*;` never binds a unique target: it is an [on-demand import](#what-an-import-binds) record and binds nothing. | Resolved |
| Associated items | Methods, fields, variants and associated consts are not lexical names: a bare `f()` never reaches an `impl` member. `impl` and trait headers resolve in the enclosing scope, never in the impl body. | Resolved |
| Paths | `Self::f()` and `Type::f()` are `Scoped` only when `Type` (or the self type of the `impl` around `Self`) resolves to one in-file struct or enum and exactly one inherent `impl` of it declares `f`; `Enum::Variant` resolves the same way. Any other path keeps its written qualifier and is `NameOnly` or `Unresolved`; so is a rooted path (`::f`, `::m::f`), which is never looked up lexically and so never binds a shadowing `let` or parameter. Calling a path that names a value (`Self::C()` or `(S::C)()` with `const C: fn() = Self::f`), or whose candidates include a value, keeps the binding or candidates but is a call through a value: the constant's initializer is never followed. | Resolved; Limited (`indirect_dispatch`) for calls of a value |
| Method calls | `x.f()` and `self.f()` are `NameOnly` with in-file `f` methods as candidates: trait dispatch and auto-deref can select another implementation. | Limited (`indirect_dispatch`) |
| Nested callables | A closure is an anonymous owner. A nested `fn` is its own owner and is visible in its enclosing block. Calling a variable or parameter (a closure held in a `let`) is a call through a value. | Limited (`indirect_dispatch`) for calls through a value |
| Macros | `name!(…)` is a `Usage` of the macro. Written names in arguments, including `default` in `vec![Value::default()]`, are also usages. The terminal token supplies the span and a qualified path preserves its source spelling. The expansion leaves the enclosing region's call coverage limited. | Limited (`unexpanded_macro`) |

A call such as `Wrapper::pick(value)` outside the feature gate of its
in-file inherent member keeps the written path without a scoped target.
Another impl can supply `pick` when the gate is off. A call such as
`Self::pick(self)` inside the shared gate can still establish that target
from the file.

## TypeScript and JavaScript

| Rule | Behavior | State |
|---|---|---|
| Block vs function scope | `let`, `const`, `class` and block-level `function` are block scoped; `var` is function scoped. | Resolved |
| Declaration order | A block's `let`/`const`/`class` hides the outer name for the **whole** block, even before its declaration (the temporal dead zone). `function` and `var` are hoisted. | Resolved |
| Parameters | Plain, default, rest and destructured parameters bind in the function and are visible to later defaults and to the body. A default is evaluated before the body runs: it sees the parameters and everything outside the function, never a declaration of the body (`let`, `const`, `class`, `function` or `var`). When the parameter list holds an expression (a default, or a computed key in a destructured parameter), the body's `var`s form their own scope, so in `function g(x = f()) { var f = () => {}; }` the default calls the outer `f`, while every `f` in the body, before or after the `var` and in closures, is the body's `f`, and a body `var` named like a parameter is the body's own copy. Without such an expression a `var` named like a parameter declares the parameter again, so a use of that name is `NameOnly` with both declarations as candidates. A direct `eval` in the body limits only the body, never the defaults. | Resolved |
| Expression names | A named function, generator or class expression (`const g = function f() { f(); }`) binds its name only inside itself: its parameters, body and, for a class, its `extends` clause. Inside, `f` is `Scoped` with no target ID (the expression has no declaration record) and hides any outer `f`; outside, `f` is the outer declaration. A self-call through that name proves nothing about an outer function of the same name, which keeps its own recursion verdict. | Resolved |
| Calls through values | Calling a `const` bound to a function or class expression calls that function. Calling any other variable or parameter is a call through a value. | Limited (`indirect_dispatch`) for calls through a value |
| Loop and catch bindings | `for (let …)`, `for…of`/`for…in` and `catch (e)` bind in their statement. | Resolved |
| Export clauses | A local export reads its binding: `k` in `export { k }`, `export { k as j }` and `export = k` is `Scoped` to `k`. The exported name (`j`, `default` in `export { k as default }`) names the module's export and is no occurrence, and nothing in a re-export from another module is one either (`export { k as j } from "m"`, `export * as ns from "m"`, `export { default } from "m"`, TypeScript `export type { T } from "m"`), since those names are the other module's exports, never a local `k`. TypeScript `export as namespace X` declares a global name (no occurrence); `export import A = N.S` binds `A` like `import A = N.S` and reads `N`. Export records and their re-export flags are unchanged. | Resolved |
| Name categories (TypeScript) | `interface` and `type` are types only; `class`, `enum` and `namespace` are both; `function`, `var`, `let` and `const` are values. Type-only imports (`import type { F }` or `import { type F }`) bind only the type category: a local `function F() { F(); }` remains a proved self-call while `let x: F` uses the import. `typeof F` queries the value category even inside a type expression. | Resolved |
| Imports and aliases | `import { a as b }` binds `b`; `import * as ns` binds `ns`; a default import `import d from "m"` binds `d`; TypeScript `import q = require("m")` binds `q` and `import R = N.S` binds `R` (`N` is read). The original name is kept in the import record, never bound and never an import of its own. | Resolved |
| Members | Class and interface members are not lexical names. `this.f()` and `obj.f()` are `NameOnly`. | Limited (`indirect_dispatch`) |
| Class field initializers and static blocks | References resolve lexically, but the owner is absent and the region limited. | Limited (`ownership_unknown`) |
| Decorators | Evaluated in the scope enclosing the class, and owned by it. | Resolved |
| Dynamic access | `obj[name]()` and other calls of computed values never bind a unique target. A name inside a `with` body that the body does not declare, and a name inside a function holding a direct `eval(…)` that the function does not declare, is never `Scoped` (`NameOnly` or `Unresolved`), so it proves no caller and no recursion. An optional `eval?.(…)` or tagged ``eval`…` `` is no direct `eval` and hides no name. | Limited (`indirect_dispatch`; `unsupported_binding_form` for a direct `eval` and `with`; an optional `eval` only `indirect_dispatch`, a tagged one nothing) |

## Every other language

| Language | Scope captures today | Occurrences reported | State |
|---|---|---|---|
| Go | blocks, functions, `if`/`for`/`switch`, func literals | identifiers, call targets, package selectors and package-qualified values (`geo.Max`), selector callees (`x.m()`, `pkg.F()`), [field uses](../references.md#field-uses) (`p.X`, `T{X: 1}`) | Limited (`unsupported_language`) |
| Python | module, functions, classes, comprehensions | identifiers, call targets, attribute objects, decorators | Limited (`unsupported_language`) |
| Java | blocks, methods, constructors, lambdas, loops, `catch` | identifiers (including method names), annotations, `new` types | Limited (`unsupported_language`) |
| C# | blocks only | identifiers, invocation targets, `new` types, attributes | Limited (`unsupported_language`) |
| C | translation unit, functions, compound statements, loops | identifiers, call targets, field-access objects, field callees (`s.cb()`), [field uses](../references.md#field-uses) (`p.x`, `p->x`) | Limited (`unsupported_language`) |
| C++ | as C, plus classes, namespaces, lambdas, templates, `catch` | as C, plus namespace qualifiers and method callees (`obj.m()`, `obj.template m<T>()`) | Limited (`unsupported_language`) |
| Scala | blocks, functions, lambdas, template bodies, `for` | identifiers, call targets, annotations | Limited (`unsupported_language`) |
| Swift | statements, functions, types, control flow | identifiers, call targets, navigation targets | Limited (`unsupported_language`) |
| PHP | classes, interfaces, traits, enums, functions, methods | names, variables, call targets, class constants | Limited (`unsupported_language`) |
| Lua | chunk, functions, control-flow blocks | identifiers, call targets, table objects | Limited (`unsupported_language`) |
| Perl | blocks, named subs | variables, bareword calls, method names, package names | Limited (`unsupported_language`) |
| Bash, Zsh | function bodies only | variable expansions, command names, words | Limited (`unsupported_language`) |

The scope captures exist, but several of them sit on declaration or import
nodes rather than bodies (Python imports, C++ function declarators, PHP
classes). None of these languages captures call targets separately from
other uses, so their scope trees and call coverage cannot yet support
`Scoped` results. Their occurrences are `NameOnly` with every same-named
declaration in the file as a candidate, or `Unresolved`; `kind` is `Call`
where the invocation syntax shows it.

A name that only reads something is an occurrence in these languages too,
never a declaration that would hide it: a parameter's type and default
value (`def g(x=external)` in Python, `void g(W x, int y = external)` in
C#), a PHP constant's value (`const B = A;`) and a PHP parameter default
are listed as usages, and the only candidates of `external`, `W` or `A` are
their real declarations. `hug refs external` therefore selects the function
alone, not an invented parameter of the same name.

A Java qualified name is an import only inside an `import` clause, and only
its final segment is: `import a.b.C;` imports `C`, `import a.b.*;` imports
everything in `b`, and `import static a.b.C.m;` imports `m`. Every other
qualified name is read where it is written, with its
[written path](identity-and-written-names.md#written-paths), exactly like a qualified type (`p.q.A x;`): a
qualified annotation, and every operand of a module directive.

```java
class A {}
@p.q.A class G {}
// ^ ^ ^ `p` and `q` are usages; `A` is a usage written `p.q.A`,
//       a suggestion for the class `A`. The file imports nothing.
```

```java
module m {
    requires a.b;
    exports p.q to x.y, z.w;
    uses a.b.C;
    provides a.b.C with d.e.D, f.g.F;
}
// every segment is a usage (`C` written `a.b.C`, `D` written `d.e.D`, …);
// `hug imports` lists nothing for this file
```

A C# `using` directive imports one name, and every other name in it is
read, the same way: `using A.B;` and `using static C.D;` import their last
segment (`B`, `D`; the record's `source` is the whole path), `global using`
and `using global::A.B;` likewise, and an alias directive imports its alias
(`using E = F.G;` imports `E` from `F.G`, whose `F` and `G` are reads; a
pointer or tuple target such as `using unsafe P = int*;` has no original
name). C# is limited, so a later `E` is an `Unresolved` usage, never bound
to the import.

```csharp
using A.B;      // `A` is a usage; `B` is the import, no occurrence
using E = F.G;  // `E` is the import; `F` and `G` (written `F.G`) are usages
```

A Swift selective import (`import struct Foo.Bar`, and likewise with
`typealias`, `class`, `enum`, `protocol`, `func`, `var` or `let`) imports
the one name it binds: the record is named `Bar`, its `source` is the path
`Foo.Bar`, and the module `Foo` is a usage. A whole-module import names the
module path it imports (`import Foo.Sub` is the import `Foo.Sub`), and no
segment of that path is an occurrence.

```swift
import struct Foo.Bar  // `Bar` is the import; `Foo` is a usage
import Foo.Sub         // the import `Foo.Sub`; neither segment is an occurrence
let z = Bar            // a usage (Swift is limited: `Unresolved`, never bound)
```

## What is not an occurrence

An occurrence is a read of a name, or a Rust, Go, C or C++
[field use](../references.md#field-uses) (writes and pattern fields
included). These are not reads, so they are never occurrences in any
language:

- Declaration names, including the name of a TS/JS named function,
  generator or class expression, and declarations no symbol record reports,
  such as a generic parameter or a pattern binder (see
  [Declaration names in the other languages](#declaration-names-in-the-other-languages)).
- Built-in syntax markers that only look like names, such as Java's
  inferred-type `var` or a Lua `<const>` (see
  [Syntax markers in the other languages](#syntax-markers-in-the-other-languages)).
- Comments, strings and attributes.
- Rust lifetimes, loop and block labels, and the Rust `Self` keyword.
- The wildcard `_` in Rust, Go, Swift and Scala: `_ = f()` discards a value
  and names nothing. In Python, JS/TS, Lua, C/C++ and C# `_` is an ordinary
  name, so a read of it is an occurrence.
- Everything inside a Rust `use` or TS/JS `import` statement or a TS/JS
  re-export (`export … from "m"`), and the exported name of a TS/JS export
  (`j` in `export { k as j }`).
- The name any import binds. In the other languages an import's qualifier
  segments are reads (`a` and `b` in Java `import a.b.C;`, Scala
  `import a.b.C` or Python `from a.b import c`, `b` in Python `import a.b`);
  only the bound name is excluded (see
  [What an import binds](#what-an-import-binds)).

Two captures of the same token are one occurrence; two calls on one line
are two. Occurrences are sorted by span, then owner span, kind, written
target and confidence, so the result never depends on the order the queries
match in.

## What an import binds

An import record (`hug imports`, `FileSymbolIndex::imports`) is the one name
an import brings into the file, at that name's token. Its `source` is the
path as written, and an alias also keeps the `original_name` it renames. The
token is never an occurrence, so an import that recorded a name it does not
bind would hide a real read, and one it missed would leave its name as a
read. An **on-demand import**, which binds no single name (`import a.b.*`),
is one record named by the last segment of the path it opens, with that name
as `alias` and `*` as `original_name`.

| Language | Import records (name ← written form) | Reads |
|---|---|---|
| Rust | `a` ← `use a;`; `h` ← `use a::{g::h};` (`source` `a::g`); `f` ← `e as f` (original `e`); `a` ← the `self` in `use a::{self};`; `z` ← `extern crate y as z;` (original `y`); on demand: `b` ← `use a::b::*;` (`source` `a::b`) | none: nothing inside a `use` is an occurrence |
| TypeScript, JavaScript | `d` ← `import d from "m"`; `b` ← `{ a as b }` (original `a`); `ns` ← `* as ns` (original `*`); TypeScript `q` ← `import q = require("m")`, `R` ← `import R = N.S` (original `N.S`) | `N` in `import R = N.S` |
| Python | `a` ← `import a.b` (`source` `a.b`: only `a` is bound); `c` ← `import a.b as c` (original `a.b`); `y` ← `from m import x as y` (original `x`); `annotations` ← `from __future__ import annotations` (`source` `__future__`); on demand: `b` ← `from a.b import *`, `.` ← `from . import *` | every other module path segment (`b` written `a.b` in `import a.b`, `a` and `b` in `from a.b import c`) and an aliased original (`x`) |
| Scala | `C` ← `import a.b.C` (`source` `a.b.C`); `b` and `d` ← `import a.b, c.d`; `D` ← `import a.{D}` (`source` `a.D`); `F` ← `E => F` or `E as F` (original `E`), including unbraced `import a.E as F` (`source` `a.E`); symbolic names and qualifiers work too (`import a.+`, `import a.+.C`, `import a.{C as ++}`); backticks stay as written; a hidden alias (`C as _`) binds nothing; on demand: `b` ← `import a.b.*` or `a.b._`, `a` ← `import a.given` or a selector wildcard `a.{_, given T}` (original `given` when it opens only given instances) | qualifiers (`b` written `a.b`), a rename's original, a hidden selector (`x` in `x => _`), a `given` selector's type |
| PHP | `A` ← `use A;`; `B` ← `use A\B;` (`source` `A\B`); `C` ← `use A\B as C;` (original `B`); `B` and `D` ← `use A\{B, C as D};` (`source` `A\B`, `A\C`); `use function` and `use const` alike | qualifiers and an aliased original |
| Go | `fmt` ← `import "fmt"` or the raw-string `` import `fmt` `` (`source` the path without quotes); `f` ← `import f "a/fmt"` (original `fmt`); `_` ← `import _ "a/fmt"` (a blank import binds nothing); on demand: `fmt` ← `import . "a/fmt"` | none (the path is a string) |
| Java, C#, Swift | see [Every other language](#every-other-language) | |
| C, C++, Lua, Perl, Bash, Zsh | none: `#include`, `using namespace`, `require`, `use` and `source` are not import records | their operands are ordinary occurrences |

```scala
import a.b.C              // `C` is the import; `a` and `b` (written `a.b`) are usages
import a.{D => E, F}      // `E` and `F` are imports; `D` is a usage
import a.b.*              // an on-demand import named `b`; `a` is a usage
import a.*                // an on-demand import named `a`; no qualifier read
import static a.*         // the same on-demand record convention
```

```python
import a.b         # `a` is the import (source `a.b`); `b` is a usage written `a.b`
from c import *    # an on-demand import named `c`
```

Within a supported import form, comments do not change its bound names. A comment is never an
import's name or original, it never ends a path early, and in Scala it never
decides whether a path segment is the bound name or a qualifier. A `source`
or written path that spans a comment keeps it as written; a TypeScript
entity alias's original is the target without its comments, because its
last segment is what [direct recursion](../references.md#direct-recursion) compares.

```typescript
import D /* note */ = N.S;  // `D`, original `N.S`
import E = N. /* note */ S; // `E`, original `N.S`
```

```scala
import a /* note */ .b.C   // `C`, source `a /* note */ .b.C`; `b` written `a /* note */ .b`
import a.b. /* note */ *   // an on-demand import named `b`, source `a.b`
import C /* note */, d.E   // `C` and `E` are both imports
```

## Declaration names in the other languages

The token that declares a name is never an occurrence, even when the
declaration is not reported as a symbol record. Only the reads around it
are listed:

```java
class T {}
class G<T> { T f(T x) { return x; } }
//      ^ declares the type parameter: not an occurrence
//           ^   ^ read `T`: usages (suggestions for the class `T`)
```

A declared name written as a path declares every one of its segments, so
no segment is an occurrence: a package, module or namespace path (Java
`package a.b;` and `module a.b`, Scala `package a.b`, Perl `package A::B;`,
PHP `namespace A\B;`, C# `namespace A.B`, C++ `namespace A::B` and
`namespace A::inline B`, TypeScript `namespace A.B` and `module A.B`) and a
Swift whole-module import path. A C++ type declared through a qualified
name (`union A::U {}`, `enum class A::E {}`) declares only its last name;
the qualifier `A` reads the enclosing scope. This holds in TypeScript too,
whose namespace prefix is never bound to a same-named class:

```typescript
class A {}
namespace A.B { export function f() {} } // `A` declares: no occurrence
let x: A;                                // reads the class: Scoped to `A`
```

The declaration sites below are recognized by their syntax, never by
spelling (except Scala's own rule that a lower-case pattern name binds and a
capitalized one, or one in backquotes, reads a stable identifier). Bounds,
constraints, defaults, iterables, initializers, computed keys and later
uses stay occurrences, a bare name included: in `int k = xs;` only `k` is
the declaration, and `xs` is a usage.

| Language | Declaration names that are not occurrences, beyond reported declarations |
|---|---|
| Java | type parameters (`<T extends Bound>`), a compact constructor's name, statement labels, pattern binders (`o instanceof P p`, `case String s`, record pattern components), `try` resources, annotation types (`@interface A`, top-level or nested; a later `@A` reads) and their elements, module names (`module m`, `open module a.b`; directive operands read), package names |
| Scala | type parameters (also variant, higher-kinded, polymorphic-function and type-lambda ones, `[X] =>> F[X]`), named context bounds (`[T: Ord as o]`), abstract `type` members, `given` names, package clauses (statement, stacked and braced) and package objects, an import rename's new name (`import a.{b => bb, c as cc}`: `b` and `c` read), named tuple element names (`(x: Int)`), lower-case names bound by `val`/`var` patterns, `case` patterns (`x @ …` binders whatever their spelling) and `for` enumerators (`x <- xs`, `y = …`) |
| Go | type parameters, a type switch's `t :=`, a `select` case's `m := <-ch` (not `m = <-ch`) |
| Python | `from __future__ import` feature names and aliases (an aliased feature `division as d` reads `division`), PEP 695 type parameters (`T`, the name of `T: Bound`, `*Ts`, `**P`), a `type` alias's name, lambda parameters, `*args`/`**kwargs` with annotations, `match` captures (sequence, mapping values and `**rest`, class pattern arguments, `as` aliases), assignment, `for` and `with … as` targets including starred and nested ones. `del`, `global`/`nonlocal` names and augmented assignment targets stay occurrences |
| C++ | defaulted and pack type parameters, template-template parameter names, range-`for` variables, structured bindings (`auto [a, b]`), namespace aliases and namespace names, `struct`/`class`/`union`/`enum` names that are defined or declared alone (`enum class E;`, `enum class G : int;`; an explicit specialization `S<int>` reads `S`), destructor names in declarations (`~C()`, `C::~C()`), lambda init-captures (`[z = xs]`) |
| C# | `catch` variables, declaration and designation patterns (`x is C p`, `x is var v`, `case C q`, `{ … } named`), delegate and destructor names, `static` constructor names, event names with accessors (`event Action E { add {} remove {} }`; in `IFace.E` only `E`), `extern alias` names (a later `A::T` reads `A`), namespace names, statement labels, query variables (`from`, `let`, `join`, `into`), tuple element names |
| Swift | macro names (`macro foo() = …`; a call `foo()` reads), precedence group names (`precedencegroup P`; `higherThan: P` and an operator's `: P` read), external parameter labels and `_`, closure parameters, parameter packs (`each T`; `repeat each T` reads), `let`/`var` pattern names (`if let`, `guard let`, `while let`, `case let`, tuple patterns, `for (i, j) in`), setter and observer parameter names, capture-list initializers (`[k = o]`; `[weak self]` reads), enum associated-value and subscript labels |
| PHP | namespace names, promoted constructor parameters (`private int $p`, `&$p`), variadic parameters (`...$xs`), `catch` variables, `static` variables, destructuring targets (`[$a, $b] = …`, `list($a, $b)`, in `foreach` too; a key before `=>` reads) |
| Perl | package names (`package A::B;`, `package A::B v1.0 { … }`), `for my $x`/`foreach our $x` iterators (a `for $x` without `my`/`our` reads), signature parameters |
| Lua | literal table keys (`{ field = v }`; `{ [key] = v }` reads the key), labels (`::name::`) |
| Bash, Zsh | the operands of `declare`, `typeset`, `local`, `export` and `readonly` (and Zsh `integer`, `float`) after their options: `local x`, `typeset +x y`, `declare -f g`. Only a declaration with a value (`local x=1`) is a reported record, so a bare `local x` is excluded without one. An expansion operand (`local $v`) reads, and so does any word passed to an ordinary command (Bash has no `integer` builtin, so `integer i` there is a command and `i` a usage) |
| C | `struct`/`union`/`enum` names that are defined or declared alone (also reported records); an elaborated use (`struct S x;`, a parameter `struct S *p`, `typedef struct S T;`) reads `S` and is no record |

Recognizing a declaration adds no record, no candidate and no binding: the
language stays `Limited (unsupported_language)` and its reads stay
`NameOnly` or `Unresolved`.

## Syntax markers in the other languages

Some tokens the reference queries capture as names are built-in syntax: they
read no binding, so they are never occurrences and never suggestions for a
declaration that happens to share their spelling. The same spelling in a
name role is still an occurrence:

```lua
local const = 1
local x <const> = const
--       ^ the variable attribute: not an occurrence
--                ^ reads the local `const`: a usage
```

```java
void g() { var x = factory(); int var = 1; use(var); }
//         ^ the inferred-type marker: not an occurrence
//                                              ^ reads the variable `var`: a usage
```

Each marker is recognized by its grammar role. Where that role also holds
real names, only the one spelling the language reserves there is a marker:

| Language | Markers that are not occurrences | Still occurrences |
|---|---|---|
| Java | a bare `var` as the type of a local variable (with or without `final`), an enhanced `for` variable, a `try` resource, an explicitly typed lambda parameter (`(var z) -> z`) and a record pattern component (`P(var a)`) | a variable named `var` and its reads; `var` as a field, parameter or return type, or qualified (`a.var`) |
| Lua | the attribute of a local variable (`<const>`, `<close>`) | the initializer and every other read of a local named `const` or `close` |
| C# | `global` in `global::X.Y` (also in `using global::System.Text;`) | the path's names (`X`, `Y`), an `extern alias` qualifier (`A::T`) |
| PHP | `self`, `static` and `parent` (any letter case) as a type (`: static`, `?self`, `self\|null`), after `new` and after `instanceof` | a method named `static`, `self` or `parent` and its calls (`$this->static()`, `static::static()`), a constant `C::self` |
| Swift | in a `precedencegroup` body, each directive name (`associativity`, `assignment`, `higherThan`, `lowerThan`) and the value of `associativity` (`left`, `right`, `none`); every word of a pre-Swift 3 operator body (`infix operator +++ { associativity left precedence 140 }`); the platforms of `#available(iOS 13, *)`; the name of a built-in attribute (`@objc`, `@escaping`, `@_spi`; list below), every identifier argument of `@available`, `@objc`, `@convention`, `@inline` and `@exclusivity`, and an attribute argument's label (`of:`); the operands of an `#if`/`#elseif` condition (`os(macOS)`, `DEBUG`, `canImport(UIKit)`) | the group named after `higherThan` or `lowerThan`, an operator's group (`infix operator +++ : P`), a property wrapper, result builder or global actor name (`@W`, `@MainActor`), `@Sendable`, the arguments of any other attribute (`@Wrapper(message)`, `@derivative(of: f)`'s `f`), and any variable named like a marker (`left`, `macOS`, `DEBUG`), with its reads |
| Bash, Zsh | the options of `declare`, `typeset`, `local`, `export` and `readonly` (`-i`, `+x`, through `--`) | any word passed to an ordinary command (`grep -i`); the operands after the options are declaration names (see [Declaration names in the other languages](#declaration-names-in-the-other-languages)) |

Java has reserved `var` as a type name since Java 10, so no class may be
called `var` and a bare `var` in these slots is the marker. Source written
for Java 9 or earlier could name a type `var`; a file that declares one
(a class, interface, enum, record, annotation type or type parameter) or
imports one by name with an ordinary single-type import (`import a.b.var;`)
can only be such source, so there every `var` in these slots stays a usage
of that type:

```java
class var {}
class R { void g() { var x = make(); } } // `var` is a usage of the class
```

Other imports prove nothing, and the marker is excluded: an on-demand import
(`import a.b.*;`, `import static a.B.*;`), an import that writes `var` only as
a qualifier (`import p.var.T;`), and a static import, even one ending in
`var`. A static import names a static field or method as readily as a
member type, so it is no evidence of a type:

```java
import static p.Methods.var;
record G() {
    void g() { var x = var(); }
    //         ^ the inferred-type marker: not an occurrence
    //                 ^ calls the imported method `var`: a call
}
```

In the slots where Java never infers a type (fields, method
parameters, return types) a bare `var` is always a usage.

PHP reserves `self`, `static` and `parent` as class names, so in a type,
`new` or `instanceof` operand they always mean the class around the code;
`static::f()` and `self::K` write them as a scope, which was never an
occurrence. C#'s implicitly typed `var`, C++ `auto` and the modifiers of
every other language are not captured at all. A contextual keyword that can
name a declaration stays an occurrence: C# `dynamic` and `nameof`, Go `any`
and `comparable`, Python's soft keywords `match` and `type` used as names.
Swift's `Self` also stays a usage: a declaration can take that name only in
backquotes (``func `Self`()``), so it never becomes a suggestion.

A Swift attribute's name slot holds both built-in attributes and real types
(a property wrapper `@W`, a result builder, a global actor `@MainActor`, an
attached macro), so a name there is a marker only when it is spelled as one
of the compiler's built-in attributes, which the compiler matches before it
looks for a custom attribute. The list is the Swift 5.10 one (the language
the pinned grammar parses): `available`, `objc`, `nonobjc`, `objcMembers`,
`discardableResult`, `escaping`, `autoclosure`, `convention`, `inline`,
`inlinable`, `usableFromInline`, `frozen`, `main`, `testable`, `unknown`,
`unchecked`, `retroactive`, `preconcurrency`, `exclusivity`,
`dynamicCallable`, `dynamicMemberLookup`, `propertyWrapper`,
`resultBuilder`, `globalActor`, `attached`, `freestanding`, `backDeployed`,
`specialize`, `derivative`, `differentiable`, `transpose`, `noDerivative`,
`storageRestrictions`, `requires_stored_property_inits`,
`warn_unqualified_access`, `NSCopying`, `NSManaged`, `NSApplicationMain`,
`UIApplicationMain`, `LLDBDebuggerFunction`, `GKInspectable` and the `IB…`
attributes (`IBAction`, `IBDesignable`, `IBInspectable`, `IBOutlet`,
`IBSegueAction`), plus every `_`-prefixed name (`@_spi`). A spelling that
also names a real type stays a usage: `@Sendable` (the `Sendable` protocol)
and `@MainActor`. Only the arguments of `@available`, `@objc` (selector
pieces), `@convention`, `@inline` and `@exclusivity` are all keywords; any
other argument is an expression and stays a read except for its label
(`@derivative(of: f)` reads `f`, `@_spi(Internal)` keeps `Internal`):

```swift
@objc func h() {}
// ^ a built-in attribute: not an occurrence
struct S { @W var q: Int }
//          ^ a property wrapper type: a usage
```

### Argument and tuple labels

A label is not a read either. A named argument names a parameter of the
callee and a tuple label names an element, so neither reads a binding in
view, while the value written after it does:

```python
x = 1
f(x=x)
# ^ the label: not an occurrence
#   ^ reads the module's `x`: a usage
```

| Language | Labels that are not occurrences | Still occurrences |
|---|---|---|
| Python | a keyword argument's name (`f(x=v)`, `class K(metaclass=M)`) | the value |
| C# | a named argument (`f(x: v)`) and a named attribute argument (`[A(x: 1)]`) | the value; a member assigned in an attribute or object initializer (`[A(X = 2)]`, `new C { X = 1 }`) |
| PHP | a named argument (`f(x: v)`) | the value |
| Swift | a call's argument label (`f(x: v)`), the labels of a function reference (`f(x:)`, `#selector(f(x:))`), tuple labels in an expression (`(x: v)`), a type (`(x: Int)`) and a pattern (`case (x: let a, y: _)`) | the value, a member (`t.x`), a dictionary key (`[k: v]`) |
| Scala | a named argument, an assignment written directly in an argument list (`f(x = v)`, `new C(x = v)`) | the value; a parenthesized assignment (`f((x = 2))`) |
| Perl | the word before a fat comma (`x => v`), which Perl quotes | the value; a call `x()` |
| Go | a field key of a composite literal whose type is a written `struct { … }` (a [field use](../references.md#field-uses) instead) | the value; a map key (`map[K]V{X: 1}`) and the key of a literal of a named type (`T{X: 1}`), which the grammar cannot tell from a map key or array index (also a field use) |

TypeScript and JavaScript capture no property key (`{ x: y }`), and their
shorthand (`{ x }`) is a read. A Rust struct field key (`S { x: y }`) is a
[field use](../references.md#field-uses), and its shorthand (`S { x }`) is
both a read and a field use. C and C++
designators (`.x = v`) and Lua table keys (`{ x = v }`) are never captured.

Like a declaration name, a marker adds no record, no candidate and no
binding, and changes no coverage: the language stays
`Limited (unsupported_language)`.

## Package resolution

The occurrences above are resolved within one file. `hug refs` and
`hug blast-radius` then hand every use the file leaves unproven to a
**package resolver**, built for each run from every source of the
declaration's package (nothing it derives is stored). The resolver answers
one question per use: which declaration of the package, if any, does it bind
to?

```mermaid
flowchart LR
    U[A use another file's lookup leaves unproven] --> R{Package resolver}
    R -- exactly one declaration --> P[proven: resolved, with the route followed]
    R -- another declaration, or nothing in the package --> X[not listed]
    R -- cannot tell --> L[name_only, with a resolution limit]
```

A use is proven only when the language's own rules leave exactly one
binding. Anything else is a [resolution limit](#resolution-limits), never a
guess. Every supported language has a resolver; the sections below list
what each one proves and which forms it reports as limited. In every
language a member is proven only through a receiver whose type is written.

### Rust

The resolver reads the package's `Cargo.toml` and builds one module tree per
crate root, following Cargo's target rules. Each target uses its own
edition when it declares one, or the package edition otherwise. A package
without an edition uses Rust 2015. A package with `edition.workspace = true`
takes that value from the captured workspace manifest within the same
checkout. Use `workspace = "../workspace"` in `[package]` when Cargo's
workspace location is explicit. An unavailable workspace edition limits
package resolution.

An explicit target claims its name and path within its own kind. For example,
`[[bin]]` with `name = "probe"` and `path = "tools/probe.rs"` suppresses
automatic discovery of `src/bin/probe.rs` and `src/bin/probe/main.rs`. An
example also named `probe` can still have its own root. A suppressed file
can still participate through an authored `mod` declaration. When an
inferred target has competing paths, a package reference through that
target stays limited until the manifest selects a path.
An ignored conventional entry can still compete during target discovery.
Its path informs that decision, while the symbol scan follows the normal
ignore rules.

In Rust 2015, an explicit target list, including `bin = []`, disables
automatic discovery for that kind by default. Set `autobins = true` to
discover other binaries alongside that list. The corresponding `auto*`
flags control the other target kinds.

A captured `build.rs` is a separate crate when `[package]` omits `build`
or sets it to `true`. Set `build = false` to disable it, or set
`build = "tools/build.rs"` to choose a script inside the package. The
resolver reads the selected script and its modules as source. Invalid build
settings and unsupported build-script arrays yield a located configuration
diagnostic.

A literal `#[path = "wiring"]` on `mod scope { mod inner; }` redirects
`inner` to the `wiring` directory. A top-level attribute uses the
directory containing the Rust source file. A nested attribute uses the
enclosing inline module's directory. An inner `#![path = "wiring"]` in
the inline module can supply the same redirect. An out-of-line module's
source can use an inner `#![path]` attribute to find conventional child
modules beside that file.

A conditional or unsupported directory redirect limits evidence through
affected child paths. Declarations authored directly in the inline
module can still resolve. For example, given
`#[cfg_attr(feature = "alt", path = "wiring")]` on `mod scope`,
`scope::inner::pick()` stays limited while `scope::local()` can resolve
to a function defined in the body of `scope`. If another module already
loads `wiring/inner.rs`, a relative reference inside that file or its
children stays limited when the redirect can give it another position.

A source file can have several authored module placements within or across
crates. The resolver checks a reference in every placement. For example, if
two parents mount `shared.rs` as `child`, a `super::pick()` call is limited
when the parents supply different declarations. An anchored
`crate::left::pick()` can still resolve when all placements agree. Explicit
paths such as `crate::left::child::run()` and `crate::right::child::run()`
resolve to the same authored `run` declaration. Each concrete owner of a
shared `impl` participates in member lookup.
An omitted module placement can hide an `impl Shape for Value {}` that
supplies a trait default. For example, `mod shape;` has two candidate files
when both `shape.rs` and `shape/mod.rs` exist. If either candidate supplies
an impl, dot calls and qualified calls in the affected crate or on its
types report limited evidence when lookup depends on trait fallback.
Direct fields and definite inherent members still resolve when they take
precedence.

| Form | Example | Result |
|---|---|---|
| Crate roots | `src/lib.rs`, `src/main.rs`, `src/bin/*.rs`, `tests/`, `examples/`, `benches/`, explicit `path`, the `auto*` flags, and the selected build script | Proven; binaries, tests, examples, and benches can reach the library by its crate name, including through a Rust 2015 `extern crate` import |
| Modules | `mod parse;` reaching `parse.rs` or `parse/mod.rs`, and literal paths for out-of-line modules and inline child directories | Proven |
| Imports | `use crate::parse::parse;`, `use super::super::x;`, `use a::b as c;` | Proven, route `import` |
| Re-exports | `pub use point::Point;`, a chain of them, and an aliased one searched under the name it exposes | Proven, route `reexport` |
| Globs | `use crate::geo::*;`, including keyword globs (`use super::*;`), globs in a function body and cyclic globs | Proven, route `glob` |
| Paths | `crate::a::f()`, `self::f`, `Type::f`, `Self::f`, `Enum::Variant`, and paths written inside macro calls | Proven |
| Members | `p.x` where `p: &Point` is written; struct literals, constructors returning `Self` or the type, field chains through declared field types; fields in struct literals and patterns | Proven when the written type identifies a concrete declaration |
| Traits | A positive `impl Shape<u8> for Circle` contributes one `implements` site at `Shape` with the written `Shape<u8>`. A direct or renamed import of the self type can identify a same-file owner. An empty impl for a type in another file has an ownerless site. A supertrait such as `Shape<Item = u8>` keeps its own header site. | Proven when the trait path resolves |
| Shadowing | a local that hides an import | Excluded |
| Outside | `std::`, `core::`, `alloc::`, or a route through another crate | A known outside path is excluded from current package targets. A surviving outside binding can limit a historical match. The path written below another crate's name is kept, so a workspace search can follow it into that package (planned for reports; see [Blast Radius](../blast-radius.md#dependents-in-other-packages-of-a-workspace-planned)). |

| Form | Limit |
|---|---|
| two globs binding one name differently | `ambiguous_binding` |
| competing target roots (`src/bin/probe.rs` and `src/bin/probe/main.rs`), competing module files (`foo.rs` and `foo/mod.rs`), a recursive module placement, a placement graph beyond the resolver's expansion budget, or placements that disagree on the binding | `ambiguous_module_route` |
| competing bindings or written receiver types under `#[cfg]`, or a conditional or unsupported `#[path]` | `conditional_declaration` |
| a file no crate root reaches, or a package without `Cargo.toml` | `module_not_in_tree` |
| several trait or impl candidates for one member | `multiple_member_candidates` |
| a receiver whose type is not written (`make().x`, an untyped `let`) | `unwritten_receiver_type` |
| item-position macros, `macro_rules!` bodies, `$crate`, generic parameters, type aliases, `Deref` | `unsupported_form` |
| items declared inside a block, or names exposed to possible bindings inside a macro argument | `unmodeled_scope_rule` |
| an outside wildcard may supply the name, or an outside binding survives a removal | `outside_scope` |

In a Rust 2015 submodule, `use api::parse;` and `::api::parse()` start at
the current crate's root. An ordinary `api::parse()` can still reach a
local module. Starting in Rust 2018, the bare import also starts in the
local scope and the leading `::` starts in the extern prelude. An
explicit `crate::api::parse()` starts at the crate root in all editions.
The same rules apply inside blocks, through re-exports, and to paths
written in macro arguments.

Rust looks for a binding in the nearest block that supplies the name in
the requested namespace. For example, an inner `use crate::geo::*;` that
supplies the type `Point` shadows an outer named import of another
`Point`. Named imports take precedence over globs in their own scope.
A value-only `fn Point()` leaves the outer type visible in `p: Point`.
In `let p: Next = Next::make(p.x)`, the initializer reads the previous
`p`. The new binding starts after the statement, including after a
`let … else` failure arm. A `for` pattern starts in the body. A successful
`if let` or `while let` pattern shadows the outer binding in later
conditions and in the body. Untyped pattern receivers remain limited.
An explicit closure parameter type, as in `|p: Point| p.x`, supplies the
receiver type inside the closure.

A bare pattern such as `Some(READY)` can read an imported constant. An
unconditional route proves the constant from the pattern and leaves its
binding visible to a macro argument in the body. If the name introduces
a local instead, the pattern supplies no dependency on a package item.

Paths in macro arguments use the same package lookup as ordinary paths.
For example, `pass!(crate::api::union /* separator */ ::create())`
looks up `create` through `crate::api::union` and keeps the written path.
The resulting usage appears in incoming refs. It is outside the call-only
directions because the macro determines what runs.

When a macro argument can introduce a binding, the surrounding scope may
no longer identify a token's target. In `matches!(callback, Some(build) if build())`,
both `build` tokens stay limited. This also applies to guardless patterns
in `matches!` and its directly imported aliases, closure parameters,
and imports or declarations written inside an argument. A root such as
`crate::api::build()` can still prove a target in the guard. A value-only
binding leaves a type or module qualifier available. A nested module or
impl can change the context of a relative `self`, `super`, or `Self` path.

An import path such as `use geo::Point;` can use a block-local import of
`geo` visible where that path is written. When a glob supplies that
qualifier and an outer scope supplies a different `geo`, the import is
ambiguous.

Raw identifiers and their ordinary spellings share a binding. For example,
`use crate::geo::Shape;` can resolve `impl r#Shape<u8> for Kid {}`. The
report keeps the written `r#Shape<u8>`.

Type parameters can shadow concrete types in an annotation, field type,
constructor qualifier or return type, or impl header. For example, in
`fn call<Point>(p: Point)`, the parameter's member references are limited.
`p: crate::geo::Point` establishes the concrete type instead. The type
parameter leaves value bindings such as a tuple struct's constructor
available.

A gated binding with no viable alternative can still prove a target.
A gated named import leaves a same-scope wildcard candidate visible, and
a gated block import leaves candidates from outer scopes visible:

```rust
use crate::baseline::*;
#[cfg(feature = "alternate")]
use crate::alternate::Point;

// Point::area is conditional if both routes supply different Point types.
fn area(point: Point) -> u8 { point.area() }
```

An unconditional named import can shadow a same-scope wildcard. If both
routes lead to the same declaration, the report uses the unconditional
route when one exists. Qualified paths and re-exports preserve gating
from each hop. Different declared types of gated locals, parameters or
chained fields limit the member use. A gated binding can also compete with
the package library's crate name or an implicit prelude binding. For
example, a gated package `String` import can compete with the standard
library's `String`. A `no_std` crate uses the core prelude, which still
supplies names such as `Option`, `Some`, and `drop`. A module with
`no_implicit_prelude` can still import a prelude explicitly.

A named or wildcard re-export can take a route outside the package.
For example, if `pub use crate::local::min` changes to
`pub use std::cmp::min`, the unchanged calls through that route have
`outside_scope` evidence for the removed package function. The same
rule applies to paths in macro arguments and authored `impl` clauses.
An outside wildcard can supply both types and values. An unrelated
`std::cmp::min` that already reached the standard library in the base
is excluded from the removed function's report.

A field read can follow built-in references and an identified standard
`Box`, `Rc`, or `Arc` to its referent. The resolver recognizes prelude `Box`
and the pointer types in `std` and `alloc`, including named imports,
re-exports, and globs of the modeled standard modules. For example,
`use std::rc::Rc as Shared;` supplies the standard receiver for
`p: Shared<Point>`. An opaque external glob can hide the prelude name.
`::std::boxed::Box<Point>` can still establish the standard type from its
explicit root. An external type imported as `Box` keeps its own identity
and limits lookup with `outside_scope`. When a written type is missing
from a package import, the pinned base can prove a dangling member use if
the current sources are complete. A recovered target module instead
limits the use with `incomplete_sources`.

For a dot call, Rust tries the written receiver, its shared and mutable
borrows, then repeats that search after dereferencing. An inherent method
that is visible from the caller's module and matches the written receiver
directly can prove the call. For example, `p.clone()` on `&Point` can
prove a public `Point::clone(&self)`. A private `clone` in a sibling
module cannot supply that call, so a visible derived `Clone` may keep the
site limited. On
`Rc<Point>`, an earlier candidate may supply the method. An explicit
`Point::clone(&p)` uses qualified lookup.

Availability follows the module placement and any enclosing block as well
as the attributes on the impl and member. For example, if
`#[cfg(feature = "fast")] mod fast;` supplies an inherent `Value::pick`
and an in-scope trait also supplies `pick`, outside callers receive limited
evidence when the feature can change which method wins. A call under the
same activation gate can still prove the inherent member. For example, a
recursive call inside a directly gated method can prove that method. Inner
`#![cfg(...)]` attributes can gate a module, impl, or method body. A
conditional lint setting such as `#[cfg_attr(feature = "fast", allow(dead_code))]`
leaves the item's availability definite.

Later candidates need more evidence. For example, when `Cursor`
implements `Iterator`, a call to `value.count()` on an owned `Cursor`
can use the trait before borrowing `value` for `Cursor::count(&self)`.
A standard trait impl whose defaults are outside the package can limit
fallthrough with `multiple_member_candidates`. Authored package trait
methods and built-in derives can also supply earlier candidates, including
derives inside nested conditional attributes. An
opaque extension trait imported by name, as `_`, or through a glob
limits fallthrough with `outside_scope`. These limits also prevent
a surviving call from being marked dangling after a removal.
[Rust method lookup order](https://doc.rust-lang.org/reference/expressions/method-call-expr.html#candidate-search)

An implicit prelude uses its crate's edition. Rust 2021 adds `TryFrom`,
`TryInto`, and `FromIterator`, and Rust 2024 adds `Future` and
`IntoFuture`. In Rust 2018, for example, `value.try_into()` may need an
explicit import of `std::convert::TryInto` after removal of an inherent
method. The selected standard or core prelude also governs ordinary type
and value references.

An authored prelude glob can supply a blanket conversion even with
`no_implicit_prelude`. For example, `use ::core::prelude::v1::*` can make
`value.into()` use `Into` before Rust borrows the receiver for an
inherent method. The 2021 and 2024 preludes also supply `TryInto`. These
imports count inside blocks and through package re-exports. An authored
2024 prelude also brings `IntoFuture` into scope. A visible
conversion can also compete with a package trait method reached through
`Value::into(value)`, including an impl of `Into` for a different
destination type.

Qualified calls and constructor-local initializers check the same member
visibility. A trait impl can supply a receiver call only when the caller
can reach that trait in scope, for example through `use crate::api::Rank as _`.
An explicit `Rank::rank(value)` names the trait declaration through its
written path. A definite inherent item takes precedence in qualified
lookup. Qualified lookup checks trait fallbacks when an inherent
member is unavailable. For example, `Cursor::count(value)` can still
reach an `Iterator` method.

A method also needs an applicable impl. For example, `Value<u8>::clone`
can be proven from `&Value<u8>` or `Value::<u8>::clone`. A written
`Value<u16>` rules that specialization out. The same check applies to
written const arguments, trait methods, and custom dereference. A written
type or explicit argument list supplies any supported omitted defaults in
the declaring type's scope. For example, with
`struct Packet<T, const N: usize = 16>(T)`, `impl<T> Packet<T>`
and `Packet::<u8>::read` both use the default `16`. Bare expression
paths and literals can leave arguments open to inference. Inferred
arguments, unmodeled default expressions, and unproven trait bounds can
leave a call as `multiple_member_candidates`.
A constructor carries the instantiation in its declared return type into
later member lookup. An ordinary field belongs to the named declaration
for every instantiation of that type.

Each explicit `*` removes one written layer, including a raw pointer.
`self: Rc<Self>` supplies the written receiver in the method body. A
compatible inherent method with that receiver can prove a direct dot
call.

An impl header such as `impl Picks for Access`, where
`type Access = Wrapper`, leaves the impl's owner unresolved because
Tree Hugger stops at the type alias declaration. Calls on `Wrapper`
stay limited when that impl could supply the selected member, including
a method inherited from a trait default. An import rename such
as `use crate::Wrapper as Access` still resolves to `Wrapper` and can
establish the impl's owner.

Different receiver types can implement the same trait. With
`impl Picks for Value` and `impl Picks for &Value`, a call to
`v.pick()` on `&&Value` stays limited when the reference impl can win
before Rust reaches the nominal impl. This also applies when the reference
impl uses a type alias or supplies a trait default. A shallow `&Value` call
can still prove the nominal `pick(&self)` at its first receiver candidate.
`Value::pick(v)` selects the written owner and rules out an impl known to
require a reference or standard pointer. A generic trait can also supply
multiple impls of the same type through different trait arguments. When
the arguments that select an impl are uncertain, calls stay limited.

The standard library supplies iterator impls for mutable references and
boxes. For a `Value` that implements `Iterator`, `v.count()` on
`&mut Value` or `Box<Value>` stays limited for `Value::count`. Even when
a wrapper method forwards to the underlying type, the source call can
bind to the wrapper. For example, `v.next()` on `Box<Value>` stays
limited, while `v.next()` on `&mut Value` can prove `Value::next` at
the first receiver position. A written `Value::count(v)` still uses
the named owner. The same receiver order applies to the standard
`DoubleEndedIterator`, `ExactSizeIterator`, and `Ord` wrappers. For
example, `v.min(other)` on two `Box<Value>` values can use the box's
`Ord` implementation before reaching an authored `Value::min`.

A custom `Deref` can supply an alternative when a feature gate makes a
direct method or field conditional. For example, if `Wrapper::pick` is
feature-gated and `Wrapper` dereferences to `Target`, a call to
`value.pick()` can reach either declaration. The package reports keep
the call as limited evidence, including when the dereference impl is
written as `impl Deref for Access` with the type alias above. The same
rule applies to field reads and writes. When `value.inner` can select
another field after dereferencing, `value.inner.leaf` and
`value.inner.measure()` also stay limited because the type of `inner`
is uncertain. A qualified call such as
`Wrapper::pick(value)` and fields in a `Wrapper { ... }` literal or
pattern select the written owner. When the receiver has no direct
member, a possible custom dereference can limit lookup with
`unsupported_form`.

An unreadable or invalid `Cargo.toml` disables the resolver and is
reported as a configuration limit.

### TypeScript and JavaScript

One resolver covers both languages, since a TypeScript file can import a
JavaScript one. It reads `package.json` and `tsconfig.json` (a JavaScript
importer reads `jsconfig.json` when there is one).

| Form | Example | Result |
|---|---|---|
| Imports | `import { a as b } from "./m"`, default and namespace imports, TypeScript `import x = require("./m")` | Proven, route `import` |
| Re-exports | `export { a } from "./m"`, `export * as ns from "./m"`, `export * from "./m"` (an explicit name wins over a wildcard), import then export | Proven, route `reexport` or `glob` |
| Local exports | `export function f`, `export { a as b }`, `export default f` | Proven |
| CommonJS exports | a literal `module.exports = { a, b: c }`, `exports.x = f` | Proven |
| CommonJS `require` | a literal specifier (`"./m"`, `'./m'`, or a template without `${}`) when `require` is not shadowed, bound by a `const`, or a `let`/`var` the file never assigns again: `const m = require("./m")` then `m.a()`; `const { a } = require("./m")` then `a()`; `const { a: b } = …` (or `{ ["a"]: b }`, `` { [`a`]: b } ``) then `b()`; `const b = require("./m").a` (or `["a"]`) then `b()`. The same holds with a type annotation on the declarator (`const { a: b }: T = require("./m")`, `const m: any = require("./m")`), in a later declarator of the statement, in an `export const`, and with the call in parentheses or behind TypeScript `as`, `satisfies` or `!` | Proven, route `import` |
| Specifiers | relative paths, probed as the exact file, the TypeScript substitution (`./a.js` → `a.ts`), added extensions, then `index` files; `paths` (exact key, then longest prefix) and `baseUrl` | Proven |
| Self-name | `import { f } from "app/parse"` through the package's own `exports`, with the conditions the use proves (`import` or `require`, `default`, and `types` for TypeScript) | Proven |
| Members | `m.x` through a namespace import; a static member of an imported or local class, enum or namespace; `p.x` where `p: P` or `p = new P()`; `this` in a class method | Proven |
| Relations | `class C extends A` and `class C implements I` with the base imported, also under an alias (`import { A as B }`, or a re-export alias imported under another); a base qualified by a namespace import (`extends ns.A`, `implements ns.I`, also with comments between the names or generic arguments: `extends ns /* c */ . A<T>`), proven as the namespace's member; an instantiated base (`extends A<string>`), proven by its name | Proven |
| Outside | a bare specifier that is not the package's own name, `node:*`, a blocked `exports` subpath | Excluded |

| Form | Limit |
|---|---|
| `import()`, including a local destructured from one (`const { a: b } = await import("./m")`, or a callback parameter: `import("./m").then(({ a: b }) => b())`, also a `function` callback); `require` of a computed specifier; a shadowed `require` | `dynamic_import` |
| an untyped receiver | `unwritten_receiver_type` |
| union, nested or array types; `export =`; `export import`; a default import of a CommonJS module; inherited members; `#imports`, absolute specifiers and URLs | `unsupported_form` |
| a default in a destructured `require` (`const { a = f } = require("./m")`, `const { a: b = f } = …`), a pattern nested in one (`const { a: { b } } = …`), or a fallback for the module (`const { a: b } = require("./m") \|\| {}`, also `??` and `(require("./m") \|\| {}).a`, because the fallback may supply a member of its own): each local is a limited use of the member written as the key, `a` | `unsupported_form` |
| a computed key that is not a literal (`const { [k]: b } = require("./m")`, `require("./m")[k]`): the local may be any member, so each of its uses is a limited use of each changed declaration the file is searched for | `unsupported_form` |
| a rest element (`const { ...m } = require("./m")` then `m.a()`) | `unwritten_receiver_type` |
| a reassigned `let` or `var`; a bare name no import binds (it may be a global); a renamed destructured local whose name the file declares again | `unmodeled_scope_rule` |
| several files tied in one probe step (`a.ts` and `a.d.ts`) | `ambiguous_module_route` |
| colliding wildcards, conflicting explicit exports | `ambiguous_binding` |
| a specifier that leaves the package | `outside_scope` |
| a conditional re-export | `conditional_declaration` |
| an unusable `tsconfig.json` or `jsconfig.json` (invalid, `extends`, `references`) | `unsupported_config`, for bare specifiers only; relative imports are still proven |

A local taken from a `require` result is followed by the member's
exported name, so a call through a renamed local is found even though the
file never spells the member as a use:

```js
// use.js: `parse()` is a resolved use of `read` in api.js
const { read: parse } = require("./api");
function run() { return parse(); }
```

A use that the file's own scoping binds to another declaration of the same
name (an inner `function read()`) is that declaration's, not the member's.

### Python

The resolver maps each `.py` file to its module from the package root, in a
flat or `src/` layout; `pyproject.toml` bounds the package but does not
change resolution. Stub files (`.pyi`) are not modules.

| Form | Example | Result |
|---|---|---|
| Relative imports | `from .math import add`, `from . import math` | Proven, route `import` |
| Absolute imports | `from pkg.math import add`, `import pkg.math` then `pkg.math.add`, `import pkg.math as m` then `m.add` | Proven |
| Forwarding | `__init__.py` re-exporting `from .math import add as plus`, followed hop by hop | Proven, route `reexport` |
| Wildcards | `from .m import *` when `m` has a literal `__all__` (without one, names starting with `_` are skipped) | Proven, route `glob` |
| Scopes | function, comprehension, class body (only when innermost), module, star imports, then builtins; shadowing by parameters, locals and comprehension variables; imports inside functions | Proven or excluded |
| Members | an annotated parameter or local (string annotations too), a local assigned once from a package class, `self` and `cls`, `Point.norm`; inherited members when every base is a package class | Proven |
| Bases | `class C(Point)`, `class C(math.Point)` | Proven |

| Form | Limit |
|---|---|
| `global` or `nonlocal`, a module name bound more than once, a binding in a comprehension or class body that hides the name, `setattr`/`delattr` or `Cls.attr = …` | `unmodeled_scope_rule` |
| an import or definition inside `if` (including `if TYPE_CHECKING:`), `try`, a loop, `with` or `match` | `conditional_declaration` |
| a wildcard without a literal `__all__`; module or class `__getattr__`; a scope with a `match` statement | `unsupported_form` |
| two star imports that disagree | `ambiguous_binding` |
| one module in two roots | `ambiguous_module_route` |
| a relative import from outside the module tree, or a folder without `__init__.py` | `module_not_in_tree` |
| a file using `importlib`, `__import__` or `sys.path` | `dynamic_import` |
| an unannotated receiver, `f().x`, `super().x`, or an annotation that is not a package class (`Any`, `int`) | `unwritten_receiver_type` |
| a class with a package base and an outside base | `multiple_member_candidates` |

### Go

The resolver reads `go.mod`'s `module` path and each file's `package`
clause. Without a `go.mod`, only files in the same directory are searched.

```go
// app/use.go, in module example.com/demo
import (
    "example.com/demo/geo"
    og "github.com/other/geo"
)

func Run() int     { return geo.Add(1, 2) } // resolved, route import
func Outside() int { return og.Add(1, 2) }  // name_only (outside_scope)
```

| Form | Example | Result |
|---|---|---|
| Same package | `Twice()` declared in another file of `package geo` | Proven, route `module` |
| Imports | `import "demo/geo"` then `geo.Add()`; `import g "demo/geo"` then `g.Add()` | Proven, route `import` |
| Exported type alias | `type Key = geo.ID` | Proven to `geo.ID`, route `import` then `reexport` |
| Members | `p.X` or `p.Norm()` where `p geo.Point`, `var p geo.Point` or `geo.Point{X: 1}` is written; each field use keeps its `field_access` | Proven |
| Literal keys | `T{X: 1}`: the field use when `T` is a struct type, the value read when it is a map or other type | Proven |
| Embedded interfaces | `geo.Shape` embedded in `type Kid interface`, also instantiated (`geo.Shape[int]`) or through an import named like the type (`Shape.Shape`): proven as any other use of the name, and the site, at `Shape`, stays the `extends` relation of `Kid` | Proven |
| Shadowing | a parameter or local named like the declaration | Excluded |
| Outside | a standard-library import (`math.Add`), a blank import | Excluded |

| Form | Limit |
|---|---|
| an import path covered by a `replace` directive in `go.mod` or `go.work` | `unsupported_config` |
| an import of another module | `outside_scope` |
| without `go.mod`, a file in another directory | `module_not_in_tree` |
| a declaration in a build-tag or `_linux.go`-style file, or a method in a `_test.go` file | `conditional_declaration` |
| several top-level declarations of the name | `ambiguous_binding` |
| a dot import, a method expression (`T.M`), an embedded (promoted) member | `unsupported_form` |
| an interface method | `multiple_member_candidates` |
| a receiver whose type is unwritten or a type parameter | `unwritten_receiver_type` |

Type parameters declared by a generic type, type alias, or method receiver
are visible in its written types. In `func (h Holder[Point]) use(p Point)`,
`p` has the receiver's generic type. In `func use(Point Point)`, the
parameter's annotation can still name the package type.

In `for _, p := range p.Items()`, the range expression reads the outer
`p`. The loop body uses the new binding, whose receiver type is unwritten.
Within a grouped `var` declaration, each binding starts after its own
specification. A type switch's guard reads the outer binding, and its
case bodies see the switch variable. In a `select`, `case p = <-ch` keeps
the existing binding, while `case p := <-ch` creates a case-local one.

A `go.mod` without exactly one valid `module` directive (missing, empty,
repeated, or followed by anything but a comment) disables the Go resolver
and is reported as a configuration limit with its line and column. So does
any other directive, inline or in a `( … )` block, without its arguments:

| Directive | Needs | Rejected example |
|---|---|---|
| `require`, `exclude` | a module path and a version | `require example.com/b` |
| `replace` | `old [version] => new [version]` | `replace example.com/other` |
| `retract` | one version or one `[low, high]` interval | `retract v1.0.0 v1.1.0` |
| `go`, `toolchain` | one version | `go 1.22 extra` |
| `tool`, `ignore` (and `use` in `go.work`) | one path | `tool a/cmd b/cmd` |
| `godebug` | one `key=value` | `godebug default` |

```text
go.mod:3:9 replace — go.mod has a malformed `replace` entry at 3:9
```

`go` and `toolchain` may each appear once; a second one is a limit at the
repeated directive (``go.mod repeats the `go` directive at 4:1``). Every
version token must also have the form Go accepts in a main module, or the
resolver is disabled with the token's line and column:

| Token | Accepted | Rejected example |
|---|---|---|
| `go` version | `1.23`, `1.21.0`, `1.21rc1` | `go sometime`, `go 1`, `go v1.22` |
| `toolchain` name | `default`, `go1`, or `go1.` followed by anything (`go1.21.0`, `go1.22rc1`, `go1.21.0-custom`) | `toolchain stable` |
| `require`, `exclude`, `retract` and `replace` versions | canonical semantic versions: `v1.2.3`, a prerelease such as the pseudo-version `v0.0.0-20230101000000-abcdef123456`, and `+incompatible` | `require example.com/dep banana`, `v1`, `v1.2.3+meta` |

A `replace` whose replacement is a directory (`./x`, `../x`, `/x`, `.\x`,
`C:\x`) takes no version, and one whose replacement is a module path needs
one (`replace example.com/a => example.com/b` is rejected). Versions are
only checked for their form: none is looked up, compared or selected.

Quoted tokens (`"example.com/b"`, `` `v1.0.0` ``) and `//` comments are
read as Go reads them. Parentheses,
brackets, and commas are tokens however they are spaced, so these are all
accepted:

```text
require(                         // a block opener without a space
	example.com/b v1.0.0
) // end
require ()                       // an empty block on one line
retract [ v1.0.0 , v1.9.9 ]      // a spaced interval
module (                         // `module` may be a block; `go` and `toolchain` may not
	example.com/demo
)
```

A `(` opens a block only as the last token on its directive's line, and a
`)` closes it only alone on its line (a comment may follow). A closing `)`
after an entry, as in `example.com/b v1.0.0)`, is rejected, as Go rejects it.

**Workspaces.** Go uses the nearest `go.work` at or above the module, and
so does the resolver: it reads one at the package root or in the nearest
directory above it, up to the checkout root (on the base side, from the
base commit's tree). The `GOWORK` environment variable is not read.

```text
go 1.22

use .

replace example.com/demo/geo => ./fork   // go.work:5:9
```

Each workspace `replace` is reported as a configuration limit with its
line and column, and every import path it covers is `unsupported_config`;
uses in the same package are still proven. A `use` list alone limits
nothing: another workspace module that provided a package this module
holds would make the import ambiguous, which Go rejects. A `go.work` that
is malformed by the same rules as `go.mod`, a repeated `go` or
`toolchain` and an invalid version token included (or holds a directive a
workspace file does not allow, such as `module` or `require`), disables
the resolver. A removed declaration's uses are searched in the base
commit, so a `go.mod` or `go.work` the base commit holds in an invalid
form limits them even when the working tree has repaired it.

### Swift

Modules are the conventional Swift Package Manager groups: every file
under `Sources/<Module>/` or `Tests/<Module>/` of a package with a
`Package.swift`. The directory holding `Package.swift` is the package, so
running `hug` in `Sources/Geo` searches the whole package, and a Swift
package nested inside another package is left out of the outer one.

```swift
// Sources/App/main.swift
import Geo

func run(s: Shape) -> Int {
    let a = Geo.add(1, 2)   // resolved
    return a + s.area()     // name_only (multiple_member_candidates: a protocol member)
}
```

| Form | Example | Result |
|---|---|---|
| Same module | `add(a, a)` declared in another file of `Sources/Geo` | Proven |
| Imports | `import Geo` then `add()` or `Geo.add()`; `import func Geo.add` | Proven, route `import` |
| `@_exported import` | `Api` re-exporting `Geo` | Proven, route `import` then `reexport`; the feature is unofficial, so its coverage is noted |
| Members | `p.x` where `p: Point`, `Point(x:)`, `Point.origin`, `self.x`; a stored property or `final` member of a class | Proven |
| Relations | `struct Kid: Shape` or `struct Kid: Geo.Shape` where `Shape` is a protocol of another file of the module or an imported one: the name is proven as any other use, and the site, at `Shape`, stays the conformance of `Kid` | Proven |
| Shadowing | a parameter or local named like the declaration | Excluded |

| Form | Limit |
|---|---|
| a file outside `Sources/` and `Tests/`, or a package without `Package.swift` | `module_not_in_tree` |
| a declaration inside `#if` | `conditional_declaration` |
| overloaded top-level functions | `ambiguous_binding` |
| an `open` member, a protocol member, overloaded members | `multiple_member_candidates` |
| a member declared only in an extension; a member missing from a type that inherits | `unsupported_form` |
| an unqualified name in the body of a type with an inheritance clause or extension | `unmodeled_scope_rule` |
| a generic or untyped receiver, optional chaining | `unwritten_receiver_type` |

Written receiver annotations use the type namespace. In
`func read(Point: Point)`, the second `Point` can name the package type.
A generic parameter written as `Point` or `` `Point` `` hides that type
within its scope.

In `for p in p.items()`, the collection uses the outer `p` and the
loop's `where` and body use the pattern binding. For `if let`,
`while let`, or `guard let`, the initializer reads the previous binding.
Later conditions can read the new binding. Failure branches keep the
previous binding, and a successful `guard` exports its bindings to the
rest of the block. The types of these pattern receivers remain limited.

A `Package.swift` that sets a target's `path:`, `sources:`, `exclude:` or
`resources:` changes which files a module compiles (a custom layout), so it
disables the Swift resolver and is reported as a configuration limit with
the label's line and column. The label and its colon are separate tokens,
so `path :`, a label and colon on different lines or with a comment
between them, and `` `path`: `` count the same as `path:`. The words inside
comments and string literals (multi-line, raw and interpolated ones
included) do not count, nor do other labels such as `publicHeadersPath:`.

```swift
targets: [.target(name: "Geo", path : "Custom")]   // limited: path at 6:36
dependencies: [.package(path: "../Local")]         // a dependency, not a layout
```

A `Package.swift` that is not UTF-8 also disables the resolver, and so
does one that Tree-sitter's Swift grammar parses only with error recovery,
such as a target list missing its closing `])`: its targets cannot be read,
so the conventional layout is no evidence. The limit is located at the
first syntax error and has no pointer:

```text
Package.swift:4:22 — has a syntax error, so its target layout is not read
```

### Scala

Packages come from each file's written `package` clause.

```scala
// app/Use.scala
package demo.app
import demo.geo.{add => plus}

def run() = plus(1, 2)      // resolved, route import
def area(s: Shape) = s.size // name_only (multiple_member_candidates: a trait member)
```

| Form | Example | Result |
|---|---|---|
| Same package | `add()` declared in another file of `package demo.geo` | Proven, route `module` |
| Named and renamed imports | `import demo.geo.add`, `import demo.geo.{add => plus}` | Proven, route `import` |
| Wildcard import | `import demo.geo._` when no other wildcard binds the name | Proven, route `glob` |
| Qualified paths | `demo.geo.add()`, `Tools.helper()` on an `object` | Proven |
| Scala 3 exports | `export Tools.{helper as h, hidden as _, *}`, honoring exclusions | Proven, route `import` |
| Members | `p.y` where `p: Point` or `new Point(1)` is written, for a field, a `final` member or an `object` member | Proven |
| Relations | `class Kid extends Root with GeoShape` after `import demo.geo.{Shape => GeoShape}`: each parent is proven as any other use of its name, and the site stays the relation of `Kid` | Proven |

| Form | Limit |
|---|---|
| two wildcards at the winning scope, a nearer wildcard and a different outer named binding, or an outside wildcard that could bind the name | `ambiguous_binding` |
| a joined `export a.b, c.d`, a top-level export, a packaging block | `unsupported_form` |
| a member missing from a class that inherits, or any member miss in a package with a `given`, `implicit` or `extension` | `unsupported_form` |
| a trait member, a non-final `def`, overloads | `multiple_member_candidates` |
| a conditional export entry | `conditional_declaration` |
| an unqualified name in the body of a class that inherits | `unmodeled_scope_rule` |
| a path that resolves both relative to the package and from the root | `ambiguous_module_route` |
| an untyped or generic receiver | `unwritten_receiver_type` |

An annotation like `def read(Point: Point)` reads `Point` as a type. A
type parameter inside that scope can hide a package type of the same name.
When two named imports introduce `Point` at different depths, or both are
wildcards that supply it, the nearer import wins. A named import also
wins over a wildcard in its own scope or farther out. An outer named
import and an inner wildcard that supply different declarations of
`Point` are ambiguous. A wildcard that supplies no `Point` leaves the
outer import available. An inner import of a function named `Point`
also leaves the outer type available in a type annotation.

In `for (p <- p.items()) yield p.area()`, the source expression reads the
outer `p`. The generator's pattern is visible in later enumerators and
the body. A guard introduces no pattern binding of its own. Receivers
whose types come from a generator remain limited.

Import and export qualifiers are read in the clause's scope. For example,
`import demo.inner.Tools` can supply the `Tools` in a later
`export Tools.action`. A qualifier beginning with `_root_` starts at the
root package.

### C and C++

C and C++ share one resolver, so a C++ file can use a C header. A file
sees what its quoted `#include`s (followed recursively) declare. A `.h`
header is always read as C.

```c
/* util.h */
static inline int twice(int x) { return x + x; }

/* main.c */
#include "util.h"
int run(void) { return twice(2); }   /* resolved, route import */

/* stray.c */
#include <util.h>
int stray(void) { return twice(3); } /* name_only (ambiguous_module_route): an angle include */
```

| Form | Example | Result |
|---|---|---|
| Quoted includes | `#include "add.h"` relative to the including file, recursively (`main.c` → `add.h` → `geometry/point.h`) | Proven, one `import` step per include |
| Include guards | `#ifndef X_H` / `#define X_H` around the whole header | Not treated as a condition |
| Header declarations | a unique function, macro, type, typedef, enumerator or variable a header declares | Proven |
| Own definitions | `add.c` includes `add.h` and calls `add` | Established, to the definition |
| Fields | `p.x` where `struct Point p` is written, `p->x`, `(*p).x`, `c->origin.x` (each a field use with its `field_access`), a function-pointer field call `o->cb()` (a call) | Proven |
| C++ paths | `geo::area()`, `geo::inner::deep()`, `::geo::area()` | Proven |
| C++ `using` | `using geo::area;` at namespace scope (also from a header), `using namespace geo;` as a fallback | Proven, route `import` (`reexport` through a header) or `glob` |
| C++ members | `geo::Shape::count()` (static), `s.size()` or `p->size()` for a nonvirtual member, `s.w` for a field | Proven |
| C++ bases | `class Square : public geo::Shape` | Proven |
| Shadowing | a parameter, block local, local typedef or tag | Excluded |
| Outside | a `static` function of another file, `std::` | Excluded |

| Form | Limit |
|---|---|
| an angle include (`<geo.h>`) or a quoted path found only through an include directory, when that file could declare the name | `ambiguous_module_route` |
| an include or declaration inside `#if`/`#ifdef` | `conditional_declaration` |
| a computed include (`#include HEADER`) | `dynamic_import` |
| a use inside a function-like macro's arguments; token pasting (`##`) with nothing visible | `unsupported_form` |
| a prototype or `extern` visible while the definition is in another file | `unsupported_form` |
| nothing visible, while another file defines the name (an implicit declaration) | `unsupported_form` |
| two visible definitions | `ambiguous_binding` |
| a field through a typedef name (`Pt p; p.x`), the wrong pointer depth (`p->x` on `struct Point **p`) | `unsupported_form` |
| a cast or call receiver | `unwritten_receiver_type` |
| a name that is `#undef`ed, a block-scope function declaration | `unmodeled_scope_rule` |
| C++: a `virtual` or `override` member, a member of a class with bases, overloads | `multiple_member_candidates` |
| C++: an unqualified call that argument-dependent lookup could redirect; a declaration and a `using namespace` binding at the same level | `ambiguous_binding` |
| C++: templates (template arguments in a path, a template target, a use inside a template), a namespace alias (`namespace g = geo;`) | `unsupported_form` |
| C++: an out-of-line member body (`int A::f() { … }`), a member a class with bases does not declare, a block-scope `using` | `unmodeled_scope_rule` |
| C++: an `auto` receiver | `unwritten_receiver_type` |

In `for (New& p : p.items)`, the range initializer reads the outer
`p`, and the loop body uses the declared `New&`. A separate initializer
in the same range loop is visible in the range expression. Variables
declared in a C++ control condition are visible in the associated bodies.

A header wrapped in `#ifdef __cplusplus` / `extern "C" {` does not parse
as C, so its declarations are not reported as changes at all.

### Java

Packages come from each file's `package` declaration.

```java
// src/app/Use.java
package app;
import geo.shapes.Point;

class Use {
    Point a() { return Point.make(); }  // `make`, static: resolved, route import
    int b(Point p) { return p.norm(); } // `norm`, not final: name_only (multiple_member_candidates)
}
```

| Form | Example | Result |
|---|---|---|
| Single-type import | `import geo.util.Helper;` then `Helper.twice(1)` | Proven, route `import` |
| Same package | `Helper.twice(1)` in another file of `package geo.util` | Proven, route `module` |
| Qualified type | `geo.util.Helper.twice(1)` | Proven |
| Static import | `import static geo.util.Helper.twice;` then `twice(1)` | Proven, route `import` |
| Static members | `Point.ORIGIN`, `Point.make()` | Proven |
| Typed receivers | `p.x` where `Point p` is written, `this.origin.norm()`; methods only when `final`, `private` or `static`, or in a `final` class | Proven |
| Bases | `class A extends Shape` | Proven |
| Shadowing | a parameter, local or nearer member | Excluded |

| Form | Limit |
|---|---|
| a wildcard or static wildcard import that could supply the name; anything in `module-info.java` | `unsupported_form` |
| an open (non-final) method through a receiver, overloads, any method of a type with a supertype | `multiple_member_candidates` |
| a name a class with a supertype does not declare, `super.x`, an inaccessible member | `unmodeled_scope_rule` |
| a generic method, a member a `record` or annotated class does not declare (generated names), an instance member through a type name | `unsupported_form` |
| one qualified type declared in two files | `ambiguous_binding` |
| a `var`, lambda-parameter or pattern-variable receiver | `unwritten_receiver_type` |

The nearest declaration decides a written type name. For example, a
member class named `Point` inside `Inner` is visible in `Inner` even if
an outer class has a type parameter also named `Point`.

In `for (New p : p.items())`, the sequence uses the outer `p`, and the
loop body uses the `New` local. Each ordinary declarator binds at its own
initializer. A resource variable in `try (Resource p = …)` is visible
through later resources and the try body. A catch or finally block
can still use the enclosing field. Pattern receivers in matched branches
stay limited, while an outer binding may supply a type in an unmatched
branch. A use after the conditional stays limited when the syntax leaves
the pattern's visibility uncertain.

### C\#

Namespaces come from block and file-scoped `namespace` declarations.

```csharp
using Geo.Util;
using H = Geo.Util.Helper;

class Use {
    int A() => H.Twice(1);        // resolved, route import
    int B(Shape s) => s.Area();   // name_only (multiple_member_candidates: a virtual member)
}
```

| Form | Example | Result |
|---|---|---|
| Enclosing namespaces | `Helper.Twice(1)` inside `namespace Geo.Util.Deep` | Proven, route `module` |
| `using` a namespace | `using Geo.Util;` then `Helper.Twice(1)` | Proven, route `glob` |
| Aliases | `using H = Geo.Util.Helper;` then `H.Twice(1)` | Proven, route `import` |
| `using static` | `using static Geo.Util.Helper;` then `Twice(2)` | Proven, route `import` |
| Qualified names | `Geo.Util.Helper.Twice(2)`, `global::Geo.Util.Helper.Twice(2)` | Proven |
| Members | a unique static, nonvirtual or sealed member; `this.origin.Norm()` through a written field type | Proven |

| Form | Limit |
|---|---|
| a `global using` that could supply the name | `unsupported_form` |
| a name no `using` binds while a package type has it (project or implicit usings) | `unsupported_config` |
| a type named by `[TypeForwardedTo]` | `outside_scope` |
| a partial type, a generic method, an instance call an extension method could supply | `unsupported_form` |
| overloads; a virtual, abstract, override or interface member of a non-sealed type | `multiple_member_candidates` |
| a declaration or `using` inside `#if` | `conditional_declaration` |
| inherited lookup, `base.`, private or protected access from another type | `unmodeled_scope_rule` |
| a `var` receiver | `unwritten_receiver_type` |
| two `using` namespaces that both supply the name | `ambiguous_binding` |

The nearest declaration decides a written type name. In a method
declared as `Read<Point>(Point p)`, the method's type parameter can
shadow an enclosing member class named `Point`. `Read<Point>(App.Point p)`
can still use the concrete member class.

In `foreach (New p in p.Items())`, the sequence uses the outer `p`
and the body uses the `New` local. A deconstructed `var (p, q)` shadows
those names in the body and limits member proof from their unwritten
types. A pattern in a nested block or switch arm uses that declaration
space. An enclosing field can still supply a type outside it.

### PHP

Names are identified by their written `namespace`. Composer autoload
configuration is never read.

```php
<?php
namespace App;
use App\Util\Helper as H;

function a() { return H::twice(2); }  // resolved, route import
function b($p) { return $p->norm(); } // name_only (unwritten_receiver_type)
```

| Form | Example | Result |
|---|---|---|
| `use` aliases | `use App\Util\Helper as H;` then `H::twice(2)` or `new H()` | Proven, route `import` |
| Function and constant imports | `use function App\Util\double;`, `use const …`, group uses | Proven, route `import` |
| Qualified names | `\App\Util\Helper::twice(1)`, `namespace\double(1)` | Proven |
| Same namespace | `Helper::twice(1)` inside `namespace App\Util` | Proven, route `module` |
| Static members | a static method or property, a class constant, an enum case, `self::make()` | Proven |
| Typed receivers | `$this` in a method, a typed parameter never reassigned, a typed property one level deep; methods only when `final` or `private`, or in a `final` class | Proven |

| Form | Limit |
|---|---|
| an unqualified function or constant the namespace lacks while a global one exists (PHP's run-time fallback) | `ambiguous_binding` |
| `static::`, overloads, an open method | `multiple_member_candidates` |
| `parent::`, a reassigned parameter, `$this` in a closure, `$$x`/`extract`/`compact`, inherited or private access | `unmodeled_scope_rule` |
| `$cls::m()`, a class some file renames with `class_alias()`, a member a class with magic methods or traits does not declare | `unsupported_form` |
| a variable `include`/`require`, `eval` | `dynamic_import` |
| a declaration inside `if`, a loop or a function | `conditional_declaration` |
| an untyped receiver | `unwritten_receiver_type` |
| one class declared twice | `ambiguous_binding` |

Reading a typed parameter as the collection in `foreach ($p as $item)`
preserves its receiver type. Using it as the iteration target, including
in a destructuring pattern, or as the variable in `catch (Exception $p)`
marks it as reassigned and limits its member uses.

A limited static call whose class is written differently from the
declaration's is still listed with its limit: after
`class_alias('App\Util\Helper', 'App\Aliased\Alias')`, `Alias::twice(1)`
is `name_only` (`unsupported_form`), because the alias may name the
changed class. A class the package declares under that name is proven to be
another class, so its `Alias::twice(1)` is not listed.

### Perl

A module `Foo::Bar` is the file `lib/Foo/Bar.pm` or `Foo/Bar.pm` that
declares `package Foo::Bar`. Imports are followed through literal
`Exporter` lists.

```perl
use Foo::Bar qw(f);
sub run { f() }        # resolved, route import
sub call { $obj->f() } # name_only (unwritten_receiver_type)
```

| Form | Example | Result |
|---|---|---|
| Qualified names | `Foo::Bar::f()` | Proven, route `module` |
| Literal imports | `use Foo::Bar qw(f);`, a tag `qw(:all)` from `%EXPORT_TAGS`, a default `@EXPORT` | Proven, route `import` |
| Forwarding | a module that imports `f` and lists it in its own `@EXPORT` | Proven, route `import` then `reexport` |
| Own package | `sub g { f() }` in the file that defines `f` | Established |

| Form | Limit |
|---|---|
| both `lib/Foo/Bar.pm` and `Foo/Bar.pm` | `ambiguous_module_route` |
| a local sub plus an import, two providers | `ambiguous_binding` |
| a custom `sub import`, `require` of an expression, `do FILE`, `@INC` changes, a computed `use lib` | `dynamic_import` |
| a computed import or export list, string `eval`, `AUTOLOAD`, `Pkg->m()` | `unsupported_form` |
| a typeglob assignment (`*f = …`), a lexical `my sub f` | `unmodeled_scope_rule` |
| an export list assigned under a condition | `conditional_declaration` |
| a default import from a module outside the package next to the proven one (`use Carp;`) | `outside_scope` |
| `$obj->m()` | `unwritten_receiver_type` |

`require $module;` does not parse in the Perl grammar Tree Hugger uses, so
a file containing it contributes no evidence (it is a limited file).

### Lua

`require("a.b")` names `a/b.lua` or `a/b/init.lua` under the scope root,
as Lua's default search path would.

```lua
local geo = require("a.geo")
local function run() return geo.add(1, 2) end -- resolved, route import
local function f(t) return t.add(1, 2) end    -- name_only (unwritten_receiver_type)
```

| Form | Example | Result |
|---|---|---|
| Literal `require` | `local b = require("a.b")` (also `require "a.b"`), then `b.f()` or `b:m()` | Proven, route `import` |
| Module tables | a module that returns an unchanged local table (`return M`) | Proven to the table's field (`M.f`) |
| Forwarding | `M.plus = util.add`, `return require("a.util")` | Proven, route `reexport` |

| Form | Limit |
|---|---|
| both `a/b.lua` and `a/b/init.lua` | `ambiguous_module_route` |
| `require(name)`, `pcall(require, …)`, a shadowed or reassigned `require`, any change to `package.path` or the loaders | `dynamic_import` |
| `local b = x and require(…)`, a conditional forwarding entry | `conditional_declaration` |
| a reassigned alias, a module field written (or the alias passed to a call) anywhere in the package | `unmodeled_scope_rule` |
| a shadowing local or parameter, a chain such as `b.sub.f` | `unwritten_receiver_type` |
| a module that returns something other than a table, or escapes through `setmetatable` | `unsupported_form` or `dynamic_import` |

### Bash and Zsh

Bash and Zsh share one resolver. A command is proven only when exactly
one earlier, unconditional `source` (or `.`) of a literal in-scope path
provides the function.

```bash
source "/repo/lib.sh"   # an absolute path inside the scope
greet                   # resolved, route import
source ./lib.sh         # relative to the working directory
greet                   # name_only (dynamic_import)
```

| Form | Example | Result |
|---|---|---|
| Absolute source | `source "/repo/lib.sh"`, `. /repo/lib.sh`, followed transitively | Proven, one `import` step per source |
| Bash script anchor | `source "${BASH_SOURCE[0]%/*}/lib.sh"`, when another script sources this one by an absolute path | Proven |
| Zsh script anchor | `source ${${(%):-%N}:A:h}/lib.zsh` | Proven |
| Own functions | a top-level function defined earlier in the same script | Established |

| Form | Limit |
|---|---|
| a relative or `PATH`-dependent source, a path built from variables, a Bash anchor without an absolute entry, Zsh `autoload` and `fpath` | `dynamic_import` |
| `eval`, `alias`, a use before its source or definition, a function only an environment or caller provides | `unsupported_form` |
| a local definition and a source, a redefinition, two sources that both provide the name | `ambiguous_binding` |
| a source under `if`, `&&`/`\|\|`, a loop, a subshell or a function | `conditional_declaration` |
| `unset -f`, `unfunction` | `unmodeled_scope_rule` |
| an absolute path outside the scope | `outside_scope` |

## Resolution limits

When a package resolver cannot prove which declaration a use in another file
binds to, the use is kept as a `name_only` dependent and its evidence
carries one of these codes as `limit` (`hug blast-radius --json`). A use the
resolver proves binds to something else, or to nothing in the package, is
not listed at all.

| `limit` | Meaning | Example |
|---|---|---|
| `ambiguous_binding` | More than one declaration or import binds the name. | Two glob imports that both export `parse`. |
| `ambiguous_module_route` | The module a path names has several possible files, or the file is reachable as several modules that disagree. | Both `src/a.rs` and `src/a/mod.rs` exist. |
| `conditional_declaration` | The binding depends on a conditional declaration. | `#[cfg(unix)] fn open()` beside `#[cfg(windows)] fn open()`, or a Python `try: import a except ImportError: import b`. |
| `module_not_in_tree` | No module tree the resolver derived reaches the file. | A Rust file no `mod` declaration names. |
| `outside_scope` | The route leaves the package. | `import { f } from "../../other/f"` reaching above the package root. |
| `dynamic_import` | The module is chosen at run time. | `import("./a")` with a computed specifier, `importlib.import_module(name)`. |
| `unsupported_form` | A written form the resolver does not model. | An item a macro generates, or a TypeScript union type `p: A \| B`. |
| `unsupported_config` | Package configuration limits resolution; see the report's configuration limits. | An unparsable `tsconfig.json`. |
| `unwritten_receiver_type` | A member use whose receiver's type is not written. | `x.parse()` where `x` comes from a call. |
| `multiple_member_candidates` | Several members match a written type. | Two trait impls of the same type that both declare `parse`. |
| `unmodeled_scope_rule` | A scope rule the resolver does not model. | Python `global`/`nonlocal`, or a reassigned import. |
| `incomplete_sources` | A source of the language could not be read or analyzed, or parsed only with recovery, so the resolver cannot prove the use binds nothing; an unreadable source also withholds every target in another file, and a recovered one every target whose route passes through it (in a language whose routes do not name every file they depend on, every target in another file). A using file, forwarding hop or target file that parsed with recovery anywhere, in either the working tree or the base, withholds the target of every route through it; in TypeScript, JavaScript and Python so does any other module the lookup read (a redirected forwarder, a branch of an `export *` barrel), and in the other languages any recovered file of the language withholds every "binds nothing" answer. Applies to every language. | A forwarding module that is not UTF-8, a re-export followed by an incomplete `export { gone } from`, a sibling Go file with invalid bytes, a caller with `const gone =` left unfinished after its call, a base caller ending in `function writing(`, or a barrel whose second `export *` module ends in `function writing(`. |

## Related pages

- [Name lookup](name-lookup.md): the scope walk these rules plug into.
- [Invocation forms](invocation-forms.md): which syntax is a `Call`.
- [Coverage and limitation reasons](coverage.md): what `Limited` means for
  a region.
