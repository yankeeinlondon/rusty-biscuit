---
$schema: feature-review.yaml
ready: false
findings:
  - "R10-F1 (high): Rust impl lookup treats omitted generic defaults as unconstrained"
  - "R10-F2 (high): Rust macro argument bindings can prove dependencies on unrelated declarations"
  - "R10-F3 (high): Rust reference lookup applies newer edition rules to older crates"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-28T05:27:32-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-10.md
previous: 2026-11-26-blast-radius/review-9.md
next: 2026-11-26-blast-radius/review-11.md
log: '/home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md'
implemented_by: codex/gpt-6.2-sol
---

# Blast Radius Review 10

**Production readiness is false.** The four Review 9 repairs are verified for
their recorded cases. New cases show false dependencies on Rust methods and
functions, plus missing dependencies in packages that use older Rust editions.
All three findings can be repaired within the current contract.

## Previous Finding Verification

The 44 required instances come from the Review 9 repair's finding ledger. I
checked the public-result assertions, ran the full Level 1 suite, and used the
compiler and shipped CLI for independent checks of method visibility, generic
argument binding, the authored prelude, and macro lookup. Earlier review tables
close their carried findings. No earlier review contains a human ruling.
[Review 9](review-9.md) · [Repair ledger](log.md#implementation-of-review-findings-9)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R9-F1** Rust credits methods that are unavailable in the caller's scope | All nine child rows | **verified fixed** | Compiler and CLI checks preserve the same-module method and limit the sibling dot and qualified calls. The tests exercise trait visibility, construction, and shared source placement. | None for the recorded instances |
| R9-F1.1 | Private sibling, same-module, and `pub(super)` dot calls | verified fixed | Exact call sites distinguish restricted and permitted methods. The independent compiled sibling fixture and all three cache modes agree. [Visibility fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3099) | — |
| R9-F1.2 | Qualified method visibility across inline modules | verified fixed | The exact rows split `pub(in ...)` callers inside and outside the permitted module. [Inline visibility fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3136) | — |
| R9-F1.3 | Hidden and imported traits, dot, qualified, macro, and explicit trait path | verified fixed | Same-named traits, aliases, underscore imports, forwarding, and explicit trait paths use the intended declaration or preserve uncertainty. [Trait identity fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3161) | — |
| R9-F1.4 | Private constructor, inferred local field, and written receiver control | verified fixed | Exact sites keep the inaccessible constructor and its field read limited. The written receiver proves the field, with no false relay. [Constructor visibility fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3225) | — |
| R9-F1.5 | Incoming refs, callers, callees, and macro usage | verified fixed | Both CLI tests check the direction-specific rows. The independent private-clone fixture gives incoming proof only for the inner call, with no outgoing target on the sibling call. [CLI visibility cases](../../cli/tests/symbols/refs.rs#L5002) | — |
| R9-F1.6 | Live and pinned scope, depth, and cache | verified fixed | Disabled, cold, and warm assertions check exact dependents and a warm occurrence hit. The independent live comparison also omits the false relay. [Visibility fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3099) | — |
| R9-F1.7 | Ordinary paths, direct fields, and authored trait relations | verified fixed | The visibility change is applied to impl members. The exact written field and authored relation controls still pass. [Field control](../../lib/tests/l1/resolution_rust_self_types.rs#L3225) · [Authored relations](../../lib/tests/l1/resolution_relations.rs#L288) | — |
| R9-F1.8 | Inherited defaults, shadowed trait aliases, blanket and reference candidates | verified fixed | The tests exercise where the trait is visible, an outer trait alias hidden in ordinary path lookup, and receiver order for blanket and reference impls. [Trait identity fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3161) · [Scoped defaults](../../lib/tests/l1/resolution_rust_self_types.rs#L3255) · [Receiver order](../../lib/tests/l1/resolution_rust_self_types.rs#L2479) | — |
| R9-F1.9 | Source mounted independently in library and binary | verified fixed | The test checks per-crate placement and visibility of the same source. [Shared source fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3277) | — |
| **R9-F2** Rust credits specialized impl members to other type arguments | All 14 child rows | **verified fixed** | Written specializations, applicability limits, constructors, and exact target IDs pass at the recorded sites. | R10-F1 covers newly tested omitted defaults |
| R9-F2.1 | Explicit type and const arguments and written receiver sources | verified fixed | Matching and incompatible arguments are distinguished for dot and qualified calls. Scoped aliases, wrappers, literals, fields, and written locals retain their own arguments. [Type fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3299) · [Const fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3348) · [Receiver fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3443) | — |
| R9-F2.2 | Inline and where bounds, with unrestricted blanket controls | verified fixed | Exact call sites limit unproven bounds and resolve the unrestricted dot and qualified methods. [Bounds fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3373) | — |
| R9-F2.3 | Qualified and `Self` forms, including macro turbofish | verified fixed | Live and pinned cases check matching selectors and withheld proof for incompatible and unsupported selectors. [Selector fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3299) | — |
| R9-F2.4 | Constructor applicability and downstream field | verified fixed | The wrong specialization leaves the initializer and field limited. The matching initializer and independently typed field retain proof. The relay stays out. [Constructor fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3397) | — |
| R9-F2.5 | Refs directions, depth, removal, and cache | verified fixed | CLI assertions check the retained call sites and target IDs. The public blast-radius fixture runs disabled, cold, and warm and checks removal and no false relay. [Refs fixture](../../cli/tests/symbols/refs.rs#L5081) · [Pinned fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3299) | — |
| R9-F2.6 | Nominal generic fields and written trait relations | verified fixed | The ordinary field lookup uses the declaring type, and relation proof uses the written trait span. The public controls pass. [Field fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3397) · [Authored relations](../../lib/tests/l1/resolution_relations.rs#L288) | — |
| R9-F2.7 | Return type belongs to the correct crate mount | verified fixed | The shared-source fixture checks exact rows and distinguishes types with the same physical record. [Shared return fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3472) | — |
| R9-F2.8 | Specialized package trait default | verified fixed | The `u8` default can compete, while the `u16` control proves its distinct inherent method. [Specialized default fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3502) | — |
| R9-F2.9 | Standard traits and custom dereference | verified fixed | The standard trait test checks exact live sites. The dereference test distinguishes surviving and truly dangling method and field sites, and follows the true miss. [Standard fallback fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3502) · [Pinned dereference fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3534) | — |
| R9-F2.10 | Written constructor result and `Self` substitution | verified fixed | The fixture distinguishes the returned specialization from the qualifier and verifies the matching `Self` and field controls. [Constructor result fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3397) | — |
| R9-F2.11 | Implicit `Sized` and provably unsized arguments | verified fixed | The test distinguishes `str`, slices, sized arguments, and relaxed bounds at exact sites. [Sized fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3567) | — |
| R9-F2.12 | File-local `Self`, stored occurrences, and refs | verified fixed | The exact `Self` sites lose the wrong scoped proof, and revision 64 is refused before a corrected warm hit. [CLI fixture](../../cli/tests/symbols/refs.rs#L5116) · [Cache upgrade](../../cli/tests/symbols/cache_upgrade.rs#L2609) | — |
| R9-F2.13 | Exact identity for same-named declarations and ambiguous public seeds | verified fixed | Live, pinned, and outgoing results distinguish IDs. The public seed without an exact ID stays limited. [Identity fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3597) · [Outgoing IDs](../../cli/tests/symbols/refs.rs#L5148) | — |
| R9-F2.14 | Elided lifetimes keep argument positions aligned | verified fixed | The exact sized call remains proven and the unsized alternative is excluded. [Lifetime fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3645) | — |
| **R9-F3** Explicit Rust prelude globs hide surviving conversion methods | All 12 child rows | **verified fixed** | The authored-glob tests and independent legacy, 2021, and 2024 probes distinguish surviving conversions from true misses. | R10-F3 covers implicit editions and 2015 paths |
| R9-F3.1 | Block, module, and forwarded globs | verified fixed | The removal fixture checks the exact limited direct callers and no spurious depth in the three cache modes. [Authored-glob fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3676) | — |
| R9-F3.2 | Owned fallthrough and exact borrowed inherent receiver | verified fixed | The two written receiver forms give limited and proven sites, respectively. [Live order fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3750) | — |
| R9-F3.3 | Ordinary and macro `self` sites | verified fixed | Recorded call and usage forms stay limited after removal, without a relay. [Removal fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3676) | — |
| R9-F3.4 | Named, underscore, conversion-module glob and qualified forms | verified fixed | Existing qualified Default and From controls and the new direct import variants preserve outside evidence. [Authored trait controls](../../lib/tests/l1/resolution_rust_self_types.rs#L3063) · [Removal fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3676) | — |
| R9-F3.5 | Both refs directions, true misses, depth, and cache | verified fixed | The exact incoming call remains and the owned callee loses its target. The public fixtures check true dangling and cache reuse. [Refs fixture](../../cli/tests/symbols/refs.rs#L5176) · [Removal fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3676) | — |
| R9-F3.6 | Ordinary paths, constructors, impl paths, and fields | verified fixed | The ordinary `drop`, constructor, and authored clause and field controls pass. [Ordinary names](../../lib/tests/l1/resolution_rust_self_types.rs#L2888) · [Constructor and field](../../lib/tests/l1/resolution_rust_self_types.rs#L3018) · [Authored relation](../../lib/tests/l1/resolution_rust_self_types.rs#L2687) | — |
| R9-F3.7 | Authored Rust 2021 `TryInto` alternatives | verified fixed | Dot and qualified sites lose proof when the authored 2021 prelude supplies the conversion. My compiler and CLI probe also checks a qualified macro usage. [Fallible conversion fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3783) | — |
| R9-F3.8 | Authored legacy `TryInto` absence | verified fixed | Both inherent controls retain live proof. The independent explicit Rust 2018 prelude run gives real dangling sites and a relay. [Legacy fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3822) · [Removal fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3783) | — |
| R9-F3.9 | Authored std prelude `ToOwned` and `ToString` | verified fixed | I compiled both sides of a crate with a derived Clone, an authored Display impl, and an explicit std prelude. Both uses keep limited direct evidence without dangling or depth in all three cache modes. [Standard trait fallback](../../lib/src/package/references/rust.rs#L409) | — |
| R9-F3.10 | Qualified competition between distinct package and standard traits | verified fixed | The test keeps ambiguous qualified calls limited and the explicitly qualified package trait call proven. [Distinct trait fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3843) | — |
| R9-F3.11 | Same standard trait with different conversion destinations | verified fixed | Both written result types are covered through dot and qualified calls. All four stay limited. [Conversion destinations](../../lib/tests/l1/resolution_rust_self_types.rs#L3868) | — |
| R9-F3.12 | Authored 2024 Future and IntoFuture | verified fixed | The test distinguishes the older true misses from the surviving authored 2024 calls. [Authored future fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3896) | — |
| **R9-F4** Rust macro paths lose contextual identifiers | All nine child rows | **verified fixed** | The tests preserve the written terms and their usage roles in the recorded contexts. Both goldens and the stale cache checks pass. | R10-F2 covers newly tested scopes inside the macro arguments |
| R9-F4.1 | Contextual terminal names, spans, and owners | verified fixed | Complete symbol index and blast-radius fixtures assert exact sites for `default`, `union`, and `gen`. [Complete-index fixture](../../lib/tests/l1/symbols_occurrences.rs#L8723) · [Package fixture](../../lib/tests/l1/resolution_rust.rs#L579) | — |
| R9-F4.2 | Contextual and raw intermediate segments | verified fixed | Named, escaped, and commented qualified paths preserve exact package results. [Intermediate path fixture](../../lib/tests/l1/resolution_rust.rs#L624) | — |
| R9-F4.3 | Same-file `Self`, regular and raw names, and exclusions | verified fixed | The same-file owner and terminal sites hold. The string, attribute, and definition controls do not supply false targets. [Package fixture](../../lib/tests/l1/resolution_rust.rs#L579) · [Occurrence fixture](../../lib/tests/l1/symbols_occurrences.rs#L8723) | — |
| R9-F4.4 | Default incoming and both call-only directions | verified fixed | Incoming lists the contextual macro usages. Callers and callees retain the ordinary call. [CLI macro fixture](../../cli/tests/symbols/refs.rs#L5211) | — |
| R9-F4.5 | Pinned true misses, surviving derive, warm hits, and stale revision | verified fixed | Exact rows assert both spellings, both relays, the limited surviving derive, and a warm occurrence hit. Revision 65 is refused and the fresh load becomes reusable. [Pinned fixture](../../lib/tests/l1/resolution_rust.rs#L682) · [Cache upgrade](../../cli/tests/symbols/cache_upgrade.rs#L2644) | — |
| R9-F4.6 | Comments and the actual path separator | verified fixed | Package and legacy result assertions preserve the written path and use the separator node even when a comment contains `::`. [Package fixture](../../lib/tests/l1/resolution_rust.rs#L624) · [Legacy fixture](../../lib/tests/l1/symbols_occurrences.rs#L8723) | — |
| R9-F4.7 | Bare calls and values, contextual item introducer, nested macro name | verified fixed | `union()` and both `gen` value forms are usages. The item keyword and nested macro name give no false function target. [Bare token fixture](../../lib/tests/l1/resolution_rust.rs#L660) | — |
| R9-F4.8 | Explicit qualifier beside a same-named surrounding lexical item | verified fixed | The explicit path is retained and resolved. My probe also excludes a bare use of a local declared before the macro call. [Qualified fixture](../../lib/tests/l1/resolution_rust.rs#L624) · [Occurrence fixture](../../lib/tests/l1/symbols_occurrences.rs#L8723) | — |
| R9-F4.9 | JSON and JSON Lines extractor provenance | verified fixed | Each golden contains 94 revision-66 provenance fields and both golden tests passed. [JSON fixture](../../cli/tests/fixtures/golden/symbols.json) · [JSON Lines fixture](../../cli/tests/fixtures/golden/symbols.jsonl) | — |

## Unblocked Findings

### R10-F1 (high) — Rust impl lookup treats omitted generic defaults as unconstrained

**Authority — spec, Dependents and Member access.** A resolved edge requires
a written form that “uniquely identifies a declaration.” Member lookup
must follow “the language's lookup rules,” and traversal follows only
proven edges. The defect class is treating an omitted generic argument as
unconstrained when Rust fills it from the declaring type's default. In the
Tree Hugger library, `WrittenImpl::read` collects only arguments written on
the impl. `ImplArguments::applicability` considers an empty list, or a list
of all unconstrained parameters, a match for every receiver. Type readers
similarly lose defaults when the omission appears in an annotation or a
return type. The file-local proof also accepts an impl whose self type is a
bare identifier, independently of whether it has default arguments.
[Impl argument reader](../../lib/src/package/references/rust/generics.rs#L54) ·
[Type reader](../../lib/src/package/references/rust/members.rs#L486) ·
[File-local proof](../../lib/src/analysis/occurrences.rs#L894)

Use a scratch Cargo package with `pub mod old; pub mod user;` in
`src/lib.rs`. Put the first block in `src/old.rs` and the second in
`src/user.rs`. Compile with
`rustc --edition=2021 --crate-type=lib --emit=metadata src/lib.rs`.
Pin the sources and change the docs on the inherent `decode` in `impl
Packet`. The distinct return types verify which method Rust selects.
Run `hug blast-radius --json --depth 2 decode`.

```rust
pub struct Packet<const N: usize = 16>;
pub trait Codec {
    fn decode(&self) -> u16 { 16 }
}
impl Codec for Packet<32> {}
impl Packet {
    pub fn decode(&self) -> u8 { 8 }
}
macro_rules! pass { ($e:expr) => { $e }; }
impl Packet<32> {
    pub fn same_file(&self) -> u16 { Self::decode(self) }
    pub fn macro_path(&self) -> u16 { pass!(Self::decode(self)) }
}
```

```rust
use crate::old::{Codec, Packet};
pub fn dot(p: &Packet<32>) -> u16 { p.decode() }
pub fn qualified(p: &Packet<32>) -> u16 { Packet::<32>::decode(p) }
pub fn relay(p: &Packet<32>) -> u16 { dot(p) }
pub fn defaulted(p: &Packet) -> u8 { p.decode() }
pub fn explicit(p: &Packet<16>) -> u8 { p.decode() }
```

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R10-F1.1 | Impl index and dot and qualified proof | The main const case. Repeat with `struct W<T = u8>(T)`, `impl W`, and a visible trait impl on `W<u16>`. Add a leading unrestricted `T` and write `impl<T> Packet<T>` on `Packet<T, const N: usize = 16>`. | The nondefault const reaches the inherent method in dot and qualified calls, including when only the trailing const is omitted. The type-default dot call also proves the wrong inherent method. In the type case with an explicit competing impl method, the qualified call limits that choice. Both explicit and omitted default const controls prove while the inherent method exists. | Limit or exclude the nondefault receivers. Prove the same inherent declaration for known default and explicit matching written types. |
| R10-F1.2 | Other written receivers | On the same `Packet<32>`, use a typed local through `(&p).decode()`, `Box<Packet<32>>`, `Holder::item` declared as `Packet<32>`, and a `Packet::<32>` struct literal with a public field. | Local, wrapped, and chained field receivers prove the wrong method. The literal stays limited. | Apply the same argument check to the nominal receiver recovered from each supported source. Preserve the literal's uncertainty where it remains unsupported. |
| R10-F1.3 | File-local and package `Self` forms | The `Packet<32>` impl above has ordinary and macro `Self::decode` sites. Check `hug symbols --json-full` and incoming refs as well as blast radius. | Ordinary `Self::decode` is scoped to the wrong method in the file-local occurrence used by refs. The macro path resolves to the same wrong method through package lookup. Both become established blast-radius rows. | Use the same applicability check for file-local and package evidence. Keep the macro's usage kind. |
| R10-F1.4 | Constructor candidates and return typing | Add `Packet::build() -> Self` in the defaulted impl. Give `Codec::build() -> Other` a default body, with `Other::field: u16` and `Packet::field: u8`. Compare `let p = Packet::<32>::build(); p.field`, the `Packet::<16>` call, and a field read on a written `Packet<32>`. Separately add `Packet::<32>::make() -> Packet` and call `(&p).decode()` on its result. | The first initializer proves the wrong `build` and yields a resolved edge to the wrong field. Both field controls and the explicit default return case prove the intended declaration. | A mismatched method cannot provide a receiver type. A written `-> Packet` and a proven `Self` return must preserve the default, so the valid constructors and field read keep their proof. |
| R10-F1.5 | Candidates supplied by package and standard trait impls | Reverse the specialization. Use `impl DefaultCodec for Packet {}` with a default `decode(&self)`, and `impl AsRef<()> for Packet`. Give `Packet<32>` inherent mutable `decode` and `as_ref` methods. Call them on a mutable owned `Packet<32>` and with explicit `Packet::<32>::` qualifiers. | Both dot controls and the qualified `as_ref` are name-only because the other instantiation's impl can compete. The qualified inherent `decode` control proves. | Test the defaulted trait impl's applicability before counting it as competition. Let the applicable inherent methods produce proof. |
| R10-F1.6 | Pinned removal, real misses, custom dereference and depth | Remove the inherent `decode` in the main case. In a separate copy, give `Packet` a default-only `Deref` to a type with `field` and `touch`. Remove the nominal `Packet<N>` field and method. Compare `Packet<16>` and `Packet<32>` uses with a relay. | The nondefault `decode` sites correctly stay limited after removal. The explicit `Packet<16>` miss dangles but the same type spelled `Packet` does not. The dereference case limits both receivers and drops the real `Packet<32>` misses and relay. The `Packet<16>` calls still compile through dereference. | Keep limits for surviving routes. Mark genuine misses on the same default instantiation consistently, and let the pinned dereference check exclude an impl for a different instantiation. |
| R10-F1.7 | Incoming, callers, callees, and cache | Query `hug refs --json src/old.rs#Packet::decode 'src/**'` with and without `--callers`. Query `dot`, `qualified`, and the wrong constructor caller with `--callees`. Replay the live and pinned reports uncached, cold, and warm. | Incoming and callers include the wrong nondefault calls. Callees reports the wrong inherent method and constructor. All cache modes repeat the live false relay and the pinned discrepancies. Macro usage is correctly outside the call-only filter. | Share the applicability result in all projections and cache modes. Follow only proven edges. |
| R10-F1.8 | Direct fields and authored trait relations | Read `p.field` on a written `Packet<32>` before editing the field and check the trait referenced by `impl Codec for Packet<32>`. | The written nominal field control and the exact authored `implements` fixture both prove. These routes do not select an impl member to look up that field or trait. | Keep those proofs. The instantiation check applies when a lookup selects a member, trait fallback, or dereference route. |

Use the declaring type's written defaults to complete a type when Rust
does so in that context. Feed that evidence into impl placement and the
shared receiver check. In expression positions that rely on inference,
or where the default's identity is outside the model, withhold proof
when it affects selection. A narrow implementation can start with the
same simple type and const arguments already modeled for explicit
specializations. In the file-local pass, defer the proof when an omitted
default affects it. Update the extractor revision if occurrence contents
change. [Impl eligibility](../../lib/src/package/references/rust/lookup.rs#L648) ·
[Constructor lookup](../../lib/src/package/references/rust/members.rs#L666) ·
[Dereference fallback](../../lib/src/package/references/rust/lookup.rs#L1116)

### R10-F2 (high) — Rust macro argument bindings can prove dependencies on unrelated declarations

**Authority — spec, Dependents and Import resolution.** “Exclude references
known to bind elsewhere, including locals with no record.” The Rust
language table supports written macro paths, and whatever cannot be proven
must degrade to `name_only` with a coverage reason. The defect class is
using the scope outside a macro to prove a token's target even though
the argument can declare a closer binding. Tree-sitter represents the
inside of the argument as tokens. In the Tree Hugger library,
file-local occurrence resolution and package `resolve_form` use the
surrounding Rust syntax to look up bare names. They can record a local
definition token and its uses as references to a same-named function.
A written qualifier can cause the same error when its first segment is
declared or imported inside the argument.
[File-local lookup](../../lib/src/analysis/occurrences.rs#L795) ·
[Macro form reader](../../lib/src/package/references/rust/members.rs#L216) ·
[Package scope check](../../lib/src/package/references/rust/members.rs#L352)

In a scratch Cargo package, put `pub fn default() -> bool { true }`
in `src/old.rs`, declare both modules in `src/lib.rs`, and use the
following in `src/user.rs`. The `matches!` arm invokes the function
pointer from `callback`. Pin the crate, edit the package function's
body, and run `hug blast-radius --json --depth 2 default`. The crate
compiles on both sides with Rust 2021.

```rust
use crate::old::default;

pub fn check(callback: Option<fn() -> bool>) -> bool {
    matches!(callback, Some(default) if default())
}
pub fn relay(callback: Option<fn() -> bool>) -> bool {
    check(callback)
}
```

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R10-F2.1 | Contextual and ordinary token candidates | The `matches!` case above, then rename the package and pattern binding to ordinary `build`. Repeat with `pass!({ let default = \|\| false; default() })` and `pass!((\|default: fn() -> bool\| default())(\|\| false))`, where `pass!` expands an `expr` argument to itself. | The pattern binder or local declaration and its use each become proven package usages. Ordinary `build` has the same failure. | Withhold package proof from both the binding and the bound use when the macro argument's local scope is unproven. |
| R10-F2.2 | Qualified macro paths | Import the old module as `api`. Within `pass!({ ...; api::build() })`, shadow that alias with a nested `mod api` or `use crate::user as api`, each with a different `build`. Use `crate::old::build()` in the same shape as a control. | The two `api::build` sites resolve to the old module. The fully anchored control correctly proves. | Qualifier capture alone cannot establish the identity of a locally introduced head. Keep the anchored path proven. |
| R10-F2.3 | Complete occurrence index and same-file proof | Put the `matches!` caller beside `default`, and inspect both source locations via `hug symbols --json-full 'src/**'`. Compare with the imported caller. | The same-file binder and call are `Scoped` to the function's record ID. The other file marks both tokens with the package import span before package search. Blast radius reports both same-file sites as established. | The file-local result must withhold the disproven ID and import span even before package lookup runs. |
| R10-F2.4 | Refs consumers and clean contexts | Run incoming refs and `--callers` on `default`, and `--callees` on the `matches!` caller. Compare `pass!(default())` with no local, a Rust local declared before the invocation, an ordinary Rust `match`, a nested macro named `default`, and `crate::old::default()` in a guard with a same-named binding. | Incoming lists the false usages, including both same-file tokens. Call-only views correctly omit them. The bare no-local call and explicit path resolve, but the explicit path's row also contains a false pattern site. The surrounding-local, ordinary-match, and nested-macro controls contribute no package proof. | Keep both call filters and the actual package usages. Suppress the binding-site proof even when the same owner also has a real package use. |
| R10-F2.5 | Historical lookup, traversal, and cache | Delete `default` beside a same-file `matches!` caller, and keep an unchanged sibling caller with `use crate::old::*`. Both versions compile. In a separate removal comparison keep a genuinely broken explicit `crate::old::default()`. Replay disabled, cold, and warm cache modes. | The compiled removal marks the same-file pattern and guard `established / dangling`, and the sibling pattern and guard `resolved / dangling`. Both reach their relays. The explicit-path control correctly dangles. A live edit also reaches the false relays in all three cache modes. | A macro-local token supplies neither historical proof nor a traversal edge. Keep the true dangling explicit path. |

Share a conservative test for possible bindings inside the argument
between file-local and package lookup. Apply it to bare names and
unanchored qualifier heads in affected token regions. Preserve qualified
paths whose roots the argument cannot shadow and simple bare uses where
the existing proof still applies. The repair can withhold proof here
without implementing macro expansion, hygiene, or a second Rust parser.
Bump the occurrence revision for any changed stored proof. The legacy
reference list reports spellings and qualifiers, with no declaration or
import identity to withhold.
[Capture and legacy projection](../../lib/src/file/tree_file.rs#L313) ·
[Macro token reader](../../lib/src/analysis/rust_macro.rs#L17) ·
[Live and historical settlement](../../lib/src/package/references/search.rs#L496)

### R10-F3 (high) — Rust reference lookup applies newer edition rules to older crates

**Authority — spec, Dependents, Import resolution, and Acceptance and
verification.** A name is proven under the language's scope rules, and a
removed dependency is dangling when the pinned resolver identifies it
and current lookup has no target. The acceptance checklist also requires
that package configuration can change resolution without changing source
bytes. The defect class is sharing scope rules across Rust editions when
the edition changes which namespace or trait the caller can reach. The
Tree Hugger library's Cargo manifest loader omits the package's edition.
Implicit lookup opens the latest standard or core prelude, and the
dot-call conversion guard also bypasses the edition filter. Path and
import lookup use modern root rules for a Rust 2015 crate.
[Cargo manifest fields](../../lib/src/package/manifest.rs#L218) ·
[Implicit prelude](../../lib/src/package/references/rust/lookup.rs#L837) ·
[Conversion guard](../../lib/src/package/references/rust/members.rs#L803) ·
[Path roots](../../lib/src/package/references/rust/lookup.rs#L894)

Start with the authored-prelude `TryInto` fixture from Review 9. Remove
`no_implicit_prelude` and the explicit prelude import, and put
`edition = "2018"` in `[package]`. Keep the explicit standard
`TryFrom<Value> for Output` impl, the inherent `Value::try_into`,
and the unchanged dot, qualified, and macro callers. When the inherent
method is removed, Rust 2018 requires a separate import of `TryInto`.
Rust 2021 and 2024 compile the replacement via their implicit preludes.
For every edition tested, the CLI reports the same non-dangling
limitations.
[Original authored fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3783)

The root-rule case is independent of standard conversions. In a Rust 2015
package put `#[path = "old.rs"] pub mod api; pub mod user;` in
`src/lib.rs`, and `pub fn pick() -> u8 { 8 }` in `src/old.rs`.
In `src/user.rs` use the following. Pin it, edit the package API's body,
and run `hug blast-radius --json --depth 2 pick`. The return types check
the actual bindings.

```rust
mod api { pub fn pick() -> u16 { 16 } }
use api::pick;
macro_rules! pass { ($e:expr) => { $e }; }
pub fn imported() -> u8 { pick() }
pub fn absolute() -> u8 { ::api::pick() }
pub fn in_macro() -> u8 { pass!(::api::pick()) }
pub fn relative() -> u16 { api::pick() }
pub fn explicit() -> u8 { crate::api::pick() }
pub fn relay() -> u8 { imported() }
```

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R10-F3.1 | Implicit prelude, dot and qualified calls, macro usage | Remove the inherent `try_into` in the same fixture under Rust 2015, 2018, 2021, and 2024. Compare `v.try_into()`, `Value::try_into(v)`, and the qualified macro argument. | All editions produce three limited sites and no relay. Only 2021 and 2024 have that surviving `TryInto` alternative. | Keep the genuine 2015 and 2018 misses and their relay. Preserve limits for surviving newer-edition conversions and preserve macro usage. |
| R10-F3.2 | Live method precedence and refs | In Rust 2018 use `Value::try_into(&self) -> u8`, calling it by dot on an owned `Value` and by qualified path on a reference. Change the docs. Compare incoming, callers, and the dot caller's callees. | The dot caller is limited and missing from proven refs and the relay frontier. The qualified control proves. | Keep proof for both calls when the out-of-scope conversion cannot compete. |
| R10-F3.3 | Other edition-bound standard traits and ordinary type lookup | Remove inherent `into_future` with a written standard `IntoFuture` impl in 2021 and 2024. In separate copies, use an ordinary `T: Trait` bound with a package glob and remove the package's `TryFrom`, `TryInto`, `FromIterator`, `Future`, or `IntoFuture`. Compare before and after the compiler's prelude boundary for each trait. | The method sites are absent from the removed inherent seed in both future editions. The bounds produce outside limits even in older editions where the corresponding bare trait name has no binding. | In the older editions, report the true misses. Keep the newer replacements outside the package and preserve ordinary type and relation paths that name an explicit import. |
| R10-F3.4 | Explicit prelude and edition-independent controls | Repeat with `no_implicit_prelude` plus authored `std::prelude::rust_2018::*`, `rust_2021::*`, and `rust_2024::*`. The existing tests also exercise authored core, module and block globs, re-exports, named and underscore imports, and direct fields. Check standard `size_of` in all four compiler editions. | The 2018 authored comparison returns the three real misses and the relay. The 2021 and 2024 versions keep the conversion limited. The always-visible `size_of` control is available in all four editions. Direct fields bypass prelude trait selection. | Preserve those results. Explicit prelude choice comes from the written path. |
| R10-F3.5 | Path roots, import endpoints, and pinned lookup | In the Rust 2015 module case, compare the bare import, leading `::`, macro path, ordinary relative lookup, and explicit `crate::`. Remove the root function in a second run, and compare a Rust 2018 control with the local import. | Only the `crate::` path reaches the changed 2015 seed or dangles after its removal. The report loses the import, both leading-root uses, and the relay. The relative local and Rust 2018 import controls select the inline module. | Honor the 2015 root for the 2015 import and leading-root paths. Preserve the ordinary relative path, the explicit `crate::` path, and the newer-edition import behavior. |
| R10-F3.6 | Config input and report consumers | Change `edition` from 2018 to 2021 and from 2021 to 2018 during the same inherent-method removal. Leave caller bytes intact. Check live refs for the 2015 and 2018 cases and compare cache modes. | The package graph receives no edition for either inventory. Both edition changes give the same limited CLI sites, although rustc accepts the 2021 replacement and rejects the 2018 calls with E0599. Refs shares the lost live edges, and each cache mode repeats them. | Use the edition from each captured package configuration and preserve results across cache modes. A missing historical value must not be supplied from the live manifest. |
| R10-F3.7 | Block imports, globs, and forwarding | In the 2015 root fixture, use `use api::*` at module level and inside a function, `use api::pick as local` inside a function, and `pub use api::pick as exported`. Make equivalent Rust 2018 callers return `u16`. | All four valid 2015 routes omit the changed root function. The explicit `crate::api::pick` still proves. The 2018 routes correctly give no evidence for the root function. | Apply the edition's import anchor before the named, glob, or forwarder decision, including inside blocks. |

Carry the known Cargo edition into both the current and pinned Rust
graphs. Reuse the existing explicit-prelude table for implicit bindings
and remove the unconditional dot conversion shortcut when the prelude
cannot supply that trait. Use the edition at the leading-root and import
entry points. Cargo's default when edition is omitted and an unproven
inherited edition need distinct handling. Preserve a coverage limit if
the relevant inherited value is unavailable. A repair can reuse the
existing manifest validator and the existing per-side configuration
capture.
[Edition-aware export table](../../lib/src/package/references/rust/lookup.rs#L43) ·
[Import endpoint](../../lib/src/package/references/rust/lookup.rs#L485) ·
[Rust crate graph](../../lib/src/package/references/rust/crates.rs#L32)

## Blocked Findings

None.

## Recurrence

- **R10-F1** is a newly found sibling of **R9-F2** and the earlier Rust
  impl identity findings **R5-F1** and **R4-F3**. Those repairs verified
  explicit type and const arguments and bounded generic parameters.
  Their sweeps needed to include omitted defaults in impl placement,
  caller annotations, constructor returns, and `Self`. The same
  applicability decision controls trait defaults, standard traits and
  custom dereference. The explicit-argument cases from Review 9
  still pass. [Review 9](review-9.md#r9-f2-high--rust-credits-specialized-impl-members-to-other-type-arguments) ·
  [Review 5](review-5.md#r5-f1-high--rust-member-lookup-mistakes-a-generic-parameter-for-a-concrete-type) ·
  [Review 4](review-4.md#r4-f3-high--rust-impl-evidence-can-travel-through-the-wrong-self-type)
- **R10-F2** is a newly found sibling of **R9-F4** and **R7-F1**. The
  Review 9 sweep checked valid token roles, shadowing by surrounding
  Rust syntax and the explicit path that escapes that shadowing. Review
  7 checked locals and pattern bindings in ordinary Rust syntax. Both
  sweeps missed scopes declared inside the macro arguments themselves.
  The ordinary-name control confirms this is a scope defect independent
  of the contextual-name capture repair. [Review 9](review-9.md#r9-f4-high--rust-macro-paths-lose-contextual-identifiers) ·
  [Review 7](review-7.md#r7-f1-high--receiver-lookup-applies-local-bindings-outside-their-scope)
- **R10-F3** is a newly found sibling of **R9-F3**, **R8-F2**, and the
  nested import scope finding **R6-F1**. The authored-prelude repair
  checked edition names supplied by a written glob. The sweep needed
  to check the implicit prelude and the path and import rules governed
  by the crate's edition. The previous explicit-prelude probes still
  pass. [Review 9](review-9.md#r9-f3-high--explicit-rust-prelude-globs-hide-surviving-conversion-methods) ·
  [Review 8](review-8.md#r8-f2-high--rust-reports-dangling-references-when-a-standard-library-binding-survives) ·
  [Review 6](review-6.md#r6-f1-high--nested-imports-can-attribute-references-to-the-wrong-declaration)

The repeated method and macro findings have a concrete stopping point.
The acceptance criteria require supported written references to prove
their actual target, a coverage limit when proof is unavailable, and
correct traversal and dangling flags. The new regressions affect those
outcomes on compiler-checked fixtures. Broader generic inference and
macro expansion remain outside the feature's stated scope.

## Verification and Input Robustness

| User-visible requirement | Verification level and result |
| --- | --- |
| Git bases, selection, checkout ownership and work avoided | Level 1 scratch repositories cover all four base forms, divergent history, unborn and missing refs, linked worktrees, nested ownership, staged restoration, empty stdout on Git failure, and zero historical source reads in file-only selection. [Base tests](../../cli/tests/changed/bases.rs) · [Ownership tests](../../cli/tests/changed/ownership.rs) · [Read counters](../../lib/tests/l1/blast_radius_reads.rs) |
| Change attribution and declaration filtering | Level 1 covers exact and edited moves, conditional twins, separate trait impls, field and variant signatures, combined change classes, indentation, literal edits, formatting-only results, nested scope, parent context, and recovered syntax. [Change comparison](../../lib/tests/l1/change_compare.rs) · [CLI selection](../../cli/tests/changed/selection.rs) |
| Command and machine-readable output | Level 1 checks JSON, JSON Lines, count, ordering, empty and partial results, argument conflicts, complete-index selection, and exit status. [Blast-radius CLI tests](../../cli/tests/changed/blast_radius.rs) |
| Package reference evidence, limitations and depth | Level 1 exercises Rust, ECMAScript and Python direct and aliased imports, shadowing, historical removal and re-export routes, new modules and surviving replacements. It also exercises Rust methods, fields and macro paths, both refs directions, name-only thresholds, test callers, package exclusion and shortest paths through cycles. The new compiler-backed CLI cases expose the three gaps listed above. [Rust resolution](../../lib/tests/l1/resolution_rust.rs) · [ECMAScript resolution](../../lib/tests/l1/resolution_ecma.rs) · [Python resolution](../../lib/tests/l1/resolution_python.rs) · [Depth](../../lib/tests/l1/blast_depth.rs) · [Refs](../../cli/tests/symbols/refs.rs) |
| SQLite correctness, reuse and collection | Level 1 compares disabled, cold, warm, locked, damaged and unknown stores, cache refresh after edits, cross-checkout paths and IDs, selective reads, concurrent writes, index repair, collection, and old JSON isolation. Prior Rust stale-revision checks and both current record goldens pass. [Store tests](../../lib/tests/l1/cache_store.rs) · [Projection repair](../../lib/tests/l1/cache_index_repair.rs) · [Revision gates](../../cli/tests/symbols/cache_upgrade.rs) |
| Styled blast-radius and refs listing | Level 2 captures text, styles, coverage, and supported links in real terminals. The fixtures are selected for tmux, WezTerm, and Kitty. This run verified the views with headless tmux. WezTerm and Kitty used their availability gates. The feature has no OS-input behavior that requires Level 3. [Terminal assertions](../../cli/tests/level2_declarations.rs#L1014) |

Linux `just test` ran **6,957 tests**, with zero failed, zero skipped,
and zero at or above five seconds. The longest took **1.856 seconds**.
`just lint` passed both Tree Hugger packages, and
`just check-tier-coverage tree-hugger` found zero stranded tests.
The focus-safe `BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2` run
passed 37 selected entries and recorded **12 actual tmux executions**.
Cross-platform evidence remains part of CI.

Review 9 changed source analysis and reference consumers. It introduced
no distinct manifest or stored-data loader. The existing public-result
matrices ran again. Their invalid-input defaults are a located rejection
or a coverage limit before proof, and damaged cache data is refused and
recomputed when possible. The earlier matrices record the format-specific
exceptions and test the applicable absent, empty, null, wrong-type,
duplicate-key and trailing-content cases. The edition decision in R10-F3
is absent from the current manifest reader. An edition-aware repair will
need a public control for explicit values, the Cargo default, and the
inherited form, with invalid shapes handled through the existing loader.
[Manifest fixtures](../../lib/tests/l1/manifest_loaders.rs) ·
[Review 2 loader matrix](review-2.md#verification-and-input-robustness) ·
[Review 5 loader matrix](review-5.md#verification-and-input-robustness)
