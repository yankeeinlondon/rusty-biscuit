---
$schema: feature-review.yaml
ready: false
findings:
  - "R5-F1 (high): Rust member lookup mistakes a generic parameter for a concrete type"
  - "R5-F2 (medium): Rust impl evidence reuses a type summary in place of the written clause"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-27T20:52:59-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-5.md
previous: 2026-11-26-blast-radius/review-4.md
next: 2026-11-26-blast-radius/review-6.md
log: /home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md
implemented_by: codex/gpt-6.2-sol
---

# Blast Radius Review 5

**Production readiness is false.** Review 4's required cases pass. Two newly
found siblings affect Rust reports. The first can mark a field reference as
dangling even though the caller still compiles. The second can omit a
dependent or give it the wrong written trait. Both repairs fit the existing
contract.

## Previous Finding Verification

I checked the ledger's named assertions and their call paths, ran the Tree
Hugger Level 1 suite, and used scratch repositories to check the Rust
boundaries around the repairs. Reviews 1 through 3 had no open findings going
into this pass. No earlier review contains human rulings. [Review 4](review-4.md) ·
[Review 4 repair ledger](log.md#finding-ledger-3)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R4-F1** Damaged alternatives can still produce proven bindings | R4-F1.1–R4-F1.8 and R4-F1.D1–D2 | **verified fixed** | The four named redirections and JS/TS wildcard branches withhold the prior dangling claim on the affected side. Incoming refs, callers, outgoing callees and depth withhold the wildcard proof and expose the limited file. The TS relation and Rust field fixtures share that check. The Go, Swift, Scala, Java, C# and PHP fixtures put damage on both sides, as do the C, C++, Bash, Zsh and Perl hop fixtures. Lua and Rust wildcard controls retain their limits. Completed, deleted, competing and independent routes keep their expected distinctions. The extra Python/Rust glob cases pass, and the recovered off-route source now appears in coverage. [Alternative fixtures](../../lib/tests/l1/resolution_damaged_alternatives.rs) · [Recovered-source control](../../lib/tests/l1/resolution_recovered_scope.rs) · [Shared proof check](../../lib/src/package/references/search.rs#L226) | — |
| **R4-F2** Base-clause evidence can name the wrong token or lose its relation kind | R4-F2.1–R4-F2.9 and R4-F2.D1–D4 | **verified fixed** | Assertions distinguish constraints from clauses, both TS heritage clauses, generic clauses in TS/Python/Go/Rust, the repeated qualifier in all eight reported languages, comments and renamed package qualifiers, Swift forms, and C++'s unsupported generic case. Historical TS, depth and all reported CLI formats preserve the written sites. Refs keeps usage rows and excludes them from callers. The no-clause adapters and C# control pass. The qualifier and Python subscript siblings are covered in those cases. A direct CLI fixture with a local Rust self type in a file outside the crate module tree retains one name-only relation at the trait with `module_not_in_tree`. The record tests and stale-revision tests verify the new terminal spans. [Relation fixtures](../../lib/tests/l1/resolution_relation_clauses.rs) · [Record tests](../../lib/tests/l1/symbols_relations.rs) · [CLI tests](../../cli/tests/changed/blast_radius.rs) | R5-F2 covers a different case in which two Rust impls use distinct trait arguments and the second token inherits the first impl's text. |
| **R4-F3** Rust impl evidence can travel through the wrong self type | R4-F3.1–R4-F3.6 and R4-F3.D1–D6 | **verified fixed** | The two separate `Kid` declarations retain distinct owners in outer and inline modules, with and without methods. Same-spelled traits bind per written site, including the same-file case. Depth reaches the builder, refs keeps distinct owners, and history retains the original limit. The impl-before-type, multiple self-type instantiations, member-only header and detached Swift cases pass. The constructor returning the other module's `Kid` stays limited. Named `self.f()`, `Self::f` and `Type::f` controls pass, as do the Swift extension, C# partial and Scala extension/given cases. [Rust identity cases](../../lib/tests/l1/resolution_rust_self_types.rs) · [Rust clause controls](../../lib/tests/l1/resolution_relations.rs) · [Swift extension control](../../lib/tests/l1/resolution_swift.rs) · [CLI refs](../../cli/tests/symbols/refs.rs) | R5-F1 covers generic names that shadow a concrete type. R5-F2 covers an impl whose self type is a renamed import or absent from the file's declaration records. |
| **R4-F4** Syntax checks load occurrence detail outside the candidate search | R4-F4.1–R4-F4.4 | **verified fixed** | Outgoing lookup loads occurrences only for the asked file and the CLI cache dump shows no occurrence section for the target. The pinned-base fixture loads only current candidate occurrences, with zero when the search is skipped. The incoming fixture builds the cold index and loads only the one matching file at either depth when warm. Missing and off-route paths add no loads. The source-health check now reads the family model's recorded parse fact. [Work-counter assertions](../../lib/tests/l1/resolution_damaged_alternatives.rs#L351) · [Source-health check](../../lib/src/package/references/search.rs#L256) · [CLI cache check](../../cli/tests/symbols/refs.rs) | — |

## Unblocked Findings

### R5-F1 (high) — Rust member lookup mistakes a generic parameter for a concrete type

**Authority — spec, Member access, Import resolution, and Acceptance and verification.**
The Rust support table lists “associated items of generic parameters” as
limited. Member access is proven only when the written type establishes a
unique declaration. Acceptance names typed field reads and a surviving
replacement that rules out a dangling match. The defect class is reading a
type name without the lexical bindings visible where it was written. Tree
Hugger's [ordinary Rust path lookup](../../lib/src/package/references/rust/members.rs#L212)
checks for generic parameters. The [receiver type
readers](../../lib/src/package/references/rust/members.rs#L305) and the
[impl-member index](../../lib/src/package/references/rust.rs#L184) can use the
package type with the same name instead.

Start from the constructor control in [the Review 4 Rust identity
fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L107). In a scratch
crate, give `Kid` and `Other` their own `x` and `area`. Define
`impl Kid { pub fn make<Kid: Default>() -> Kid { Kid::default() } }`.
A caller uses `let k = Kid::make::<Other>();` and then `k.area() + k.x`.
Change the concrete `Kid` method and field, then repeat with those
declarations removed. Rust compiled the live fixtures, including the caller
after removal. The following cases move the generic binding to the other
positions the package resolver uses to discover a receiver type.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R5-F1.1 | Constructor return at its declaration | `Kid::make::<Other>()` where `make<Kid>() -> Kid` is generic. Read and write `k.x`. | Blast radius proves `k.area()` and both field accesses against the concrete `Kid`. Incoming refs and callers include `run`. Outgoing callees gives `Kid::area` as the target. | The generic result supplies no proof for the concrete `Kid`. Report a limit for its member uses. |
| R5-F1.2 | Constructor qualifier at the call site | In `fn run<Kid: Factory + Deref<Target = Other>>()`, call `Kid::make()`, then `k.area()` and `k.x`. Import the concrete `Kid` too. The concrete factory returns `Self`. | Outgoing callees leaves the factory call unresolved, but binds the later method to the concrete `Kid`. Blast radius proves both the method and field on the concrete type. | The initializer type check must honor the same generic qualifier as ordinary path lookup. |
| R5-F1.3 | Written parameter and local annotations | Use `fn run<Kid: Metric>(k: Kid)`, `let k: Kid = value`, and `&Box<Kid>` while a concrete `Kid` is imported. Substitute a `Deref<Target = Other>` bound for field reads. | All three method forms resolve to the concrete `Kid::area`. The direct and local field forms resolve to its `x`. | Honor the generic binding at the annotation, including after unwrapping a built-in pointer. |
| R5-F1.4 | Declared type of a field in a chain | `struct Holder<Kid> { child: Kid }` and `fn run(h: Holder<Other>)` using `h.child.area()` and `h.child.x`. | The chain proves the concrete package `Kid`'s method and field. Outgoing callees also identifies its method. | Use the field declaration's generic scope. The outer `child` field can still be proven. Generic substitution can stay limited. |
| R5-F1.5 | `self`, `Self::` and indexing impl members | `impl<Kid: Metric> Twice for Kid` calls `self.area()` or `Self::area(self)`. Separately, use a bounded blanket `Tagged` impl alongside a concrete `Kid` impl. | Both `Self` forms are established calls to the concrete `Kid::area`, including in outgoing refs. The blanket member is indexed as a second concrete `Kid::tag` candidate. | Keep the generic receiver limited and avoid indexing the blanket member under the unrelated concrete declaration. |
| R5-F1.6 | Historical lookup, field reporting, and depth | Remove concrete `Kid::x` in the factory fixture. In the qualifier fixture add a `relay` that calls `run` and ask for depth two. | The removed field reports `resolved / dangling: true` at `k.x` with cache disabled, cold and warm. The qualifier fixture incorrectly reaches `relay` at distance two. | The field has no proven base binding to the removed declaration. The unproven call to `area` must end that depth path. |
| R5-F1.7 | Concrete receiver and ordinary path controls | Return `Self`, `self::Kid`, a renamed import of the same type, or the separate `Other` from the constructor. Test a qualified concrete parameter under a same-named generic and a `Kid { x }` literal and pattern. | Same-type constructors and the qualified parameter still prove the right method. A different declared return stays limited. The literal, pattern and subsequent write prove the right field. A plain generic-qualified factory call already stays unresolved in outgoing refs. | Preserve these distinctions. |

Use the scope at the written type for the existing nominal lookup, including
the constructor's signature, field declaration, or impl header as applicable.
Carry the generic-parameter distinction through the few readers that work
from captured declaration facts instead of syntax nodes. A generic type does
not establish a concrete receiver for either report. The repair can withhold
the proof using the existing limit. It needs no generic substitution or
dispatch inference. Java and C# already gate simple types against captured type
parameters. Go, Swift, and Scala send written type paths through their own
lexical binding lookups. The constructor-result shortcut and blanket Rust
`impl` index are specific to the Rust path tested here.
[Rust constructor and field readers](../../lib/src/package/references/rust/members.rs#L348) ·
[Rust package impl index](../../lib/src/package/references/rust.rs#L184) ·
[Go type lookup](../../lib/src/package/references/go.rs#L424) ·
[Swift type lookup](../../lib/src/package/references/swift.rs#L624) ·
[Scala type lookup](../../lib/src/package/references/scala.rs#L503) ·
[Java type lookup](../../lib/src/package/references/java.rs#L226) ·
[C# type lookup](../../lib/src/package/references/csharp.rs#L305)

### R5-F2 (medium) — Rust impl evidence reuses a type summary in place of the written clause

**Authority — spec, Dependents.** “Keep the source span and written reference
as evidence, including for a type relation.” A proved owned edge can
introduce users of that declaration at distance two. The defect class is
using a declaration's relation summary to discover and describe individual
impl clauses. Tree Hugger's [relation
collector](../../lib/src/package/references/search.rs#L583) starts from a
`SymbolRecord` relation. [The Rust clause
selector](../../lib/src/package/references/rust.rs#L420) then finds additional
blocks with the same trait path but no distinction between trait arguments.
When there is no local summary or member, a written clause may go through
the ordinary occurrence path alone.

Use the Review 4 fixture with `Shape` in `api.rs` and `Kid` and its impl
in `holder.rs`. Give `Shape` a doc edit and run
`hug blast-radius --depth 2 --json Shape` and
`hug refs --json Shape src/api.rs`. Change the self-type spelling to a local
renamed import, or make the trait generic and write
`impl Shape<u8> for Kid {}` followed by `impl Shape<u16> for Kid {}`.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R5-F2.1 | Same-file self type through a renamed import | Insert `use self::Kid as Alias;` and replace `for Kid` with `for Alias`. Repeat in an inline module with `use super::Kid as Alias`, with a renamed trait, and with a member in the impl. | Empty impls give an ownerless `usage`. A member gives an ownerless `implements`. In each case the type's builder disappears from depth two. Refs loses the declaration owner, including when the trait is also in the same file. | The explicit import identifies the local `Kid`. Keep one `implements` site with that owner, and reach the builder. |
| R5-F2.2 | Multiple written instantiations | Pair `Shape<u8>` and `Shape<u16>` impls for `Kid` in the same file. Repeat with the self-type import alias in the second clause. | Spans are distinct, but the two sites both display `Shape<u8>` in JSON, JSONL, plain output and incoming refs. Cold, warm and disabled cache agree. | Preserve each span and its own trait text. The second site must display `Shape<u16>`. |
| R5-F2.3 | Candidate eligibility for a generic or negative impl | After the concrete `Shape<u8>` impl, write `impl<Kid: Clone> Shape<u16> for Kid {}`. Also try a negative impl of `Shape<u16>` under disabled `cfg` in the same parsed file. | Each variant contributes a second positive `Shape<u8>` site owned by the concrete `Kid`. | A generic self type supplies no owner of that identity. A negative clause supplies no positive implementation edge. |
| R5-F2.4 | Empty impl in a file with no self-type declaration or member records | Move an empty impl into a third module and use fully qualified trait and type paths. Repeat in a Rust file outside the module tree. | Blast radius emits ownerless `usage` in both cases, `resolved` in the included module and limited in the other. | Retain the implemented-trait relation kind at that token and keep the existing ownerless and coverage rules. |
| R5-F2.5 | Pinned-base and incoming report projections | In the same-file renamed-import variant, delete `Shape` from the file but retain the impl. Use a separate variant with the trait file deleted and the original qualified module route retained. | The first variant produces a dangling `usage` with no owner. The second produces a limited ownerless `usage`. | Keep the written relation and the surviving self-type owner while preserving the distinct proven and limited dispositions. |
| R5-F2.6 | Direct ownership and independent relation controls | Use a plain self type, two instantiations of the self type with the same written trait, or a member-only impl in another file. Also run the Rust supertrait, Swift qualified and detached conformance, and other language clause tests. | Direct Rust sites retain the right owners, separate tokens and depth. The member-only header stays an ownerless `implements`. Supertraits and Swift conformances keep their own clause tokens. Remaining adapters have no Rust-style detached impl selector. A Rust `type Alias = Kid` fixture remains outside the documented import-alias proof. | Preserve the controls and existing unsupported type-alias limit. |

Read each Rust impl's trait text, terminal span and polarity from the same
syntax facts. Use its own written self path and scope to find a local owner
when one is proven, and keep the written clause when ownership is unavailable.
This gives the package search a single source for the evidence and lets the
public symbol record keep its current summary. Update the Rust docs and repo
skill alongside the change. Their current descriptions of renamed impl
owners and per-clause evidence overstate the results above.
[Impl syntax facts](../../lib/src/package/references/rust/facts.rs#L277) ·
[Type summary construction](../../lib/src/file/tree_file/relations.rs#L2424) ·
[Package span collection](../../lib/src/package/references/search.rs#L861) ·
[Rust impl guide](../../docs/type-relations/rust-impls.md#what-an-impl-adds) ·
[Blast radius guide](../../docs/blast-radius.md#evidence)

## Blocked Findings

None.

## Recurrence

- **R5-F1** is a new sibling of **R4-F3's constructor and member-index
  checks**, following **R1-F4** and **R2-F3** at the typed-member boundary.
  The previous repair checked two nominal types from different modules and
  retained the correct result there. It did not sweep generic bindings at
  the constructor call, its return declaration, written receiver types,
  field chains, and blanket impls. The false dangling field is a concrete
  failure of the typed-field and surviving-binding rules. [Review 4](review-4.md) ·
  [Review 2](review-2.md) · [Review 1](review-1.md)
- **R5-F2** is a new sibling of **R4-F2** and **R4-F3** and continues
  **R3-F3** and **R3-F4's** relation-evidence work. Earlier sweeps used direct
  or qualified self types, members as an independent source of relation
  records, and repeated impls with identical trait text. They missed empty
  impls without an owner summary, renamed self-type imports, and distinct
  written arguments on a repeated trait path. The successive repairs added
  span recovery and per-clause lookup around the same summary. Another
  special case would leave that pattern in place. This is medium under the
  recurrence rule because the acceptance checklist names typed member
  reads and separate impl members, but does not name these combinations of
  impl headers. [Review 4](review-4.md) · [Review 3](review-3.md)

## Verification and Input Robustness

| User-visible requirement | Verification level and result |
| --- | --- |
| Git bases, ownership, moved and staged paths, EOL conversion, and file-only reads | Level 1 exercises the four bases, missing refs, unborn and linked checkouts, exact and edited moves, staged edits restored on disk, changed-path failures and source-read counters. Sniff's implementation did not change in this cycle. Its Git suites were verified in review 3. [CLI base cases](../../cli/tests/changed/bases.rs) · [Review 3 verification](review-3.md#verification-and-input-robustness) |
| Change matching, attribution, selectors, exit status and structured output | Level 1 library and CLI cases exercise symbol matching, member changes, syntax errors, class filtering, unchanged context parents, conflicts, export formats, exit status and empty reports. [Comparison cases](../../lib/tests/l1/change_compare.rs) · [Blast radius CLI cases](../../cli/tests/changed/blast_radius.rs) |
| Scope, import and reference evidence, dependency depth and limits | Level 1 exercises aliases, globs, shadowing, replacement and deletion routes, relation location, member uses and depth. The scratch CLI cases in both findings are additional public-result checks. [Depth cases](../../lib/tests/l1/blast_depth.rs) · [Reference report cases](../../cli/tests/symbols/refs.rs) |
| Selective SQLite reads, equivalent reports, cache repair and collection | Level 1 checks cache-off, cold, warm and failed storage; stale paths; missing, damaged and computed-empty sections; projections; overlapping writes; maintenance and read reuse. [Cache store cases](../../lib/tests/l1/cache_store.rs) · [Projection repair cases](../../lib/tests/l1/cache_index_repair.rs) |
| Styled listings and links | Level 2 captures refs and blast radius in tmux. Assertions cover evidence, owners, distances, dangling labels, wrapping and link styles. The same scenarios are registered for WezTerm and Kitty. The commands have no interactive key behavior requiring Level 3. [Terminal scenarios](../../cli/tests/level2_declarations.rs#L1099) |

On Linux, `just test` passed **6,772 tests**, with zero skipped and zero at or
above five seconds. `just lint` passed for both packages.
`just check-tier-coverage tree-hugger` found zero stranded tests.
`BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2` proved **12 tmux
executions** including both feature scenarios. The recipe reported 37
passing entries overall, including availability checks. WezTerm and Kitty
did not produce local rendering evidence.

The [plan's matrix](plan.md#input-robustness-matrix) makes invalid input a
located request error or coverage limit. A damaged known-layout cache section
is rejected before use and the analysis can be recomputed. I checked the
changed readers for permissive defaults, collapsed missing and null values,
filtered invalid elements and dropped parse errors. The repair changes the
cache's stored parse fact and relation spans. The manifest validators in the
previous matrix still run through their original loaders.

| Loader or decision | Verified controls and exceptions |
| --- | --- |
| Cargo TOML and strict Node JSON | Public loader tests distinguish absent and empty fields, invalid containers and elements, duplicate fields, and trailing or malformed content. Cargo's automatic-target defaults and Node's explicit `exports: null` are covered. [Manifest fixtures](../../lib/tests/l1/manifest_loaders.rs) |
| TypeScript and JavaScript JSONC | One loader permits comments and trailing commas and rejects duplicates, extra documents and bad field shapes. A valid empty options object supplies no overrides. [JSONC fixtures](../../lib/tests/l1/tsconfig_loader.rs) |
| Go and Swift package configuration | Go covers a missing, malformed and duplicate module directive and valid quoted paths. A Go workspace redirect stays limited. Swift covers a conventional manifest, unsupported paths, invalid UTF-8, captured read failures and syntax recovery. [Go fixtures](../../lib/tests/l1/resolution_go.rs) · [Swift fixtures](../../lib/tests/l1/resolution_swift.rs) · [Shared read fixtures](../../lib/tests/l1/blast_radius_reads.rs) |
| Git data | The Git request tests distinguish missing and empty index files from damaged index data, exercise EOL settings, and check that a preflight failure produces empty stdout. [Index cases](../../cli/tests/changed/index_corruption.rs) · [Base cases](../../cli/tests/changed/bases.rs) |
| Cache parse fact and spans | The positional Items section encodes a required Boolean. Its default is for the test helper's JSON input. The public query tests distinguish clean false and recovered true across cache-off, cold and warm paths, and verify that the stored flag is used. Existing section tests reject malformed frames and treat missing rows differently from computed-empty rows. Terminal base spans round-trip, and revision 62 entries are excluded from current lookups. [Items decoder](../../lib/src/cache/sections.rs#L38) · [Cache query cases](../../lib/tests/l1/symbols_cache.rs#L4609) · [CLI revision check](../../cli/tests/symbols/cache_upgrade.rs#L2556) |

The conservative source-health decision from review 4 stays within the
spec's existing coverage limits. There is no pre-repair or post-cycle
decision to send to the author. I corrected the implementation records where
their broader Rust claims disagreed with the scratch runs. [Repair record](log.md#2026-11-27-review-5-corrections) ·
[Implementation record](implementation-log.md#2026-11-27-review-5-correction)
