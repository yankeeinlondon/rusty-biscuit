---
$schema: feature-review.yaml
ready: false
findings:
  - "R8-F1 (high): Rust dot calls can prove a local method when an earlier trait method wins"
  - "R8-F2 (high): Rust reports dangling references when a standard library binding survives"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-28T03:13:15-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-8.md
previous: 2026-11-26-blast-radius/review-7.md
next: 2026-11-26-blast-radius/review-9.md
log: '/home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md'
implemented_by: codex/gpt-6.2-sol
---

# Blast Radius Review 8

**Production readiness is false.** The recorded Review 7 cases pass. Two
newly found cases can credit dependencies to Rust declarations the caller
never used. They can also make a valid call look broken after a removal.
Both repairs fit the existing report contract.

## Previous Finding Verification

I checked the required ledger rows against their public-result assertions,
the lookup decisions they exercise, and the independent Level 1 run.
Reviews 1–6 have no remaining open findings, and Reviews 1–7 contain no
human rulings. [Review 7](review-7.md) · [Repair ledger](log.md#finding-ledger-6)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R7-F1** Receiver lookup applies local bindings outside their scope | All 37 ledger rows, .1–.22 and their subrows | **verified fixed** | .1–.4.1 and .14 check exact Rust initializer, branch, iterator, macro, closure, and ordinary binding sites. .5–.10.1 and .15–.21 check headers, bodies, failure arms, declarators, and assignments in Swift, Scala, Java, C#, C++, Go, and PHP. .11–.12.4 and .22 check same-file and cross-file proof, all three refs views, a pinned removal, a surviving local pattern, depth, and disabled, cold, and warm cache results. .13–.13.3 are the ECMAScript, Python, Perl, Lua, shell, and PHP controls. The named tests ran and passed. The shared Rust lexical helper preserves the existing file-local binding IDs in the two asserted intervals. [Rust scope fixtures](../../lib/tests/l1/resolution_rust_self_types.rs#L1658) · [C#](../../lib/tests/l1/resolution_csharp.rs#L316) · [Java](../../lib/tests/l1/resolution_java.rs#L284) · [Swift](../../lib/tests/l1/resolution_swift.rs#L526) · [Scala](../../lib/tests/l1/resolution_scala.rs#L483) · [C++](../../lib/tests/l1/resolution_cpp.rs#L325) · [Go](../../lib/tests/l1/resolution_go.rs#L567) · [PHP](../../lib/tests/l1/resolution_php.rs#L260) · [CLI views](../../cli/tests/symbols/refs.rs#L4838) | None in the ledger. |
| **R7-F2** Rust pointer lookup credits members to the wrapped type without proof | All 31 ledger rows, .1–.18 and their subrows | **verified fixed** | .1–.4.3 cover the external aliases and field chains, competing conditional `Box` routes, and exact foreign-wrapper refs and callees. .5–.8 cover the named `Rc` and `Arc` clone and `Box` borrow cases, the pinned foreign call, the field forms, and shared versus explicitly dereferenced references. .9–.15 cover standard aliases, globs and the `core` and `alloc` case, typed `self`, custom dereference, competing package and external traits on wrappers and references, raw borrows, and nested pointers. .16–.18.2 exercise the pinned explicit receiver, the surviving qualified `Box::new`, and exact field, chain, and dot-call outcomes on recovered versus clean paths. The tests assert independent expected sites and limits, including actual cache hits where the ledger calls for them. [Rust receiver fixtures](../../lib/tests/l1/resolution_rust_self_types.rs#L1957) · [Foreign receiver CLI views](../../cli/tests/symbols/refs.rs#L4867) · [Recovered and clean package paths](../../lib/tests/l1/resolution_damaged_alternatives.rs#L206) | R8-F1 and R8-F2 cover new sibling inputs. The original wrapper and qualified `Box::new` examples pass. |

## Unblocked Findings

### R8-F1 (high) — Rust dot calls can prove a local method when an earlier trait method wins

**Authority — spec, Member access and Dependents.** “Ambiguous traits,
dynamic lookup, unproven overloads, and receiver types the analysis cannot
establish stay `name_only`.” The report follows only proven edges at depth
and requires proof of no current target before declaring a use dangling.
The defect class is treating an unchecked receiver candidate as absent.
In the Tree Hugger library, [method lookup](../../lib/src/package/references/rust/members.rs#L745)
skips the earlier-candidate check for a receiver with no written pointer or
reference layer. With a layer, its [standard-method table](../../lib/src/package/references/rust/members.rs#L109)
also treats unlisted methods as absent. Rust can find a by-value trait
method before an inherent method that requires borrowing the value.
[Rust method lookup order](https://doc.rust-lang.org/reference/expressions/method-call-expr.html#candidate-search)

Start from the [built-in receiver fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L2065).
Put the type and its implementations in `src/cursor.rs`, the callers in
`src/user.rs`, and declare both modules. `rustc --edition=2021 --crate-type=lib`
accepts this fixture. The return types distinguish the selected methods.
Use doc edits on the two inherent methods, then remove both methods and
keep their trait callers. Run `hug blast-radius --json --no-cache --depth 2 is_sorted count`.

```rust
#[derive(Clone, Copy)]
pub struct Cursor { pub start: u8 }
impl Cursor {
    pub fn is_sorted(&self) -> u8 { self.start }
    pub fn count(&self) -> u8 { self.start }
}
impl Iterator for Cursor {
    type Item = u8;
    fn next(&mut self) -> Option<u8> { None }
}

// In src/user.rs, import crate::cursor::Cursor.
pub fn boxed(value: Box<Cursor>) -> bool { value.is_sorted() }
pub fn borrowed(value: &mut Cursor) -> bool { value.is_sorted() }
pub fn direct(value: &Cursor) -> u8 { value.is_sorted() }
pub fn owned(value: Cursor) -> usize { value.count() }
pub fn relay(value: Box<Cursor>) -> bool { boxed(value) }
```

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R8-F1.1 | Standard pointer and reference parameters | `Box<Cursor>`, `&mut Cursor`, `Rc<Cursor>`, and `Arc<Cursor>` all call `is_sorted` and return `bool`. | All four calls are `resolved` to the inherent method returning `u8`. In the `Rc` and `Arc` cases the `Copy` cursor can be reached by dereference, then passed by value to the trait. | Withhold proof of the inherent method where the standard trait wins. |
| R8-F1.2 | Owned receiver and explicit dereference | `value: Cursor` calls `count` and returns `usize`. `(*value).is_sorted()` on `&Cursor` returns `bool`. | Both are `resolved` to the inherent `u8` method. The pointer-layer check no longer applies at these sites. | Check candidates before the borrow of the written or dereferenced value. Neither call proves the inherent method. |
| R8-F1.3 | Typed local, literal, constructor result, and declared field | Call `is_sorted` through `let local: Box<Cursor> = value` and through `holder.cursor` declared as `Box<Cursor>`. Call `count` on a local initialized with `Cursor { start: 0 }` and on one from `Cursor::new() -> Self`. | The box sites are `resolved` to `Cursor::is_sorted` and both owned locals are `resolved` to `Cursor::count`. The compiled return types show all four calls use the trait. | Apply the same limits to receivers built from the supported local and field forms. The intermediate field can retain its own evidence. |
| R8-F1.4 | `self`, ordinary and inside a macro | Add `&mut self` and `self: Box<Self>` methods returning `bool` from `self.is_sorted()`. In a second boxed method pass `self.is_sorted()` to a macro that returns its argument. | All three sites are `established` in the declaring file. The macro argument is recorded as a usage. | Withhold proof at all three sites. Keep the existing distinction between a macro usage and a recorded call. |
| R8-F1.5 | External extension import on an owned receiver | Compile a scratch dependency with `trait Rank { fn rank(self) -> bool; }` and an implementation for all `T`. Try `use ext::Rank as _`, `use ext::Rank`, and `use ext::*`. Call `value.rank()` on `Value` and `&Value`, where `Value::rank(&self)` returns `u8`. | For all three imports the report proves `Value::rank` in both callers. Rust selects the trait for the `bool` caller and the inherent method for the `u8` caller. | Keep the owned call limited and preserve the exact inherent reference call. [External import guard](../../lib/src/package/references/rust/lookup.rs#L356) |
| R8-F1.6 | Exact receiver, explicit qualification, and earlier wrapper controls | Use `value: &Cursor` returning `u8`, and `Cursor::is_sorted(&value)` with `value: Box<Cursor>`. Run the prior `clone`, `as_ref`, explicit-self, and package trait cases from the Review 7 fixture. | Both scratch controls prove the correct inherent method. The prior wrapper tests retain the expected limits and legal field and method proofs. Ordinary Rust field lookup uses a separate path and never queries method slots. | Preserve those proofs and limits. [Prior receiver controls](../../lib/tests/l1/resolution_rust_self_types.rs#L2065) |
| R8-F1.7 | Default incoming refs, `--callers`, and `--callees` | Query `refs src/cursor.rs#Cursor::is_sorted` in both incoming modes, then query `refs boxed --callees`. | Both incoming modes include the incorrect direct call sites along with the controls. Default incoming also includes the macro usage. Outgoing callees attaches `src/cursor.rs#Cursor::is_sorted` to the boxed call. | Keep the proper direct and qualified incoming sites. Withhold the packaged target for the boxed callee. |
| R8-F1.8 | Historical lookup, dangling, depth, and cache | Remove both inherent methods and their direct and qualified controls. Keep the trait calls and `relay`, then compile the edited crate. Run the edit and removal reports without cache, cold and warm. | The surviving trait calls get dangling rows, including `count` on the owned value and both forms of initialized local. `relay` appears at distance two via `boxed`. All three cache modes repeat both failures. | The surviving calls should have no dangling flag or second-step edge. Cache modes should agree on that result. |

Use one proof rule for live calls and historical absence. Retain immediate
inherent matches and explicit qualified calls. Before proving a call that
requires borrowing or dereferencing, keep it limited when an applicable
standard trait or opaque extension could have an earlier receiver. Reuse
the existing coverage reasons. Extending the flat list with one more
method would leave the same error in the owned-receiver branch and make
each newly observed name another fix cycle. Keep the repair within written
type and import evidence. Add public-result assertions for the surviving
call and the exact positive controls. Describe the supported proof in the
language guide, whose current promise for earlier standard methods is
broader than the implemented check.
[Rust language support](../../docs/references/language-support.md#rust-1)

### R8-F2 (high) — Rust reports dangling references when a standard library binding survives

**Authority — spec, Dependents, Import resolution, and Acceptance and
verification.** “A surviving binding to a replacement rules out a dangling
result.” The acceptance checklist explicitly requires that case. Other
crates remain limited, and candidates that depend on conditional selection
must stay limited when the binding is ambiguous. The defect class is
discarding a possible outside binding before deciding that a name is absent
or a package candidate is unique. In the Tree Hugger library,
[Rust candidate settlement](../../lib/src/package/references/rust.rs#L317)
returns `Missing` for opaque outside paths. The [implicit type reader](../../lib/src/package/references/rust/lookup.rs#L483)
recognizes `Box` and crate roots, but omits ordinary prelude types and values
from the same distinction. The shared [dependent search](../../lib/src/package/references/search.rs#L499)
uses `Missing` to allow pinned-base proof of a dangling use.

In a scratch package, define a local `min` with the same call shape as
`std::cmp::min`, a `Display` trait with the standard `fmt` signature, and
`Range<T> { start: T, end: T }`. Re-export them from `bridge`, use them
from `user`, and pin that state. Remove the three local declarations and
replace the forwarding statement with `pub use std::{cmp::min, fmt::Display,
ops::Range};`. Leave the use sites identical. Both revisions compile.
Run `hug blast-radius --json --no-cache --depth 2 min Display start`. For
the implicit variant, pin local `String` and `Vec` types imported through
`use crate::custom::*;` and empty `custom` while leaving its module and
the wildcard in place. Use the standard and core prelude controls below.
[Rust prelude rules](https://doc.rust-lang.org/reference/names/preludes.html)

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R8-F2.1 | Imported, qualified and macro paths | Call `min(1, 2)`, `crate::bridge::min(1, 2)`, and `call!(min)` through the bridge, where `call!` calls its argument. | The three unchanged sites are `resolved` and `dangling` against the deleted function even though the forwarding route now leaves the package. The edited local-target control proves all three sites before replacement. | Keep the outside endpoints limited. Preserve the positive package re-export. |
| R8-F2.2 | Authored `impl` relation and relation-driven depth | Keep `impl Display for Item` and its `fmt` body while the bridge switches to `std::fmt::Display`. | The `implements` site is `resolved` and `dangling` for the local trait and leads to a distance-two row. | Keep the authored relation with outside-scope evidence. It cannot prove a dependency path to the old trait. [Rust relation lookup](../../lib/src/package/references/rust.rs#L451) |
| R8-F2.3 | Standard prelude types and associated paths | After the glob loses the local types, keep `String::new()`, `Vec::new()`, and `.len()` on written `String` and `Vec<u8>` parameters. | Each surviving constructor and method call is dangling for the old type's member. A relay calling the typed `String` function is followed at depth two. | Keep both associated-path and receiver lookup limited for the standard types. |
| R8-F2.4 | Core prelude types, variants and pattern classification | In a `#![no_std]` crate, remove a package `Option` and its forwarded variants `Some` and `None` from a retained wildcard module. Keep `Some(1)`, `Some(_)`, `Option::Some(_)`, `Option::None`, and a dot call to `value.is_some()`. | All listed sites get dangling rows for the old enum's members. The bare `None` pattern is the clean control and stays `name_only` with `outside_scope`. | Preserve the implicit outside alternative for both namespaces and retain the bare `None` behavior. |
| R8-F2.5 | Conditional import with a standard prelude fallback | Gate `use crate::old::String` with `#[cfg(any())]`. Edit the docs on the package `String::new` and `String::len`. Also call `len` on a parameter written as `crate::old::String`. | The unqualified constructor and receiver call both prove the gated package target. The explicitly package-qualified parameter correctly proves its call. | Retain the competing prelude route for unqualified lookup. Preserve the explicit package binding. |
| R8-F2.6 | Written field receivers, chained receivers, literals and patterns | In the bridge fixture use `v.start`, `v.inner.start`, `Range { start: 1, end: 2 }`, and `Range { start, .. }`. | With the package target, all four prove the local field. With the outside target, all four are `name_only` with `outside_scope`, with no dangling flag. | Keep these outcomes. The field reader already preserves the named external type. [Rust field selection](../../lib/src/package/references/rust/members.rs#L833) |
| R8-F2.7 | Current incoming and outgoing reports | Query the bridge's local declarations while present and the surviving callers with `refs --callees` after switching the bridge. Also run the qualified `Box::new` and opaque glob controls from the prior repair. | Incoming refs proves the expected local function, trait, and field sites while present. The surviving calls to external `min` have no package annotation in outgoing callees. The tested qualified `Box` path and typed field under an opaque glob retain their existing limits. | Preserve the package boundary in refs and carry the same outside evidence into historical decisions. |
| R8-F2.8 | Missing package targets, source trust, depth, and cache | Repeat the bridge replacement report with and without cache. Run the existing clean and recovered package-route comparison and the pinned surviving local-pattern and package-replacement cases. | The bridge's wrong flags and distance-two rows recur with cache disabled, cold, and warm. The established controls correctly distinguish an actual missing target, a recovered route, and a surviving package or local binding. | Fix the outside-route decision before base lookup. Keep true dangling results and source-trust and replacement controls. [Source trust and replacement fixtures](../../lib/tests/l1/resolution_damaged_alternatives.rs#L206) · [Local replacement fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L1899) |
| R8-F2.9 | Opaque wildcard in the value namespace | Change the bridge from `pub use crate::old::*` to `pub use std::cmp::*` and remove the local `min`. Keep `use crate::bridge::*`, a bare call and a qualified call. Both revisions compile. | The bare and qualified calls are both dangling. The report follows the bare call to `relay`. The existing opaque wildcard in the type namespace limits the competing `Box` control. | Preserve the uncertainty from the external wildcard in the value namespace as well. [Rust wildcard lookup](../../lib/src/package/references/rust/lookup.rs#L267) |

Preserve confirmed or plausible outside routes through the existing lookup
result and reuse `outside_scope` when the resolver cannot identify the
outside declaration. Use the same result for ordinary and macro paths,
authored relations, and written receiver types. Recognize which prelude is
available for the implicit bindings exercised here, keeping the existing
`Box`, `no_std`, and package-only miss controls. The regression should keep
the use sites identical across the pinned replacement and assert that no
proven edge reaches `relay`.

## Blocked Findings

None.

## Recurrence

- **R8-F1** is a newly found sibling of **R7-F2**, Rust pointer lookup
  crediting the wrapped type without proof. Review 7 checked known wrapper
  methods and extension traits on earlier pointer and reference layers.
  That sweep also needed trait defaults reachable through an owned value
  or through dereference, and calls that borrow the nominal type in the
  presence of an opaque extension. The current table lacks a reliable
  boundary if each new method spelling requires another entry. Use the
  conservative proof boundary in this finding. The acceptance requirement
  for a surviving replacement directly covers the false dangling case.
  [Review 7 pointer finding](review-7.md#r7-f2-high--rust-pointer-lookup-credits-members-to-the-wrapped-type-without-proof)
- **R8-F2** is a newly found sibling of **R7-F2**, which verified the
  qualified replacement only on a recognized `Box`, and **R6-F2**, which
  checked conditional shadowing with package, `Box`, and `std` alternatives.
  Those sweeps needed to follow opaque external endpoints and other
  implicit prelude bindings through ordinary paths, macro paths, authored
  relations, typed receivers, dangling classification, and depth. The
  previous package and pointer controls still pass. Earlier damaged-source
  findings address a different reason that lookup cannot prove absence.
  [Review 7 pointer finding](review-7.md#r7-f2-high--rust-pointer-lookup-credits-members-to-the-wrapped-type-without-proof) · [Review 6 conditional import finding](review-6.md#r6-f2-high--conditional-imports-can-hide-a-viable-fallback-and-produce-a-false-proof)

## Verification and Input Robustness

| User-visible requirement | Verification level and result |
| --- | --- |
| Base selection, checkout ownership, and file-only selection | Level 1 tests cover all four bases, divergent branches, missing refs, unborn and linked checkouts, staged restoration, errors before output, and zero historical source reads for file-only selection. The Sniff implementation is unchanged since its previous independent check. [CLI base cases](../../cli/tests/changed/bases.rs) · [Ownership cases](../../cli/tests/changed/ownership.rs) · [Read counters](../../lib/tests/l1/blast_radius_reads.rs) · [Sniff verification](review-3.md#verification-and-input-robustness) |
| Changed declaration matching, attribution, and selection | Level 1 tests cover exact and edited moves, same-named and conditional declarations, trait context, field and enum payload signatures, combined change classes, formatting, line endings, recovered syntax, nested selection, and unchanged parent context. [Comparison cases](../../lib/tests/l1/change_compare.rs) · [CLI selection](../../cli/tests/changed/selection.rs) |
| CLI output and errors | Level 1 tests check argument conflicts, count, versioned JSON and JSON Lines, stable order, empty and partial output, complete indexes in file-only mode, and exit status. [Blast-radius output](../../cli/tests/changed/blast_radius.rs) |
| Reference evidence, removal, package scope, and depth | Level 1 tests cover direct and forwarded imports, shadowing, typed and limited receivers, pinned package and module changes, package and test-file selection, the five- and six-file cutoff, and shortest paths through cycles. Independent compiled fixtures identify the wrong proof, dangling, and depth behavior in the two findings. [Rust references](../../lib/tests/l1/resolution_rust.rs) · [ECMAScript](../../lib/tests/l1/resolution_ecma.rs) · [Python](../../lib/tests/l1/resolution_python.rs) · [Scope and depth](../../lib/tests/l1/blast_depth.rs) · [CLI refs](../../cli/tests/symbols/refs.rs) |
| SQLite equivalence, reuse, and maintenance | Level 1 tests exercise disabled, cold, warm, locked, damaged and unknown databases, paths and IDs across checkouts, freshness, concurrent coverage writes, section widening, projection recovery, controlled collection, base-use retention, and the old cache boundary. [Store cases](../../lib/tests/l1/cache_store.rs) · [Index repair](../../lib/tests/l1/cache_index_repair.rs) · [Cache upgrade](../../cli/tests/symbols/cache_upgrade.rs) |
| Styled listing and refs | Level 2 captures rows, coverage, styles, and links where supported on the same fixture registered for tmux, WezTerm, and Kitty. Headless tmux ran both feature views. The optional GUI backends passed their availability gates. The spec has no keyboard behavior requiring Level 3. [Terminal assertions](../../cli/tests/level2_declarations.rs#L1014) |

On Linux, `just test` passed 6,897 Level 1 tests with zero skipped and
zero at or above five seconds. The longest took 1.868 seconds. The
headless `BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2` run passed 37
entries, with 12 verified tmux executions. `just lint` passed both Tree
Hugger packages, and `just check-tier-coverage tree-hugger` found zero
stranded tests. Cross-OS execution remains a CI check.

Review 7's repairs change source-language binding and proof settlement.
The feature's existing configuration and SQLite loader matrices still ran
in Level 1. Their invalid-input default is a located request error or
explicit coverage limit before proof, with invalid stored sections refused
and recomputed when possible. Public-result tests cover absent, empty, and
null values where permitted, wrong field and element types, duplicate keys,
trailing content, and format-specific syntax. A pinned invalid Cargo
manifest still retains the authored relation with `unsupported_config`.
The earlier matrices record the loader defaults and exceptions.
[Manifest fixtures](../../lib/tests/l1/manifest_loaders.rs) · [Pinned Cargo case](../../lib/tests/l1/resolution_rust_self_types.rs#L522) · [Review 2 loader matrix](review-2.md#verification-and-input-robustness) · [Review 5 loader matrix](review-5.md#verification-and-input-robustness)
