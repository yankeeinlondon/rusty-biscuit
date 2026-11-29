---
$schema: feature-review.yaml
ready: false
findings:
  - "R16-F1 (medium): Rust dot calls discard earlier implementations of the same trait"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-28T22:18:44-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-16.md
previous: 2026-11-26-blast-radius/review-15.md
next: 2026-11-26-blast-radius/review-17.md
log: /home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md
implemented_by: codex/gpt-6.2-sol
---

# Blast Radius Review 16

**Blast radius needs one repair before it is production-ready.** All
23 required instances from Review 15 are verified fixed. A newly found
sibling assigns some Rust dot calls to the wrong implementation when
the same trait is implemented for a type and for a reference or wrapper
around it. The false link can appear in both reports, become a dangling
row after removal, and bring unrelated callers into a depth-two report.

## Previous Finding Verification

I checked the assertions behind each ledger row and ran the declared
Level 1 targets. An independent Cargo run using the original aliased
dereference fixture confirmed that the feature changes which methods,
fields, and chained members are reached. On the same fixture, `hug`
reported the exact ambiguous call, read, and write sites as name-only.
With the gated members removed and the dereference still present, both
Cargo feature configurations passed and the report kept the sites
limited at distance one. Reviews 2 through 15 account for the findings of
their predecessors. The review files contain no outstanding earlier
findings or human rulings. [Review 15](review-15.md) · [Repair ledger](log.md#implementation-of-review-findings-15)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R15-F1** Rust type aliases on impl headers hide competing member bindings | All 23 ledger entries below | **verified fixed** | The original aliased dereference and gated same-trait controls keep possible targets in view. Every listed assertion passed. | None from the ledger. R16-F1 is a newly found sibling involving a definite impl with an earlier receiver candidate. |
| R15-F1.1 | Direct, import-renamed, local, chained, and qualified alias headers | verified fixed | The header variants assert the exact two limited calls. The independent Cargo and CLI probe also exercised the chained alias. [Header controls](../../lib/tests/l1/resolution_rust.rs#L3178) | None |
| R15-F1.2 | Opaque dereference through direct and aliased impl headers | verified fixed | The dependency re-export fixture checks the exact dot, read, and write sites with direct, local alias, and qualified alias headers. [Opaque traits](../../lib/tests/l1/resolution_rust.rs#L3193) | None |
| R15-F1.3 | Typed dot, `self` dot, macro token, and same-file dot calls | verified fixed | Both file layouts assert the exact limited calls. The macro case checks the written usage token and span. [Dot cases](../../lib/tests/l1/resolution_rust.rs#L2970) · [Same file](../../lib/tests/l1/resolution_rust.rs#L3031) · [Macro](../../lib/tests/l1/resolution_rust.rs#L3224) | None |
| R15-F1.4 | Direct and same-file reads and writes, plus macro field use | verified fixed | The assertions preserve the exact read and write roles, their spans, and the macro's limited usage. [Field roles](../../lib/tests/l1/resolution_rust.rs#L2979) · [Same file](../../lib/tests/l1/resolution_rust.rs#L3031) · [Macro](../../lib/tests/l1/resolution_rust.rs#L3224) | None |
| R15-F1.5 | Intermediate field type, terminal field, and terminal method | verified fixed | Both seeds retain the exact limited chain sites. Direct terminal field reads remain proven. The exact result excludes the chain relays. [Field and method chains](../../lib/tests/l1/resolution_rust.rs#L3003) | None |
| R15-F1.6 | Gated inherent alias and competing package trait on dot, qualified, and `Self` calls | verified fixed | Both seeds and both impl header forms keep exactly the three limited sites, with no depth-two result. [Competing members](../../lib/tests/l1/resolution_rust.rs#L3414) | None |
| R15-F1.7 | Authored package trait members and omitted trait defaults through alias impls | verified fixed | As the only impl, each aliased form admits the two limited candidates. The nominal authored control proves both sites and their relay. [Authored and default members](../../lib/tests/l1/resolution_rust.rs#L3456) | None |
| R15-F1.8 | Standard trait default and a qualified inherent control | verified fixed | The owned `count` call retains the limitation. The qualified call still proves the inherent member at its exact span. [Iterator control](../../lib/tests/l1/resolution_rust.rs#L3493) | None |
| R15-F1.9 | Constructor target and later field type | verified fixed | Both constructor seeds remain limited at the written call. The later field stays limited and the outgoing call carries no target ID. [Field after construction](../../lib/tests/l1/resolution_rust.rs#L3430) · [Outgoing constructor](../../cli/tests/symbols/refs.rs#L5782) | None |
| R15-F1.10 | Alternate dereference seeds and explicit initializer | verified fixed | Both seeds retain the exact implicit sites. The target initializer is established with the initializer role. [Dot seeds](../../lib/tests/l1/resolution_rust.rs#L2970) · [Field seeds](../../lib/tests/l1/resolution_rust.rs#L2979) | None |
| R15-F1.11 | Incoming refs and callers, and outgoing callees | verified fixed | Incoming reports omit the unproven dot and field rows. Outgoing reports preserve written names and spans without package or lexical IDs, including in the same file. [Refs projections](../../cli/tests/symbols/refs.rs#L5682) | None |
| R15-F1.12 | Removal with a live or pinned alternative and depth-two traversal | verified fixed | The exact pinned method, field, chain, and iterator results exclude false dangling and relay rows. The independent removal probe compiled and returned only limited method, read, and write sites. [Pinned dereference](../../lib/tests/l1/resolution_rust.rs#L3056) · [Pinned iterator](../../lib/tests/l1/resolution_rust.rs#L3493) | None |
| R15-F1.13 | Explicit method and written field forms, shared gate, and unconditional lookup | verified fixed | The gated and unconditional method controls retain their proof. Written-owner initializers and patterns retain their roles and correctly dangle after their field is removed. [Explicit and definite controls](../../lib/tests/l1/resolution_rust.rs#L3086) | None |
| R15-F1.14 | Structured and plain output, disabled/cold/warm cache, and complete index | verified fixed | The CLI tests assert exact sites and counts alongside a stored caller-analysis hit. The complete index preserves written names, spans, and field roles. [Blast-radius output and cache](../../cli/tests/changed/blast_radius.rs#L1875) · [Complete index](../../cli/tests/symbols/refs.rs#L5715) | None |
| R15-F1.15 | Direct trait-clause token and owner | verified fixed | Editing the trait's docs yields exactly the established `Picks` token at 10:6 under `Wrapper`. [Trait-clause control](../../lib/tests/l1/resolution_rust.rs#L3430) | None |
| R15-F1.16 | Conditional placement, earlier trait precedence, and generic applicability | verified fixed | The full Level 1 run includes the shared-module, impl availability, earlier trait, and written/default argument cases. These assert limited and definite rows independently. [Rust controls](../../lib/tests/l1/resolution_rust.rs#L2586) | None |
| R15-F1.17 | Inherent or unrelated-trait methods named `deref` or `deref_mut` | verified fixed | The controls preserve method, field, chain, and genuine removal proofs under those alias headers. [Unrelated trait and inherent controls](../../lib/tests/l1/resolution_rust.rs#L3144) | None |
| R15-F1.18 | Binary caller sees unplaced impls from its companion library | verified fixed | For the original package-trait and standard-default alternatives, both dot sites stay limited and the expressly qualified inherent calls remain proven. [Binary-to-library controls](../../lib/tests/l1/resolution_rust.rs#L3344) | None |
| R15-F1.19 | Blanket standard trait fallbacks reached through alias prerequisites | verified fixed | The `Clone`, `Display`, and `Future` cases check the exact limited dot sites and proven qualified calls. [Blanket trait controls](../../lib/tests/l1/resolution_rust.rs#L3271) | None |
| R15-F1.20 | A gated nominal impl and an alias impl of the same trait | verified fixed | The original fixture shows the two exact limited dot and qualified sites when the gated impl may vanish. R16-F1 exercises an ungated impl and a distinct receiver type. [Gated same-trait case](../../lib/tests/l1/resolution_rust.rs#L3320) | None for the gated case |
| R15-F1.21 | Same-file qualified calls, both seeds, target IDs, and stale cache | verified fixed | The impl and member gate tests admit both eligible seeds and reject the unrelated ones. Refs retain the in-gate proof and withhold the outside ID. The cache test proves revision 69 misses and the corrected revision 70 analysis is reused. [Qualified cases](../../lib/tests/l1/resolution_rust.rs#L3524) · [Refs](../../cli/tests/symbols/refs.rs#L5750) · [Stale analysis](../../cli/tests/symbols/cache_upgrade.rs#L2768) | None |
| R15-F1.22 | Suppressed Cargo targets, mounted unknown receivers, and binary-local alias | verified fixed | The test asserts the exact dangling site for a suppressed target, the limited site after mounting the unknown dereference, and the library removal after substituting a binary-local alias. [Cargo target control](../../lib/tests/l1/resolution_rust.rs#L1486) | None |
| R15-F1.23 | JSON and JSON Lines provenance at extractor revision 70 | verified fixed | Both checked-in snapshots passed against the built CLI. The extractor declares revision 70. [JSON Lines](../../cli/tests/symbols/golden.rs#L230) · [JSON](../../cli/tests/symbols/golden.rs#L340) · [Revision](../../lib/src/file/mod.rs#L26) | None |

## Unblocked Findings

### R16-F1 (medium) — Rust dot calls discard earlier implementations of the same trait

**Authority — spec, Member access and Dependents.** The spec states that
“a written type can establish a unique member declaration under the
language's lookup rules.” Only proven edges may be traversed, and a
dangling row also requires a unique base binding to the removed
declaration. The defect class is using a trait's identity to rule out a
second implementation without checking which receiver type Rust tries
first. [Member access](spec.md#member-access) · [Dependents](spec.md#dependents)

The Tree Hugger library's dot-call lookup first selects an authored
member on the underlying type. When that member is available, it passes
its trait to both fallback checks. The package-trait check discards
every unplaced impl of the selected trait. The standard-trait check
likewise discards an unplaced same-trait route. The code that indexes
impl headers has already recorded these alternatives, but the call
lookup uses a trait match as if it proved a receiver match. Rust can use
the impl on a reference or wrapper before reaching the underlying type.
[Dot-call lookup](../../lib/src/package/references/rust/members.rs#L754) · [Package-trait check](../../lib/src/package/references/rust/lookup.rs#L744) · [Standard-trait check](../../lib/src/package/references/rust.rs#L462) · [Rust method lookup order](https://doc.rust-lang.org/reference/expressions/method-call-expr.html#candidate-search)

To reproduce, start from the gated same-trait fixture used in Review 15.
Use an edition 2021 scratch Cargo package named `demo`. Make both impls
available and give the alternate impl a distinct self type by making
the alias a reference. These are the three library files.
[Starting fixture](../../lib/tests/l1/resolution_rust.rs#L3320)

```rust
// src/lib.rs
mod other;
pub mod entry;
pub struct Value;
pub trait Picks { fn pick(&self) -> u8 { 2 } }
impl Picks for Value { fn pick(&self) -> u8 { 1 } }
impl Value { pub fn own(&self) -> u8 { self.pick() } }
```

```rust
// src/other.rs
use crate::{Picks, Value};
type Alias<'a> = &'a Value;
impl Picks for Alias<'_> { fn pick(&self) -> u8 { 3 } }
```

```rust
// src/entry.rs
use crate::{Picks, Value};
pub fn dot(v: &&Value) -> u8 { v.pick() }
pub fn shallower(v: &Value) -> u8 { v.pick() }
pub fn qualified(v: &Value) -> u8 { Value::pick(v) }
pub fn relay(v: &&Value) -> u8 { dot(v) }
```

A Cargo driver printing `dot(&&v)`, `shallower(&v)`,
`qualified(&v)`, and `v.own()` prints `3 1 1 1`. Pin the library
files and change only the underlying impl's `{ 1 }` to `{ 4 }`.
The first command credits `dot` at 2:34 to `Value::pick` and follows
it to `relay` at 5:34. Both incoming modes publish the wrong edge.
The outgoing mode attaches the underlying impl's ID.

```sh
hug blast-radius --json --no-cache --depth 2 --file src/lib.rs Value::pick
hug refs --json --no-cache 'src/lib.rs#Value::pick'
hug refs --json --no-cache --callers 'src/lib.rs#Value::pick'
hug refs --json --no-cache --callees 'src/entry.rs#dot'
```

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R16-F1.1 | Impl placement and authored package-trait fallback | Repeat with the alias impl, direct `impl Picks for &Value`, and `impl Picks for &Alias` with an import rename of `Value`. | Cargo prints `3 1 1 1` in all three. The modified underlying impl receives a proven `dot` and its relay in all three. | Retain an earlier possible impl for the dot site. A name-only result is sufficient when Tree Hugger cannot place the reference impl. |
| R16-F1.2 | Default supplied by the package trait | Omit `pick` from the reference impl. | Cargo prints `2 1 1 1`. The report still proves `dot` on the authored underlying impl and follows its relay. | A default supplied by a different impl of the same trait must also keep the dot site limited. |
| R16-F1.3 | Standard trait defaults and authored-method control | Use `Iterator` for both `Value` and `&Value`. Override `count` on `Value` to return 1. Give the reference impl an empty iterator and its default `count`. Repeat with aliased and direct reference headers. Compare two authored `IntoIterator::into_iter` methods. | Cargo returns 0 from `v.count()` on `&Value` and 1 from `Value::count(Value)`. The dot incorrectly proves the authored `count` at 2:36 and reaches the relay. The authored `into_iter` control already stays limited for both seeds. | Apply the same receiver-order check for a standard default. Preserve the existing limit when authored alternatives already keep the binding open. |
| R16-F1.4 | Receiver forms feeding dot lookup | Exercise a shared or mutable typed reference, a standard `Box<Value>` receiver, and a terminal call on a declared field. In the by-value trait variant on `&Value`, compare `self.pick()` with `expr!(self.pick())`. | The reference or wrapper impl wins in Cargo. The ordinary calls and the macro usage are credited to the underlying impl in blast radius. The macro retains its written usage rather than a call row. | Apply the same limitation to each supported written receiver form, keeping the source span and occurrence kind. |
| R16-F1.5 | File and crate placement | Put the typed caller beside the nominal impl, then call from the package binary with both impls in its library. | Same-file blast radius reports an established edge and a relay. The binary reports a resolved edge and a relay. Both outgoing reports attach the nominal target. | Report limited evidence in both placements when the earlier receiver impl is possible. |
| R16-F1.6 | Candidate admission for the alternate seed | Change only the reference impl's method body. Repeat with the aliased and direct reference headers. | The reports omit the exact dot site for the declaration Cargo reaches. The same site is credited to the nominal seed when it changes. | Admit the site for the possible reference impl as well as the underlying impl when the target cannot be established. Keep harmless qualified controls on their own target. |
| R16-F1.7 | Both snapshots, dangling classification, and depth | Remove the underlying impl with the reference impl present, then remove both. Repeat for the package trait and `Iterator::count`. The relay calls only the dot owner. | With the reference impl present, the dot site stays limited. After both impls are removed, the pinned lookup credits the old site to the wrong impl and publishes a dangling row and relay. | Preserve the live limit. When the base cannot prove the removed seed was the target, retain only limited evidence for the dot and end traversal there. Preserve genuine qualified dangling rows. |
| R16-F1.8 | Incoming uses and calls, outgoing callees | Select the underlying `Value::pick` and `Value::count` in both incoming modes, then select the dot callers in outgoing mode. | The incoming package rows include the wrong dot span. The outgoing report gives that same written call the underlying impl's ID. | Withhold proven incoming rows at the affected sites and retain the outgoing calls without a package target ID. |
| R16-F1.9 | JSON, JSON Lines, plain output, cache, and complete index | Run the package alias example disabled, cold, warm, and with each output form. Inspect the stored caller with `cache dump` and the file-local evidence with `symbols --json-full`. | All blast-radius views reproduce the false proof and relay. The caller analysis is present in the database. The complete index preserves the exact written dot sites with no target IDs. | Use the corrected shared package decision in all modes. Preserve the existing complete-index evidence. |
| R16-F1.10 | Qualified lookup and constructor receiver typing | Inspect `Value::pick(v)` and `Value::count(v)`. Trace the separate written-owner lookup used for associated constructors. | Cargo and the CLI agree on the qualified targets. Constructor selection calls qualified lookup on the named type, so the earlier dot receiver rank cannot alter the chosen owner. | Keep qualified and written-owner proofs when their types establish a target. Apply the new limit to dot receivers for which the earlier impl may win. |
| R16-F1.11 | Field forms, authored trait clauses, and definite method controls | Check the shallow `&Value` dot and remove the alternate impl. Edit the `Picks` docs to check both impl clauses. Trace fields through the prior fixture. | Shallow and no-alternative calls prove correctly. Both impl clauses resolve at their written trait tokens. Field reads, writes, patterns, and initializers use the field path independently. | Preserve these proofs and roles. Only the method decision with a potentially earlier receiver needs to change. |

The smallest repair is to keep an unplaced same-trait candidate in dot
lookup whenever its receiver could precede the selected member. A
trait ID can still rule out a duplicate of the same known receiver.
The existing limited result is sufficient wherever the order is unknown.
Use the same decision in both snapshots. That removes the false incoming
and outgoing target IDs and stops traversal at the affected call. This
repair can reuse the two existing fallback inventories. General alias
expansion or type inference would cost more than this finding warrants.
Update the explanation of alias impls alongside the behavior. [Pinned settlement](../../lib/src/package/references/search.rs#L509) · [Rust support page](../../docs/references/language-support.md#rust-1)

## Blocked Findings

None. The spec supplies the default of limited evidence when the target
cannot be established.

## Recurrence

R16-F1 is a **newly found sibling** of R15-F1, Review 15's alias
placement finding. Review 15 checked an alias of the nominal receiver and
fixed the same-trait case when the selected impl was gated. The surviving
trait-identity shortcut can still suppress an impl of the same trait on
a different receiver. R8-F1, Review 8's Rust method precedence finding,
checked earlier trait methods versus later inherent methods. That sweep should
also have compared two impls of the same trait at different receiver
positions. R7-F2, Review 7's wrapper lookup finding, checked whether a call can
be credited through a wrapped type. The sweep here includes references
and a standard wrapper, authored and default methods, aliases and
direct impl headers, and the resulting report and removal decisions.
This class keeps returning as lookup learns more ways to recognize a
candidate. A conservative limit at the point where receiver order is
unknown bounds the repair. [Review 15 alias placement](review-15.md#r15-f1-medium--rust-type-aliases-on-impl-headers-hide-competing-member-bindings) · [Review 8 method precedence](review-8.md#r8-f1-high--rust-dot-calls-can-prove-a-local-method-when-an-earlier-trait-method-wins) · [Review 7 wrapper lookup](review-7.md#r7-f2-high--rust-pointer-lookup-credits-members-to-the-wrapped-type-without-proof)

## Verification

| User-observable requirement | Strongest relevant verification |
| --- | --- |
| Git bases, package ownership, and captured source reads | Level 1 scratch repos cover the four bases, divergence, missing refs, unborn and linked checkouts, moves, staged reversions, and fatal errors with empty stdout. Read counters distinguish file-only selection, a skipped search, and the pinned reads needed for a removal. [Bases](../../cli/tests/changed/bases.rs) · [Ownership](../../cli/tests/changed/ownership.rs) · [Read counts](../../lib/tests/l1/blast_radius_reads.rs) |
| Change matching, attribution, and declaration selection | Level 1 checks method-only edits, conditional and trait twins, field and variant signatures, independent change classes, layout and literals, formatting, recovery, local scopes, nested functions, and unchanged context parents. [Comparison](../../lib/tests/l1/change_compare.rs) · [Selection](../../cli/tests/changed/selection.rs) |
| CLI output, filter conflicts, and exit status | Level 1 checks exact structured and plain output, stable ordering, count, empty and partial reports, argument conflicts, and complete indexes with file-only selection. [Blast-radius CLI](../../cli/tests/changed/blast_radius.rs) · [Argument checks](../../cli/tests/changed/parser.rs) |
| Reference evidence, package scope, removals, and depth | Level 1 covers the first-pass imports, aliases and re-exports, shadowing, dangling uses after file and route changes, supported and limited Rust members, name-only thresholds, callers in tests, and shortest paths through cycles. The second-pass resolver tables have file-backed fixtures. Compiler-backed CLI checks reproduce the gap in R16-F1. [Rust](../../lib/tests/l1/resolution_rust.rs) · [ECMAScript](../../lib/tests/l1/resolution_ecma.rs) · [Python](../../lib/tests/l1/resolution_python.rs) · [Depth](../../lib/tests/l1/blast_depth.rs) · [Language coverage](../../docs/references/language-support.md) |
| Persistence, cache fallback, and configuration freshness | Level 1 covers equivalence with cache disabled, cold, warm, locked, corrupt, or foreign; new, edited and removed callers; configuration-only changes; section validation and projection repair; checkout-specific IDs; concurrent writes; and collection. The existing loader matrix remains applicable to these tests. [Store](../../lib/tests/l1/cache_store.rs) · [Selective reads](../../lib/tests/l1/cache_read_set.rs) · [Projection repair](../../lib/tests/l1/cache_index_repair.rs) · [Loader matrix review](review-12.md#input-robustness-matrix) |
| Styled blast-radius and refs views | Level 2 exercises both views in headless tmux. The same assertions are registered for Kitty and WezTerm, whose availability gates supplied no local execution evidence. These commands take ordinary arguments and have no keyboard-event behavior requiring Level 3. [Real-terminal assertions](../../cli/tests/level2_declarations.rs#L1014) |

- `just test` passed all 7,160 Tree Hugger Level 1 tests on Linux. The
  longest took 1.851 s. Zero tests reached 5 s.
- `BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2` recorded 12 verified
  tmux runs among 37 selected tests. Both feature views executed and no
  selected test reached 5 s.
- `just lint` passed for both Tree Hugger packages.
  `just check-tier-coverage tree-hugger` found zero stranded tests.
- The implementation record now scopes the alias fallback claim to the
  verified cases and gives the compiler and CLI evidence for the newly
  found exception. [Dated correction](log.md#2026-11-28-review-16-correction)
