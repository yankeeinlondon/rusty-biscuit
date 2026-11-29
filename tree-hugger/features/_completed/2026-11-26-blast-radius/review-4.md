---
$schema: feature-review.yaml
ready: false
findings:
  - "R4-F1 (high): Damaged alternatives can still produce proven bindings"
  - "R4-F2 (high): Base-clause evidence can name the wrong token or lose its relation kind"
  - "R4-F3 (high): Rust impl evidence can travel through the wrong self type"
  - "R4-F4 (medium): Syntax checks load occurrence detail outside the candidate search"
human_review: true
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-27T19:24:53-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-4.md
previous: 2026-11-26-blast-radius/review-3.md
human_review_items:
  - "R4-F1: outside TS/JS and Python, one source that parsed with recovery withholds that language's cross-file \"no target\" proofs and non-isolating routes package-wide (family-wide incomplete_sources) instead of per consulted file; confirm this coarse scope or ask for per-resolver consulted sets"
log: /home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md
implemented_by: claude/opus
next: 2026-11-26-blast-radius/review-5.md
---

# Blast Radius Review 4

**Production readiness is false.** Review 3's specified cases pass. Four
new findings concern binding proof, relation location and ownership, and
the amount of cache data the syntax check needs. The repairs fit the
existing contract.

## Previous Finding Verification

