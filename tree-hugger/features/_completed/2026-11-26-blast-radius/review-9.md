---
$schema: feature-review.yaml
ready: false
findings:
  - "R9-F1 (high): Rust credits methods that are unavailable in the caller's scope"
  - "R9-F2 (high): Rust credits specialized impl members to other type arguments"
  - "R9-F3 (high): Explicit Rust prelude globs hide surviving conversion methods"
  - "R9-F4 (high): Rust macro paths lose contextual identifiers"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-28T04:08:09-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-9.md
previous: 2026-11-26-blast-radius/review-8.md
log: "/home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md"
implemented_by: codex/gpt-6.2-sol
next: 2026-11-26-blast-radius/review-10.md
---

# Blast Radius Review 9

**Production readiness is false.** Both Review 8 findings are verified fixed
for their recorded instances. Three newly found cases can credit a dependency
to a Rust declaration the caller never used. One also marks working calls
as dangling after a removal. A fourth drops written macro references. All
four repairs fit the existing report contract.

## Previous Finding Verification

The required instances below come from the Review 8 finding ledger. I
checked the cited assertions in the current source and ran the Level 1
suite. I also reran compiler-backed scratch cases against the built CLI
with caching disabled, cold, and warm. Earlier reviews carried no open
finding or author ruling into this iteration.
[Review 8](review-8.md) · [Finding ledger](log.md#implementation-of-review-findings-8)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R8-F1** Rust dot calls can prove a local method when an earlier trait method wins | All 16 rows below | **verified fixed** | Inherent proof observes receiver order in the recorded Iterator, extension, derive, and gated cases. | None for these cases. The new scope, specialization, and explicit prelude cases are listed separately. |
| R8-F1.1 Earlier receivers | Box, mutable reference, Rc, and Arc | verified fixed | Exact sites have `multiple_member_candidates`; the same typed calls compile with the trait return type. [Iterator fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2359) | None |
| R8-F1.2 Owned and dereferenced values | Owned `count`, explicit dereference for `is_sorted` | verified fixed | Both exact spans stay name-only in the public-result test and compiled CLI probe. [Iterator fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2359) | None |
| R8-F1.3 Locals and fields | Typed local, field, literal and constructor local | verified fixed | All four method sites are limited. The intermediate `Holder::cursor` field read stays established. [Iterator fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2359) | None |
| R8-F1.4 Self and macro | Mutable self, boxed self, macro argument | verified fixed | Same-file sites stay name-only, with call kind for the first two and usage for the macro argument. [Iterator fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2359) | None |
| R8-F1.5 Opaque extension imports | Named, underscore and glob imports on owned and borrowed receivers | verified fixed | Each owned site is outside scope. Each exact reference site still proves the inherent method. A separately compiled extension confirms the selections. [Import fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2417) | None |
| R8-F1.6 Positive controls | Exact and qualified calls, wrapper and trait controls, field lookup | verified fixed | Exact and qualified calls prove the inherent method. Built-in pointer, typed-self, custom dereference, package-trait and field tests pass. [Iterator fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2359) · [Pointer controls](../../lib/tests/l1/resolution_rust_self_types.rs#L2065) | None |
| R8-F1.7 Reference directions | Default incoming, callers and outgoing callees | verified fixed | Incoming proof lists only the exact and qualified calls and the same-file control. Outgoing boxed call has no package target. [CLI refs fixture](../../cli/tests/symbols/refs.rs#L4910) | None |
| R8-F1.8 Pinned lookup | Removal, depth two, disabled, cold and warm cache | verified fixed | All surviving Iterator uses stay name-only at distance one. The tests require cache hits and the independent CLI reports agree across all three modes. [Iterator fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2359) | None |
| R8-F1.9 Language guide | Receiver order and the limits for traits, gates, and historical proof | verified fixed | The guide's Iterator example and listed limits match the exact test results. The general scope and type restrictions are part of the new findings. [Rust language guide](../../docs/references/language-support.md#rust-1) | None for the Review 8 receiver-order cases |
| R8-F1.10 Package trait defaults | Concrete, blanket and reference impls, and immediate controls | verified fixed | Public tests distinguish owned and shared-first competition from the exact receiver. The same-rank generic trait control also passes. [Concrete default](../../lib/tests/l1/resolution_rust_self_types.rs#L2445) · [Blanket and reference defaults](../../lib/tests/l1/resolution_rust_self_types.rs#L2479) | None |
| R8-F1.11 Exact by-value inherent method | Outside glob and exact `take(self)` | verified fixed | `take` keeps its proof with the opaque extension glob in scope. [Import fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2417) | None |
| R8-F1.12 Shared receiver competition | Clone, ToOwned, PartialEq, AsRef, gated derive and exact mutable control | verified fixed | Public assertions distinguish earlier shared candidates from the exact mutable match. The compiled Clone case independently confirms both results. [Shared trait fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2514) | None |
| R8-F1.13 Block trait impl | Block-scoped Iterator alias and external call sites | verified fixed | The implementation is visible for competition outside the block. The exact reference control keeps its proof. [Block impl fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2579) | None |
| R8-F1.14 Gated immediate method | Surviving derive, definite immediate and gated sole controls | verified fixed | The derived fallback keeps the gated call conditional. The two controls retain proof at their exact locations. [Gated method fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2604) | None |
| R8-F1.15 Recursive imports | Recursive block aliases and a qualified positive control | verified fixed | The recursive alias adds no external candidate, and the qualified route remains proof. [Recursive import fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L961) | None |
| R8-F1.16 Nested conditional derive | Dot Clone, qualified Default and a lookalike string | verified fixed | Dot lookup limits the derived Clone site and proves the doc-string control. Compiled qualified Default retains the outside limit after removal. [Nested derive fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2634) · [Derive reader](../../lib/src/file/extract/attributes.rs#L188) | None |
| **R8-F2** Rust reports dangling references when a standard library binding survives | All 21 rows below | **verified fixed** | The recorded current outside routes suppress historical dangling and depth, and the true package misses still prove. | None for these cases. R9-F3 is an additional dot-call site with an authored prelude. |
| R8-F2.1 Re-export endpoints | Bare, qualified and macro callback uses | verified fixed | All three prove the package route before replacement and stay outside scope after it. [Bridge fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2687) | None |
| R8-F2.2 Authored impl relation | `impl Display for Item` and depth | verified fixed | The report retains the exact `implements` site with `outside_scope` and has no relay. [Bridge fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2687) | None |
| R8-F2.3 Standard prelude types | String and Vec constructors, typed parameters and constructor locals | verified fixed | The old package sites prove before removal and both types have independent outside-scope rows afterward. [Prelude type fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2736) | None |
| R8-F2.4 Core prelude variants | Bare and qualified Some and None, patterns, and typed dot call under `no_std` | verified fixed | The exact call and pattern sites stay limited after replacement, including the bare None control. [Core variant fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2776) | None |
| R8-F2.5 Conditional prelude imports | Gated String and drop with explicit package controls | verified fixed | Unqualified lookup carries the conditional limit. Explicit package receiver and path retain proof. [Conditional import fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2809) | None |
| R8-F2.6 Field shapes | Written receiver, chain, literal and pattern | verified fixed | Before replacement all four bind the local field. Afterward all four have `outside_scope` and none is dangling. [Bridge fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2687) | None |
| R8-F2.7 Current references | Incoming, outgoing, qualified Box and opaque glob controls | verified fixed | The package bridge appears in incoming and outgoing proof before replacement. Afterward outgoing min has no package target. Box and opaque glob tests pass. [CLI refs fixture](../../cli/tests/symbols/refs.rs#L4958) · [Pointer controls](../../lib/tests/l1/resolution_rust_self_types.rs#L2065) | None |
| R8-F2.8 Absence and trust | True miss, recovered source, surviving local or package replacement, cache and depth | verified fixed | True misses retain the dangling flag. Damaged routes and surviving replacements supply no such proof. The bridge and wildcard cases stay at one step in every cache mode. [Source trust fixtures](../../lib/tests/l1/resolution_damaged_alternatives.rs#L206) · [Local replacement](../../lib/tests/l1/resolution_rust_self_types.rs#L1899) | None |
| R8-F2.9 Value wildcards | Bare and qualified min via `std::cmp::*` | verified fixed | Both existing calls stay outside scope, and the relay is excluded. [Wildcard fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2840) | None |
| R8-F2.10 Qualified associated fallback | Standard impl and scoped external extension | verified fixed | The surviving calls retain their limitations after the inherent members are removed. [Qualified fallback fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2918) | None |
| R8-F2.10.1 Qualified call forms | Ordinary, Self-qualified and macro Iterator paths | verified fixed | The public assertions check all three spellings, preserve macro usage, and omit the relay after removal. [Qualified fallback fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2918) | None |
| R8-F2.10.2 Block extension | Qualified associated call with an external trait imported inside the caller | verified fixed | The surviving block-imported route yields `outside_scope` at the exact call. [Qualified fallback fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2918) | None |
| R8-F2.11 Authored and implicit prelude values | Implicit drop and explicit edition-prelude wildcard with implicit prelude off | verified fixed | Both compiled replacement fixtures keep the drop sites limited without a relay. [Core value fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2888) | None |
| R8-F2.12 Partial standard namespace | `std::iter::*` and known pointer controls | verified fixed | Both once sites stay limited after removal. Known Rc, Arc and Box globs keep field proof. [Wildcard fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2840) · [Standard pointer controls](../../lib/tests/l1/resolution_rust_self_types.rs#L2065) | None |
| R8-F2.13 Bare outside crate import | External crate head, scoped extension and recursive alias | verified fixed | The owned caller stays limited, the exact reference caller proves, and the package recursion control still passes. [Outside crate fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2955) | None |
| R8-F2.14 Derived and blanket associated functions | Qualified Default and From, positive inherent controls | verified fixed | Both associated calls prove before removal and stay outside scope afterward. [Derived and blanket fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2986) | None |
| R8-F2.14.1 Explicit associated trait visibility | Underscore and glob Default and From with implicit prelude off | verified fixed | All four qualified sites survive without dangling. These tests exercise qualified lookup. [Authored trait fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3063) | None for the qualified sites |
| R8-F2.15 Unrelated outside path | Explicit std path while the package seed exists and after its removal | verified fixed | The independent `std::fs::read` probe and the bridge's explicit std control contribute no unrelated row. [Bridge fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2687) | None |
| R8-F2.16 Constructor-local receiver | Conditional associated call and written package control | verified fixed | The constructor and its field site stay conditional, and the directly written type keeps field proof. The outside constructor form also remains limited. [Constructor fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3018) | None |
| R8-F2.17 Historical outside receivers | Different removed members sharing `len` | verified fixed | Each old member receives only its own former typed sites, independently checked in the cached and uncached CLI output. [Typed prelude fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2736) | None |
| R8-F2.18 Authored package alias | Module and block aliases that actually lose their package target | verified fixed | Both sites are dangling at the exact spans, with the real bare-external route covered separately. [Missing alias fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3042) | None |

## Unblocked Findings

### R9-F1 (high) — Rust credits methods that are unavailable in the caller's scope

**Authority — spec, Dependents, Member access, and Import resolution.**
A resolved edge requires a written form that “uniquely identifies a
declaration.” A written receiver can establish the member only “under the
language's lookup rules,” including lexical scope and visibility. The
defect class is treating a method as eligible from the receiver type alone
when the caller cannot access that inherent method or has no matching
trait in scope. In the Tree Hugger library, the impl-member index retains the
method's name, receiver and return type. It drops the method's visibility
and the module that governs it, and keeps only the last segment of the
trait path. Dot and qualified lookup can both promote this candidate to
proof. [Impl index](../../lib/src/package/references/rust.rs#L202) · [Dot lookup](../../lib/src/package/references/rust/members.rs#L749) · [Qualified lookup](../../lib/src/package/references/rust/lookup.rs#L758)

Start with the Review 8 derived Clone case. Put this type in `src/old.rs`
and the two callers in sibling `src/user.rs`, with both modules declared
in `src/lib.rs`. Pin the files, add a doc comment to the private method
and run `hug blast-radius --json --depth 2 clone`. The two caller return
types check Rust's selection when compiled with
`rustc --edition=2021 --crate-type=lib --emit=metadata src/lib.rs`.

```rust
// src/old.rs
#[derive(Clone)]
pub struct Value;
impl Value {
    fn clone(&self) -> u8 { 1 }
    pub fn inner(&self) -> u8 { self.clone() }
}

// src/user.rs
use crate::old::Value;
pub fn dot(v: &Value) -> Value { v.clone() }
pub fn path(v: &Value) -> Value { Value::clone(v) }
pub fn relay(v: &Value) -> Value { dot(v) }
```

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R9-F1.1 | Dot candidate and same-module control | The private `clone` fixture above. Repeat with `pub(super)` and change the sibling callers' return types to `u8`. | Private `clone` gets `resolved` for `dot` and `established` for `inner`. The visible variant correctly proves both calls. | Withhold the sibling's private-method proof. Keep the visible and same-module proof. |
| R9-F1.2 | Qualified access and same-file modules | Run `Value::clone(v)`. Place `Value` in `old::one::api` with `pub(in crate::old::one)`, and call from `one::permitted` and `old::two::denied` in the same source file. | The sibling-file qualified site is `resolved`. Both inline-module calls are `established` even though the second selects the derive. | Check the method's declaring module and the caller's module before using exact inherent precedence. Keep the allowed same-file call. |
| R9-F1.3 | Trait impl candidates and macro path | Give `Value` a derived Clone plus a package `Local::clone(&self) -> u8` impl. Import only `Value` and call `v.clone()` on owned `Value`, `Value::clone(v)` on `&Value`, and `pass!(Value::clone(v))`. Separately call an imported `Alias::clone(v)` where `Alias` is `Local`. | Dot, qualified, and macro resolve to the hidden `Value::clone` impl. The explicit trait path correctly resolves to `Local::clone`. A Display/ToString variant limits the dot call but still misattributes the qualified and macro paths. | A trait impl cannot supply proof through the receiver when the trait is out of scope. Keep the explicitly imported trait path. |
| R9-F1.4 | Constructor-local typing and downstream field lookup | Give `Value` a private `build() -> Self` and a visible `Build` trait default returning `Other`, which has its own `x`. In a sibling module use `let v = Value::build(); v.x`. Edit docs on the private method and on `Value::x`. | The initializer proves the private method and its subsequent read proves `Value::x`. The report follows the false method edge to depth two from the field. The typed `v: Value` field control is correct. | A method without scope proof cannot provide a constructor's return type. Keep the read limited for `Value::x`. Preserve the direct written receiver control. |
| R9-F1.5 | Incoming and outgoing refs | Run `hug refs --json src/old.rs#Value::clone 'src/**'` with default and `--callers`, then query `dot` and `path` with `--callees`. | Both incoming modes list the inaccessible calls. Outgoing reports the private member as `resolved_target`. The hidden trait macro is mistakenly listed in default incoming as usage. | Suppress those package targets and keep the allowed control and the existing macro usage kind. |
| R9-F1.6 | Pinned removal, depth, cache, and ordinary visibility | Remove the private `clone`, keeping sibling calls unchanged and changing the owner's control to return `Self`. Compare disabled, cold and warm cache. Inspect ordinary qualified module symbols and field and relation lookup for bypasses. | Both revisions compile. Removal correctly keeps the surviving calls name-only. The live edit incorrectly adds `relay` at distance two in all three cache modes. Ordinary module bindings already check visibility. Authored trait relations and direct ordinary field reads bypass method candidate selection. | Share eligibility between live and pinned method decisions. Keep the removal result and stop following the false live edge. |

The smallest repair is to check eligibility before either lookup can prove an
impl member. Reuse the module visibility rules for inherent methods. Require
a visible trait identity for a trait impl to prove a receiver call, and keep
the call limited where only its written type is known. Apply the same decision
to constructor-local typing and to the same-file reference paths while
preserving explicit trait qualification and the ordinary lexical references.
The language guide's examples of exact Rust method proof need the scope
condition. [Existing module visibility rules](../../lib/src/package/references/rust/lookup.rs#L237) · [Constructor-local lookup](../../lib/src/package/references/rust/members.rs#L658) · [Rust language guide](../../docs/references/language-support.md#rust-1)

### R9-F2 (high) — Rust credits specialized impl members to other type arguments

**Authority — spec, Member access, and Import resolution.** “A written type
can establish a unique member declaration under the language's lookup
rules.” Unsupported or ambiguous member uses must stay name-only. The defect
class is erasing a written receiver's generic arguments and impl constraints
before checking which implementation can supply its member. The Tree Hugger
library's impl index keys members by the nominal type's declaration. The
written type and qualified path readers also drop the arguments, so an
impl for one argument looks applicable to every instance of that type.
[Impl index](../../lib/src/package/references/rust.rs#L202) · [Path reader](../../lib/src/package/references/rust/facts.rs#L569) · [Written receiver reader](../../lib/src/package/references/rust/members.rs#L485)

Use the same Clone control as above, with a public inherent method on a
concrete instantiation. Put the type and impls in `src/old.rs`. Add the
three calls in sibling `src/user.rs`, pin the package, and edit only the
docs on `Value<u8>::clone`. Run the same `rustc` and blast-radius commands.
The compiler uses the derived method where the return type is `Value<u16>`.

```rust
#[derive(Clone)]
pub struct Value<T> { pub x: T }
impl Value<u8> {
    pub fn clone(&self) -> u8 { self.x }
}
impl<T: Clone> Value<T> {
    pub fn duplicate(&self) -> Self { self.clone() }
    pub fn qualified(&self) -> Self { Self::clone(self) }
}

// In the caller, import crate::old::Value.
pub fn dot(v: &Value<u16>) -> Value<u16> { v.clone() }
pub fn path(v: &Value<u16>) -> Value<u16> { Value::<u16>::clone(v) }
pub fn exact(v: &Value<u8>) -> u8 { v.clone() }
```

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R9-F2.1 | Impl index and receiver arguments | `impl Value<u8>` versus `&Value<u16>` and the exact `&Value<u8>` control. Repeat with const arguments `4` and `8`. | Both nonmatching dot receivers are `resolved` to the specialized impl. Both matching controls correctly prove. | Unequal or unproven arguments cannot establish applicability. |
| R9-F2.2 | Impl bounds and ordinary blanket receiver | Change the impl header to `impl<T: Copy> Value<T>`; call on `Value<String>` and `Value<u8>`. Repeat with an unconstrained `impl<T> Value<T>`. | Both bounded calls get proof, even though `String` fails the bound. Unconstrained dot and qualified calls correctly prove. | Keep bounds that can change the selected member as uncertainty when they are unproven. Preserve the unconstrained control. |
| R9-F2.3 | Qualified paths, Self and macro syntax | Use `Value::<u16>::clone(v)`, dot and `Self::clone(self)` in the generic impl, and `pass!(Value::<u16>::clone(v))`. Use an explicit `Value::<u8>::clone(v)` control. | The first three forms prove the specialized impl. The macro already stays name-only with `unsupported_form`. The explicit matching control proves. | Keep the incompatible ordinary and Self forms out of proof, and preserve the existing macro limitation. |
| R9-F2.4 | Constructor initializer and field result | Specialize `Value<u8>::build() -> Self`. Give `Value<u16>` a visible package trait default `build() -> Other`. Read `x` after `let v = Value::<u16>::build()`. Repeat with `Value::<u8>::build()`. | The first initializer and its field prove the specialized method and the wrong field. It adds a depth-two row from the field via the method. The matching initializer proves the correct field. | Check the qualifier's applicability before trusting an associated return type. Keep a limit for the field without that proof. |
| R9-F2.5 | Refs and live versus pinned decisions | Check incoming refs and `--callers`, outgoing `--callees`, and a depth-two relay after a docs edit. Then remove the specialized Clone method while its generic and `u16` calls remain unchanged. | Incoming and outgoing carry the false target and the live report follows the relay. Both removal revisions compile and the removed-seed report correctly limits the survivors, without dangling or relay. The same outputs recur in all cache modes. | Stop the live false targets and traversal. Preserve the pinned removal result. |
| R9-F2.6 | Plain fields and authored relations | Follow the same nominal declaration into ordinary field and relation search. A field `Value<T>::x` is one declaration for all arguments, and the relation search reports the authored trait path at the impl clause. | Both use their own declaration or authored clause without trying to select a specialized method. The erroneous field result in R9-F2.4 gets its nominal type from the constructor decision. | Keep ordinary field and relation evidence. Put the applicability boundary at member selection. |

Carry enough impl-header information to withhold a proof when the
instantiation or bounds that select a member are unknown. Reuse that decision
for dot, qualified and constructor calls in the current and pinned package.
This can conservatively limit specialized or constrained impl candidates
without adding type inference or a general trait-bound solver. A fix should
keep proof where matching written arguments are already sufficient and
preserve the ordinary unconstrained, nongeneric, and field controls.
[Member candidate selection](../../lib/src/package/references/rust/lookup.rs#L801) · [Explicit receiver check](../../lib/src/package/references/rust/members.rs#L827)

### R9-F3 (high) — Explicit Rust prelude globs hide surviving conversion methods

**Authority — spec, Dependents and Acceptance and verification.** “A
surviving binding to a replacement rules out a dangling result.” The final
checklist requires a surviving replacement and limits fallback that cannot
be proven. The defect class is discarding a visible outside trait before
deciding whether an inherent method is unique or a removed method has no
replacement. In the Tree Hugger library, the named and underscore import
walk recognizes a conversion trait. It recognizes that trait through a
standard prelude glob when the qualified caller supplies the trait name.
Dot lookup supplies only the method name, so this branch skips the
authored prelude trait. With the implicit prelude off, the separate shortcut for
implicit conversions cannot cover the authored import.
[Import competition](../../lib/src/package/references/rust/lookup.rs#L480) · [Dot fallback](../../lib/src/package/references/rust/members.rs#L806) · [Qualified fallback](../../lib/src/package/references/rust/lookup.rs#L775)

Adapt the Review 8 authored core prelude fixture. Put
`#![no_implicit_prelude]`, `extern crate core;`, and both module
declarations in `src/lib.rs`. In `src/old.rs` use this implementation.
Keep the caller in `src/user.rs`, with `use crate::old::{Output, Value};`.
Pin the crate, remove only the inherent `into`, then run
`hug blast-radius --json --depth 2 into`. Both revisions compile with
`rustc --edition=2021 --crate-type=lib --emit=metadata src/lib.rs`.

```rust
pub struct Value;
pub struct Output;
impl crate::core::convert::From<Value> for Output {
    fn from(_: Value) -> Self { Self }
}
impl Value {
    pub fn into(self) -> Output { Output }
}

// In the caller module.
pub fn convert(value: Value) -> Output {
    use crate::core::prelude::v1::*;
    value.into()
}
pub fn relay(value: Value) -> Output { convert(value) }
```

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R9-F3.1 | Block, module and forwarded globs | Use the block glob above, a module-level `core::prelude::rust_2021::*`, and a package bridge re-exporting `std::prelude::rust_2021::*`. The caller imports the bridge's glob. | Each pinned removal gives the surviving dot call a resolved dangling row and follows `relay`. | The visible conversion keeps the use limited at distance one. |
| R9-F3.2 | Live dot ordering | In the same fixture change the inherent method to `into(&self) -> u8`. The owned caller returns `Output`, and an exact `&Value` caller returns `u8`. | Both are resolved to the inherent method. Rust's owned caller uses the earlier blanket conversion from its visible trait. | Keep the owned call limited and retain the exact reference call. |
| R9-F3.3 | Ordinary self and macro self | Put the explicit glob inside methods calling `self.into()` and `pass!(self.into())`. Remove `into(self)` with callers unchanged. | Both surviving sites are established and dangling. The macro site remains a usage, and the normal call supplies a distance-two edge. | Preserve call and usage kinds and remove the false direct and downstream proof. |
| R9-F3.4 | Other import forms and qualified consumer | Use `core::convert::Into` by name, as `_`, and through `core::convert::*`. Also use `Value::into(v)` with the original explicit prelude glob or with the forwarded standard prelude. | The named, underscore and convert-module glob cases stay limited. The qualified calls already keep `outside_scope` after removal, including the forwarded glob. Review 8's Default and From controls still pass. | Preserve these results while giving dot lookup the same authored prelude evidence. |
| R9-F3.5 | Incoming, callers, callees, depth and cache | Query the live `into(&self)` with refs in both incoming modes and query the owned caller's callees. Compare cache disabled, cold and warm for the two blast-radius scenarios. | Incoming and callers show the wrong target, outgoing annotates it, and all cache states repeat the false live and dangling edges. | Keep the exact reference and the true missing-target behavior. Remove the false targets and relay results in every cache state. |
| R9-F3.6 | Ordinary paths and other member consumers | Follow the same authored glob through ordinary path lookup, qualified constructor fallback, and authored impl lookup. Run the existing explicit `drop`, From and Default fixtures. | The glob already retains the outside value and qualified associated alternatives. Authored trait relations use the ordinary path reader. Field receivers bypass the dot-method trait check. | Preserve those routes and share the trait visibility check only where method candidates are decided. |
| R9-F3.7 | Fallible conversion under the edition prelude | In the same fixture implement `TryFrom<Value> for Output`, import `core::prelude::rust_2021::*`, and remove the inherent `try_into(self)`. Both revisions compile. | `v.try_into()` is resolved and dangling, and its relay is followed. `Value::try_into(v)` stays outside scope. | Preserve the visible TryInto alternative in dot lookup and keep the qualified result. |

Reuse the known prelude trait bindings for the dot decision. Check the known
conversion traits by method name and keep the same eligibility rules for
named, block, direct glob and forwarded glob imports. Share the result
between live and pinned dot lookup. The qualified and ordinary prelude
controls already give the required result. [Standard trait bindings](../../lib/src/package/references/rust/lookup.rs#L32) · [Historical settlement](../../lib/src/package/references/search.rs#L499)

### R9-F4 (high) — Rust macro paths lose contextual identifiers

**Authority — spec, Import resolution and Acceptance and verification.**
The Rust support table includes “paths written inside macro invocations,”
and the acceptance checklist requires a macro path. The defect class is
dropping valid Rust identifiers because the syntax grammar uses different
token kinds inside a macro argument. In the Tree Hugger library, the Rust
reference query captures named identifier nodes. In a macro token tree the
grammar produces literal tokens for `default`, `union`, and `gen`, so the
terminal never becomes an occurrence. The package resolver's macro path
reader also rejects these tokens as intermediate segments. The common
`vec![Value::default()]` spelling exposes the missing dependency.
[Rust reference query](../../lib/queries/rust/references.scm) · [Macro path reader](../../lib/src/package/references/rust/members.rs#L219)

Start from the existing Rust macro-path test. In a scratch package define
`pub struct Value;` and `impl Value { pub fn default() -> Self { Self } }`.
In a sibling module define `raw`, `nested`, and `relay` as below and add
`use crate::old::Value;`. Pin the crate, edit the constructor's docs and
run `hug blast-radius --json --depth 2 default`. The compiler accepts the
fixture. Under the same command, the raw-identifier spelling supplies the
missing occurrence and traversal. [Existing macro path fixture](../../lib/tests/l1/resolution_rust.rs#L195)

```rust
macro_rules! pass { ($e:expr) => { $e }; }
pub fn plain() -> Value { Value::default() }
pub fn nested() -> Vec<Value> { vec![Value::default()] }
pub fn raw() -> Value { pass!(Value::r#default()) }
pub fn relay() -> Vec<Value> { nested() }
```

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R9-F4.1 | Occurrence capture and candidate name | Compare ordinary `Value::default()`, `pass!(Value::default())`, and `vec![Value::default()]`. Repeat with `union` and with `gen` in a Rust 2021 crate. | The ordinary paths resolve. The macro forms for all three names lack the terminal occurrence and yield no dependent. The complete symbol index confirms the missing occurrence for `default`. | Capture the exact terminal token of each written path inside the macro and carry it as usage evidence. |
| R9-F4.2 | Intermediate macro path reader | Use `pass!(crate::old::default::create())` and equivalent `union` and Rust 2021 `gen` paths. Repeat with raw-identifier module segments. | The normal spellings have a captured terminal but give `unsupported_form`. The raw forms prove the package function. | Reconstruct legal intermediate segments from the same token kinds as the terminal capture. |
| R9-F4.3 | Same-file Self and clean token controls | Compare `pass!(Self::default())` with `pass!(Self::build())` inside the impl. Compare ordinary `build`, contextual `raw` and raw-identifier spellings, and put the exact path inside a string argument. | `Self::default` vanishes. Ordinary `Self::build` is established. The named-node and raw-identifier paths resolve and the string contributes no row. | Capture the contextual terminal with the same location and ownership as the ordinary terminal. Preserve the controls. |
| R9-F4.4 | Current refs directions | Query incoming refs to the inherent `default`; compare ordinary, raw and unescaped macro sites. Check `--callers` and outgoing calls from the ordinary caller. | Incoming refs carries the ordinary and raw sites and omits the unescaped macro. `--callers` retains only the ordinary call, and its outgoing target is correct. | Default incoming should contain all written proofs. Keep macro usages outside call-only results. |
| R9-F4.5 | Pinned lookup, depth, and cache | Remove the only `default` declaration. Keep ordinary, raw macro, and unescaped macro sites in the comparison, with separate relays. Run uncached, cold, and warm. Also remove a same-file inherent `default` where a derive survives. | The ordinary and raw sites are dangling and the raw relay is followed. The unescaped macro and its relay are absent in all cache modes. The surviving derive yields no macro row either. | Supply the same pinned decision for both spellings. A true absence should report the dangling site and relay. A surviving derive should keep limited evidence without a relay. |

Capture only the grammar's contextual identifier tokens in macro paths and
reuse the set when reconstructing path segments. The existing scope, macro
body and usage rules still apply. This changes occurrence and index contents,
so update the extractor revision and exercise warm recovery alongside the
uncached public-result check. [Occurrence creation](../../lib/src/analysis/occurrences.rs#L633) · [Extractor revision](../../lib/src/file/mod.rs#L26)

## Blocked Findings

None.

## Recurrence

- **R9-F1** is a newly found sibling of **R7-F1**, which applied a written
  binding outside its lexical scope, and **R8-F1**, which let a nominal
  method win before checking other candidates. Those sweeps covered where
  receiver bindings and extension imports were in scope. They needed to
  check whether the selected impl member itself was available in the
  caller's module or trait scope, including qualified and constructor
  lookups. The previous receiver controls still pass.
  [Review 7 scope finding](review-7.md#r7-f1-high--receiver-lookup-applies-local-bindings-outside-their-scope) · [Review 8 method finding](review-8.md#r8-f1-high--rust-dot-calls-can-prove-a-local-method-when-an-earlier-trait-method-wins)
- **R9-F2** is a newly found sibling of **R4-F3** and **R5-F1**, which
  addressed impl self-type and generic-name identity. The earlier sweeps
  checked which declaration a written type name referred to. They needed to
  follow that identity through impl placement and the receiver or qualifier
  when the declaration takes different type or const arguments, including
  constructor returns and same-file `Self` calls. The earlier shadowing
  controls still pass.
  [Review 4 impl identity finding](review-4.md#r4-f3-high--rust-impl-evidence-can-travel-through-the-wrong-self-type) · [Review 5 generic identity finding](review-5.md#r5-f1-high--rust-member-lookup-mistakes-a-generic-parameter-for-a-concrete-type)
- **R9-F3** is a newly found sibling of **R8-F1** and **R8-F2**. Their
  sweeps checked named, underscore and opaque globs for dot lookup and
  explicitly imported prelude globs for qualified associated lookup. The
  explicit prelude's trait evidence also needed to reach dot lookup,
  including forwarded, same-file and pinned forms. The qualified authored
  prelude controls still pass. The acceptance checklist names the
  surviving-replacement outcome.
  [Review 8 method finding](review-8.md#r8-f1-high--rust-dot-calls-can-prove-a-local-method-when-an-earlier-trait-method-wins) · [Review 8 replacement finding](review-8.md#r8-f2-high--rust-reports-dangling-references-when-a-standard-library-binding-survives)

Adding individual method spellings would keep reopening the first three
classes. The relevant boundaries are whether a member is available in the
caller's scope, whether its impl applies to the written type, and whether
an alternative trait is visible. The spec requires the proven-edge and
surviving-replacement outcomes exercised here.

## Verification and Input Robustness

| User-visible requirement | Verification level and result |
| --- | --- |
| Git bases, selection and checkout ownership | Level 1 scratch Git tests exercise all four bases, divergent histories, unborn and missing refs, linked and nested checkouts, staged restoration, errors before output, and zero historical reads in file-only selection. Sniff's unchanged base implementation has independent evidence from Review 3. [Base tests](../../cli/tests/changed/bases.rs) · [Ownership tests](../../cli/tests/changed/ownership.rs) · [Read counters](../../lib/tests/l1/blast_radius_reads.rs) · [Sniff verification](review-3.md#verification-and-input-robustness) |
| Declaration comparison, attribution and filters | Level 1 covers exact and edited moves, conditional twins, separate trait impls, member signatures, combined edit classes, significant text and line endings, recovered syntax, nested declarations and unchanged parent context. [Comparison cases](../../lib/tests/l1/change_compare.rs) · [Selection cases](../../cli/tests/changed/selection.rs) |
| CLI formats, ordering and errors | Level 1 covers option conflicts, structured JSON and JSON Lines, count, order, partial and empty reports, complete indexes and exit status. [CLI output cases](../../cli/tests/changed/blast_radius.rs) |
| Package evidence, removal and depth | Level 1 covers the recorded direct and aliased imports, local shadowing, deleted and moved declarations and forwarding routes, replacement and module guards, typed fields, language support cases, five- and six-file thresholds, package and test-file selection, and shortest paths through cycles. Compiler-backed tests exposed the four missing behaviors above at the CLI results. [Rust tests](../../lib/tests/l1/resolution_rust.rs) · [ECMAScript tests](../../lib/tests/l1/resolution_ecma.rs) · [Python tests](../../lib/tests/l1/resolution_python.rs) · [Scope and depth](../../lib/tests/l1/blast_depth.rs) · [CLI refs](../../cli/tests/symbols/refs.rs) |
| SQLite correctness, reuse and maintenance | Level 1 exercises disabled, cold, warm, locked, damaged and unknown stores, cross-checkout IDs and paths, freshness, partial and concurrent writes, projection repair, collection and old cache isolation. Independent disabled, cold and warm runs reproduced the new reference defects consistently. [Store cases](../../lib/tests/l1/cache_store.rs) · [Index repair](../../lib/tests/l1/cache_index_repair.rs) · [Cache upgrade](../../cli/tests/symbols/cache_upgrade.rs) |
| Terminal listing and refs | Level 2 asserts visible rows, terminal styles, coverage and links where supported. The scenarios are registered for tmux, WezTerm and Kitty. This review independently exercised both views in headless tmux. The spec contains no Level 3 input requirement. [Terminal assertions](../../cli/tests/level2_declarations.rs#L1014) |

Linux `just test` passed 6,919 Level 1 tests with zero skipped and zero
at or above five seconds. The longest took 1.859 seconds. The focus-safe
`BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2` passed 37 selected entries
and recorded 12 verified tmux executions. WezTerm and Kitty used their
availability gates in this run. `just lint` passed the two Tree Hugger
packages. `just check-tier-coverage tree-hugger` reported zero stranded
tests. Cross-OS execution remains a CI check.

Review 8 changed Rust source binding and occurrence consumers. No new
configuration or stored-data loader changed in that repair. The existing
Level 1 loader matrices ran again. Their invalid-input defaults are a
located request error or a reported coverage limit before proof, and a
refused stored section is recomputed when possible. Their public-result
tests cover the relevant absent, null, empty, wrong-type, duplicate-key,
trailing-content, and format-specific cases. The loader defaults and
exceptions are recorded in the earlier matrices.
[Manifest fixtures](../../lib/tests/l1/manifest_loaders.rs) · [Review 2 loader matrix](review-2.md#verification-and-input-robustness) · [Review 5 loader matrix](review-5.md#verification-and-input-robustness)
