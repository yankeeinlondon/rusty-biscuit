---
$schema: feature-review.yaml
ready: false
findings:
  - "R7-F1 (high): Receiver lookup applies local bindings outside their scope"
  - "R7-F2 (high): Rust pointer lookup credits members to the wrapped type without proof"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-28T02:05:06-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-7.md
previous: 2026-11-26-blast-radius/review-6.md
log: "/home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md"
implemented_by: codex/gpt-6.2-sol
next: 2026-11-26-blast-radius/review-8.md
---

# Blast Radius Review 7

**Production readiness is false.** The Review 6 repairs pass their required
cases. Two newly reproduced defects can assign dependencies to declarations
the caller never used. One affects the scope of local variables and patterns
in several languages. The other affects Rust receiver types behind pointers
and similarly named external types. Both have repairs within the existing
contract.

## Previous Finding Verification

I checked the child rows from the repair ledger against the public report
assertions, the lookup decisions those assertions exercise, and the
independent Level 1 run. The report and ledger identify no open finding
from Reviews 1–5. Those reviews also contain no human rulings.
[Review 6](review-6.md) · [Review 6 repair ledger](log.md#finding-ledger-5)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R6-F1** Nested imports can attribute references to the wrong declaration | R6-F1.1–.20, including .9a and .9b | **verified fixed** | Rows .1–.8 check exact inner and outer sites, receiver and impl ownership, all three refs directions, pinned removals and depth, namespace controls and pinned declaration facts. Rows .9, .9a, .9b and .10 check Scala's equal-rank, mixed-rank and miss cases, plus the other languages' scope controls. For .9a, Scala's partial order makes the distinct outer named and inner wildcard bindings incomparable. The public test correctly requires `ambiguous_binding`, and the controls prove the stronger same-scope or nearer named import. Rows .11–.17 check authored Rust import qualifiers, type and value namespaces, opaque local items, recursive paths and the 13-glob case. I independently compiled and ran the .12 same-file glob case: the inner call was established and the outer symbol had zero proved rows. Rows .18–.20 check Scala import and export qualifiers, aliased callers and the 13-wildcard control. [Rust tests](../../lib/tests/l1/resolution_rust_self_types.rs#L689) · [Scala tests](../../lib/tests/l1/resolution_scala.rs#L325) · [CLI projections](../../cli/tests/symbols/refs.rs#L4654) · [Scala language specification](https://www.scala-lang.org/files/archive/spec/3.4/02-identifiers-names-and-scopes.html) | R7-F1 covers the scope of variable and pattern bindings, a newly found sibling of the import-scope issue. |
| **R6-F2** Conditional imports can hide a viable fallback and produce a false proof | R6-F2.1–.17 | **verified fixed** | Rows .1–.6 test both ranks and both scopes, exact limited members and impl clauses, refs, base removal, independent targets, and the established lone-conditional policy. The other-language safeguards in .7 pass the named fixture groups. Rows .8–.12 check qualified, glob and re-export routes, conditional return and impl consumers, the package-defined `Box` and `std` controls, the unconditional route to one identity, and file-local occurrence and revision-63 cache behavior. Rows .13–.17 check typed rebindings, parameters, intermediate fields, opaque impl owners and the package library fallback from a binary. The named tests were selected and passed, including disabled, cold and warm controls and the warm occurrence assertion. [Rust conditional cases](../../lib/tests/l1/resolution_rust_self_types.rs#L1106) · [Conditional CLI cases](../../cli/tests/symbols/refs.rs#L4743) · [Stale scoped-proof case](../../cli/tests/symbols/cache_upgrade.rs#L2573) | R7-F2 covers a distinct external type aliased to a pointer name and an earlier member on a genuine pointer. The package-defined pointer alternatives in the prior ledger pass. |

## Unblocked Findings

### R7-F1 (high) — Receiver lookup applies local bindings outside their scope

**Authority — spec, Member access and Dependents.** Typed locals and parameters
supply their declared type, and a proven member edge must follow “the
language's lookup rules.” A dangling edge requires a unique historical
binding and no current target. The defect class is using a binding at a
source position where the language gives that name to another declaration.
In the Tree Hugger library, Rust's [receiver lookup](../../lib/src/package/references/rust/members.rs#L362)
selects a `let` whose start precedes the use, including inside its own
initializer. It also misses pattern bindings in the successful body of
`if let` and `while let`. Several other language adapters have the same kind
of scope-boundary error.

Use the [Rust receiver fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L689)
with the following caller. Put `Old` and `New` in separate modules, each
with a public `x: u8` and an inherent `area(&self) -> u8`. Edit both fields'
docs and both method bodies. Run
`hug blast-radius --json --no-cache --depth 2 x area` and check the exact
positions on each declaration. For the removal control, start from a copy
with only `branch` and `relay`, and delete `Old::area`. Both revisions
compile with `rustc`.

```rust
use crate::{new::New, old::Old};

pub fn convert(value: Old) -> u8 {
    let value: New = New { x: value.x + value.area() };
    value.x + value.area()
}

pub fn branch(value: Old, other: Option<New>) -> u8 {
    if let Some(value) = other { value.x + value.area() } else { 0 }
}

pub fn relay(value: Old, other: Option<New>) -> u8 {
    branch(value, other)
}
```

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R7-F1.1 | Rust typed, literal and constructor local initializers | Use the sample, omit the annotation, then use `let value = New::make(value.x + value.area());` where `make` returns `Self`. | In all three, the initializer's read and call and the following read and call resolve to `New`. The `New { x: … }` initializer and a subsequent write to `value.x` are correct controls. | Resolve the read and call in the initializer to `Old`. Keep the literal's field label and the following accesses on `New`. |
| R7-F1.2 | Rust refutable bindings in `let … else`, conditions, and `for` | Start from a parameter `value: Old`. Use `let Some(value) = value.next() else { return value.x; };`, `if let Some(value) = value.next() { value } else { value.x }`, and `for value in value.iter()`. | Both calls to `next`, the `let … else` failure-arm read and the `iter` call are name-only. The `if let` failure-arm read already resolves to `Old`. | Resolve all the pre-binding sites and failure-arm reads to the written parameter type. Keep the newly bound pattern value limited when its type is unwritten. |
| R7-F1.3 | Rust successful pattern scopes and match control | Use the sample's `if let` body. Repeat in `while let Some(value) = other.take()`. Contrast `match other { Some(value) if value.area() > 0 => value.x, _ => 0 }`. | Both successful conditional bodies prove `Old::area` and `Old::x`. The match guard call and arm read already stay name-only. | Keep the successful body uses limited, since the pattern introduces a new value without a written type. Preserve the match control. |
| R7-F1.4 | Rust bare macro arguments and file-local lexical evidence | Import `start` from another file. Use `let start: u8 = invoke!(start);` with `macro_rules! invoke { ($f:expr) => { $f() } }`. Rename the local as a control. | The argument with the same spelling is name-only with `unmodeled_scope_rule`. The renamed control proves the import. The library's ordinary file-local Rust scope collector already starts a `let` at its end and a `for` binding at the body. | Both macro arguments refer to the imported function. Preserve the existing boundaries in ordinary lexical occurrences. [File-local Rust scope](../../lib/src/analysis/scope/rust.rs#L142) |
| R7-F1.5 | Swift loop and optional-binding scopes | With typed parameter `p: Point`, use `for p in p.items()`, `if let p = p.next() { … } else { return p.x }`, and `guard let p = p.next() else { return p.x }`. Use the same expressions outside these headers. | The headers and failure-arm sites are name-only. The ordinary access controls resolve. | Keep the written parameter visible in the sequence expression, the binding initializers and the failure arms. [Swift receiver scope](../../lib/src/package/references/swift/facts.rs#L341) |
| R7-F1.6 | Scala generator source and body | With `p: Point` and `Point.items(): List[Item]`, run `for (p <- p.items()) yield p.area()`. Both classes declare a final `area`. Rename the generator value to `i` as a control. | Both calls to `Point.items` resolve. The same-name body also proves `Point.area`, although its receiver is the generated `Item`. The renamed body gives no proof to either area. | Keep the source calls on `Point`. Keep the generator's unwritten receiver limited in either body. [Scala receiver scope](../../lib/src/package/references/scala/facts.rs#L379) |
| R7-F1.7 | Java enhanced `for` and C# `foreach` | Give the caller an `Old p` field. Use Java `for (New p : p.items()) { sum += p.x; }` and C# `foreach (New p in p.Items()) { sum += p.X; }`. Both classes declare the named method and the `New` class is final or sealed. Rename the iteration variable as a control. | Both resolvers assign the sequence call to `New` and the body read to `New`. In the renamed control the call correctly goes to `Old`. | Resolve the sequence call through the field's `Old` type and the body read through the `New` iteration variable. [Java scope collector](../../lib/src/package/references/java/facts.rs#L180) · [C# scope collector](../../lib/src/package/references/csharp/facts.rs#L383) · [Java language specification](https://docs.oracle.com/javase/specs/jls/se21/html/jls-6.html#jls-6.3) · [C# language specification](https://learn.microsoft.com/en-us/dotnet/csharp/language-reference/language-specification/statements#1395-the-foreach-statement) |
| R7-F1.8 | Java adjacent declarators and resource declarations | With the same field, use `New result = p.fetch(), p = new New();` where both types have `fetch`, and `try (Resource p = new Resource()) { … } catch (Exception e) { return p.items().length; }`. | The earlier initializer proves `New.fetch`. The catch call stays limited despite the written type of the field. | Start each ordinary binding at its own declarator. End resource-variable visibility at the end of the try body. Both calls here are through the `Old` field. |
| R7-F1.9 | C# pattern in a nested block | With the same field, use `{ if (input is New p) { return p.Items().Length; } }` followed by `return p.Items().Length;`. | Both calls prove `New.Items`. An explicit `this.p.Items()` proves `Old.Items`. | Keep the successful pattern proof inside its block. The use outside that block refers to the field. |
| R7-F1.10 | C++ range statement and Go range control | In C++ use `for (New& p : p.items)` with a parameter `Old p` where `Old::items` is an array of `New`. Give `New` its own `items` field and rename the loop variable in a control. In Go use `for _, p := range p.items()` with a typed parameter `p`. | The C++ fixture compiles with `g++` and assigns the sequence field to `New::items`; the renamed control uses `Old::items`. Go proves the same `Old.items` call in both the range clause and the ordinary control. Its range reader waits until the clause ends before introducing its bindings. | C++ should use the outer `Old` parameter for the sequence. Retain the Go behavior. [Native scope lookup](../../lib/src/package/references/c.rs#L765) · [Go range lookup](../../lib/src/package/references/go/facts.rs#L439) |
| R7-F1.11 | Incoming refs, callers, outgoing callees and same-file proof | Query the Rust conversion fixture for both methods, with and without `--callers`, and query `convert --callees`. Repeat with both types and the caller in the same file. | The report gives `New::area` both call sites, gives `Old::area` none, and annotates both outgoing calls as `New::area`. The wrong dependency is `resolved` across files and `established` in one file. | Each method gets exactly its own site. Both outgoing targets and both blast-radius tiers agree with the binding at each use. |
| R7-F1.12 | Base lookup, dangling classification, depth and cache | Remove only `Old::area` from the branch-only reproduction, keeping `New::area`. Check `--depth 2`. Run the edit fixture uncached, cold and warm. | The removal gives the successful `if let` and `while let` bodies dangling rows and follows the `if let` edge to `relay`. The edited report repeats the same wrong targets across all three cache modes. | All these pattern-body uses are limited. No dangling flag or second-hop row follows them. The cache modes agree on the corrected result. |
| R7-F1.13 | Other lexical readers | Check the named-import and rebinding fixtures for ECMAScript and Python and the package resolvers for PHP, Perl, Lua and shell. | ECMAScript gates the package result through its occurrence's lexical selection. Python's static function scope applies throughout the function as designed. The PHP, Perl, Lua and shell adapters limit object receivers or follow module and import identities, without supplying a package member from a written typed local in this boundary. | Preserve those controls and scope contracts. [ECMAScript package lookup](../../lib/src/package/references/ecma.rs) · [Python package lookup](../../lib/src/package/references/python.rs) |

Reuse the existing Rust binding intervals for the package lookup where
possible. Use declaration, header and body boundaries in the other
adapters. Where a visible pattern has no supported written receiver type,
keep the limited observation. Add public-result assertions for the exact
source locations and the excluded target, with a pinned removal and an
outgoing report to cover the two consumers that turn a wrong binding into
a user-facing claim. This repair needs neither expression-type inference
nor a new report field.
[Current and historical proof](../../lib/src/package/references/search.rs#L499) ·
[CLI refs projections](../../cli/src/refs.rs)

### R7-F2 (high) — Rust pointer lookup credits members to the wrapped type without proof

**Authority — spec, Member access.** “Strip a reference or unwrap a standard
pointer only when the resolver can prove the language's built-in access rule
or the wrapper's identity.” A written type must select a unique member under
the language's lookup rules. The defect class is dropping the outer
receiver before proving that its type and member lookup permit access to
the enclosed value. In the Tree Hugger library,
[Rust's written-type reader](../../lib/src/package/references/rust/members.rs#L276)
unwraps any `Box<T>`, `Rc<T>` or `Arc<T>` spelling for which package lookup
returns `Missing`. That result also represents an external declaration.
When the type really is a standard pointer, the same conversion loses
methods callable on the pointer before dereferencing it.

Use the [standard-pointer receiver fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L1243)
with `Old` in a separate module. Give `Old` a field `start: u8` and an
inherent `get_mut(&mut self) -> &mut Self`. Import the two unrelated types
below in separate caller modules, edit the field docs and method docs, and
run `hug blast-radius --json --no-cache --depth 2 start get_mut`.

```rust
// In the field caller module
use std::ops::Range as Box;
fn first(value: Box<Old>) -> Old { value.start }

// In the method caller module
use std::cell::RefCell as Box;
fn first(value: &mut Box<Old>) -> u8 { value.get_mut().start }
```

The return type in the first caller requires the range's `start: Old`.
The second caller still compiles after removing `Old::get_mut`, because
`RefCell::get_mut` supplies the reference. For genuine-pointer methods,
compile `fn copy(v: Rc<Old>) -> Rc<Old> { v.clone() }` with an inherent
`Old::clone(&self) -> u8`. The return type pins the pointer's method.
[Method lookup order in the Rust Reference](https://doc.rust-lang.org/reference/expressions/method-call-expr.html)

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R7-F2.1 | Rust written parameter and reference types, field reads and writes | Alias `std::ops::Range as Box`; read `value.start` and assign an `Old` to `value.start` through `&mut Box<Old>`. Compare `std::boxed::Box<Old>`. | The two range sites are resolved to `Old::start` with read/write evidence. The standard box read correctly proves `Old::start`. | Give no proof to `Old::start` for range storage. Preserve the standard box field proof. |
| R7-F2.2 | Rust qualified re-export, typed local and declared intermediate field | Re-export `Range as Arc` from `export`. Read `holder.wrapped.start` where the field is written as `export::Arc<Old>`. Also annotate a local with that type and read `wrapped.start`. | Both sites resolve to `Old::start`. The public JSON reports are identical uncached, cold and warm, and incoming field refs carry the wrong sites. | Preserve the external or limited type through the re-export, local annotation and field chain. Withhold the two wrong field proofs. |
| R7-F2.3 | Rust conditional external alias versus standard fallback | Gate `use std::ops::Range as Box` with `#[cfg(any())]`. Compare `p: Box<Old>` and `p: ::std::boxed::Box<Old>`, then run the package-defined `Box` and `std` cases from the previous ledger. | Both external paths prove `Old::start`. The package-defined alternatives are correctly limited. The resolver groups the two external candidates under one placeholder identity, so the foreign route cannot compete with the standard route. | Keep the unqualified type limited while the two external routes compete. Preserve the absolute standard path and the package-defined controls. [Rust candidate identity](../../lib/src/package/references/rust.rs#L246) · [Standard fallback](../../lib/src/package/references/rust/lookup.rs#L427) |
| R7-F2.4 | Rust call on a foreign wrapper, incoming refs, callers and callees | Use the `RefCell` caller above. Query `refs src/old.rs#Old::get_mut` with and without `--callers`, and `refs first --callees`. | Blast radius and incoming reports prove `Old::get_mut`. The outgoing report assigns that same target to `value.get_mut`. | No report proves `Old::get_mut` at this site. Keep an appropriate coverage limit if the external receiver prevents a positive proof. |
| R7-F2.5 | Rust earlier methods on genuine wrappers | In addition to the `Rc` copy example, use `Arc<Old>` and `v.clone()` returning `Arc<Old>`. Use `v.as_ref().start` on `Box<Old>` with an inherent `Old::as_ref(&self) -> u8`. Include ordinary `&Old` method and standard `Rc`/`Arc` field controls. | The three pointer calls are credited to `Old::clone` or `Old::as_ref`. The return types and the compiler establish that the standard wrapper gets each call. The controls correctly prove the inner fields and the methods directly on `Old`. | Apply member lookup at the wrapper before crediting the enclosed method. Withhold proof where an earlier candidate can supply the call. Preserve the field and direct-method controls. |
| R7-F2.6 | Pinned base, dangling and depth | Remove `Old::get_mut` and keep the `RefCell` caller and a function that calls it. Compile the edited crate and run `hug blast-radius --json --no-cache --depth 2 get_mut`. | The compiler accepts the edited crate. Blast radius marks the foreign receiver call dangling and includes its caller at distance two. | No dangling flag or depth-two edge follows the foreign call. |
| R7-F2.7 | Other pointer readers and Rust field-literal controls | Compare a Rust literal or pattern with the same field name, the package-defined pointer, and Go and C/C++ pointer handling. | Rust literals and patterns resolve their named type directly, and the prior package-defined pointer control keeps its own members. Go strips a written pointer node. C and C++ use the parsed declarator and the access operator. Those language paths do not infer a standard wrapper from a generic name. | Preserve the direct spelling, package control and built-in pointer rules. [Rust field forms](../../lib/src/package/references/rust/members.rs#L533) · [Go type forms](../../lib/src/package/references/go.rs#L431) · [C and C++ receiver forms](../../lib/src/package/references/c.rs#L668) |
| R7-F2.8 | Rust built-in references and explicit dereference | Give `Old` an inherent `clone(&mut self) -> u8`. Compare `fn copy(v: &Old) -> &Old { v.clone() }`, `fn control(v: &mut Old) -> u8 { (*v).clone() }`, and a field read from `&Old`. | The report proves `Old::clone` for both calls. Rustc confirms that the first call copies the reference. The explicit dereference proves the inherent method and the field lookup also gives the correct target. | Keep the reference layer when deciding the implicit call. Preserve the explicit dereference and ordinary field controls. |

Preserve the identity of the written outer type through alias, re-export
and conditional selection. Recognize the prelude `Box` and known standard
pointer routes explicitly. For field access, unwrap only an established
standard pointer. For calls, keep the outer layer until lookup can exclude
an earlier candidate, and limit ambiguous dispatch. Reuse the existing
coverage reasons. The smallest safe repair avoids a general trait solver
and can state the recognized pointer and receiver forms in the existing
language support table. [Rust member documentation](../../docs/references/language-support.md#rust-1)

## Blocked Findings

None.

## Recurrence

- **R7-F1** is a newly found sibling of **R5-F1**, which swept the written
  type's lexical context, and **R6-F1**, which swept the nesting and
  precedence of imports. Those sweeps reached written parameter, local
  and field types but omitted the range in which a local value actually
  denotes that type. They should also have checked initializer expressions,
  successful and failure branches, iteration headers and the resulting
  proof consumers. The earlier instances still pass.
  [Review 5](review-5.md#recurrence) · [Review 6](review-6.md#recurrence)
- **R7-F2** is a newly found sibling of **R5-F1**, which checked generic
  and package-local wrapper shadows, and **R6-F2**, which checked whether
  a package-defined pointer name could hide a standard fallback. Those
  sweeps should also have checked opaque external aliases, same-spelled
  outer and inner members, and the current and pinned-base decisions that
  read the result. The previous package-defined alternatives still pass.
  The spec explicitly requires pointer identity and a unique member
  binding. [Review 5](review-5.md#recurrence) · [Review 6](review-6.md#recurrence)

## Verification and Input Robustness

| User-visible requirement | Verification level and result |
| --- | --- |
| Git base selection, checkout ownership and file-only work | Level 1 exercises the four base forms, branch divergence, missing refs, unborn and linked checkouts, errors before output, staged restoration and zero historical reads on the file-only path. Sniff's implementation is unchanged since the earlier independent review. [Base selection cases](../../cli/tests/changed/bases.rs) · [Earlier Sniff verification](review-3.md#verification-and-input-robustness) |
| Symbol matching, attribution and formatting | Level 1 checks moves, same-name additions, trait context, field and variant signatures, combined classes, local attribution, line endings and recovered syntax. [Comparison cases](../../lib/tests/l1/change_compare.rs) · [Comparison reads](../../lib/tests/l1/blast_radius_reads.rs) |
| Selectors, structured output, ordering and errors | Level 1 checks nested declarations and parent context, selector conflicts, full indexes in file-only mode, empty and partial output, JSON and JSONL, exit status and stable order. [Declaration selection](../../cli/tests/changed/selection.rs) · [Blast-radius CLI](../../cli/tests/changed/blast_radius.rs) |
| Package and reference proof | Level 1 exercises direct and forwarded imports, shadowing, module scope, typed and limited reference forms, current and historical routes, dangling on removal or edited moves, surviving replacement, and cross-file refs and callees. The independent public-report probes identify the scope and pointer gaps above. [Rust cases](../../lib/tests/l1/resolution_rust.rs) · [ECMAScript cases](../../lib/tests/l1/resolution_ecma.rs) · [Python cases](../../lib/tests/l1/resolution_python.rs) · [Refs cases](../../cli/tests/symbols/refs.rs) |
| Dependency coverage and depth | Level 1 checks package isolation, tests outside seed filters, the five- and six-file threshold, ownerless sites, shortest paths through cycles, candidate-only occurrence reads, and no base package inventory when there are no removals. Wrong receiver proofs currently reach depth as shown in both findings. [Depth cases](../../lib/tests/l1/blast_depth.rs) · [Library blast-radius cases](../../lib/tests/l1/blast_radius.rs) · [Read counters](../../lib/tests/l1/blast_radius_reads.rs) |
| Store correctness and maintenance | Level 1 covers disabled, cold, warm, locked, damaged and unknown stores, path/ID rebinding, freshness, concurrent writes, section widening, missing projection repair, base-use retention, collection and the untouched old cache. The revision-63 regression exercises the prior cached occurrence proof and refuses the old key. [Store cases](../../lib/tests/l1/cache_store.rs) · [Projection cases](../../lib/tests/l1/cache_index_repair.rs) · [CLI cache upgrade](../../cli/tests/symbols/cache_upgrade.rs#L2573) |
| Styled blast radius and refs | Level 2 asserts the real-terminal listing, coverage, proof groups, styles and links where supported. The same helpers are registered on tmux, WezTerm and Kitty. The local run proved tmux execution. WezTerm and Kitty completed availability gates. No keyboard encoder behavior is required. [Terminal cases](../../cli/tests/level2_declarations.rs#L1014) |

On Linux, `just test` passed **6,865 Level 1 tests**, including 52 named
for the Review 6 repairs, with zero skipped and zero at or above five
seconds. The longest test took 1.868 seconds. `just lint` passed both
packages and the tier audit found zero stranded tests.
`BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2` passed 37 entries,
with 12 proved tmux executions. Cross-OS execution remains a CI check.

The input default is a located request error or an explicit coverage
limit before unusable configuration contributes proof. Invalid stored
sections are refused and recomputed when possible. The recent resolver
changes read Rust source attributes through the source grammar and keep
the existing configuration and stored-data loaders. The full Level 1 run
included the existing public-result matrix for missing and empty values,
null where the format supports it, wrong field and element types,
duplicate keys, trailing content and format-specific syntax. The pinned
invalid Cargo case still retains authored clause evidence with
`unsupported_config`. The public configuration defaults and loader
exceptions are recorded in the previous matrix.
[Manifest cases](../../lib/tests/l1/manifest_loaders.rs) ·
[Pinned Rust configuration case](../../lib/tests/l1/resolution_rust_self_types.rs#L522) ·
[Review 5 input matrix](review-5.md#verification-and-input-robustness) ·
[Review 2 input matrix](review-2.md#verification-and-input-robustness)
