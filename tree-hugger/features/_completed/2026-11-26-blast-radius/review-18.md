---
$schema: feature-review.yaml
ready: true
findings: []
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: false
created: "2026-11-28T23:16:57-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: false
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-18.md
previous: 2026-11-26-blast-radius/review-17.md
---

# Blast Radius Review 18

**Blast radius is production-ready.** All 17 required instances of the
previous finding are verified fixed. The iterator repair keeps calls that
may bind to a standard wrapper out of proven dependencies while retaining
the exact written call and the genuine qualified link. This review found
no new defects or rulings to request.

## Previous Finding Verification

I checked every child row against the resolver, the report consumers, and
the assertions that ran. I also compiled scratch copies of the iterator,
scoped subtrait, and ordering fixtures with `rustc --edition=2021
--crate-type=lib --emit=mir`. The compiler's intermediate representation
identifies the selected implementation. For the iterator fixture I compared
those selections with incoming references, callers, and outgoing callees
from the built `hug` binary. Earlier reviews account for their predecessors'
findings. No earlier finding remains open, and the earlier review files
contain no human rulings. [Review 17](review-17.md) · [Repair ledger](log.md#implementation-of-review-findings-17)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R17-F1** Rust dot calls can credit an iterator override through a standard-library implementation | All 17 ledger rows below | **verified fixed** | The Tree Hugger library compares wrapper candidates with the authored receiver position. The library and CLI assertions passed, and the independent compiler and CLI checks agree on the risky receiver shapes. [Shared method lookup](../../lib/src/package/references/rust/members.rs#L772) · [Standard trait candidates](../../lib/src/package/references/rust.rs#L529) | None |
| R17-F1.1 | Mutable-reference `count` and `last` | verified fixed | The test requires limited evidence for both exact dot calls. The compiler selects `<&mut Value as Iterator>::count`, and incoming refs omits the borrowed dot. [Dispatch matrix](../../lib/tests/l1/resolution_rust.rs#L4034) | None |
| R17-F1.2 | `Box<Value>`, `std::boxed::Box<Value>`, and `&mut Box<Value>` | verified fixed | The three box spellings yield the exact limited `count` sites at 4:42, 5:62, and 6:48. The compiler selects the box implementation in the direct boxed probe. [Dispatch matrix](../../lib/tests/l1/resolution_rust.rs#L4034) | None |
| R17-F1.3 | First-position `next` on `&mut Value`, forwarding boxed calls, and a mutable reborrow | verified fixed | The exact list proves the direct borrowed `next`. It limits `next` on a box, a borrowed box, and a reborrow, and `last` on a box. [Dispatch matrix](../../lib/tests/l1/resolution_rust.rs#L4034) | None |
| R17-F1.4 | Typed local, explicit reborrow, and a box stored in a declared field | verified fixed | All three terminal `count` sites stay limited. Editing the field's declaration independently gives an established `holder.iter` use at 9:48. [Dispatch and field assertions](../../lib/tests/l1/resolution_rust.rs#L4034) | None |
| R17-F1.5 | Ordinary and macro `self`, boxed `self`, same-file caller, and companion binary | verified fixed | The exact list retains all five limited sites. The macro remains a `Usage` at 15:55. The other four remain calls with their written receivers. [Dispatch matrix](../../lib/tests/l1/resolution_rust.rs#L4034) | None |
| R17-F1.6 | Live default replacement and whole-impl removal | verified fixed | Removing the override limits both calls while the default survives. Removing the impl makes only the qualified call dangling and leaves the dot limited. The exact depth-two result contains no relay from the dot. [Removal fixture](../../lib/tests/l1/resolution_rust.rs#L4129) | None |
| R17-F1.7 | Incoming references, callers, and outgoing callees | verified fixed | Both incoming views show the qualified call at 3:46. Callees retains cross-file and same-file `v.count` with no target ID and attaches the package ID to the qualified call. The independent scratch CLI checks reproduced the cross-file result. [Incoming and outgoing assertions](../../cli/tests/symbols/refs.rs#L5920) | None |
| R17-F1.8 | JSON, JSON Lines, plain text, cache disabled/cold/warm, and the complete file index | verified fixed | The CLI tests check exact rows in all three formats and compare the three cache states after proving an occurrence section and a cache hit. The complete index retains `v.count` at 2:40 without a declaration ID. [Formats and cache](../../cli/tests/changed/blast_radius.rs#L2049) · [Complete index](../../cli/tests/symbols/refs.rs#L5930) | None |
| R17-F1.9 | Authored package and standard alternatives, competing distinct traits, derives, and opaque imports | verified fixed | The earlier same-trait and self-type tests ran and passed. The distinct-trait fixture gives both seeds the same exact limited call. [Authored alternatives](../../lib/tests/l1/resolution_rust.rs#L3616) · [Distinct traits](../../lib/tests/l1/resolution_rust.rs#L4152) · [Opaque imports and defaults](../../lib/tests/l1/resolution_rust_self_types.rs#L2417) | None |
| R17-F1.10 | Other modeled iterator traits and Clone, Display, Future, and conversion controls | verified fixed | The scoped subtrait assertions keep the wrapped calls limited. The standard fallback fixtures also ran, retaining their limited calls and positive qualified controls, including the edition-sensitive conversion checks. [Scoped subtraits](../../lib/tests/l1/resolution_rust.rs#L4173) · [Blanket copies and conversions](../../lib/tests/l1/resolution_rust.rs#L3271) · [Edition controls](../../lib/tests/l1/resolution_rust_self_types.rs#L4490) | None |
| R17-F1.11 | Owned, qualified, explicit dereference, shared-reference, Rc, and Arc controls | verified fixed | The nominal `count` sites in these six forms prove their exact targets. Written wrapped owners `Box::count` and `<&mut Value as Iterator>::count` stay limited. Constructor and field-role controls pass in their separate lookup paths. [Receiver controls](../../lib/tests/l1/resolution_rust.rs#L4034) · [Constructor and field](../../lib/tests/l1/resolution_rust.rs#L3916) | None |
| R17-F1.12 | Current candidate admission and outgoing target selection | verified fixed | The exact `Value::min` results exclude `Plain::min`. A boxed `Plain` still proves its own method. The iterator dot is retained as a limited candidate and its written outgoing call carries no package target. [Ordering controls](../../lib/tests/l1/resolution_rust.rs#L4210) · [Outgoing assertions](../../cli/tests/symbols/refs.rs#L5930) | None |
| R17-F1.13 | Base lookup, dangling classification, and depth | verified fixed | The current and historical decisions use the same resolver. The exact whole-impl removal list contains one genuine dangling call and one limited dot. The current body-edit CLI fixture also excludes the dot's relay. [Settlement](../../lib/src/package/references/search.rs#L509) · [Removal fixture](../../lib/tests/l1/resolution_rust.rs#L4129) · [CLI depth fixture](../../cli/tests/changed/blast_radius.rs#L2026) | None |
| R17-F1.14 | Rust language guide, blast-radius guide, README, and repo skill | verified fixed | All four describe the earlier standard wrapper implementation and retain the direct and qualified examples. Tree Hugger has no caller skill source to publish. [Language guide](../../docs/references/language-support.md#rust-1) · [Blast-radius guide](../../docs/blast-radius.md) · [Overview](../../README.md) · [Repo skill](../../../.claude/skills/tree-hugger/cli-architecture.md#blast-radius) | None |
| R17-F1.15 | Scoped `DoubleEndedIterator::rfind` and `ExactSizeIterator::len` | verified fixed | The compiler selects the box impl for `rfind` and both the box and mutable-reference impls for `len`. The public result requires all three exact sites to be limited. [Scoped fixture](../../lib/tests/l1/resolution_rust.rs#L4173) | None |
| R17-F1.16 | Authored and derived ordering with wrapped, owned, and unrelated controls | verified fixed | The compiler selects the library implementations for wrapped `min`, `max`, and derived `clamp`. It selects the nominal `Value::min`, `Value::clamp`, and unrelated `Plain::min` for the controls. The public test distinguishes the same sites. [Ordering fixture](../../lib/tests/l1/resolution_rust.rs#L4210) | None |
| R17-F1.17 | `Rc<Box<Value>>` versus `Box<Rc<Value>>` | verified fixed | The compiler selects Box for the first `size_hint` and the nominal Value for the second. The exact assertions and the scratch CLI keep the first call without a package target and attach `Value::size_hint` to the second. [Receiver-layer check](../../lib/src/package/references/rust/members.rs#L92) · [Mixed-layer assertions](../../lib/tests/l1/resolution_rust.rs#L4034) | None |

## Unblocked Findings

None.

## Blocked Findings

None.

## Verification

| Spec requirement | Strongest relevant verification |
| --- | --- |
| Git bases, package boundaries, and source capture | Level 1 covers all four bases, divergent branches, missing refs, unborn and linked checkouts, staged edits restored on disk, exact and edited moves, exclusions, and fatal errors with empty stdout. Counters check zero historical source reads for file-only selection, zero base package inventory without a searched removal, and reuse of captured source bytes. [Base cases](../../cli/tests/changed/bases.rs) · [Ownership](../../cli/tests/changed/ownership.rs) · [Read counters](../../lib/tests/l1/blast_radius_reads.rs) · [Historical inventory](../../lib/tests/l1/blast_depth.rs#L25) |
| Matching, change attribution, and declaration selection | Level 1 checks individual method edits, conditional and trait twins, field and variant signatures, combined classes, documentation and formatting, literal and indentation changes, parse recovery, nested declarations, and unchanged context parents. [Comparison](../../lib/tests/l1/change_compare.rs) · [Declaration selection](../../cli/tests/changed/selection.rs) |
| CLI filters, report shape, ordering, and exit status | Level 1 drives the shipped CLI for JSON, JSON Lines, plain text, and counts. It checks empty and partial reports, argument conflicts, and complete indexes with file-only selection. [Blast-radius CLI](../../cli/tests/changed/blast_radius.rs) · [Parser cases](../../cli/tests/changed/parser.rs) |
| Package references, evidence, and depth | Level 1 checks imports, aliases, cyclic globs, shadowing, typed members, macro paths, removed or moved targets and re-exports, replacements, both refs directions, candidate thresholds, and shortest proven paths through cycles. The second-pass language fixtures exercise the supported and limited forms in the language guide. [Rust](../../lib/tests/l1/resolution_rust.rs) · [ECMAScript](../../lib/tests/l1/resolution_ecma.rs) · [Python](../../lib/tests/l1/resolution_python.rs) · [Thresholds](../../lib/tests/l1/blast_radius.rs#L291) · [Depth](../../lib/tests/l1/blast_depth.rs) · [Language support](../../docs/references/language-support.md#package-resolution) |
| Cache correctness, reuse, and maintenance | Level 1 compares disabled, cold, warm, locked, damaged, and foreign stores. It checks source and config freshness, checkout-specific paths and IDs, narrow reads, concurrent writes, section and projection repair, collection, and preservation of the old JSON store. [Store](../../lib/tests/l1/cache_store.rs) · [Read sets](../../lib/tests/l1/cache_read_set.rs) · [Projection repair](../../lib/tests/l1/cache_index_repair.rs) |
| Styled blast-radius and refs listings | Level 2 captures both listings in headless tmux. The same checks are registered for Kitty and WezTerm. This run supplies backend evidence for tmux. The commands have no keyboard-event requirement that needs Level 3. [Terminal checks](../../cli/tests/level2_declarations.rs#L1014) |

- Tree Hugger `just test` passed 7,194 Level 1 tests with zero skips. The
  longest took 1.837 s. The declared targets selected all nine Review 17
  regressions.
- `just test sniff` passed 3,879 selected Level 1 tests, including the
  committed-tree and Git-base cases. Nextest excluded 33 tests from the
  selection. The longest selected test took 3.155 s. Both Level 1 runs
  recorded zero tests at or above five seconds.
- `BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2` selected 37 entries.
  Its backend receipt verified 12 headless tmux executions, including
  blast radius in 0.666 s and refs in 0.790 s.
- `just lint` passed for both Tree Hugger packages.
  `just check-tier-coverage tree-hugger` found zero stranded tests. The
  library and CLI regressions ran at Level 1, and the terminal targets
  register the enabled `terminal-tests` feature. [Library test target](../../lib/Cargo.toml#L68) · [CLI terminal targets](../../cli/Cargo.toml#L56)

## Input Robustness Matrix

The feature's loaders still follow the plan's default. Invalid boundary
data produces a located request error. Invalid resolver configuration
produces a located limitation and supplies no proof for the affected
routes. Rejected cache data yields a miss or a maintenance error. The
iterator repair uses parsed source facts and introduces no new file or
configuration loader. The existing public-result test cases ran in the
Level 1 suites above. [Plan matrix](plan.md#input-robustness-matrix)

| Loader | Valid controls and exceptions checked |
| --- | --- |
| Cargo TOML | Absent discovery settings use Cargo defaults. An empty package table still sets the boundary, and an empty target array adds no targets. The matrix covers declared targets, build paths, and inherited editions and distinguishes invalid types, bad elements, duplicate keys, and trailing content. [Cargo matrix](../../lib/tests/l1/manifest_loaders.rs) |
| Node package JSON | Absent exports permits ordinary in-package probing. Null and an empty exports map both block routes, with null preserved explicitly. The strict loader refuses duplicate keys, trailing content, and invalid shapes. [Node matrix](../../lib/tests/l1/manifest_loaders.rs) |
| TypeScript and JavaScript JSONC | Comments and trailing commas are valid. Empty options supply no overrides. The shared loader reports duplicate keys, trailing content, and invalid alias shapes through package coverage. [JSONC cases](../../lib/tests/l1/tsconfig_loader.rs) |
| Go and Swift package configuration | Quoted Go module paths and conventional Swift targets give positive controls. Missing, malformed, or duplicate directives and unsupported layouts have the tested limitations. Swift also covers invalid UTF-8 and failed captured reads. [Go fixtures](../../lib/tests/l1/resolution_go.rs) · [Swift fixtures](../../lib/tests/l1/resolution_swift.rs) · [Captured reads](../../lib/tests/l1/blast_radius_reads.rs#L426) |
| Git config, attributes, and index | Missing settings use Git defaults. An absent or valid empty index permits the run. EOL normalization and malformed-input cases cover the comparison result and empty stdout on fatal failures. [Bases and EOL](../../cli/tests/changed/bases.rs) · [Index corruption](../../cli/tests/changed/index_corruption.rs) |
| SQLite layout and stored sections | An absent store is a cold miss. Computed-empty coverage is valid. Unrecognized layouts remain intact, and damaged sections or projections are refused before a result is served. [Store cases](../../lib/tests/l1/cache_store.rs) · [Projection repair](../../lib/tests/l1/cache_index_repair.rs) · [Stored-data checks](../../cli/tests/symbols/cache_robustness.rs) |
