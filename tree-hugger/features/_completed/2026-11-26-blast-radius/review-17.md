---
$schema: feature-review.yaml
ready: false
findings:
  - "R17-F1 (medium): Rust dot calls can credit an iterator override through a standard-library implementation"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-28T22:48:58-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-17.md
previous: 2026-11-26-blast-radius/review-16.md
next: 2026-11-26-blast-radius/review-18.md
log: "/home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md"
implemented_by: codex/gpt-6.2-sol
---

# Blast Radius Review 17

**Blast radius needs one repair before it is production-ready.** All 24
instances in the Review 16 repair ledger are verified fixed. One newly
found sibling lets a call on a mutable reference or a box appear to call
the underlying iterator's override directly. The false link reaches both
reference reports and can make an unrelated caller appear two steps away
from a removed declaration.

## Previous Finding Verification

I checked each ledger row against the implementation and assertions, then
ran the declared Level 1 targets. I also rebuilt the previous iterator
fixture with both the direct and aliased reference headers. Cargo returned
`0 1` for the dot and qualified calls before the body edit and `0 4` after
it. The built CLI reported the exact limited dot and proven qualified
call, and preserved those distinctions after removing the owned impl.
The earlier reviews account for their predecessors' findings. The review
files contain no open earlier findings or human rulings. [Review 16](review-16.md) · [Repair ledger](log.md#implementation-of-review-findings-16)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R16-F1** Rust dot calls discard earlier implementations of the same trait | All 24 ledger instances below | **verified fixed** | The named tests passed in the declared targets. Independent Cargo and CLI runs verified the standard default and pinned lookup with both authored reference headers. | None from the ledger. R17-F1 covers an earlier impl supplied by the standard library. |
| R16-F1.1 | Package trait with direct, aliased, and import-renamed reference impls | verified fixed | Each header keeps the dot at 2:34 limited and retains the shallow and qualified proofs. [Header fixtures](../../lib/tests/l1/resolution_rust.rs#L3616) | None |
| R16-F1.2 | Default inherited from the package trait | verified fixed | An empty reference impl keeps the deep dot limited while the shallow and qualified controls prove their targets. [Default fixture](../../lib/tests/l1/resolution_rust.rs#L3648) | None |
| R16-F1.3 | Standard default on direct and aliased reference headers, plus authored `IntoIterator` controls | verified fixed | The two `Iterator` fixtures and independent probe keep 2:36 limited. The authored `IntoIterator` test checks the exact rows for both seeds. [Iterator](../../lib/tests/l1/resolution_rust.rs#L3682) · [IntoIterator](../../lib/tests/l1/resolution_rust.rs#L3724) | None for authored alternatives |
| R16-F1.4 | Mutable reference, Box, field terminal, ordinary self, and macro self | verified fixed | Exact lists retain the competing call sites and the macro's written usage at 8:48. [Typed forms](../../lib/tests/l1/resolution_rust.rs#L3835) · [Self forms](../../lib/tests/l1/resolution_rust.rs#L3860) | None for authored alternatives |
| R16-F1.5 | Same-file and companion-library-to-binary callers | verified fixed | Both placements keep the exact limited dot, exclude its relay, and omit the nominal target from outgoing calls. [Blast radius](../../lib/tests/l1/resolution_rust.rs#L3883) · [Callees](../../cli/tests/symbols/refs.rs#L5862) | None |
| R16-F1.6 | Alternate seed admission | verified fixed | Each authored reference seed receives exactly the deep dot. The shallow and qualified proofs appear only for the underlying seed. [Both-seed assertions](../../lib/tests/l1/resolution_rust.rs#L3616) | None |
| R16-F1.7 | Pinned removal with the alternative live and with both impls gone | verified fixed | The exact package and standard reports retain the limited base dot, exclude its relay, and keep the genuine qualified dangling row. [Package removal](../../lib/tests/l1/resolution_rust.rs#L3759) · [Iterator removal](../../lib/tests/l1/resolution_rust.rs#L3693) | None for authored alternatives |
| R16-F1.8 | Incoming uses and calls and outgoing callees | verified fixed | Each incoming mode requires the exact qualified `Picks` and `Iterator` proof. Outgoing calls keep their written names and spans with both targets absent. [Refs assertions](../../cli/tests/symbols/refs.rs#L5847) | None |
| R16-F1.9 | JSON, JSON Lines, plain, cache off/cold/warm, cached caller, and complete index | verified fixed | The fixture asserts expected formatted rows, cache equivalence, an occurrence section and cache hit, and the written complete-index entries without targets. [Formats and cache](../../cli/tests/changed/blast_radius.rs#L1951) · [Index](../../cli/tests/symbols/refs.rs#L5881) | None |
| R16-F1.10 | Qualified methods and constructor receiver typing | verified fixed | The package and standard qualified controls prove the exact spans. The written constructor gives a proven subsequent field read. [Qualified controls](../../lib/tests/l1/resolution_rust.rs#L3616) · [Constructor and field](../../lib/tests/l1/resolution_rust.rs#L3916) | None |
| R16-F1.11 | Shallow and no-alternative dots, authored trait clauses, and field roles | verified fixed | The no-alternative dot and relay prove. The separate clause and field tests preserve the exact two trait tokens and all four field roles. [No-alternative control](../../lib/tests/l1/resolution_rust.rs#L3654) · [Clause and field controls](../../lib/tests/l1/resolution_rust.rs#L3905) | None |
| R16-F1.12 | Gated same-trait, earlier distinct traits, and built-in wrapper controls | verified fixed | The gated and earlier-trait fixtures and the earlier pointer and custom dereference tests passed with their original assertions. [Gated same-trait case](../../lib/tests/l1/resolution_rust.rs#L3320) · [Earlier trait](../../lib/tests/l1/resolution_rust.rs#L2816) · [Wrapper controls](../../lib/tests/l1/resolution_rust_self_types.rs#L2065) | None for the controls named in the ledger |
| R16-F1.13 | Language support, blast-radius guide, README, and repo skill | verified fixed | The current text describes the authored impl alternatives and the shallow and qualified controls. The area has no caller skill source. [Language guide](../../docs/references/language-support.md#rust-1) · [Blast-radius guide](../../docs/blast-radius.md) · [Overview](../../README.md) · [Repo skill](../../../.claude/skills/tree-hugger/cli-architecture.md) | None from the authored-impl repair |
| R16-F1.14 | Current candidate admission | verified fixed | Both authored seeds receive the limited dot. Settlement excludes a unique target that belongs to another seed. [Both-seed control](../../lib/tests/l1/resolution_rust.rs#L3616) · [Settlement](../../lib/src/package/references/search.rs#L509) | None |
| R16-F1.15 | Pinned settlement, dangling classification, and depth | verified fixed | The removal fixtures require the qualified dangling proof and the limited dot at distance one. Their exact lists exclude a relay through that dot. [Standard removal](../../lib/tests/l1/resolution_rust.rs#L3693) · [Package removal](../../lib/tests/l1/resolution_rust.rs#L3759) | None for the tested alternatives |
| R16-F1.16 | Outgoing package target collection and file-local evidence | verified fixed | Package annotation requires a unique target. Callees and the standalone index retain exact call evidence without a target at the limited sites. [Target collection](../../lib/src/package/references/search.rs#L1316) · [CLI assertions](../../cli/tests/symbols/refs.rs#L5862) | None |
| R16-F1.17 | Ordinary and macro method dispatch, field dispatch, and authored clauses | verified fixed | Both method forms enter the same lookup. Exact tests distinguish the macro usage, direct trait tokens, and field roles. [Method dispatch](../../lib/src/package/references/rust/members.rs#L404) · [Public controls](../../lib/tests/l1/resolution_rust.rs#L3860) | None |
| R16-F1.18 | Nominal qualified calls after removal with a reference-only alternative live | verified fixed | Both authored fixtures retain the genuine dangling qualified row at its exact column, including both direct and aliased iterator headers. [Iterator controls](../../lib/tests/l1/resolution_rust.rs#L3693) · [Package control](../../lib/tests/l1/resolution_rust.rs#L3759) | None |
| R16-F1.19 | Same package trait with different trait arguments | verified fixed | A `u16` call retains both seeds at exactly the dot and qualified sites. [Generic package trait](../../lib/tests/l1/resolution_rust.rs#L3778) | None |
| R16-F1.20 | Same standard trait with different arguments and an aliased default | verified fixed | The `PartialEq<u16>` alias keeps the qualified call limited for the `PartialEq<u8>` override. I added an owned dot call to a scratch copy of the fixture. Cargo kept both results true after the unrelated edit, and the CLI limited both exact sites at 2:47 and 3:59. [Aliased default test](../../lib/tests/l1/resolution_rust.rs#L3807) · [Standard fallback](../../lib/src/package/references/rust.rs#L529) | None |
| R16-F1.21 | Placed standard impl with a different argument and omitted method | verified fixed | Exact `PartialOrd` dot and qualified rows remain limited. The one-impl control proves both. [Placed and single-impl cases](../../lib/tests/l1/resolution_rust.rs#L3989) | None |
| R16-F1.22 | Derived standard method with a different trait argument | verified fixed | The derived `PartialOrd<Self>` alternative leaves both exact calls limited against the authored `PartialOrd<u8>` override. [Derive fixture](../../lib/tests/l1/resolution_rust.rs#L4001) | None |
| R16-F1.23 | Qualified call naming the reference alias | verified fixed | The alternate seed receives both the exact alias-qualified site and the deep dot. [Written alias control](../../lib/tests/l1/resolution_rust.rs#L4011) | None |
| R16-F1.24 | Owned rank-zero `IntoIterator` proof with a reference-only alternate | verified fixed | The owned dot and qualified call prove the nominal seed. The reference dot remains a limited candidate of both seeds. [Exact result assertions](../../lib/tests/l1/resolution_rust.rs#L3724) | None |

## Unblocked Findings

### R17-F1 (medium) — Rust dot calls can credit an iterator override through a standard-library implementation

**Authority — spec, Member access and Dependents.** The spec says “a
written type can establish a unique member declaration under the
language's lookup rules” and “Traverse only proven edges.” A dangling
reference also needs a unique binding to the removed declaration in the
base. The defect class is treating an applicable impl on the underlying
type as the only same-trait impl when the standard library supplies an
earlier impl on the actual receiver. [Member access](spec.md#member-access) · [Dependents](spec.md#dependents)

Tree Hugger's [method lookup](../../lib/src/package/references/rust/members.rs#L756)
keeps the written receiver layers, then looks up authored methods on
the underlying type. Its [standard trait fallback](../../lib/src/package/references/rust.rs#L529)
considers authored impls and a small set of derives and blanket routes.
Once it finds the owned `Iterator` override, it drops that same-trait
candidate from the placed fallback list. The inventory has no entry
for the library's impl on `&mut I` or `Box<I>`. Both supply their own
default `count`. Rust reaches that default before it dereferences to
the owned iterator. [Mutable-reference Iterator impl](https://doc.rust-lang.org/stable/src/core/iter/traits/iterator.rs.html#4237) · [Box Iterator impl](https://doc.rust-lang.org/src/alloc/boxed/iter.rs.html#19)

Start from the Review 16 iterator fixture in an edition 2021 Cargo
package. Drop its authored alternate impl, and change the dot and relay
parameters to `&mut Value`. Pin these files as the Git base in a scratch repository,
then change only the owned `count` body from `{ 1 }` to `{ 4 }`.
[Starting fixture](../../lib/tests/l1/resolution_rust.rs#L3666)

```rust
// src/lib.rs
pub mod entry;
pub struct Value;
impl Iterator for Value {
    type Item = u8;
    fn next(&mut self) -> Option<u8> { None }
    fn count(self) -> usize { 1 }
}

// src/entry.rs
use crate::Value;
pub fn dot(v: &mut Value) -> usize { v.count() }
pub fn qualified(v: Value) -> usize { Value::count(v) }
pub fn relay(v: &mut Value) -> usize { dot(v) }
```

A driver that prints `dot(&mut Value)` and `qualified(Value)` changes
from `0 1` to `0 4`. The compiler's intermediate representation calls
`<&mut Value as Iterator>::count` for the first and
`<Value as Iterator>::count` for the second. The first `hug` command
below credits the dot at 2:40 to the changed override and follows its
relay at 4:40. To test the historical decision, replace the body edit
with deletion of the whole impl and keep the callers.

```sh
hug blast-radius --json --no-cache --depth 2 --file src/lib.rs Value::count
hug refs --json --no-cache 'src/lib.rs#Value::count'
hug refs --json --no-cache --callers 'src/lib.rs#Value::count'
hug refs --json --no-cache --callees 'src/entry.rs#dot'
```

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R17-F1.1 | Standard fallback and mutable-reference receiver order | Run the fixture above. Substitute `Iterator::last`, overriding it on the owned type. | Both dot calls are resolved to the owned override. The borrowed `count` stays 0 and the borrowed `last` stays `None` when the corresponding owned override changes. | Keep the borrowed site limited. The library can supply the binding at an earlier receiver position. |
| R17-F1.2 | Standard Box and nested receiver layers | Substitute `Box<Value>`, `std::boxed::Box<Value>`, and `&mut Box<Value>` for the dot parameter. | Each dot returns 0 through the library default and each appears as a resolved call to the changed override. | Keep the earlier standard Box or reference implementation in consideration. |
| R17-F1.3 | Forwarding method on the wrapper and first-position control | Change `Iterator::next` and compare `v.next()` on `&mut Value`, `Box<Value>`, `&mut Box<Value>`, and `(&mut v).next()` with `v: &mut Value`. Also compare `last` on a Box. | The CLI proves them all. Compiler intermediate output selects the nominal impl for the first `next`, the Box impl for the next two, and the mutable-reference impl for the reborrow. The Box `last` forwards through the standard impl. | Keep the true first-position proof. Limit wrapper calls whose source-level target is the standard implementation, even when it delegates later. [Box forwarding code](https://doc.rust-lang.org/src/alloc/boxed/iter.rs.html#19) |
| R17-F1.4 | Typed locals, reborrow expressions, and declared fields | Put the receiver in a typed `let`, call `(&mut *v).count()`, or call `holder.iter.count()` with a declared box field. | The exact terminal sites all prove the owned override. The edited override leaves each result at 0. | Retain the written call and limit its target. The declared field is still independently available to the field lookup. |
| R17-F1.5 | `self`, macro self, same-file, and binary placement | Add ordinary and macro calls under `&mut self`, an ordinary call under `self: Box<Self>`, a same-file free function, and a binary using the library's type. | The same-file sites are established and the binary site is resolved. All five return 0. The macro site remains written as a usage. | Apply the limit at each site while keeping its source span and call or usage kind. |
| R17-F1.6 | Current replacement, pinned settlement, and depth | First remove only `count`. Then remove the whole `Iterator` impl. Leave the qualified and dot calls and the relay untouched. | With the override removed, both surviving calls stay limited and Cargo prints `0 0`. With the whole impl removed, both calls become dangling for the override and the dot's relay appears at distance two. | Preserve the live default. On whole-impl removal, the qualified call genuinely dangles. The dot cannot dangle to the owned override or seed the relay. |
| R17-F1.7 | Incoming references, callers, and outgoing targets | Query the owned `count` both ways in the incoming report. Query the dot in callees, including the same-file version. | Both incoming modes show the false dot proof. Callees attach the owned override's package ID to the written dot call, even beside the impl. | Exclude the unproven dot from proven incoming rows, preserve the qualified proof, and keep the written outgoing call without a package target. |
| R17-F1.8 | JSON, JSON Lines, plain, cache, and complete file index | Run the fixture cache off, cold, and warm, and render all three formats. Inspect the caller with `cache dump` and `symbols --json-full`. | All report variants repeat the owned attribution. The cache contains the caller's occurrence analysis. The complete index keeps the written `v.count` at 2:40 with no target ID. | Settle the corrected package result before projecting it. Preserve the file-local occurrence and reuse it across cache states. |
| R17-F1.9 | Authored package, authored standard, and distinct-trait alternatives | Repeat the original direct and aliased `Iterator for &Value` fixtures. Give a package trait a `count(&self)` beside an `Iterator` impl and call on `&mut Value`. Recheck the package trait, derived standard method, and opaque-import tests. | The authored defaults on `&Value` and the distinct-trait dot all stay limited. The package-trait defaults, derive, and opaque-import cases retain their asserted limits and positive controls. | Preserve the existing inventories and scope checks. [Authored standard fixture](../../lib/tests/l1/resolution_rust.rs#L3682) · [Package defaults](../../lib/tests/l1/resolution_rust_self_types.rs#L2445) · [Opaque imports](../../lib/tests/l1/resolution_rust_self_types.rs#L2417) |
| R17-F1.10 | Other modeled iterator traits and standard fallback controls | Override `DoubleEndedIterator::rfind` and `ExactSizeIterator::len` using the same wrapped and owned shapes. Recheck existing `Clone`, `Display`, `Future`, and prelude-conversion routes. | The wrapped `rfind` and `len` sites are already limited, including the Box call that stays `None` after editing the underlying `rfind`. The existing blanket-route and edition controls pass. | Preserve the conservative results. A new model for the other standard traits' complete method surfaces is unnecessary. [Existing blanket-route fixtures](../../lib/tests/l1/resolution_rust.rs#L3271) · [Edition control](../../lib/tests/l1/resolution_rust_self_types.rs#L4490) |
| R17-F1.11 | Written-owner, explicit dereference, and non-owning controls | Compare `Value::count(v)`, owned `v.count()`, and `(*v).count()` on a box. With a copyable iterator, also call through `&Value`, `Rc<Value>`, and `Arc<Value>`. Compare `Box::count(v)` and `<&mut Value as Iterator>::count(v)`. | All direct nominal controls follow the owned edit and are proven. The two explicitly wrapped selections remain limited. Written constructor and field-role controls pass independently. | Preserve earlier valid proofs and the existing limitations for written wrapped owners. [Qualified lookup](../../lib/src/package/references/rust/lookup.rs#L1044) · [Field controls](../../lib/tests/l1/resolution_rust.rs#L3916) |

The smallest repair is a conservative check in the shared dot-call lookup
for the standard iterator on an earlier mutable-reference or Box layer.
Use the existing applicable trait evidence and keep the site's written
occurrence. The same decision should govern current reports and pinned
lookups. Preserve exact owned and qualified controls, and keep the first
receiver proof for cases such as `next` on `&mut Value`. A catalog of
every standard-library method and forwarding body would cost more to
maintain than this defect warrants. Two public-result fixtures can cover
the different dispatches and the cross-report effect. Document the
standard wrapper limit with the existing Rust examples. [Method lookup](../../lib/src/package/references/rust/members.rs#L756) · [Pinned settlement](../../lib/src/package/references/search.rs#L509) · [Rust guide](../../docs/references/language-support.md#rust-1)

## Blocked Findings

None.

## Recurrence

R17-F1 is a **newly found sibling** of R16-F1, which checked earlier
implementations of a shared trait when both were authored in the package.
Its standard-default sweep should also have removed the authored
reference impl and tried the standard library's automatic impls on
`&mut Value` and `Box<Value>`. R8-F1 tested the same wrappers for
earlier trait methods competing with an **inherent** member. That sweep
missed a wrapped iterator competing with a trait override on the
underlying type. R7-F2 tested the broader question of whether a
wrapped value proves a member of its referent. The sweep here checks
the earlier standard implementation, authored and derived controls,
and the decisions that consume the selected target. Each added candidate
rule has exposed another way to reach the same error. The repair can
bound the recurring class by withholding proof when the relevant
standard receiver layer is unchecked. The acceptance checklist gives
the general rule for limited evidence, with no specific requirement to
resolve this automatic iterator implementation, so the finding is medium.
[Review 16 same-trait order](review-16.md#r16-f1-medium--rust-dot-calls-discard-earlier-implementations-of-the-same-trait) · [Review 8 method precedence](review-8.md#r8-f1-high--rust-dot-calls-can-prove-a-local-method-when-an-earlier-trait-method-wins) · [Review 7 wrapper lookup](review-7.md#r7-f2-high--rust-pointer-lookup-credits-members-to-the-wrapped-type-without-proof)

## Verification

| User-observable requirement | Strongest relevant verification |
| --- | --- |
| Git bases, package scope, and captured reads | Level 1 verifies all four bases, divergent branches, missing refs, unborn and linked checkouts, exact and edited moves, staged changes restored on disk, and fatal errors with empty stdout. Counters verify zero historical reads for file-only selection, no pinned package inventory without a searched removal, and reuse of captured bytes. [CLI bases](../../cli/tests/changed/bases.rs) · [Ownership](../../cli/tests/changed/ownership.rs) · [Read counts](../../lib/tests/l1/blast_radius_reads.rs) · [Pinned inventory](../../lib/tests/l1/blast_depth.rs#L25) |
| Matching, attribution, and declaration selection | Level 1 verifies individual method edits, conditional and trait twins, field and variant signatures, independent change classes, meaningful layout and literal edits, parse recovery, local and nested declarations, and unchanged context parents. [Comparison](../../lib/tests/l1/change_compare.rs) · [Selection](../../cli/tests/changed/selection.rs) |
| CLI filters, machine-readable output, and exit status | Level 1 exercises JSON and JSON Lines, order, count, empty and partial reports, conflicts, and complete indexes with file-only selection. [Blast-radius CLI](../../cli/tests/changed/blast_radius.rs) · [Conflicts](../../cli/tests/changed/parser.rs) |
| Source references, package boundaries, removals, and depth | Level 1 covers imports, aliases, re-exports, shadowing, dangling sites after file and route changes, surviving replacements, supported and limited members, and both refs directions. The second-pass language fixtures cover the documented support forms. Separate tests verify the five-file and six-file candidate thresholds and shortest proven paths through cycles. The compiler and CLI comparison found the remaining Rust gap in R17-F1. [Rust](../../lib/tests/l1/resolution_rust.rs) · [ECMAScript](../../lib/tests/l1/resolution_ecma.rs) · [Python](../../lib/tests/l1/resolution_python.rs) · [Thresholds](../../lib/tests/l1/blast_radius.rs#L291) · [Depth](../../lib/tests/l1/blast_depth.rs) · [Language tables](../../docs/references/language-support.md#package-resolution) |
| Store correctness and maintenance | Level 1 covers cache off, cold, warm, locked, damaged and foreign stores, source and config freshness, checkout-specific paths and IDs, narrow section reads, concurrent writes, missing projections, and collection. [Store tests](../../lib/tests/l1/cache_store.rs) · [Read sets](../../lib/tests/l1/cache_read_set.rs) · [Projection repair](../../lib/tests/l1/cache_index_repair.rs) |
| Styled blast-radius and refs views | Level 2 captures both views in headless tmux. Kitty and WezTerm register the same assertions and supplied no local execution evidence. These commands have no keyboard-event requirement that calls for Level 3. [Terminal tests](../../cli/tests/level2_declarations.rs#L1014) |

- Tree Hugger `just test` passed all 7,185 selected Level 1 tests, including
  the 25 Review 16 regressions. The longest took 1.846 s.
- `just test sniff` passed all 3,879 selected Level 1 tests, including the
  Git-base and committed-tree tests. The longest took 3.287 s.
- `BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2` recorded 12 verified
  tmux executions among 37 selected tests. Blast radius and refs ran in
  0.669 s and 0.789 s. Neither tier recorded a test at or above 5 s.
- `just lint` passed for both Tree Hugger packages.
  `just check-tier-coverage tree-hugger` found zero stranded tests. The
  Rust library and CLI regressions are included in their active Level 1
  targets. The terminal tests are registered under the enabled
  `terminal-tests` feature. [Library test target](../../lib/Cargo.toml#L68) · [CLI terminal targets and feature](../../cli/Cargo.toml#L56)
- The Review 16 implementation record now scopes its claim to the
  verified fixtures and records the exception. [Dated correction](log.md#2026-11-28-review-17-correction)

## Input Robustness Matrix

The loader matrix still applies to the feature's manifests, Git data,
and cache sections. The current Rust repair operates on parsed source
facts. Invalid configuration gives a located request error or coverage
limit before the affected input can supply proof. A damaged known-layout
section yields a cache miss and recomputation. I checked the load-bearing
reads for dropped errors and permissive defaults and reran the public
result tests. [Plan matrix](plan.md#input-robustness-matrix) · [Previous Cargo extensions](review-12.md#input-robustness-matrix)

| Loader | Verified controls and exceptions |
| --- | --- |
| Cargo TOML and strict Node JSON | Tests distinguish absence, valid empty values, invalid fields and elements, duplicate keys, and trailing content. Cargo retains its auto-discovery and edition defaults. Node preserves explicit `exports: null`. [Manifest cases](../../lib/tests/l1/manifest_loaders.rs) |
| TypeScript and JavaScript JSONC | One loader accepts comments and trailing commas, rejects duplicates and trailing content, and preserves the valid empty options control. [JSONC cases](../../lib/tests/l1/tsconfig_loader.rs) |
| Go and Swift package configuration | Go tests cover valid quoted paths and missing, malformed, and duplicate module directives. Swift tests cover conventional and unsupported layouts, invalid UTF-8, and captured read failures. [Go cases](../../lib/tests/l1/resolution_go.rs) · [Swift cases](../../lib/tests/l1/resolution_swift.rs) · [Captured reads](../../lib/tests/l1/blast_radius_reads.rs#L426) |
| Git config, attributes, and index | Omitted settings use Git defaults. Level 1 verifies EOL normalization, absent and valid empty indexes, and located fatal errors with empty stdout for invalid data. [Base and EOL cases](../../cli/tests/changed/bases.rs) · [Index cases](../../cli/tests/changed/index_corruption.rs) |
| SQLite layout and section decoding | The tests retain a cold miss for missing data and valid computed-empty coverage. Unknown layouts are left intact. Bad section checksums, shapes, and inconsistent projections are rejected before results are served. [Store cases](../../lib/tests/l1/cache_store.rs) · [Projection mutations](../../lib/tests/l1/cache_index_repair.rs) · [Stored data mutations](../../cli/tests/symbols/cache_robustness.rs) |
