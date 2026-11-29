---
$schema: feature-review.yaml
ready: false
findings:
  - "R6-F1 (high): Nested imports can attribute references to the wrong declaration"
  - "R6-F2 (high): Conditional imports can hide a viable fallback and produce a false proof"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-28T01:11:40-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-6.md
previous: 2026-11-26-blast-radius/review-5.md
log: /home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md
implemented_by: codex/gpt-6.2-sol
next: 2026-11-26-blast-radius/review-7.md
---

# Blast Radius Review 6

**Production readiness is false.** Both Review 5 findings pass their recorded
checks. Two new findings can report dependencies on Rust declarations the
caller never used, including dangling references in code that still compiles.
Scala also loses proven references when there are equally ranked imports at
different nesting levels. Both repairs fit the existing spec.

## Previous Finding Verification

I checked the child rows against the named public-result assertions, reran the
complete Tree Hugger Level 1 suite, and checked the scope and projection paths
that those tests exercise. Earlier reviews have no open findings or human
rulings. [Review 5](review-5.md) · [Review 5 repair ledger](log.md#finding-ledger-4)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R5-F1** Rust member lookup mistakes a generic parameter for a concrete type | R5-F1.1–.9, .6a–.6b, .8a–.8c, .10–.19, .D1–.D2 | **verified fixed** | Constructor results and qualifiers, annotations, pointers, chained fields and both `Self` forms keep generic members limited. The blanket-impl test resolves the one concrete member. The removal fixture asserts the exact limited read and write in every cache mode, and the depth fixture excludes `relay`. Incoming refs and callers keep the concrete rows, while callees distinguishes a proven constructor from a generic qualifier. The raw-name, separate value namespace, closer named import, pinned constructor and field imports, standard wrapper and literal/pattern controls pass. The C#, Java, Go, Swift and Scala receiver tests exercise each escaped binding, nearer declaration and value-parameter case in the ledger. [Rust receiver fixtures](../../lib/tests/l1/resolution_rust_self_types.rs#L173) · [CLI projections](../../cli/tests/symbols/refs.rs#L4531) · [Language support](../../docs/references/language-support.md) | R6-F1 covers competing imports at different nesting levels. R6-F2 covers an import whose availability changes the winning candidate. |
| **R5-F2** Rust impl evidence reuses a type summary in place of the written clause | R5-F2.1–.17 and .2a–.2c | **verified fixed** | Aliased and block-local impls have one written terminal and the right local owner. The instantiation tests assert the individual arguments and spans with caching disabled, cold and warm, and in JSON, JSONL, plain and incoming refs. Generic, alias and negative impl controls preserve their distinct owners or usages. Detached, off-tree, malformed-manifest and historical removal fixtures preserve the authored relation and its coverage. The block-only alias reaches candidate search in all cache modes. Same-file refs retains complete text and excludes the clauses from callers. The Rust and TypeScript supertrait/base controls, C++ namespace control, raw and Unicode cases, and public symbol summary tests pass. The changed guides describe these verified cases. [Impl and historical fixtures](../../lib/tests/l1/resolution_rust_self_types.rs#L427) · [CLI blast radius](../../cli/tests/changed/blast_radius.rs#L1521) · [Same-file refs](../../cli/tests/symbols/refs.rs#L4607) · [Impl guide](../../docs/type-relations/rust-impls.md) | R6-F1 shows that a different, competing import can supply the wrong trait or self-type owner even when the clause text and span are correct. |

## Unblocked Findings

### R6-F1 (high) — Nested imports can attribute references to the wrong declaration

**Authority — spec, Import resolution and Acceptance and verification.** Rust
glob propagation must “apply lexical shadowing, visibility, and namespace
rules” before proving a unique binding. The acceptance checks require typed
field reads, literals and patterns, and a surviving replacement that rules
out a dangling match. This class of defect ranks imports without accounting
for the scope that introduced them. The Tree Hugger library's [Rust
scope lookup](../../lib/src/package/references/rust/lookup.rs#L260) collects all
visible block imports together. An outer named import wins before the inner
glob is considered, and two named imports at different levels become
ambiguous. The [Scala lookup](../../lib/src/package/references/scala.rs#L218)
similarly combines equally ranked imports from different scopes.

Start from the [Rust receiver fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L173).
Give `outer` and `inner` their own `Kid`, each with a field `x`, a method
`area`, a `make() -> Self` constructor and a trait `Shape`. Use `u8` in
`outer` and `u16` in `inner`. The following caller compiles with `rustc`.
The return type, field assignment and constructor call make the selected
type observable. Edit and then remove members of `outer::Kid` while retaining
the type and both imported names, and run
`hug blast-radius --no-cache --depth 2 --json area x make Shape`.

```rust
pub fn run() -> u16 {
    use crate::outer::{Kid, Shape};
    {
        use crate::inner::*;
        let mut typed: Kid = Kid { x: 1 };
        let made = Kid::make();
        let Kid { x } = made;
        typed.x = x;
        struct Holder;
        impl Shape for Holder {}
        let _ = Holder;
        typed.area() + typed.x + made.area() + made.x
    }
}

pub fn relay() { let _ = run(); }
```

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R6-F1.1 | Rust lookup of named and glob imports | Use an inner glob, then replace it with an inner named import of both names. | The glob version proves the outer declaration. The named version reports `ambiguous_binding` for the annotated type, `Kid::make` and the impl trait. Both variants compile. | Select the inner binding in both variants. |
| R6-F1.2 | Rust annotations, constructor qualifier, literal, pattern and field access | Use the example's typed local, literal, pattern, read and write, and the receiver from `Kid::make()`. Repeat with `std::boxed::Box<Kid>`. | The reported field sites and both kinds of receiver calls bind to the outer type. The explicit standard pointer also exposes the wrong type. | Bind these sites to the inner type. Keep the standard pointer's own identity check. |
| R6-F1.3 | Rust impl lookup of `self` and `Self::` | In the inner block, implement a local `Probe` trait for `Kid`, with `self.area() + Self::area(self) + self.x` returning `u16`. | Both call forms and the field resolve against the outer `Kid`. | All three sites use the inner `Kid` selected in the header. |
| R6-F1.4 | Rust relation target and self-type owner | In the example change the outer trait's docs. Then use a module-level trait import, an outer block alias `use self::Local as Pick`, and an inner glob that imports its own `Pick`. | The example gives the outer trait an `implements` site. The alias variant reaches the inner trait but assigns the site to the unrelated local `Local` in both reports. | Bind the example clause to the inner trait. In the alias variant, keep the site ownerless because the self type belongs to another file. |
| R6-F1.5 | Incoming refs, callers and outgoing callees | Use the inner-glob variant and ask for `refs area`, `refs area --callers`, `refs Shape`, and `refs run --callees`. | Incoming rows and callers prove the outer method, the relation gives the outer trait a usage, and outgoing rows point to the outer constructor and methods. The alternate owner in .4 reaches incoming refs as well. | All proven targets and owners agree with the inner imports. Callers still excludes impl usage. |
| R6-F1.6 | Pinned base, dangling, and depth | Remove `x`, `area` and `make` from the outer type. Keep `Kid` and `Shape` importable. Compile the edited crate again. | The report marks the literal, pattern, typed read and write, typed call and constructor call dangling. Some inferred-from-constructor sites remain limited. The false edges lead to `relay` at distance two. The edited crate compiles. | The surviving inner bindings exclude the removed declarations and end those depth paths. |
| R6-F1.7 | Rust scope and namespace controls | Put the named and wildcard imports in the same inner block, or use an explicit `crate::inner::Kid` path. Then put a local function named `Kid` in the inner block above the annotated local, or import a function of that name. | Same-block precedence, qualified paths, and the value-only import produce the right results. The local function blocks the unqualified type proofs with `unmodeled_scope_rule`, although the crate compiles using the outer type. | Preserve the proven controls. Search the type namespace past a value-only local declaration. |
| R6-F1.8 | Rust type facts read at indexed declarations | Run the pinned constructor-return and field-chain controls. Try the field chain through a type declared inside a function block. | Indexed declarations preserve their module scope, and historical annotations use their pinned imports. The block-local chain stops at `unmodeled_scope_rule`, before proving a declaring field. The impl-member index visits module-level impls. | Preserve the pinned declaration controls and the existing limit on unmodeled block-local declarations. |
| R6-F1.9 | Scala wildcard and named imports, typed receivers, constructor and report consumers | Put `import demo.outer.Kid` at the file level and `import demo.inner.Kid` inside the method in a copy of the Scala receiver fixture. Try two wildcard imports and then an outer named import with an inner wildcard. Both types have a field `x` and a final `area()`. | Equal-rank imports in different scopes make incoming references limited and leave the outgoing constructor and method without a target. The mixed-rank control resolves the outer constructor and method. | Choose the closer import at equal precedence. An outer explicit import still wins over an inner wildcard under Scala's rule. [Scala 3 name resolution](https://www.scala-lang.org/files/archive/spec/3.4/02-identifiers-names-and-scopes.html) |
| R6-F1.10 | Related scope readers | Check the Java and C# nested-type versus generic fixtures, Go and Swift typed-parameter lookups, and the C++ block-using path. | Java and C# check the closer nominal declaration before the outer parameter. Go and Swift imports stay file-scoped. C++ explicitly limits block-scope `using`. Static ECMAScript imports stay at module scope, and the Python adapter gates calls through the selected lexical occurrence rather than Rust's block import table. | Keep those existing rules. |

Resolve Rust block candidates from the use outward. Within one scope,
apply the existing explicit-over-glob rule in the namespace being queried.
For Scala, keep the language's import precedence and use nesting to choose
among imports of the same precedence. Reuse the result for receiver types,
impl paths, and the current and base searches. The reproduction needs no
inference or new wire fields. [Rust typed receiver paths](../../lib/src/package/references/rust/members.rs#L282) ·
[Rust impl ownership](../../lib/src/package/references/search.rs#L896) ·
[Scala import ranges](../../lib/src/package/references/scala/facts.rs#L150) ·
[Current and base proof decisions](../../lib/src/package/references/search.rs#L499)

### R6-F2 (high) — Conditional imports can hide a viable fallback and produce a false proof

**Authority — spec, Import resolution and Dependents.** “Where target
selection or conditional declarations make a binding ambiguous, give a
limitation.” A surviving replacement rules out a dangling result. The
defect class is discarding a viable alternative before checking whether
the route that would hide it is conditional. The Tree Hugger library's
[block lookup](../../lib/src/package/references/rust/lookup.rs#L260) drops
the captured condition for both named and wildcard imports and stops before
an outer fallback. The [module lookup](../../lib/src/package/references/rust/lookup.rs#L160)
keeps the condition but lets a gated named import discard an ungated glob
at the same level.

Use the same two-module fixture, with an unconditional import from
`outer` and a gated import from `inner`, and let `run` return `u8`. Put
`#[cfg(any())]` on the gated import for a deterministic reproduction.
A feature- or platform-gated import with an unconditional fallback reaches
the same lookup. Change `inner::Kid::area` and `x` and the docs of
`inner::Shape`. Then remove the inner members while keeping the type and
trait. Both revisions compile. Check the same reports as above.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R6-F2.1 | Rust named and wildcard imports in a block | Put either gated import in the inner block and the unconditional named import at module level. | Both variants prove the unusable inner path. The direct constructor call, typed and constructor-result methods, and field reads, write, literal and pattern point inward. | A competing outer path keeps the result limited unless the winning target is proven. |
| R6-F2.2 | Module and block import precedence | In one scope pair a gated named import of `inner::{Kid, Shape}` with an unconditional `outer::*`. Repeat at both module and block level. Then reverse which route is gated. | The gated named import hides the valid wildcard in both locations. In the reversed control, the unconditional named import keeps the correct targets. | Retain the wildcard alternative while the named import is conditional. Preserve the reversed control. |
| R6-F2.3 | Rust impl header and owner | Use the gated trait name in `impl Shape for Holder`. Use the gated self-type name in `impl Probe for Kid`, with `self.area()`, `Self::area(self)` and `self.x` inside. For ownership, put `use self::Local as Pick` at module scope and give the gated glob its own `Pick`. | The trait clause proves the gated trait. The two calls and field prove members of the gated self type. The clause for `Pick` loses its local owner because the resolver selects the gated cross-file declaration. | Keep the authored clause and terminal, and withhold a proven relation or self-type ownership while the two routes compete. An independently qualified trait can still be proven. |
| R6-F2.4 | Incoming refs, callers and outgoing callees | Select the inner method, trait and constructor, and ask for the caller's callees. | Proved incoming and callers rows include `run`. The trait has a proved incoming usage. Outgoing callees points straight to the gated constructor and methods. | Withhold those proved rows and target annotations under the same limit as blast radius. |
| R6-F2.5 | Pinned base removal and depth | Remove the inner members under the gated glob and retain the usable outer fallback. | The report claims dangling field, method and constructor references, then follows them to `relay`. The edited crate still compiles. | Neither side can prove a dangling link to the inner members. No second-step row follows those limited uses. |
| R6-F2.6 | Existing ambiguity and independent routes | Run the module-level conditional-twin fixture and test an unconditional named import beside a gated wildcard. | The twin fixture emits `conditional_declaration`. The named-over-wildcard control proves the unconditional route in both module and block lookup. | Keep both results. A single conditional declaration with no viable alternative retains the existing policy. |
| R6-F2.7 | Other conditional-import readers | Check Swift and C# import lookup, C++ `using`, Python named and wildcard lookup, and ECMAScript and Scala's recorded conditional forwarding. | Those readers guard a conditional hit before returning it as proven. Go compares build-constrained declarations and does not gate individual import statements. Java has no analogous source directive. | Keep those safeguards. [Swift imports](../../lib/src/package/references/swift.rs#L475) · [C# imports](../../lib/src/package/references/csharp.rs#L360) · [C++ using](../../lib/src/package/references/cpp.rs#L189) · [Python imports](../../lib/src/package/references/python.rs#L424) |

Carry the existing condition flag through named, wildcard, and qualified
paths until lookup has checked the alternatives that matter. An unconditional
binding can still hide a lower-priority route where the language guarantees
that choice. This repair can use the existing conditional-declaration limit
without evaluating Cargo features or target configurations.
[Rust import facts](../../lib/src/package/references/rust/facts.rs#L551) ·
[Rust glob and qualified-path lookup](../../lib/src/package/references/rust/lookup.rs#L228) ·
[Proof classification](../../lib/src/package/references/rust.rs#L278) ·
[Conditional twin control](../../lib/tests/l1/resolution_rust.rs#L335)

## Blocked Findings

None.

## Recurrence

- **R6-F1** is a newly found sibling of **R5-F1**, the generic-binding and
  declared-receiver finding, and **R5-F2**, the impl-clause owner finding.
  Their fixes correctly handle the tested generic bindings, individual
  clause spans, and a single closer import. The earlier sweep missed
  simultaneous imports at different block depths, including an imported
  self type whose identity controls ownership. The Scala repair checked
  method type parameters and term names, leaving competing import scopes
  out of its sweep. This case is high because the spec names lexical
  shadowing, glob binding, typed fields and surviving replacements.
  [Review 5](review-5.md#recurrence)
- **R6-F2** is a newly found sibling of **R4-F1**, the finding about
  overlooking alternatives when proving a binding, and **R5-F1**, where
  a path chosen without its lexical context reaches several typed
  consumers. Review 4 checked incomplete and recovered source routes.
  Review 5 checked parameter and import scopes. Neither swept gated routes
  that can lose to another viable candidate. The existing decision on a
  lone conditional declaration stands. [Review 4](review-4.md#recurrence) ·
  [Review 5](review-5.md#recurrence) · [Recorded policy](review-1.md#implementation-decisions-informational)

## Verification and Input Robustness

| User-visible requirement | Verification level and result |
| --- | --- |
| Git base selection, path ownership, EOLs and file-only reads | Level 1 covers all four base forms, missing refs, unborn and linked checkouts, staged edits restored on disk, moves, conversion, and the no-historical-read counter. Sniff's Git implementation is unchanged in this cycle. [Base cases](../../cli/tests/changed/bases.rs) · [Earlier Sniff verification](review-3.md#verification-and-input-robustness) |
| Change matching, attribution, filtering and output | Level 1 library and CLI cases check the change classes, local and member attribution, context parents, empty and partial reports, output formats, ordering, argument conflicts, and exit status. [Comparison cases](../../lib/tests/l1/change_compare.rs) · [CLI cases](../../cli/tests/changed/blast_radius.rs) |
| Reference proof, coverage, and dependency depth | Level 1 checks package boundaries, cross-file callers and callees, alias and replacement routes, five- and six-file thresholds, ownerless sites, depth through cycles, and limited dispatch. The direct CLI runs identify the additional missing scope and condition cases above. [Depth cases](../../lib/tests/l1/blast_depth.rs) · [Refs cases](../../cli/tests/symbols/refs.rs) |
| SQLite reuse, fallback and repair | Level 1 checks disabled, cold, warm, unavailable and damaged stores, shared analysis identity, edited/deleted paths, coverage reuse, overlapping writes, projection repair and collection. [Store cases](../../lib/tests/l1/cache_store.rs) · [Projection cases](../../lib/tests/l1/cache_index_repair.rs) |
| Styled blast radius and refs | Level 2 covers rows, wrapping, styles, links where supported, dangling flags and distance. The same tests are registered for tmux, WezTerm and Kitty. No user input event needs Level 3. [Real-terminal cases](../../cli/tests/level2_declarations.rs#L1103) |

On Linux, `just test` passed **6,812 Level 1 tests**, with zero skipped and
none at or above five seconds. The slowest was 1.833 seconds. `just lint`
passed both packages, and the tier audit found zero stranded tests. The
focus-safe Level 2 recipe with `BISCUIT_TEST_REQUIRED_BACKENDS=tmux` ran
**12 proved tmux executions**
including blast radius and refs. The other backend entries passed their
availability gates. The Level 2 listing fixture uses TypeScript. The
specific Rust impl spellings are asserted by the Level 1 report tests.

The input default is a located error or coverage limit before malformed
configuration contributes proof. A damaged cache section is refused and
independently recomputed when possible. Review 5's repair changed how the
Rust resolver uses a Cargo read or validation failure. It still calls the
same manifest validator. The public manifest fixtures cover omitted and
empty fields, wrong container and element types, duplicate keys, malformed
and trailing content, and documented target-discovery defaults. TOML has
no null literal. The pinned-manifest Rust fixture additionally asserts
`unsupported_config` at the authored impl without proving the trait
lookup. I found no new permissive default in this path. The remaining
loaders and stored section formats retain the matrix from Review 5.
[Manifest fixtures](../../lib/tests/l1/manifest_loaders.rs) ·
[Pinned Rust control](../../lib/tests/l1/resolution_rust_self_types.rs#L522) ·
[Earlier loader matrix](review-5.md#verification-and-input-robustness)
