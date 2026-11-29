---
$schema: feature-review.yaml
ready: false
findings:
  - "R14-F1 (high): Conditional Rust members can hide bindings reached by dereference"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-28T18:41:01-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-14.md
previous: 2026-11-26-blast-radius/review-13.md
next: 2026-11-26-blast-radius/review-15.md
log: /home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md
implemented_by: codex/gpt-6.2-sol
---

# Blast Radius Review 14

**Blast radius is not production-ready.** Both Review 13 findings are
verified fixed for all 34 ledger instances. One newly found high-priority
sibling remains. A Rust feature can change which declaration a dot call
or field access reaches. The report can mark the conditional declaration
as proven and then follow that edge to other callers, including when
checking a removal against the base commit.

## Previous Finding Verification

I checked the assertions for each repair ledger row and ran the declared
Level 1 library and CLI targets. A focused rerun passed 18 inline-path
tests, 25 impl-availability tests, and the standard-dereference control.
The previous verification tables close the earlier findings. The earlier
reviews contain no human rulings.
[Review 13](review-13.md) · [Repair ledger](log.md#implementation-of-review-findings-13)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R13-F1** Rust inline module paths can give callers to the wrong source file | All 16 ledger instances below | **verified fixed** | The tested logical module positions and selected source paths agree in current, cached, and pinned results. | None |
| R13-F1.1 | Root, regular module file, nested inline parent, and `inner/mod.rs` | verified fixed | The fixture proves each selected child at its exact call site and excludes its stale counterpart. [Layouts](../../lib/tests/l1/resolution_rust.rs#L2177) | None |
| R13-F1.2 | Child literal path and the authored `super` position | verified fixed | The redirected child and its exact `super::sentinel` call resolve. The stale file has no proven counterpart. [Child literal](../../lib/tests/l1/resolution_rust.rs#L2207) | None |
| R13-F1.3 | Conditional and unsupported inline paths, definite inline items, raw literals | verified fixed | Inside, outside, and nested child sites stay limited. The inline `own` declaration and child selected by a raw path resolve. [Conditional paths](../../lib/tests/l1/resolution_rust.rs#L2231) · [Raw literals](../../lib/tests/l1/resolution_rust.rs#L2319) | None |
| R13-F1.4 | Conventional inline, fixed external, and conditional external routes | verified fixed | Both definite controls resolve. Each conditional candidate has the expected limited site. [Route controls](../../lib/tests/l1/resolution_rust.rs#L2288) | None |
| R13-F1.5 | Direct path, named alias, glob, re-export, and macro argument | verified fixed | The selected seed receives the exact sites with their written paths and roles. The stale seed has no rows. [Route consumers](../../lib/tests/l1/resolution_rust.rs#L2377) | None |
| R13-F1.6 | Written receiver field, trait clause, and traversal | verified fixed | Exact field and `implements` sites and their valid downstream dependents select the redirected source. The stale field and trait are excluded. [Member and relation consumers](../../lib/tests/l1/resolution_rust.rs#L2377) | None |
| R13-F1.7 | Incoming refs, callers, and outgoing callees | verified fixed | Both incoming reports show the exact sites on the selected declaration. The outgoing target ID matches that declaration. [Both directions](../../cli/tests/symbols/refs.rs#L5516) | None |
| R13-F1.8 | Pinned stale removal, live replacement, and genuine removal | verified fixed | Stale and replaced targets produce no dangling rows. Removing the selected target gives two exact dangling sites and their relay. [Pinned and live controls](../../lib/tests/l1/resolution_rust.rs#L2430) | None |
| R13-F1.9 | Disabled, cold, and warm cache, plus complete index | verified fixed | The fixture first checks exact uncached callers, tiers, spans, distances, and flags. It then checks a stored caller-analysis hit and both cached reports. The complete index keeps the written qualifier without a package target ID. [Cache](../../cli/tests/changed/blast_radius.rs#L1699) · [Complete index](../../cli/tests/symbols/refs.rs#L5516) | None |
| R13-F1.10 | Inner and outer inline path literals and conditional redirects | verified fixed | Literal precedence selects the first path. Conditional inner paths leave both child routes limited. [Literal precedence](../../lib/tests/l1/resolution_rust.rs#L2319) · [Conditional attributes](../../lib/tests/l1/resolution_rust.rs#L2231) | None |
| R13-F1.11 | Inner path in an external source | verified fixed | The mounted root stays in place and the child uses the changed directory ownership. Conditional ownership limits both child routes. [External source](../../lib/tests/l1/resolution_rust.rs#L2353) | None |
| R13-F1.12 | Attribute syntax and harmless metadata | verified fixed | Raw identifiers, raw strings, comments, and escaped paths select the same child. A feature named `path` inside unrelated metadata keeps the conventional route definite. [Syntax controls](../../lib/tests/l1/resolution_rust.rs#L2319) | None |
| R13-F1.13 | Possible trait defaults behind a conditional redirect | verified fixed | Exact dot and qualified sites stay limited without a relay, including when the same impl is definitely mounted elsewhere. [Trait defaults](../../lib/tests/l1/resolution_rust.rs#L2460) · [Additional placement](../../lib/tests/l1/resolution_rust.rs#L2484) | None |
| R13-F1.14 | A possible second placement of a known descendant | verified fixed | The relative call is limited under both parents. The separate outside call remains proven. [Alternative placement](../../lib/tests/l1/resolution_rust.rs#L2509) | None |
| R13-F1.15 | Cumulative conditional directory expansion | verified fixed | The bounded graph reports `ambiguous_module_route` for the call after the alternatives exceed the budget. [Expansion limit](../../lib/tests/l1/resolution_rust.rs#L2531) | None |
| R13-F1.16 | Possible standard dereference and a genuine pinned removal | verified fixed | The current possible route limits proof. Cutting it restores the genuine dangling result for the independently proven base binding. [Standard dereference control](../../lib/tests/l1/resolution_rust.rs#L1574) | None |
| **R13-F2** Rust module-level feature gates disappear during member lookup | All 18 ledger instances below | **verified fixed** | Module and enclosing-block availability reach the tested member, trait, constructor, and report decisions. | R14-F1 is a newly found sibling for implicit dereferencing when a direct member still exists in some builds. |
| R13-F2.1 | External, inline-ancestor, and conditional module gates | verified fixed | Exact callers are limited while the gated implementation can compete with the trait. No relay is included. [Module gates](../../lib/tests/l1/resolution_rust.rs#L2577) | None |
| R13-F2.2 | Dot, qualified, `self`, `Self`, and binary calls | verified fixed | The fixture checks each exact site against the gated candidate and its competing trait. [Call shapes](../../lib/tests/l1/resolution_rust.rs#L2673) | None |
| R13-F2.3 | Constructor, inferred receiver from its declared return type, and `Self` initializer | verified fixed | Constructor and result field stay limited. The written initializer remains proven, and a definite constructor restores traversal. [Constructor control](../../lib/tests/l1/resolution_rust.rs#L2698) | None |
| R13-F2.4 | Incoming refs and callers, outgoing callees | verified fixed | The uncertain calls keep their sites without package IDs. The ungated control gives the exact target ID. [Both refs directions](../../cli/tests/symbols/refs.rs#L5561) | None |
| R13-F2.5 | Surviving fallback and ambiguous pinned binding after a current miss | verified fixed | The fallback excludes the old inherent target. With both members removed the JSON report keeps two limited sites at distance one with `dangling: false`. [Pinned API](../../lib/tests/l1/resolution_rust.rs#L2673) · [Pinned CLI](../../cli/tests/changed/blast_radius.rs#L1776) | None |
| R13-F2.6 | Directly gated impl and ungated control | verified fixed | A direct gate limits the competing sites. The ungated method and constructor restore the proven callers and relay. [Associated attributes](../../lib/tests/l1/resolution_rust.rs#L2617) · [Constructor control](../../lib/tests/l1/resolution_rust.rs#L2698) | None |
| R13-F2.7 | Authored trait precedence, default methods, and a dereference left after field removal | verified fixed | The dot and qualified trait precedence controls differ as expected. Package and standard defaults limit the competing routes. The read remains limited when the direct field is removed and a gated dereference can survive. [Trait precedence](../../lib/tests/l1/resolution_rust.rs#L2807) · [Standard fallback](../../lib/tests/l1/resolution_rust.rs#L2834) · [Field removal](../../lib/tests/l1/resolution_rust.rs#L2852) | R14-F1 tests a gated direct member that is still present in the live or pinned inventory. |
| R13-F2.8 | Complementary mounts and a definite mount | verified fixed | One authored member identity survives the complementary mounts. A definite mount preserves its proof with an in-scope trait. [Repeated placements](../../lib/tests/l1/resolution_rust.rs#L2745) | None |
| R13-F2.9 | Inner attributes of external and inline modules and nested raw attributes | verified fixed | Both inner scopes and the nested conditional attribute limit the competing sites. [Module attributes](../../lib/tests/l1/resolution_rust.rs#L2577) | None |
| R13-F2.10 | Configured enclosing function, constant, and block expression | verified fixed | Each encloses an impl whose members are available across the crate only when the enclosing item exists. All three report the limited sites. [Enclosing items](../../lib/tests/l1/resolution_rust.rs#L2598) | None |
| R13-F2.11 | Inner gate in a function body | verified fixed | The body attribute limits both external call forms to the globally visible impl. [Body gate](../../lib/tests/l1/resolution_rust.rs#L2598) | None |
| R13-F2.12 | Same-file dot, qualified, `self`, and `Self` calls | verified fixed | The outgoing report keeps the exact sites. Both target-ID fields stay absent for the competing trait fixture. [Same-file refs](../../cli/tests/symbols/refs.rs#L5611) | None |
| R13-F2.13 | Impl-list and method-body gates, raw and nested attributes, harmless metadata | verified fixed | The gated cases limit the calls. The lint and inline controls prove the member. [Associated attributes](../../lib/tests/l1/resolution_rust.rs#L2617) | None |
| R13-F2.14 | Gated match arm and enclosing associated function | verified fixed | Both cases reach the nonlocal impl availability decision and keep its exact callers limited. [Lexical gates](../../lib/tests/l1/resolution_rust.rs#L2598) | None |
| R13-F2.15 | Configured block-local module supplying an impl | verified fixed | The trait fixture keeps the two exact sites limited and has no relay. [Block-local module](../../lib/tests/l1/resolution_rust.rs#L2769) | None |
| R13-F2.16 | Inner-gated child and the wildcard alternative | verified fixed | Both independently changed declarations retain limited evidence at the competing path. [Wildcard alternative](../../lib/tests/l1/resolution_rust.rs#L2657) | None |
| R13-F2.17 | Shared gated ancestor and an additional nested gate | verified fixed | The shared ancestor preserves proven callers and their relay. An extra gate makes the call uncertain. [Shared module gate](../../lib/tests/l1/resolution_rust.rs#L2780) | None |
| R13-F2.18 | Shared lexical gate and its outside callers | verified fixed | The exact established inside call survives. Both outside calls stay limited. [Shared block gate](../../lib/tests/l1/resolution_rust.rs#L2877) | None |

## Unblocked Findings

### R14-F1 (high) — Conditional Rust members can hide bindings reached by dereference

**Authority — spec, Member access, Import resolution, and Dependents.** A
written type proves a member only when it establishes a unique declaration
under the language's lookup rules. Binding ambiguity from conditional
declarations requires a limitation. Both traversal and dangling proof
require a proven edge. The defect class is treating a conditional direct
candidate as the only binding when the language can reach another member
by implicitly dereferencing the receiver.
[Member access](spec.md#member-access) · [Import resolution](spec.md#import-resolution) ·
[Dependents](spec.md#dependents)

The Tree Hugger Rust resolver's [method lookup](../../lib/src/package/references/rust/members.rs#L754)
checks for an authored dereference when the direct member is absent.
[Direct field lookup](../../lib/src/package/references/rust/members.rs#L856)
does the same. A feature-gated candidate keeps both lookups from checking
that alternative. The [field-chain receiver lookup](../../lib/src/package/references/rust/members.rs#L548)
can then use the gated field's declared type to prove another field or
method. Rust can reach a different declaration at all three sites.
[Rust Reference on method calls](https://doc.rust-lang.org/reference/expressions/method-call-expr.html) ·
[Rust Reference on field access](https://doc.rust-lang.org/reference/expressions/field-expr.html)

I used a scratch edition 2021 Cargo package with an empty `alt` feature
and copied the gated module layout from the Review 13 availability
fixture. This version supplies a fallback through the wrapper's target
type. The key source is below. The mutable test adds a
`DerefMut` impl that returns `&mut self.target`.

```rust
// src/lib.rs
pub mod entry;
pub mod target;
#[cfg(feature = "alt")]
mod gated;

pub struct Inner { pub leaf: u8 }
pub struct Wrapper {
    pub target: target::Target,
    #[cfg(feature = "alt")]
    pub datum: u8,
    #[cfg(feature = "alt")]
    pub inner: Inner,
}
impl core::ops::Deref for Wrapper {
    type Target = target::Target;
    fn deref(&self) -> &Self::Target { &self.target }
}

// src/target.rs
pub struct Inner { pub leaf: u8 }
pub struct Target { pub datum: u8, pub inner: Inner }
impl Target { pub fn pick(&self) -> u8 { 1 } }

// src/gated.rs
impl crate::Wrapper { pub fn pick(&self) -> u8 { 2 } }

// src/entry.rs
use crate::Wrapper;
pub fn dot(v: &Wrapper) -> u8 { v.pick() }
pub fn read(v: &Wrapper) -> u8 { v.datum }
pub fn write(v: &mut Wrapper) { v.datum += 1 }
pub fn chain(v: &Wrapper) -> u8 { v.inner.leaf }
pub fn relay(v: &Wrapper) -> u8 { dot(v) + read(v) + chain(v) }
```

A binary initializing the two sets of fields separately printed
`1 11 12 31` without the feature and `2 21 22 41` with it. The
numbers are the method result, the field before and after the write,
and the last field in the chain. After pinning the files in Git, I
edited the gated method body and changed the written type of the gated
fields from `u8` to `core::primitive::u8`. Both configurations still
passed `cargo check --all-targets`. From that package, run the built CLI
with these selectors.

```sh
hug blast-radius --json --no-cache --depth 2 --file src/gated.rs pick
hug blast-radius --json --no-cache --depth 2 --file src/lib.rs datum
hug blast-radius --json --no-cache --depth 2 --file src/lib.rs leaf
hug refs --json --no-cache --callees 'src/entry.rs#dot'
```

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R14-F1.1 | Dot-call member selection | `v.pick()` and an ungated `self.pick()` on the same type, with the gate on the inherent method's module. Move the impl and caller into one source and use a direct impl gate for the same-file case. | The calls are `resolved` across files. The same-file variant is `established`. Both reports reach the relay. | Keep the written calls and their spans as limited evidence when the direct method can disappear and the receiver can dereference. |
| R14-F1.2 | Direct field access | `v.datum` on `&Wrapper` and `v.datum += 1` on `&mut Wrapper`, across files and in the same source. | The read and write both prove the gated wrapper field. The read adds the relay. | Limit both sites, retaining their read and write roles. |
| R14-F1.3 | Receiver type from an intermediate field | `v.inner.leaf` and `v.inner.measure()`, where feature selection changes the declared type reached by `v.inner`. The two `measure` methods return their respective `leaf` values. | The chains prove the wrapper-side field and method. The field adds the relay and the method adds its caller in the binary. | Stop type proof at the ambiguous intermediate field so downstream lookup cannot use only one of its possible types. |
| R14-F1.4 | Incoming refs and callers, and outgoing callees | Select `Wrapper::pick` with refs and callers, select the dot, `self`, and chained method sites with callees, and select `Wrapper::datum` with refs. | Incoming reports prove the dot call and the field read and write. The outgoing reports keep the written sites but assign the gated or wrapper-side methods' package target IDs, including for the same-file dot call. | Preserve the sites and roles without proven incoming rows or package target IDs for the ambiguous calls. |
| R14-F1.5 | Alternate declaration as the change seed | Change `Target::pick` and `Target::datum` independently in the same fixture. | The dot call and field accesses are absent from those reports after lookup assigns them to the gated direct members. The explicit target initializer still appears. | Allow the matching dot and field sites to be considered as limited evidence for the alternate seed. The report can preserve uncertainty without proving the custom dereference chain. |
| R14-F1.6 | Historical settlement and traversal | Remove the gated method and fields while keeping the dereference, then remove it too. For the terminal field, give the current intermediate field a definite type whose `leaf` is gone. | The surviving dereference control stays limited. With both routes gone, the pinned lookup marks the dot call, the read and write, and the terminal field dangling in their respective reports. The false edges reach the relay. | Apply the same uncertainty to the pinned binding. A current miss cannot turn an ambiguous base binding into a dangling edge or a distance-two dependent. |
| R14-F1.7 | Qualified and explicit field forms | Call `Wrapper::pick(v)`, construct a `Wrapper` with an explicit `datum` field, and destructure `let Wrapper { datum, .. } = v` in feature-gated callers. | The qualified call and the literal and pattern fields resolve to the written type. | Preserve these proofs. These forms select declarations on the written type. |
| R14-F1.8 | Definite direct member and shared module gate | Make the direct method unconditional, or put an additional caller in the same gated module as the impl. | The unconditional call and the call inside the shared gate prove the direct method. | Preserve these proofs when the caller can use the direct member in every build in which that site is compiled. |
| R14-F1.9 | Complete index and cache | Inspect the complete index for the dot call and field sites. Compare the same method report with the cache disabled, cold, and warm. | The complete index keeps written sites without package IDs. Every cache mode reproduces the same false package proof. | Keep the file-local index contract and give the corrected proof in all cache modes. |
| R14-F1.10 | Blast-radius output modes | Run the same method report as JSON, JSON Lines, and a plain listing. | All three show the dot and `self` calls as resolved and include the relay. | Report the same limited sites and exclude the relay in each view. |

The smallest repair is to reuse the resolver's existing authored
dereference check when a direct candidate is **conditional or absent**,
and apply that decision before using an intermediate field's type.
Restrict the change to receiver forms that admit dereferencing. The
existing qualified call, struct literal, pattern, and definite direct
member controls should continue to prove their targets. Use the same
lookup in both snapshots and keep the existing resolution-limit and
report formats. [Existing dereference check](../../lib/src/package/references/rust/lookup.rs#L1184) ·
[Shared historical settlement](../../lib/src/package/references/search.rs#L509)

## Blocked Findings

None. The existing policy of limiting ambiguous Rust bindings supplies
the repair decision.

## Recurrence

**R14-F1 is a newly found sibling of R13-F2**, specifically the sweep of
trait and dereference consumers in Review 13, instance R13-F2.7. That
repair checked the read after the direct field had already disappeared.
It also checked how a module gate makes a direct method compete with a
trait on the original receiver. It missed a conditional direct member
that disappears when the feature is disabled and exposes a member on
the receiver's dereference target. Review 12's surviving-dereference
control, R12-F1.11, also starts from a current miss. Review 8's R8-F1.14
identified the conditional-candidate problem for a trait method. The new
sweep checks candidate selection with the direct member present, the
type carried through a field chain, both report directions, and the
historical lookup and traversal that consume that decision. The older
fixtures still pass. [Review 13 member gate sweep](review-13.md#r13-f2-high--rust-module-level-feature-gates-disappear-during-member-lookup) ·
[Review 12 shared placements](review-12.md#unblocked-findings) ·
[Review 8 method precedence](review-8.md#unblocked-findings)

## Verification

| User-visible requirement | Strongest relevant evidence |
| --- | --- |
| Git bases, checkout ownership, and read cost | Level 1 scratch repositories cover head, upstream, default, explicit refs, divergent histories, unborn and linked checkouts, exact and edited moves, staged edits reverted on disk, and failure before report output. Counters cover zero base source reads for file-only selection and no base inventory without searched removals. [Bases](../../cli/tests/changed/bases.rs) · [Ownership](../../cli/tests/changed/ownership.rs) · [Read counters](../../lib/tests/l1/blast_radius_reads.rs) · [Sniff committed trees](../../../sniff/lib/tests/l1/committed_tree.rs) |
| Declaration matching and attribution | Level 1 covers conditional twins, separate trait impls, method-only changes, member signature edits, independent and combined classes, significant indentation and literals, formatting changes without dependents, and recovered syntax errors. [Comparison](../../lib/tests/l1/change_compare.rs) · [Blast-radius CLI](../../cli/tests/changed/blast_radius.rs) |
| Declaration selectors, listing, output, and status | Level 1 covers nested and local selection, contextual parents, incompatible flags, complete indexes, JSON, JSON Lines, counts, order, empty reports, and partial errors. [Selectors](../../cli/tests/changed/selection.rs) · [Argument and help checks](../../cli/tests/changed/parser.rs) · [Blast-radius CLI](../../cli/tests/changed/blast_radius.rs) |
| Reference evidence, pinned removals, and traversal | Level 1 covers imports, aliases, re-exports, shadows, removed sources and forwarders, replacements, new modules, typed fields, macro paths, five- and six-file thresholds, tests outside the declaration filter, and shortest paths in a cycle. The compiler and CLI probes found the missing dereference alternative in R14-F1. [Rust](../../lib/tests/l1/resolution_rust.rs) · [ECMAScript](../../lib/tests/l1/resolution_ecma.rs) · [Python](../../lib/tests/l1/resolution_python.rs) · [Depth](../../lib/tests/l1/blast_depth.rs) · [Second-pass language coverage](../../docs/references/language-support.md) |
| SQLite consistency, reuse, and maintenance | Level 1 covers disabled, cold, warm, unavailable, and foreign stores, fresh caller inventories, config edits with unchanged sources, concurrency, path and ID rebinding, section narrowing and widening, repair, collection, and old JSON isolation. [Store tests](../../lib/tests/l1/cache_store.rs) · [Index repair](../../lib/tests/l1/cache_index_repair.rs) · [Selective reads](../../lib/tests/l1/cache_read_set.rs) |
| Styled blast-radius and refs listings | Level 2 scenarios assert display groups, spans, and coverage through actual terminal panes. Both feature views ran in tmux. The registered Kitty and WezTerm tests used availability gates in this run. The commands require no physical keyboard input. [Terminal scenarios](../../cli/tests/level2_declarations.rs#L1014) |

- Linux `just test` in `tree-hugger/` ran 7,127 Level 1 tests. All
  passed with zero skips and zero tests at or above five seconds.
- Linux `just test sniff` ran 3,879 Level 1 tests. All passed with zero
  tests at or above five seconds. The tier filter excluded 33 entries.
- `just lint` passed for both Tree Hugger packages.
  `just check-tier-coverage tree-hugger` found zero stranded tests.
- `BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2` selected 37 tests
  and recorded 12 actual tmux executions with zero failures.
- The previous repair split its two combined Windows timing outliers
  into smaller cases. Its final parallel outliers
  measured below ten seconds on the loaded rig and at most five
  seconds in isolation. [Repair timing table](log.md#implementation-of-review-findings-13)

## Input Robustness Matrix

This iteration changes Rust source grammar and lookup, so the existing
loader matrices apply unchanged. Invalid manifest or configuration input
defaults to a located error or a limit before it can supply package proof.
The Level 1 suite ran the public-result loader checks for the existing
Cargo, Node, TypeScript and JavaScript, Go, Swift, and stored-data readers.
[Latest loader matrix](review-12.md#input-robustness-matrix) ·
[Manifest loader tests](../../lib/tests/l1/manifest_loaders.rs) ·
[TypeScript and JavaScript loader tests](../../lib/tests/l1/tsconfig_loader.rs) ·
[Stored-data tests](../../lib/tests/l1/cache_index_repair.rs)

The implementation log now records which competing routes the Review 13
fixtures verified and the CLI result for the newly tested dereference
case. [Dated correction](log.md#2026-11-28-review-14-correction)
