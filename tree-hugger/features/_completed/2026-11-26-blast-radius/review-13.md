---
$schema: feature-review.yaml
ready: false
findings:
  - "R13-F1 (high): Rust inline module paths can give callers to the wrong source file"
  - "R13-F2 (high): Rust module-level feature gates disappear during member lookup"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-28T17:29:55-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-13.md
previous: 2026-11-26-blast-radius/review-12.md
next: 2026-11-26-blast-radius/review-14.md
log: '/home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md'
implemented_by: codex/gpt-6.2-sol
---

# Blast Radius Review 13

**Production readiness is false.** The 26 recorded instances from Review 12
are verified fixed. Two new high findings can give developers a false caller
list and expand it to a second level. A Rust inline module can redirect its
children to a directory that the resolver ignores. A feature gate on the
module that supplies a method can disappear before the resolver decides which
method a caller uses.

## Previous Finding Verification

The required instances come from Review 12's repair ledger. I checked the
public-result assertions and reran the declared Level 1 targets. Earlier
verification tables close the carried findings, and the earlier reviews
contain no human rulings. [Review 12](review-12.md) ·
[Repair ledger](log.md#implementation-of-review-findings-12)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R12-F1** Rust package lookup silently chooses one of two mounts of a shared module | All 21 ledger instances below | **verified fixed** | The recorded fixtures preserve the shared source's separate placements, outcomes, and report projections. | R13-F1 is a newly tested path-placement sibling. R13-F2 concerns the availability of an already discovered placement. |
| R12-F1.1 | Both source orders, two competing declarations, unrelated seed, and relay | verified fixed | Each competing seed receives the exact limited call at depth one. The unrelated seed and relay have no rows. [Relative calls](../../lib/tests/l1/resolution_rust.rs#L1653) | None |
| R12-F1.2 | Named imports, globs, same-name suggestions, and re-export aliases | verified fixed | Both orders give one limited named or wildcard site. A differently named alias needs proof, and the single-mount control reaches the relay. [Import and alias cases](../../lib/tests/l1/resolution_rust.rs#L1678) | None |
| R12-F1.3 | Macro argument spelling and role | verified fixed | The only row is a limited usage with the written `super::pick` span in either order. [Macro argument](../../lib/tests/l1/resolution_rust.rs#L1712) | None |
| R12-F1.4 | Typed field and method sites, positive impl clause, and local field control | verified fixed | Assertions check the exact read, call, and implements roles and preserve the local established field. [Typed and clause sites](../../lib/tests/l1/resolution_rust.rs#L1825) | None |
| R12-F1.5 | Incoming refs, callers, callees, and complete index | verified fixed | Both incoming projections have no resolved row, the outgoing call keeps its written path without a package ID, and the complete index agrees on the site and owner. [Refs and index](../../cli/tests/symbols/refs.rs#L5481) | None |
| R12-F1.6 | Pinned disagreement and surviving current binding | verified fixed | Both source orders retain one limited call, with no dangling result or relay. [Pinned ambiguity](../../lib/tests/l1/resolution_rust.rs#L1786) | None |
| R12-F1.7 | Disabled, cold, and warm cache in both orders | verified fixed | The uncached result is checked for the exact call, tier, limit, span, distance and dangling flag before both cached reports are compared. [Cache comparison](../../cli/tests/changed/blast_radius.rs#L1666) | None |
| R12-F1.8 | One mount, agreeing anchored paths, and two distinct crates | verified fixed | The first two resolve and reach the relay. The library/build-script contrast stays limited. [Positive controls](../../lib/tests/l1/resolution_rust.rs#L1728) · [Cross-crate control](../../lib/tests/l1/resolution_rust.rs#L1751) | None |
| R12-F1.9 | Two explicit paths into the shared source | verified fixed | Both exact caller paths reach the one authored declaration in both orders. [Explicit paths](../../lib/tests/l1/resolution_rust.rs#L1769) | None |
| R12-F1.10 | Shared inherent impl indexed for both parent types | verified fixed | Both dot calls and both qualified calls are proven at their written sites in each order. [Impl owners](../../lib/tests/l1/resolution_rust.rs#L1798) | None |
| R12-F1.11 | Surviving dereference replacement | verified fixed | The typed field and method have limited evidence without a dangling result or relay in either order. [Dereference fallback](../../lib/tests/l1/resolution_rust.rs#L1866) | None |
| R12-F1.12 | Recursive external branch and independent sibling | verified fixed | Exact assertions limit both cycle directions and preserve the resolved sibling. [Cycle case](../../lib/tests/l1/resolution_rust.rs#L1901) | None |
| R12-F1.13 | Nested module routes, type identity, and enum variants | verified fixed | Nested sites see their own contexts. The conflicting globs stay limited, while both explicit variant paths resolve. [Nested routes](../../lib/tests/l1/resolution_rust.rs#L2009) · [Enum variants](../../lib/tests/l1/resolution_rust.rs#L2090) | None |
| R12-F1.14 | Agreement across forwarding routes and alternate-source recovery | verified fixed | Display evidence keeps the same route under both orders. Unrelated recovery preserves proof and a damaged alternate forwarder removes it. [Forwarding case](../../lib/tests/l1/resolution_rust.rs#L2059) | None |
| R12-F1.15 | Mixed known binding and absence | verified fixed | Both orders exclude an unrelated live target and keep the relevant historical use limited. [Mixed bindings](../../lib/tests/l1/resolution_rust.rs#L2035) | None |
| R12-F1.16 | Expansion budget | verified fixed | Exceeding the allowance gives a single limited authored call. [Budget case](../../lib/tests/l1/resolution_rust.rs#L2111) | None |
| R12-F1.17 | Surviving outside binding and pinned competitors | verified fixed | In both orders the two historical targets each retain one limited site. The unrelated removal is excluded. [Historical outside binding](../../lib/tests/l1/resolution_rust.rs#L2127) | None |
| R12-F1.18 | Independent Cargo target selection and pinned source availability | verified fixed | Manifest-selected targets, an unavailable explicit root, build scripts and the live/pinned selection matrix passed with their exact call assertions. [Unavailable root](../../lib/tests/l1/resolution_rust.rs#L1307) · [Pinned target selection](../../lib/tests/l1/resolution_rust.rs#L1381) · [Build selection](../../lib/tests/l1/resolution_rust.rs#L1517) | None |
| R12-F1.19 | Trait defaults behind a recursive placement | verified fixed | Dot, qualified and binary calls stay limited without a relay. Removing the cycle restores the three dangling sites and the relay. [Cycle and trait defaults](../../lib/tests/l1/resolution_rust.rs#L1921) | None |
| R12-F1.20 | Trait defaults behind competing conventional files | verified fixed | Both exact sites remain limited. Removing the competing impl file restores both dangling sites. [Competing files](../../lib/tests/l1/resolution_rust.rs#L1984) | None |
| R12-F1.21 | Field access and an authored dereference behind a cycle | verified fixed | Only the field read stays limited. The unrelated initializer is excluded. Removing the cycle restores the true dangling read. [Cycle and field fallback](../../lib/tests/l1/resolution_rust.rs#L1956) | None |
| **R12-F2** CLI help describes outdated reference scope and evidence | All five ledger instances below | **verified fixed** | The generated help matches the current package evidence and CLI directions. All four focused help tests and the behavior controls passed. | None |
| R12-F2.1 | Root listing and short refs help | verified fixed | Both help entries identify one declaration and include file-local and proven package references. [Short help assertions](../../cli/tests/changed/parser.rs#L209) | None |
| R12-F2.2 | Long refs help and help subcommand | verified fixed | Both variants explain established and proven package references and both call directions. Cross-file report tests demonstrate the advertised proof. [Long help assertions](../../cli/tests/changed/parser.rs#L217) · [Incoming proof](../../cli/tests/symbols/refs.rs#L469) | None |
| R12-F2.3 | Blast-radius evidence tiers and dangling help | verified fixed | Long help includes all three tiers and requires both the base binding and current absence for dangling. The JSON fixture demonstrates the marker and traversal. [Blast-radius help](../../cli/tests/changed/parser.rs#L239) · [JSON behavior](../../cli/tests/changed/blast_radius.rs#L337) | None |
| R12-F2.4 | Neighboring summaries, declaration selectors and guide | verified fixed | Short help names package scope. The four declaration commands distinguish changed declarations from changed files. The canonical examples describe the same package search. [Selector help](../../cli/tests/changed/parser.rs#L173) · [Short blast-radius help](../../cli/tests/changed/parser.rs#L231) · [CLI guide](../../docs/cli.md) | None |
| R12-F2.5 | Direction options and uncertain or external calls | verified fixed | Help describes callers and callees separately. The callee test checks a proven target and a written external call with no package target. [Direction help](../../cli/tests/changed/parser.rs#L217) · [Callee behavior](../../cli/tests/symbols/refs.rs#L532) | None |

## Unblocked Findings

### R13-F1 (high) — Rust inline module paths can give callers to the wrong source file

**Authority — spec, Import resolution and Dependents, and plan, rule 24.**
The spec supports Rust's module tree and `#[path]`, and requires a unique
binding before following a proven dependency. The plan explicitly requires
honoring file modules, inline modules, and literal paths while preserving
limits for conditional routes. The defect class is using a conventional
module directory after source code has redirected it. [Import resolution](spec.md#import-resolution) ·
[Dependents](spec.md#dependents) · [Resolver rules](plan.md#necessary-rules)

The Tree Hugger library's [module graph builder](../../lib/src/package/references/rust/crates.rs#L372)
always appends the inline module's name to find its child files. The
[attribute reader](../../lib/src/package/references/rust/facts.rs#L330)
already supplies the written path and whether it is conditional. The builder
uses these facts for external module declarations. The inline branch leaves
them unused.

To reproduce, adapt the existing authored-mount fixture. In an edition 2021
Cargo package, pin these files and edit both `pick` bodies. The old
conventional child can remain on disk during a module-directory move.

```rust
// src/lib.rs
#[path = "wiring"]
pub mod scope { pub mod inner; }
pub mod entry;

// src/wiring/inner.rs
pub fn pick() -> u8 { 8 }

// src/scope/inner.rs
pub fn pick() -> u8 { 7 }

// src/entry.rs
use crate::scope::inner::pick as chosen;
pub fn direct() -> u8 { crate::scope::inner::pick() }
pub fn alias() -> u8 { chosen() }
pub fn relay() -> u8 { direct() + alias() }
```

`cargo check --offline` succeeds before and after both edits.
`hug blast-radius --json --no-cache --depth 2 pick` reports `direct` and
`alias` as resolved at distance one and `relay` at distance two for
`src/scope/inner.rs`. The selected child at `src/wiring/inner.rs` has no
dependents. Removing the stale `pick` also produces two dangling results
even though the edited package still compiles. This can send a developer
to investigate a file the crate never loads.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R13-F1.1 | Inline directory choice and conventional child lookup | Use the root fixture above. Repeat from `src/host.rs` and with a nested inline parent and `inner/mod.rs`. All three compile. | The graph loads the conventional child in every case. The actual child has no proven caller. | Select the child Rust loads, including the enclosing directory rules for a crate root, a regular module file, and a nested inline parent. |
| R13-F1.2 | Authored path on a child and relative lookup back to its parent | In `src/host.rs`, give the inline parent `#[path = "wiring"]` and the child `#[path = "implementation.rs"]`. Put the real child in `src/wiring/` and make its `back` call `super::sentinel()`. | Cargo checks the real child. The report targets `src/host/scope/implementation.rs` for outside calls and limits `back` as `module_not_in_tree`. | Honor the parent's directory when loading the child and retain the child's authored position for `super` lookup. |
| R13-F1.3 | Conditional or unsupported inline redirection | Use `#[cfg_attr(feature = "alt", path = "wiring")]`, with callers inside and outside the inline parent. Also try a raw string literal for the fixed path. | The conditional case compiles with either Cargo feature setting. The CLI proves the conventional source even for the inside call. The raw literal also proves the conventional source although Cargo uses `wiring`. | Limit conditional or unmodeled child paths. A literal the resolver can interpret should reach the selected path. |
| R13-F1.4 | Conventional inline, out-of-line literal, and out-of-line conditional controls | Remove the inline attribute, move the attribute to an out-of-line declaration, or make the out-of-line path conditional with the two child files present. | The conventional and literal out-of-line cases prove the correct child. The conditional external route reports `conditional_declaration` for both candidates. | Preserve these results. |
| R13-F1.5 | Direct paths, named aliases, globs, forwarding and macro paths | Extend the root fixture with `use crate::scope::inner::*`, a facade that re-exports `pick as forwarded`, and `std::dbg!(crate::scope::inner::pick())`. | All these evidence sites follow the stale child. The macro retains its written usage. | Resolve each form to the selected child's declaration and retain its written spelling and role. |
| R13-F1.6 | Declared receiver and trait clause | Give each child its own `Value { datum }` and `Shape`. Use the glob to type `v.datum` and write `impl Shape for Wrapper {}`. Edit both declaration pairs and confirm Cargo still checks. | The field read and the authored `implements` site go to the stale field and trait. The false trait edge reaches a second step. | Credit the field and trait from the selected child only. |
| R13-F1.7 | Incoming refs, callers, and outgoing callees | Ask for refs and callers of each child's `pick`, then the callees of `src/entry.rs#direct`. | The wrong child receives the proven callers. The outgoing target ID names the wrong child. The actual child's proven group is empty. | Both directions use the selected child's ID and keep the exact call sites. |
| R13-F1.8 | Pinned lookup, surviving targets, and depth | Remove only the stale `pick` and rerun against the pin. In a separate copy change the attribute so the former stale child becomes the selected one, and remove the old selected file. | The first package still compiles but reports two dangling sites and a relay for the stale removal. The path switch retains a current replacement and yields no dangling row. | Exclude the stale removal on historical identity and keep the surviving-binding control. |
| R13-F1.9 | Cache and file-local projection | Compare disabled, cold and warm reports. Inspect the complete index of `src/entry.rs` for the direct path. | All cache modes repeat the wrong package proof. The complete index keeps the authored qualifier with no target ID. | All cache modes report the selected declaration. Preserve the file-local occurrence contract. |

Use Rust's inline directory rule in the module graph before publishing child
paths, and carry the existing path limit for an unmodeled or conditional
redirect. Keep the inline namespace itself available where its own declarations
are definite. This stays within the existing authored-module model and applies
to both current and pinned inventories. Add public-result assertions for the
selected and stale files, including the false-dangling reproduction.

### R13-F2 (high) — Rust module-level feature gates disappear during member lookup

**Authority — spec, Member access, Import resolution, and Dependents.**
A written receiver only proves a binding that is unique under the language's
lookup rules. Where conditional declarations make the binding ambiguous,
the report must give a limitation. Traversal and historical dangling proofs
require proven edges. The defect class is dropping inherited conditionality
before a member can displace a viable fallback. [Member access](spec.md#member-access) ·
[Import resolution](spec.md#import-resolution) · [Dependents](spec.md#dependents)

The Tree Hugger library's [module graph builder](../../lib/src/package/references/rust/crates.rs#L355)
records the condition on the named child edge. Its
[impl index](../../lib/src/package/references/rust.rs#L251) reads the module's
impls directly. It uses attributes on the impl and member but has no
conditional availability on the impl's placement. The
[member availability check](../../lib/src/package/references/rust/lookup.rs#L680)
can therefore return a definite inherent candidate and let it defeat a
viable trait method or constructor. The same decision affects a later field
read when the constructor is used to establish the receiver's type.

Use an edition 2021 package with `[features]` and `alt = []`. In `src/lib.rs`,
write `pub mod entry;`, `#[cfg(feature = "alt")] mod gated;`, and
`pub struct Value;`. In the same file define and implement the trait
`Fallback` for `Value`, with `fn pick(&self) -> u8 { 1 }` in its impl.
In `src/gated.rs`, write an inherent `impl crate::Value` with
`pub fn pick(&self) -> u8 { 2 }`. In `src/entry.rs` import
`crate::{Fallback, Value}`, call `v.pick()` and `Value::pick(v)`
from separate functions with `v: &Value`, and call both from `relay`.
Both feature configurations build. The binary probe returns 1 by default and
2 with `--features alt`. Edit the gated method and run
`hug blast-radius --json --no-cache --depth 2 --file src/gated.rs pick`.
The report proves both callers and follows the relay. The source supports
two possible bindings.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R13-F2.1 | Module graph and direct inherent impl placement | Run the fixture with a gated external module, a gated inline ancestor of an external child, and `cfg_attr(not(feature = "alt"), cfg(any()))` on the module. Cargo checks both configurations of each. | The gated member is proven and both calls reach the relay in all three shapes. | Carry the gate from each placement to member lookup, including through a descendant module. |
| R13-F2.2 | Dot and qualified selection, including `self` and the library's binary consumer | Add an ungated impl in `entry` calling `self.pick() + Self::pick(self)`. Add a binary that imports the library's type and trait and calls `Value::pick`. | Both self forms and the binary's qualified call have the gated method as a proven target. | Retain the site and limit the proof when the feature can change which declaration is called. |
| R13-F2.3 | Constructor target, return type, and downstream field read | Give `Value` and `Alternate` a `datum` field. The gated inherent `Value::make` returns `Self`, the trait fallback returns `Alternate`. A caller reads `let v = Value::make(); v.datum`. | The CLI proves the gated constructor, then uses its return type to prove the `Value::datum` read and traverse to callers of the reading function. The binary probe reads the alternate value by default. | Keep the constructor and its dependent field read limited when the winning binding changes the receiver. An explicitly written `Self` initializer inside the gated constructor can keep its own field evidence. |
| R13-F2.4 | Incoming refs, callers and outgoing target | Select the gated method by its file-qualified name `src/gated.rs#Value::pick` and inspect the callee of the dot caller and the two self forms. | Both incoming modes publish proven caller rows. Outgoing reports give the gated method's record ID. | Incoming proof and outgoing target IDs must reflect the same conditional member decision as blast radius. |
| R13-F2.5 | Pinned proof, live replacement, and depth | Remove the gated method, keeping the trait fallback. Then remove both members with the same caller text to test a current miss. | The fallback suppresses the old method in the first report. With both gone, the incorrectly definite pinned binding produces two dangling sites for the gated removal and reaches the relay. | A surviving fallback rules out dangling. A current miss still requires a unique pinned binding before marking dangling or expanding the caller. |
| R13-F2.6 | Unconditional and directly gated impl controls | Move the feature attribute from the module to the impl. In a second control remove the gate entirely. | An impl-level gate keeps the competing calls and constructor-result field read limited. The ungated module keeps its legitimate resolved sites and relay. | Preserve both outcomes when the module and impl checks are combined. |
| R13-F2.7 | Authored trait-member alternatives, defaults, and dereference | Gate a trait impl whose by-value receiver can beat an inherent borrow. Change a package trait default or use an authored standard trait as a possible fallback. Remove a field with a gated `Deref` replacement. | The authored trait control limits the dot call, and qualified lookup still proves the definite inherent member. The package and standard default checks contribute uncertainty only. The field stays limited after removal. | Preserve availability in member selection and keep the existing conservative fallback behavior. [Trait default predicate](../../lib/src/package/references/rust/lookup.rs#L740) · [Standard trait predicate](../../lib/src/package/references/rust.rs#L405) · [Field fallback](../../lib/src/package/references/rust/members.rs#L856) |
| R13-F2.8 | Multiple impl placements | Mount the same impl twice under complementary feature conditions. Both configurations compile and use the same authored member. | Both dot and qualified calls resolve to that authored member. | Keep one authored member identity. A conservative limit is sufficient when the resolver cannot establish availability. |

Carry a placement's conditional availability into the existing impl candidate
check, combining it with the impl and member's own flags before precedence is
applied. Use the existing conditional-result semantics and preserve a definite
alternative when the authored evidence establishes one. Tests should cover the
shared selection path for methods and constructors, the field that consumes a
constructor result, and the pinned/base and current outcomes. Evaluating Cargo
features or changing the report format would add more work than the defect
requires.

## Blocked Findings

None. Both repairs fit the existing resolution and report contract.

## Recurrence

- **R13-F1** is a newly found sibling of Review 12's **R12-F1**, where the
  Rust graph omitted an authored placement before lookup compared its
  bindings. Review 11's **R11-F1** checked Cargo's selected root and one
  authored route into a suppressed root. Review 12 checked repeated external
  mounts, a conventional nested child, and inline namespace identity. Its
  sweep missed an inline attribute that changes the directory of a child,
  including the conditional redirect. The new sweep follows the resulting
  file choice into imports, relations, member uses, both report directions,
  historical settlement, and traversal. [Review 11](review-11.md#unblocked-findings) ·
  [Review 12](review-12.md#unblocked-findings)
- **R13-F2** is a newly found sibling of Review 8's **R8-F1.14**, where a
  gated immediate method hid a surviving trait method. That repair swept
  attributes on methods and derives, and Review 6's **R6-F2** swept gated
  import precedence. Their checks missed a gate on the module that loads the
  impl. The new sweep starts at module availability and follows it into
  member precedence, constructor-based receiver selection, refs, and the
  pinned decision that can make a use dangling. [Review 6](review-6.md#unblocked-findings) ·
  [Review 8](review-8.md#unblocked-findings)

The recorded repairs still pass. The new cases use ordinary authored Rust
modules and feature flags, with successful Cargo checks for the affected
configurations. Each repair can reuse an existing limit or selection rule.

## Verification

| User-visible requirement | Strongest relevant evidence |
| --- | --- |
| Git bases, checkout ownership, and reads | Level 1 scratch repositories exercise head, upstream, default and explicit refs, divergent histories, unborn and linked checkouts, exact and edited moves, staged edits reverted on disk, and no report after a Git failure. Counters check no base source reads for file-only selection and no base inventory without searched removals. [Base cases](../../cli/tests/changed/bases.rs) · [Ownership](../../cli/tests/changed/ownership.rs) · [Read counters](../../lib/tests/l1/blast_radius_reads.rs) · [Sniff committed-tree API](../../../sniff/lib/tests/l1/committed_tree.rs) |
| Symbol matching and change attribution | Level 1 covers conditional twins, trait-impl matching, method-only and field or variant signature changes, independent and combined classes, significant literals and indentation, formatting-only edits without dependents, and recovered syntax. [Change comparison](../../lib/tests/l1/change_compare.rs) · [Blast-radius CLI](../../cli/tests/changed/blast_radius.rs) |
| Declaration filters, output, and status | Level 1 covers nested and local selection, contextual parents, incompatible flags, complete indexes, JSON, JSON Lines, counts, ordering, empty reports and partial errors. The CLI help tests exercise the advertised scope and tiers. [Declaration selection](../../cli/tests/changed/selection.rs) · [Parser and help](../../cli/tests/changed/parser.rs) · [Blast-radius CLI](../../cli/tests/changed/blast_radius.rs) |
| Package evidence and traversal | Level 1 covers named, aliased and forwarded imports, shadows, historical deletions and moves, removed forwarders, replacements, new modules, written receivers, five- and six-file thresholds, tests outside a seed filter, and traversal through a cycle. Compiler-checked and CLI probes identified the proof failures in R13-F1 and R13-F2. [Rust](../../lib/tests/l1/resolution_rust.rs) · [ECMAScript](../../lib/tests/l1/resolution_ecma.rs) · [Python](../../lib/tests/l1/resolution_python.rs) · [Depth](../../lib/tests/l1/blast_depth.rs) · [Second-pass language cases](../../docs/references/language-support.md) |
| SQLite parity, reuse, and maintenance | Level 1 covers disabled, cold, warm, unavailable and foreign stores, fresh path inventories, changes to configuration with unchanged source, concurrent writes, path and ID rebinding, section narrowing and widening, repair, collection, and legacy JSON isolation. [Store suite](../../lib/tests/l1/cache_store.rs) · [Repair](../../lib/tests/l1/cache_index_repair.rs) · [Selective reads](../../lib/tests/l1/cache_read_set.rs) |
| Styled blast-radius and refs listings | Level 2 covers display groups, spans, coverage, styling, and the terminal backends' available capture features. Blast radius and refs both executed in background tmux panes in this run. The registered Kitty and WezTerm cases used availability gates. The commands have no keyboard behavior that requires Level 3. [Terminal scenarios](../../cli/tests/level2_declarations.rs#L1014) |

- Linux `just test` in `tree-hugger/` ran 7,084 Level 1 tests. All
  passed with zero skips and zero tests at or above five seconds. The
  longest took 1.869 seconds.
- Linux `just test sniff` ran 3,879 Level 1 tests. All passed with zero
  tests at or above five seconds. The longest took 3.143 seconds and the tier
  filter excluded 33 entries.
- `just lint` passed for both Tree Hugger packages. `just check-tier-coverage
  tree-hugger` reported no stranded tests.
- `BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2` selected 37 entries
  and recorded 12 actual tmux executions with zero failures.
- The latest repair changes Rust source module routing and CLI help. The
  Cargo, Node, TypeScript and JavaScript, Go, Swift, and SQLite loader checks
  passed in Level 1. The existing input robustness matrices still apply.
  [Manifest loader cases](../../lib/tests/l1/manifest_loaders.rs) ·
  [TypeScript loader cases](../../lib/tests/l1/tsconfig_loader.rs) ·
  [Prior review's loader matrix](review-12.md#input-robustness-matrix)

The Review 12 completion report now describes the module placements verified
by its fixtures. The dated correction records the contradictory inline-path
result from Cargo and the built CLI. [Implementation log](log.md#2026-11-28-review-13-correction)
