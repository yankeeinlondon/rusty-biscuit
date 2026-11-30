---
$schema: feature-review.yaml
ready: false
findings:
  - "R15-F1 (medium): Rust type aliases on impl headers hide competing member bindings"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-28T19:06:29-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-15.md
previous: 2026-11-26-blast-radius/review-14.md
next: 2026-11-26-blast-radius/review-16.md
log: /home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md
implemented_by: codex/gpt-6.2-sol
---

# Blast Radius Review 15

**Blast radius is not production-ready.** All 17 instances in the
Review 14 repair ledger are verified fixed. A new sibling remains.
When an impl header uses a Rust type alias, Tree Hugger can miss the
implementation that applies to the receiver. This can assign a call
or field access to the wrong declaration, follow that edge to other
callers, or mark a call dangling even though the edited package compiles.

## Previous Finding Verification

I checked the assertions behind every ledger row and ran the declared
Level 1 library and CLI targets. I also repeated the original feature
toggle with Cargo and inspected the resulting CLI reports. The previous
verification tables close the earlier findings. The review directory
contains no human rulings.
[Review 14](review-14.md) · [Review 14 repair ledger](log.md#implementation-of-review-findings-14)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R14-F1** Conditional Rust members can hide bindings reached by dereference | All 17 ledger instances below | **verified fixed** | A directly placed dereference limits the exact ambiguous sites in both snapshots and both CLI reports. The compiler probe reproduced the distinct targets in both feature configurations. | None from the ledger. R15-F1 covers a newly found impl placement through a type alias. |
| R14-F1.1 | Typed and `self` dot calls, across files and within one file | verified fixed | Both layouts assert the two exact limited sites with no relay. The compiler probe confirms that feature selection changes both call targets. [Dot cases](../../lib/tests/l1/resolution_rust.rs#L2953) · [Same file](../../lib/tests/l1/resolution_rust.rs#L3014) | None |
| R14-F1.2 | Field reads and mutable writes in both layouts | verified fixed | The exact limited rows retain the read/write roles and spans. The compiler probe reads and updates the corresponding field in each build. [Field cases](../../lib/tests/l1/resolution_rust.rs#L2962) · [Same file](../../lib/tests/l1/resolution_rust.rs#L3014) | None |
| R14-F1.3 | Terminal field and method after an ambiguous intermediate field | verified fixed | Changing either terminal declaration keeps the exact chained site limited and excludes its relay. Direct reads of the respective terminal fields still prove. [Field chains](../../lib/tests/l1/resolution_rust.rs#L2986) · [Method chains](../../lib/tests/l1/resolution_rust.rs#L3003) | None |
| R14-F1.4 | Incoming refs and callers, and outgoing callees | verified fixed | Incoming dot and field reports have no proven ambiguous rows. Outgoing dot, `self`, chained, and same-file calls retain the written sites without either target ID. [Refs scenarios](../../cli/tests/symbols/refs.rs#L5681) | None |
| R14-F1.5 | Alternate method and field seeds, plus the explicit initializer | verified fixed | The alternate seeds retain the exact limited dot calls, read, and write. The target's explicit initializer remains established with its initializer role. [Both seeds](../../lib/tests/l1/resolution_rust.rs#L2953) | None |
| R14-F1.6 | Current dereference survives, or both routes are removed | verified fixed | The two pinned tests check the exact limited sites and absence of a dangling or distance-two row, including for a terminal field. The direct-header CLI probe reproduced these outcomes for the ambiguous sites. [Pinned cases](../../lib/tests/l1/resolution_rust.rs#L3038) | None |
| R14-F1.7 | Qualified call, literal field and pattern field under the gate | verified fixed | The qualified call, literal and pattern resolve at their exact written names. Outside implicit use stays limited. [Explicit forms](../../lib/tests/l1/resolution_rust.rs#L3065) | None |
| R14-F1.8 | Unconditional direct method and shared module gate | verified fixed | An unconditional direct method proves both callers and the relay. A caller inside the shared gate proves its direct method. [Shared gate](../../lib/tests/l1/resolution_rust.rs#L3065) · [Unconditional control](../../lib/tests/l1/resolution_rust.rs#L3091) | None |
| R14-F1.9 | Complete index and disabled, cold, and warm cache | verified fixed | Index assertions check the lexical target, owner, spans and field roles. Cache assertions check the expected limited report and a stored caller-analysis hit before the warm comparison. [Complete index](../../cli/tests/symbols/refs.rs#L5714) · [Cache](../../cli/tests/changed/blast_radius.rs#L1897) | None |
| R14-F1.10 | JSON, JSON Lines and plain output | verified fixed | The structured outputs check the exact limited sites and counts. The plain listing has precisely the two caller rows, without the relay. [Output checks](../../cli/tests/changed/blast_radius.rs#L1874) | None |
| R14-F1.11 | Earlier authored and default trait, qualified precedence and surviving-dereference controls | verified fixed | The named recurrence cases ran. Earlier receiver precedence, qualified inherent proof, standard fallback and both shared module orders keep their expected evidence. [Trait controls](../../lib/tests/l1/resolution_rust.rs#L2807) · [Repeated placements](../../lib/tests/l1/resolution_rust.rs#L1866) | None |
| R14-F1.12 | Candidate collection, lookup settlement and traversal | verified fixed | The exact reports admit both seeds, retain distinct sites in one file, preserve the explicit proof and stop expansion at limited rows. The definite method control reaches its relay. [Seed cases](../../lib/tests/l1/resolution_rust.rs#L2953) · [Depth controls](../../lib/tests/l1/resolution_rust.rs#L3038) | None |
| R14-F1.13 | Removed literal and pattern fields with a surviving dereference | verified fixed | The two written-owner sites are established and dangling at their exact spans. [Explicit removals](../../lib/tests/l1/resolution_rust.rs#L3103) | None |
| R14-F1.14 | Unrelated trait name, supported and opaque dereference, disjoint arguments | verified fixed | The unrelated trait allows direct method, field, chain and removal proofs. The opaque re-export limits the dot sites. Standard and disjoint generic dereference cases passed. [Trait identity controls](../../lib/tests/l1/resolution_rust.rs#L3119) | None |
| R14-F1.15 | Repeated conditional fields with the same declared type | verified fixed | The exact chained method stays limited even when the two same-type declarations agree. No relay is returned. [Repeated fields](../../lib/tests/l1/resolution_rust.rs#L3166) | None |
| R14-F1.16 | Method and field tokens written with `self` inside macro arguments | verified fixed | The two name tokens keep their exact limited sites and existing `Usage` kind. [Macro arguments](../../lib/tests/l1/resolution_rust.rs#L3176) | None |
| R14-F1.17 | Recursive call inside the method's own feature gate | verified fixed | The recursive site is established for the direct method and absent from the alternate declaration's report. The outside call stays limited. [Gated recursion](../../lib/tests/l1/resolution_rust.rs#L3196) | None |

## Unblocked Findings

### R15-F1 (medium) — Rust type aliases on impl headers hide competing member bindings

**Authority — spec, Member access, Import resolution, and Dependents.**
“A written type can establish a unique member declaration under the
language's lookup rules.” The resolver must limit an ambiguous binding.
Traversal and dangling settlement both require proof. The defect class
is treating a Rust type alias in an impl header as a separate receiver
identity, so lookups on the actual type miss a possible implementation.
[Member access](spec.md#member-access) · [Import resolution](spec.md#import-resolution) · [Dependents](spec.md#dependents)

The Tree Hugger library's [Rust impl index](../../lib/src/package/references/rust.rs#L298)
accepts a type alias as the owner of an implementation. It keys the
authored members, package trait defaults, and recognized standard trait
impls by that alias. A receiver written as the actual type looks in
different entries. The alias also bypasses the fallback that records an
impl whose owner cannot be established. For an opaque trait, the
[dereference check](../../lib/src/package/references/rust/lookup.rs#L1184)
only sees the `deref` or `deref_mut` members if they are indexed on
the receiver or retained as possible unplaced members.

To reproduce, copy the [Review 14 Rust fixture](../../lib/tests/l1/resolution_rust.rs#L2896)
into an edition 2021 Cargo package with an empty `alt` feature. Leave
the receiver annotations, fields, method gates, and targets unchanged.
Insert `type Access = Wrapper;` in `src/lib.rs` and change the
receiver of both the `Deref` and `DerefMut` impls from `Wrapper`
to `Access`. A driver that executes the parameter call, `self` call,
field read, increment and second read, chained field, and chained
method prints `1 1 11 12 31 31` with the feature off and
`2 2 21 22 41 41` with it on. The original fixture with direct headers
prints the same values. Pin the package, edit the gated method body
and vary the changed seed as shown below. The commands run from the
scratch package with the current build of `hug`.

```sh
hug blast-radius --json --no-cache --depth 2 --file src/gated.rs Wrapper::pick
hug blast-radius --json --no-cache --depth 2 --file src/lib.rs Wrapper::datum
hug blast-radius --json --no-cache --depth 2 --file src/lib.rs Inner::measure
hug refs --json --no-cache --callees 'src/entry.rs#dot'
```

For the associated-member controls, I used the same feature layout
with `struct Wrapper { datum: u8 }`, an in-scope `Picks` trait whose
impl for `Wrapper` returns `1` from `pick` and `Self { datum: 11 }`
from `make`, and an inherent `impl Alias` under `alt`.
`type Alias = Wrapper;` names the same type. The inherent impl
returns `2` from `pick` and a distinct `Built { datum: 21 }`
from `make`. The terminal `datum` read follows
`let v = Wrapper::make();`. Cargo runs print `1 1 1 11` and
`2 2 2 21` for the dot, qualified, `Self`, and constructor-result
calls. The direct-header control changes `impl Alias` to
`impl Wrapper`.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R15-F1.1 | Standard dereference placement and route controls | Put `Access = Wrapper` beside the impl, chain through a second alias, and use a qualified alias in a sibling module. Compare `use crate::Wrapper as Access` and the original direct header. | All three type-alias spellings lose the alternative. Both the import rename and direct header retain it. | An alias that cannot be followed must leave a possible implementation on the actual receiver. Preserve the valid proofs and limits for the other two header forms. |
| R15-F1.2 | Opaque dereference trait placement | Use a path dependency that re-exports `Deref` and `DerefMut` under other names. Repeat the direct and qualified self-type alias headers. Cargo checks both feature configurations. | Direct headers limit the dot calls and field uses. The type-alias header makes them proven. | Retain the opaque possible implementation when the self type also goes through an alias. |
| R15-F1.3 | Dot selection, including macro-token `self` | Change the gated `pick`. Inspect `v.pick` at 2:35, `self.pick` at 3:47, and the `pick` token in `expr!(self.pick())`. Repeat the ordinary calls in one source. | The ordinary call sites are resolved across files and established within one file. The macro token is resolved as a usage. | Keep all three forms limited at their written sites when the possible dereference can change the target. |
| R15-F1.4 | Direct field read, mutable write, and macro-token field | Change the gated `datum` type from `u8` to `core::primitive::u8`. Inspect the accesses at 4:36 and 5:35 and `expr!(self.datum)`. Repeat the ordinary sites in one file. | Reads and writes carry the correct roles but prove the gated field. The macro token also proves it. | Keep the sites and their roles or usage kind, with no proof for implicit access through the ambiguous receiver. |
| R15-F1.5 | Intermediate field type and terminal member | Edit the wrapper-side `Inner::leaf` and `Inner::measure`. Inspect `v.inner.leaf` at 6:43 and `v.inner.measure` at 7:50. | The chain proves the wrapper-side terminal field and method. Both can reach the relay. | Limit the terminal sites. `v.inner` may reach a different type under the other feature configuration. |
| R15-F1.6 | Authored inherent impl and its competing package trait | Move the feature-gated inherent `pick` to `impl Alias`. Edit either method and select the dot, `Wrapper::pick`, and `Self::pick` callers. | The three sites prove the trait impl and reach the relay. They disappear from the changed inherent impl's report. The direct-header control keeps all three sites limited for either seed. | Preserve uncertainty for both seeds and exclude depth-two rows reached through these sites. |
| R15-F1.7 | Trait impl members and package trait defaults | Use `impl Picks for Alias` as the only impl. Try an authored `pick`, then an omitted `pick` supplied by the trait default. | The calls disappear for both seeds. With the direct header, the authored member resolves and the default is visible as limited evidence. | Admit the potentially applicable trait member or default. Limited evidence is sufficient when the alias's owner is unknown. |
| R15-F1.8 | Standard trait default and genuine qualified call | Define `type Alias = Cursor` and `impl Iterator for Alias` with `next`. Give `Cursor` an inherent `count(&self)`. An owned `value.count()` prints `3`; `Cursor::count(&value)` prints `20`. | The owned call is wrongly resolved to the inherent method and adds its relay. The qualified call is correctly resolved. Writing `impl Iterator for Cursor` limits the owned call. | Limit the owned call and preserve the qualified proof. |
| R15-F1.9 | Constructor selection and the type it supplies | In the `Picks` fixture, inspect `Wrapper::make()` and the later `v.datum` read at 5:51. | The outgoing report gives the trait constructor a resolved target. The field read resolves to `Wrapper::datum` and adds a relay. The direct-header control limits both sites. | Do not use a constructor's return type to prove a field while another constructor can win. |
| R15-F1.10 | Candidate collection for the dereferenced target | Change `Target::pick` and `Target::datum` independently. | The dot calls and field uses disappear from the alternate-seed reports. The explicit `Target` initializer remains established. | Admit the implicit sites as limited candidates for either seed and preserve the explicit initializer. |
| R15-F1.11 | Incoming refs, callers and outgoing IDs | Select the gated `Wrapper::pick` with both incoming modes, `Wrapper::datum` with refs, and the dot, `self` and chained method owners with `--callees`. Repeat the dot with a same-file impl. | Incoming reports publish proven rows for those implicit sites. Outgoing reports attach a package target in `resolved_target`. | Retain outgoing written sites without assigning a package target. Keep ambiguous sites out of proven incoming evidence. |
| R15-F1.12 | Live and pinned settlement, and depth | Remove the gated method and its direct field while the aliased dereference survives, then remove the dereference too. Also remove the inherent `Cursor::count` while its iterator impl remains. | The surviving dereference package passes `cargo check --lib` with and without `alt`, yet both implicit report paths mark the method and field sites dangling and reach the relay. With both routes cut, the pinned chains also dangle and reach relays. The edited iterator package still prints `3` and reports a dangling call and relay. | Never use the absent impl-index entry to prove a live miss or a unique base target. Preserve the limited site and stop traversal. |
| R15-F1.13 | Explicit-owner and definite method controls | In the dereference fixture, check `Wrapper::pick(v)` and `v.pick()` inside the shared gate, a literal and pattern, and then an unconditional inherent method. Remove the written-owner field with the aliased dereference still present. | The inside and unconditional calls prove the direct target. The written initializer and pattern roles prove their field, and they correctly dangle after its removal. | Preserve those proofs. In these cases the aliased dereference cannot change which declaration the site reaches. |
| R15-F1.14 | Both projections of package evidence, cache, and file-local index | Run the aliased method report uncached, cold, warm, as JSON Lines, and in the plain listing. Inspect `symbols --json-full` for the caller file. | All blast-radius views reproduce the false proof and relay. The complete index retains the written calls and field roles without a package ID. | Apply the corrected package decision consistently. Preserve the complete index's file-local contract. |
| R15-F1.15 | Direct trait-clause evidence | In the constructor variant, edit the trait's docs and inspect the authored `impl Picks for Wrapper` clause. | Both versions keep the established `Picks` token at 9:6 under `Wrapper`. Clause target lookup uses the trait path directly. | Preserve the authored trait evidence. The member index's alias limitation does not alter that path. |

The smallest repair is to keep an impl written on an unmodeled self-type
alias in the existing possible-implementation paths. Feed the same
owner decision to the authored member index, package and standard
trait fallbacks, and opaque dereference check. Use the current
limitation reasons and apply the result in both snapshots. General
alias expansion, tracking Rust's active features, and resolving
custom dereference chains would add more work than this finding
requires. Keep the definite cases and explicit field forms from the
sweep as controls. Align the dereference explanation with the
implemented support boundary. [Qualified lookup](../../lib/src/package/references/rust/lookup.rs#L1040) · [Method lookup](../../lib/src/package/references/rust/members.rs#L754) · [Historical settlement](../../lib/src/package/references/search.rs#L509) · [Language support](../../docs/references/language-support.md#rust-1)

## Blocked Findings

None. The existing policy of keeping ambiguous bindings limited supplies
the repair decision.

## Recurrence

R15-F1 is a **newly found sibling** of Review 14's **R14-F1**, especially
the surviving and opaque dereference routes in R14-F1.6 and the repair
ledger's R14-F1.14. Those routes were tested with the nominal receiver in
the impl header. A type alias hides the same route earlier, when the
implementation is indexed. Review 13's **R13-F2** checked how conditional
availability flows from an impl's placement into member lookup.
Review 8's **R8-F1** checked earlier trait candidates and their defaults.
Neither sweep varied the impl owner through a type declaration alias.
Review 10's **R10-F1** checked how an impl's written type arguments
affect applicability after the owner is found. The current sweep checks
all of those index consumers and confirms the direct-header controls.
This is an unusual authored shape in a recurring class. A conservative
limit keeps the repair bounded.
[Review 14](review-14.md#r14-f1-high--conditional-rust-members-can-hide-bindings-reached-by-dereference) ·
[Review 13](review-13.md#r13-f2-high--rust-module-level-feature-gates-disappear-during-member-lookup) ·
[Review 8](review-8.md#r8-f1-high--rust-dot-calls-can-prove-a-local-method-when-an-earlier-trait-method-wins) ·
[Review 10](review-10.md#r10-f1-high--rust-impl-lookup-treats-omitted-generic-defaults-as-unconstrained)

## Verification

| User-visible requirement | Strongest relevant evidence |
| --- | --- |
| Git bases, package and checkout ownership, and file reads | Level 1 scratch repositories cover all four bases, divergence, missing refs, unborn and linked checkouts, exact and edited moves, staged reversions, and fatal errors with empty stdout. Read counters verify no base source reads for file-only selection and no base inventory for a comparison without removals. [Base scenarios](../../cli/tests/changed/bases.rs) · [Ownership](../../cli/tests/changed/ownership.rs) · [Read counts](../../lib/tests/l1/blast_radius_reads.rs) |
| Declaration comparison and attribution | Level 1 covers conditional twins, separate trait impls, member-only edits, field and variant signatures, independent and combined classes, significant layout and literals, formatting without dependents, and recovered parsing errors. [Comparison](../../lib/tests/l1/change_compare.rs) · [CLI reports](../../cli/tests/changed/blast_radius.rs) |
| CLI selection, structured output and status | Level 1 covers nested and local selection, context parents, incompatible flags, complete indexes, ordering, JSON and JSON Lines, counts, empty reports and partial errors. [Selection](../../cli/tests/changed/selection.rs) · [Argument checks](../../cli/tests/changed/parser.rs) · [Report contracts](../../cli/tests/changed/blast_radius.rs) |
| Reference proof, removals, coverage and traversal | Level 1 covers imports, aliases, forwarders, shadowing, deleted and moved sources, surviving replacements, typed fields, macro paths, newly added modules, the five- and six-file thresholds, tests beyond the declaration filter, and shortest paths in a cycle. The Cargo and CLI probes found the alias-placement gap in R15-F1. [Rust](../../lib/tests/l1/resolution_rust.rs) · [ECMAScript](../../lib/tests/l1/resolution_ecma.rs) · [Python](../../lib/tests/l1/resolution_python.rs) · [Depth](../../lib/tests/l1/blast_depth.rs) · [Other resolver coverage](../../docs/references/language-support.md) |
| SQLite consistency, reuse and maintenance | Level 1 covers uncached, cold, warm, locked, corrupt and foreign stores, concurrent writes, new and removed callers, configuration-only edits, rebinding, selective reads, widening, repair, collection and old JSON isolation. [Store](../../lib/tests/l1/cache_store.rs) · [Index repair](../../lib/tests/l1/cache_index_repair.rs) · [Selective reads](../../lib/tests/l1/cache_read_set.rs) |
| Styled blast-radius and refs listings | Level 2 covers both views through focus-safe real terminal panes. Both passed in tmux. The suite registers Kitty and WezTerm scenarios, whose availability gates supplied no local execution evidence. Neither command requires physical keyboard events. [Terminal scenarios](../../cli/tests/level2_declarations.rs#L1014) |

- Linux `just test` in `tree-hugger/` passed 7,147 Level 1 tests, with
  zero skips and zero at or above five seconds.
- Linux `just test sniff` passed 3,879 Level 1 tests, with 33 entries
  excluded by the tier filter and zero at or above five seconds.
- `just lint` passed for both Tree Hugger packages.
  `just check-tier-coverage tree-hugger` found zero stranded tests.
- `BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2` selected 37 tests,
  with zero failures and 12 verified tmux executions. The blast-radius
  and refs scenarios both executed in tmux.
- The earlier timing outliers were measured against the loaded-host
  allowance. The final recorded outliers were below ten seconds in the
  loaded runs and at most five seconds in isolation.
  [Repair timing evidence](log.md#implementation-of-review-findings-13)

## Input Robustness Matrix

The repair and the new finding concern authored Rust syntax and impl
lookup. They introduce no changed file-format or configuration reader.
The existing public-result tests for Cargo, Node, TypeScript and
JavaScript, Go, Swift, and stored SQLite data ran in Level 1. The
existing matrices record the located errors and limits for invalid
inputs before they can supply package proof.
[Loader matrices](review-12.md#input-robustness-matrix) ·
[Manifest tests](../../lib/tests/l1/manifest_loaders.rs) ·
[TypeScript and JavaScript loader tests](../../lib/tests/l1/tsconfig_loader.rs) ·
[Stored-data repair tests](../../lib/tests/l1/cache_index_repair.rs)

The implementation log now scopes its Review 14 completion claim to
the verified impl placements and records the compiler and CLI evidence
for the type-alias case. [Dated correction](log.md#2026-11-28-review-15-correction)