I checked the required cases in the repair ledger against their assertions
and implementation, then ran the Linux Level 1 suite and the real-terminal
suite. I used separate scratch repositories to exercise the newly found
cases through `hug`. Reviews 1 and 2 had no findings still open at the
start of this pass. The three earlier reviews contain no human rulings.
[Review 1](review-1.md) · [Review 2](review-2.md) · [Review 3](review-3.md) ·
[Review 3 repair ledger](log.md#finding-ledger-2)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R3-F1** Swift packages are missing from package scope detection | R3-F1.1–R3-F1.7 | **verified fixed** | Root and source-directory invocations identify the same package and caller. Incoming and outgoing refs select it even beneath a Node package. Live and deleted nested Swift sources stay out of the parent comparison, and both inventories keep the outer dangling route. The Go, Cargo, Node, and Python controls and file-only selector pass. Declaration commands start at the Swift package, and scope discovery and both inventories use the same manifest list. [Manifest list](../../lib/src/package/tree_package.rs#L193) · [Library cases](../../lib/tests/l1/resolution_swift.rs#L371) · [CLI cases](../../cli/tests/changed/blast_radius.rs#L1397) · [Refs cases](../../cli/tests/symbols/refs.rs#L4374) | — |
| **R3-F2** Partial source models still supply outgoing and historical reference proofs | R3-F2.1–R3-F2.10 | **verified fixed** | Recovered JS/TS callers and duplicate targets lose their outgoing proof, and completing the shadow preserves its exclusion. Python, Go, and Rust outgoing cases pass. Recovered base callers limit calls, relations, and fields under all three cache states. Incoming and depth cases withhold the damaged candidate. The damaged forwarder, unreadable route, Scala grammar gap, and independent route controls pass. All adapter answers in these paths enter the shared check, and alias discovery only nominates candidates. [Recovery fixtures](../../lib/tests/l1/resolution_recovered_scope.rs) · [Forwarder controls](../../lib/tests/l1/resolution_damaged_route.rs) · [Shared check](../../lib/src/package/references/search.rs#L250) | R4-F1 covers files the resolver consulted but left off the returned route. R4-F4 concerns the work of checking files that do appear on a route. |
| **R3-F3** Proven base-clause references lose their kind and owner | R3-F3.1–R3-F3.10 | **verified fixed** | Named aliases, barrel aliases, namespace clauses in the reported form, historical TS `implements`, Scala mixins, Swift conformances, and Go embeds retain their kinds and owners. The depth-two assertions reach the class or interface's users. Incoming refs retains the owner and callers excludes the clause. The direct, qualified, and unclassified controls pass. Perl, Lua, C, Bash, and Zsh supply no extracted type clauses to this collector. [Relation fixtures](../../lib/tests/l1/resolution_relations.rs) · [Incoming report cases](../../cli/tests/symbols/refs.rs) · [Source clause extraction](../../lib/src/file/extract/relations.rs#L85) | R4-F2 covers instantiated, repeated, and differently spaced clause spellings outside those fixtures. |
| **R3-F4** Blast radius puts trait evidence on tokens that do not name the trait | R3-F4.1–R3-F4.16 | **verified fixed** | Direct and aliased impls, impl before its self type, multiple impls of the same trait, Rust supertraits, and the detached Swift control keep their written sites. JSON, JSONL, plain output, depth, and incoming refs use one site per tested clause. The member-only header remains ownerless even with several members. Field, variant, property, alias, bodyless signature, and static owners pass, including the same-file refs assertions. Variable and constant initializer ownership follows the recorded region decision. [Relation cases](../../lib/tests/l1/resolution_relations.rs#L288) · [Declaration-owner cases](../../lib/tests/l1/resolution_declaration_owners.rs) · [Refs owner projection](../../cli/src/refs.rs#L764) | R4-F2 covers unrelated, same-spelled tokens. R4-F3 covers distinct self types or traits that share a short name. Neither restores the old declaration-name fallback. |
| **R3-F5** Files that double as manifests bypass source read reuse | R3-F5.1–R3-F5.10 | **verified fixed** | Counters verify one source capture for edited and unchanged Swift manifests, Python's presence-only marker, both refs inventory fixtures, and base Swift inventory. Invalid UTF-8 and captured read failure reach the Swift config limit without a reread. An ignored manifest gets one separate configuration read. Other presence-only markers use metadata. Cargo and Node have separate discovery and resolver reads by design. [Read-counter cases](../../lib/tests/l1/blast_radius_reads.rs#L394) · [Inventory handoff](../../lib/src/package/references/inventory.rs#L192) · [Boundary reader](../../lib/src/package/manifest.rs#L129) | — |
| **R3-X1** Windows package-run slow tests | Selector grouping, same-file typed callers, and unusable-cache modes | **verified fixed** | Each former spawn matrix is registered as individual Level 1 cases. The typed-call guard compares the registered cases with the fixture table. The recorded final Windows run has no case at or above five seconds, and my Linux suite selected the split cases and also had no slow tests. [Repair record](log.md#completion-report-2) · [Grouping cases](../../cli/tests/symbols/grouping_acceptance.rs) · [Blast radius cases](../../cli/tests/changed/blast_radius.rs) | — |

## Unblocked Findings

### R4-F1 (high) — Damaged alternatives can still produce proven bindings

**Authority — spec, Dependents and Acceptance and verification.** Dangling
evidence must “uniquely” bind in the base and prove the current lookup has
no target. The acceptance criteria name a surviving replacement that rules
out dangling. The defect class is treating an incomplete search of
potential bindings as proof of absence or uniqueness. In Tree Hugger,
[the shared proof check](../../lib/src/package/references/search.rs#L250)
checks the caller for a missing answer, and only the returned target and
its successful path for a unique answer. A consulted module that has no
match in its recovered tree can be absent from both sets. The package
model records some forwarding damage during construction, but ordinary
declaration damage can escape that check. On the pinned side there is no
current-candidate pass to catch it.

Start with the recovered-scope fixture's `gone` and `run`. Insert an
`entry` module that re-exports from `api` and another module,
`replacement`, that exports only `other`. Commit the clean fixture.
While moving `gone`, remove `api`, point the existing named re-export
at `replacement`, and leave an unfinished declaration at the end of the
replacement file. Also try two `export *` statements, one per module, and
put the recovery in the pinned base. The first column below identifies
each lookup or reporting decision tested with that change. Deleting the
intermediate route entirely and completing a replacement provide controls
with different expected results.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R4-F1.1 | Current named re-export absence in JS, TS, Python, and Rust | Remove the old API and redirect its existing forwarder to a module ending with an unfinished declaration | File error and `resolved / dangling: true` | No current absence proof through the damaged module. Keep the use as limited. |
| R4-F1.2 | JS/TS wildcard re-export, current and pinned base | The barrel exports from both files. Put the incomplete declaration on the competing branch, first on disk and then only in the base | `resolved / dangling: true` in both comparisons | The damaged branch can change absence or uniqueness. Withhold the dangling flag on either side. |
| R4-F1.3 | Incoming refs, callers, outgoing callees, and depth | Keep the old JS/TS declaration and edit its body. The other branch of the wildcard barrel is still damaged. Add a caller of `run` | Incoming refs and callers list a proved row. Callees sets `resolved_target`. Blast radius reaches the caller of `run` at distance two. The branch is absent from `limited_files`. | Report the affected source limit and withhold those cross-file proofs. Only a proven first edge can introduce a depth-two result. |
| R4-F1.4 | Relation and written field receiver consumers | TS `extends Shape` through a redirected barrel and Rust `p.x` where `P` comes through the redirected `pub use` | Both get `resolved / dangling: true` with a current replacement-file error | The same incomplete-source check applies to relation and field evidence. |
| R4-F1.5 | Go, Swift, Scala, Java, C#, and PHP package or namespace lookup | Remove the declaration or the selected member and append an unfinished declaration in a second eligible file of the relevant package or namespace. Run it with the damage on each side | All six report the corresponding file error and a proven dangling call on both sides | Treat the damaged candidate set as incomplete where the resolver cannot rule out that file. |
| R4-F1.6 | C, C++, Bash, Zsh, and Perl include or source chains | In the prior intermediate-file fixture, keep the include or source statement and append unfinished code. Put the damage on one side at a time | All five prove dangling on current-side damage. A damaged base hop already withholds proof with `incomplete_sources`. | Apply the current absence check to the intermediate file too. Preserve the historical control. |
| R4-F1.7 | Lua forwarder and Rust wildcard deletion controls | Put an unfinished local function before the Lua forwarder's return. In Rust, retain the wildcard route through the missing module while damaging the other branch | Lua yields limited `unsupported_form` on either side. The Rust wildcard case yields `module_not_in_tree` and no dangling flag. | Preserve the withheld proofs. |
| R4-F1.8 | Positive and negative binding controls | Delete the route completely, complete an ordinary replacement, restore a clean wildcard branch, add a competing export, or switch the barrel to a named route that leaves the damage off-route | Prior deletion fixtures still prove dangling. A completed replacement clears dangling. A clean noncompeting wildcard and a named route that bypasses the damage still resolve. A completed competing export is ambiguous and ends depth traversal. | Preserve these distinctions. |

Make parse reliability available while building the package model. Require
the evidence for absence and uniqueness to account for the files eligible
to change the answer. Where a resolver cannot certify a complete path
through the search, use the existing incomplete-source rule for the
affected scope. A named route with a complete, independent path can
continue to prove its binding. Use the same decision for incoming, outgoing,
historical, and depth searches. The existing public
`incomplete_sources` reason covers the withheld result.
[Binding and dangling decisions](../../lib/src/package/references/search.rs#L520) ·
[ECMAScript wildcard lookup](../../lib/src/package/references/ecma.rs#L340) ·
[Outgoing lookup](../../lib/src/package/references/search.rs#L1202) ·
[Relevant source limits](../../docs/blast-radius.md#what-is-not-covered-yet)

### R4-F2 (high) — Base-clause evidence can name the wrong token or lose its relation kind

**Authority — spec, Dependents.** Keep the “source span and written
reference as evidence, including for a type relation,” and count a
relation and an occurrence at the same site once. The defect class is
reconstructing a clause's identity and location by matching its text
against any same-named occurrence. In Tree Hugger,
[the relation collector](../../lib/src/package/references/search.rs#L551)
compares the declaration's name with the last segment of the full written
clause, including generic arguments and incidental whitespace. When a
candidate survives, [the span picker](../../lib/src/package/references/search.rs#L862)
can take the first same-named token in the entire header. One token can
therefore get a relation that was written elsewhere, or one source
reference can appear twice under different tiers.

Start with the direct `Shape` and `Kid` fixtures. Change only the
base spelling or add a type parameter that also names `Shape`. Modify
`Shape` to pick it as the blast-radius seed. For repeated qualifiers,
use a namespace or import alias with the same short name as the type,
as in `Shape.Shape`. The table covers adapters that extract type relations
and the consumers of the shared result.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R4-F2.1 | TS, Java, Scala, and Rust declaration headers | TS/Java `Kid<T extends Shape> extends Shape`, Scala `Kid[T <: Shape] extends Shape`, Rust `Kid<T: Shape>: Shape`. Also TS `Kid<T extends Shape> implements Shape` | The constraint is labeled with the relation. The actual base is a generic `usage` row. | Keep ordinary evidence for the constraint and the relation at the declared base. |
| R4-F2.2 | TS distinct heritage clauses | `class Kid extends Shape implements Shape {}` | First token gets `extends`. The second gets `usage`; no `implements` row. | One relation at each of the two clauses. |
| R4-F2.3 | Generic target selection in TS, Python, Go, and Rust | TS `extends Shape<string>` and `extends Geo.Shape<T>`, Python `Kid(Shape[int])`, Go `interface { shape.Shape[int] }`, and Rust `Kid: Shape<Item = u8>` or `impl Shape<u8> for Kid` | The plain target resolves as `usage`. The Rust impl becomes ownerless and cannot lead to the self type's users. | Use the identifier of the instantiated base to bind the clause, retain its written evidence, and keep its owner. |
| R4-F2.4 | Qualified target span selection in JS/TS, Java, C#, C++, Python, PHP, and Rust | The same name appears as qualifier and target. Use `Shape.Shape`, `Shape::Shape`, or `\Shape\Shape` as appropriate | The relation lands on the qualifier in all eight languages. Each report also lists the terminal token as a use of the same declaration. | Anchor the relation at the terminal reference. A qualifier with its own independently proven binding can remain evidence for that qualifier's declaration. |
| R4-F2.5 | ECMA namespace and Go embed spelling | JS/TS `extends Geo /* docs */ . Shape`, TS `implements Geo /* docs */ . Shape`, Go `import Shape "example.test/demo/shape"` with `interface { Shape.Shape }` | JS/TS extends and the Go embed lose the relation kind. The TS implements variant stays name-only `usage`. | Use the written receiver and member from the clause. Preserve a relation with a limit if the member binding remains unproved. |
| R4-F2.6 | Swift full clause span and terminal occurrence | Compare `struct Kid: Geo.Shape {}` with `struct Kid: Shape {}`. Also test `struct Kid<T: Shape>: Shape {}` | Qualified Swift gives both limited `implements` at `Geo` and resolved `usage` at `Shape`. Unqualified conformance and the generic-bound control put the relation in the right place. | One resolved conformance, retaining its clause and owner. Preserve the clean controls. |
| R4-F2.7 | C++ unsupported template base and extraction controls | `class Kid : public Shape<int> {}` and `template<class T = Shape> class Kid : public Shape {}` | The unsupported generic form is a limited `usage`. The template default and the plain declared base remain separate, with the right kind at the base. | Keep the existing limitation on an unsupported binding and identify the evidence as a relation where the clause is explicit. Preserve the plain control. |
| R4-F2.8 | Historical evidence, refs projections, and traversal | Remove `Shape` from the TS constraint fixture. Run incoming refs on the original and compare with the qualified Swift fixture | The dangling TS result repeats the kind swap, and both the plain and JSONL modified reports show it. Refs intentionally calls both rows usages and excludes them from callers. For qualified Swift, refs emits the proven terminal site only. | Preserve the historical clause location and one evidence site per written reference in blast radius. Keep refs' usage and call-filter contract. Depth may advance only through the owner of a proved site. |
| R4-F2.9 | Remaining adapters and plain controls | C, Perl, Lua, Bash and Zsh extraction, direct and aliased clauses from review 3, and a C# first class base kept as unclassified | The five adapters extract no type clauses. Existing direct and aliased cases and the C# record rule pass. | Preserve these distinctions. |

Carry the syntactic location of the written clause and its terminal name
into the package query. The extractor already enumerates actual base
syntax, including base paths and the starting byte. Use those facts to
identify the candidate and its occurrence, and deduplicate the relation
and use by the same token. Keep the written spelling for presentation,
including qualifiers and generic arguments. This can stay in the package
analysis unless reusing persisted facts is cheaper. It does not require a
new user-facing syntax or a broader type resolver.
[Base extraction](../../lib/src/file/extract/relations.rs#L111) ·
[TypeScript clause extraction](../../lib/src/file/extract/relations.rs#L436) ·
[ECMAScript clause lookup](../../lib/src/package/references/ecma.rs#L681)

### R4-F3 (high) — Rust impl evidence can travel through the wrong self type

**Authority — spec, Dependents.** Depth follows proven edges through each
declaration at its shortest distance. The defect class is treating short
type names as declaration identity and pooling the bindings of distinct
written sites. In Tree Hugger, [the Rust impl selector](../../lib/src/package/references/rust.rs#L390)
accepts an impl whenever the last segment of its self type matches the
record's name. [The trait lookup](../../lib/src/package/references/rust.rs#L426)
then combines the answers from all those impls for every written site.
If two declarations in different modules share a name, discovery order
can give both sites to the first declaration. A local import that makes
the same trait spelling resolve differently in one impl can also spoil
proof of the other impl.

Use the detached Rust impl fixture and replace its holder contents with
the following. Have `src/build.rs` import `crate::holder::other::Kid`.
Then change only the documentation of the trait in `src/api.rs`.

```rust
use crate::api::Shape;
pub struct Kid;
pub mod other { pub struct Kid; }
impl Shape for other::Kid {}
impl Shape for Kid {}
```

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R4-F3.1 | Self-type lookup and owner selection | The two types above, with two impls in the parent module | Both spans, `4:6` and `5:6`, belong to the outer `Kid` | The first belongs to `other::Kid`, the second to `Kid`. |
| R4-F3.2 | Impl placement within inline modules | Move each impl into its self type's inline module. Test an empty impl and one with a method | The two proven references are ownerless. With methods, the report can label them as `implements` but still loses both self-type owners. | Keep each relation attached to the declaration its impl names. |
| R4-F3.3 | Trait binding at each written impl | One type, two traits named `Shape` from different modules. The nested impl uses the other trait and writes `super::Kid`; the outer uses the changed trait. | The nested site is an ambiguous suggestion for the changed trait. Its real occurrence in the outer impl is ownerless. | Resolve each site separately. The nested trait is excluded from this change, and the outer trait is the proved relation of `Kid`. |
| R4-F3.4 | Depth and refs projections | The fixture above, `hug blast-radius --depth 2 --json Shape`, and `hug refs --json Shape src/api.rs` | The builder that uses `other::Kid` is absent at distance two. Refs lists both sites under the outer `Kid`. | Reach the builder through `other::Kid` and show the two distinct owners in refs. |
| R4-F3.5 | Historical relation candidates | Delete the trait file from the same fixture | Two limited `implements` sites are still grouped under the outer `Kid`. The independent `module_not_in_tree` limit withholds the dangling proof. | Each limited relation keeps the self type of its written site. Preserve the coverage limit. |
| R4-F3.6 | Single-type, multi-impl, and member-only controls | Review 3's impl before the struct, both `Kid<u8>` and `Kid<u16>` impls of one trait, and an impl whose type is declared in another file | One written site per impl, with the correct local type or ownerless region, passes. Swift's supplied extension span stays independent of the Rust impl selector. | Preserve the controls and member metadata. |

Use the existing Rust self-type resolution and source-clause location for
each impl. Bind the trait at that clause's own position. Deduplicate the
records that describe the same clause after attribution to the correct
self type. Tree Hugger already resolves the self type when assigning
impl relations to declaration records. Reuse that identity to avoid
rebuilding it from the last name segment in the report.
[Existing Rust self-type lookup](../../lib/src/file/tree_file/relations.rs#L2513) ·
[Report-side Rust impl lookup](../../lib/src/package/references/rust.rs#L390) ·
[Shared depth search](../../lib/src/package/references/mod.rs#L410)

### R4-F4 (medium) — Syntax checks load occurrence detail outside the candidate search

**Authority — spec, Paths, packages and the cross-file index.** “Load
occurrence detail only for the matching files.” The Dependents section
also limits the extra base work to listing its tree and resolving over
it. The defect class is using a full evidence query for a source-health
decision that consumes no occurrence rows. In Tree Hugger,
[the route check](../../lib/src/package/references/search.rs#L274) calls
the declarations-plus-occurrences query on a target or hop that has not
already undergone the candidate pass. For a prepared cache, this defeats
the exclusion of a file that uses none of the searched names. Without
the section, it builds and persists the file's full reference detail.

Use the clean TypeScript fixture for R4-F1 with a named `entry` forwarder
and an off-route `other` file. Let `api.ts` define `gone` and call
only `Math.abs`. Prepopulate its declarations with
`hug functions --json api.ts`. Compare `hug cache dump api.ts` after
each command in a separate scratch database. In the removed case, restore
the old bytes after the report for the read-only dump.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R4-F4.1 | Outgoing package targets | `hug refs --callees --json run caller.ts` with declaration-only cache entries | The target is correct, but the cache gains an `occurrences` section for `api.ts`. The unrelated file remains declaration-only. | Check route syntax without computing occurrence detail for the target. |
| R4-F4.2 | Historical target and route check | Remove `api.ts`, run blast radius with dependents, then dump the stored analysis for the restored source | The base target gains `occurrences` and `comparison`. With `--no-dependents`, only `comparison` is added. | Comparison and base lookup need the base declarations and syntax reliability. Keep the changes-only control. |
| R4-F4.3 | Incoming index candidate, target and depth paths | Run incoming refs and modified blast radius with declaration-only entries. Trace the same calls when occurrence-name projections are present. | With no name projection, the incoming search builds it, including for unrelated files. The warm code path consults the projection before candidate analysis, but the later route check can independently load a pruned target's occurrence section. Depth uses the same search and check. | Keep cold name-index construction and reuse matching-file occurrence detail. Keep the index's exclusion for files that only supply route syntax. |
| R4-F4.4 | Missing or already checked source and skipped search controls | Compare missing paths, an already analyzed calling file, an independent off-route file in outgoing mode, and a removal with skipped search | Missing paths do no extra analysis. The caller's already loaded occurrence data is reused. Outgoing off-route and changes-only paths do no extra occurrence work. | Preserve these boundaries. |

Use the syntax reliability fact needed for R4-F1. Check it through the
package model or the captured syntax, so the proof decision does not
widen occurrence coverage or force a second occurrence load. An
in-process counter assertion can pin the extra work at the package target
and pinned-base boundaries without timing individual calls.
[Candidate analysis](../../lib/src/package/references/search.rs#L394) ·
[Library work counters](../../lib/src/analysis/counters.rs#L63)

## Blocked Findings

None.

## Recurrence

- **R4-F1** is a newly found sibling of **R3-F2**, **R2-F2**, and **R1-F1**. The earlier sweeps covered unreadable files, recovered callers, targets, and forwarding hops named in the proof. They missed alternatives checked during a failed or apparently unique lookup, including branches of a wildcard and declarations considered together in a namespace. The repair has added checks in several places over successive cycles. A shared reliability fact, applied before asserting absence or uniqueness, gives those checks a boundary. The spec explicitly requires both parts of a dangling proof. [Review 3](review-3.md#r3-f2-high-partial-source-models-still-supply-outgoing-and-historical-reference-proofs) · [Review 2](review-2.md#r2-f2-high-an-incomplete-lookup-can-still-prove-a-binding-through-a-recovered-file) · [Review 1](review-1.md#r1-f1-high-unavailable-source-can-produce-a-proven-dangling-dependency)
- **R4-F2** is a sibling of **R3-F3** and **R3-F4**, following the same candidate-selection class as **R2-F5** and **R1-F13**. Review 3 established simple aliases and representative qualified clauses. Its sweep missed generic suffixes, a same-named token elsewhere in the header, and a supplied clause span that begins at the qualifier. The name-token fallback removed by that repair stays gone. [Review 3](review-3.md#r3-f3-high-proven-base-clause-references-lose-their-kind-and-owner) · [Review 2](review-2.md#r2-f5-high-type-annotations-and-defaults-hide-literal-require-aliases) · [Review 1](review-1.md#r1-f13-medium-qualified-name-filtering-discards-a-php-alias-limitation)
- **R4-F3** is a new sibling in **R3-F4**'s Rust impl attribution work. The existing multi-impl fixture exercised several impls of one trait and one self-type declaration. The sweep missed independent declarations and trait bindings sharing short names, and the new span selector made the reporting error observable. [Review 3](review-3.md#r3-f4-high-blast-radius-puts-trait-evidence-on-tokens-that-do-not-name-the-trait)
- **R4-F4** is a regression in selective analysis from the recovery repair for **R3-F2**, and a sibling of **R1-F10**'s extra-section reads. The repair checked reuse of the candidate's existing analysis. Its sweep missed what the fallback loads for a noncandidate route file and a pinned target. Source-byte read reuse from **R2-F6** and **R3-F5** still passes. [Review 3](review-3.md#r3-f2-high-partial-source-models-still-supply-outgoing-and-historical-reference-proofs) · [Review 1](review-1.md#r1-f10-high-narrow-cache-reads-always-load-bundled-metadata-and-imports)

## Verification and Input Robustness

| User-visible requirement | Verification level and result |
| --- | --- |
| Base selection, Git failures, file selection, ownership, and EOL conversion | Level 1 scratch and CLI cases cover local Git bases, unborn and missing refs, linked worktrees, object and index failure, restored staging edits, exact and edited moves, and file-only selection. The new Swift marker cases exercise live and base scope admission. Sniff source was unchanged in this repair and I used review 3's Sniff run. [CLI Git cases](../../cli/tests/changed/bases.rs) · [Review 3 verification](review-3.md#verification-and-input-robustness) |
| Change matching, attribution, selectors, and output | Level 1 library and CLI cases exercise matching, file errors, field and variant signatures, filters, declaration context, change classes, JSON, JSONL, plain, count, empty reports, and argument conflicts. [Comparison cases](../../lib/tests/l1/change_compare.rs) · [Blast radius CLI cases](../../cli/tests/changed/blast_radius.rs) |
| Reference tiers, removals, local shadows, scope, relation spans, and depth | Level 1 public report fixtures and direct invocations of both commands cover these data contracts. Review 3's assertions pass. The new cases in R4-F1 through R4-F3 fail through the same public commands. [Depth tests](../../lib/tests/l1/blast_depth.rs) · [Recovery tests](../../lib/tests/l1/resolution_recovered_scope.rs) · [Relation tests](../../lib/tests/l1/resolution_relations.rs) |
| Cache equivalence, repair, skipped work, and source reuse | Level 1 cache and counter cases exercise cold/warm/disabled/failed storage, stale paths, section repair, contention, collection, and comparison capture. The new Swift/Python source-read controls pass. Cache dump exposes the extra route-check work in R4-F4. [Store tests](../../lib/tests/l1/cache_store.rs) · [Read tests](../../lib/tests/l1/blast_radius_reads.rs) |
| Styled listings | Level 2 `just test-l2` ran both tmux scenarios using the focus-safe harness. The assertions cover evidence, owners, distances, dangling labels, wrapping, and styled links. The same scenarios are registered for WezTerm and Kitty. These commands have no interactive keyboard contract requiring Level 3. [Real-terminal scenarios](../../cli/tests/level2_declarations.rs#L1014) |

On Linux, `just test` passed **6,701 tests** with zero skipped and zero
at or above five seconds. `just lint` passed for both packages and
`just check-tier-coverage tree-hugger` found zero stranded tests. The
Level 2 recipe reported 37 passing entries, including its unavailable-backend
checks. The tmux refs and blast-radius captures both executed. Cross-OS
test results belong to CI.

The [plan's robustness matrix](plan.md#input-robustness-matrix) defines
a located failure or coverage limit for invalid configuration. The
affected resolver supplies no proof from that input. Unusable cache
sections are recomputed. This repair changes how manifest bytes are
acquired. The Cargo, Node, JSONC, and Go field validators themselves
stayed the same. I checked the affected branches for load-bearing
defaulting, null and absence collapsed by `Option`, dropped parse errors,
and filtered invalid collection elements.

| Loader and decision | Verified controls and exceptions |
| --- | --- |
| Swift source and manifest syntax | A conventional manifest permits layout proof. A syntax-recovered configuration, invalid UTF-8, and a captured read failure withhold it. Manifest acquisition through comparison, inventory, or an excluded-source config read gives the expected coverage. Local dependency path syntax remains supported and custom target paths give a limit. [Swift resolver fixtures](../../lib/tests/l1/resolution_swift.rs) · [Shared capture fixtures](../../lib/tests/l1/blast_radius_reads.rs#L394) |
| Package marker discovery | Missing markers allow directory discovery. Existing presence-only markers need file metadata alone. Cargo and Node retain their own content validation and workspace-only rules. The Node read-count control verifies its two separate reads. [Boundary classification](../../lib/src/package/manifest.rs#L129) · [Manifest validators](../../lib/tests/l1/manifest_loaders.rs) |
| Cargo TOML and Node strict JSON | The existing public loader cases distinguish absent and empty collections, wrong containers and elements, duplicate fields, and invalid or trailing content. Node `exports: null` explicitly blocks resolution and Cargo applies its workspace and target defaults. [Manifest cases](../../lib/tests/l1/manifest_loaders.rs) |
| TypeScript and JavaScript JSONC | One loader covers comments and trailing commas, duplicate keys, trailing documents, type and element validation, and absent or empty options. Located config errors reach refs and blast reports. [JSONC cases](../../lib/tests/l1/tsconfig_loader.rs) |
| Go module and workspace directives | The shared token reader and its fixtures distinguish absent and duplicate singletons, invalid versions, malformed blocks and arguments, and valid quoted paths/comments. A workspace redirection remains a lookup limit. [Go loader cases](../../../sniff/lib/src/filesystem/repo/go.rs#L771) · [Go report cases](../../lib/tests/l1/resolution_go.rs) |
| Git and cache data | Existing fixtures distinguish absence, valid empty files, malformed Git configuration and index data, and bad cache layouts, sections, links, spans, or projections. Git request errors suppress report output. A cache miss permits independently recomputed reports. [Git index cases](../../../sniff/lib/src/filesystem/git/index_reads_tests.rs) · [Cache cases](../../lib/tests/l1/cache_store.rs) |

The implementation records now qualify the verified scope of the
recovery, clause span, and Rust impl ownership claims. [Repair log correction](log.md#2026-11-27-review-4-corrections) · [Implementation record correction](implementation-log.md#2026-11-27-review-4-correction)
