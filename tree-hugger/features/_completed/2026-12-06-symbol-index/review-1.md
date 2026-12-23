---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: high
      description: Aggregate publication accepts inputs invalidated after its claim
      result: fixed
    - id: R1-F2
      priority: high
      description: Changes to external inputs never invalidate their captures
      result: fixed
    - id: R1-F3
      priority: high
      description: Stored declaration projections cannot return the promised complete records
      result: fixed
    - id: R1-F4
      priority: medium
      description: A verified empty aggregate is always marked partial
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: "2026-12-17T01:12:10-08:00"
spec: 2026-12-06-symbol-index/spec.md
implemented: true
description: "A **feature** review of `2026-12-06-symbol-index/spec.md`"
feature: 2026-12-06-symbol-index/review-1.md
implemented-by: claude/opus
repaired-on: "2026-12-17T01:20:33-08:00"
next: 2026-12-06-symbol-index/review-2.md
---

# Review 1: symbol index

The design is **not ready**. Four findings remain in its executable storage
and lookup contracts. All have repairs within the specification; none waits
on an author decision.

The specification's “Delivery and acceptance” explicitly makes this a
storage-schema, query-contract, refresh-contract, and staged-plan deliverable.
It does not require the production index to ship here. The planned CLI,
Darkmatter functions, editor worker, and production language coverage are
therefore not missing implementations in this review. The numbered runtime
acceptance cases remain obligations of the recorded delivery stages.

## Implementation decisions (informational)

Two agents independently read the implementation log and specification in
parallel, including all 26 `decisions-for-review` entries. The following is
the consolidated inventory, including choices explained only in the body.
I recommend retaining these choices, with the corrections in the findings.
None warrants interrupting the author for confirmation.

| Decision made during implementation | Review disposition |
| --- | --- |
| Start the disposable harness in Phase 1, using a directory of modules and an example rather than one source file. | Internal organization; reasonable for sharing input capture and fixture checks. |
| Add temporary internal resolver hooks rather than measure copied resolver code. | Keep the evidence; the hooks were removed as planned. |
| Treat proven public-route spellings as additional qualified names; require a member's qualification rather than its final component. | Consistent with qualified-name selection and alias routes to the original declaration. |
| Rank public modules, traits, variants, and trait methods after functions, structs, and enums. | Preserves the spec's preferred kinds while providing useful additional names. |
| Omit suggestions that remain ambiguous even with a path qualification. | A suggestion must identify its target; no new disambiguation syntax is needed. |
| Let the existing name glob's `*` cross `::` and include matching locals. | Keep the documented shared matcher semantics. |
| Rebuild after a blank-line span shift outside a body instead of extending the first fast path. | Conservative and consistent with the bounded body-edit proof. |
| Use Sniff's package table unchanged, including fixture workspaces, and report unlisted nested vendor packages as unseen inputs. | Accept the explicitly recorded measurement denominator. |
| Restrict searches for file-local declarations to their own files. | Appropriate for measured proven links; the reduction in cross-file name-only leads is recorded. |
| Count name-only sites rather than materialize millions of rows in measurements. | Preserves the measured proven-link quantity without charging unrelated allocation work. |
| Start the upkeep deadline after shared setup and add a 600-second equivalence run. | Produces a useful comparison; setup and the longer run are disclosed separately. |
| Replace the initially empty ownerless-fixture suggestion expectation with the public names the prover establishes. | Keep the corrected expectation rather than an uncomputed placeholder. |
| Initially prove ordinary public file modules and named, unrestricted, unconditional file-level re-exports; limit other route forms. | The spec permits incremental evidence coverage. |
| Expose partial first-use batches only when no complete head exists; retain captures needed by live link captures. | Keeps the last complete publication available while initial suggestions become useful. |
| Use a conservative textual macro/attribute guard in the trial, but require syntax-tree checks in production. | Keep the production contract, which avoids rejecting ordinary negation operators. |
| Scale declaration estimates across languages using the Rust-heavy sample; estimate only Rust links and label incomplete restaging as a lower bound. | Accept the clearly labeled estimate rather than treat it as a measured whole-repository peak. |
| Persist no relationship kind after the measured rebuild exceeded the budget. | Explicitly authorized by the spec's measurement-driven fallback. |
| Allow candidate-result body reuse for call, usage, and implementation evidence, but not inheritance evidence with no sampled site. | Keep the conservative treatment of unproven equivalence. |
| Keep dormant link tables and their two directional indexes in layout 2. | Fits the author's coordinated-layout ruling without requiring active link persistence. |
| Retain at most 64 candidate answers per checkout, each at most 4,096 rows; return larger answers without retention. | A bounded internal cache policy, not a limit on answers. |
| Remove secondary fact indexes and selected foreign keys; rely on indexed deletion order, validating readers, and inspection for those references. | The storage and deletion measurements justify the trade-off; preserve the stated integrity checks. |
| Add identity, capability-profile, scope-head, capture-file, fact-marker, and coverage-limit tables beyond the initial list. | Necessary supporting contracts, not additional user-facing scope. |
| Pin selected lookup indexes and run a full integrity check before upgrade. | Keep the measured access paths and verified migration boundary. |
| Make refresh the only capture entry point; require its capture for a current query; express suggestions as a query projection. | Clear separation between blocking capture and stored reads. |
| Default to an empty scope outside packages/areas; choose the deepest enclosing package for `--package PATH`. | Matches the intended contextual scope without an implicit repository scan. |
| Use array-only kinds, a separate authored-struct predicate, backslash refusal in path selectors, first-invalid-field reporting, and refusal of `public: false`. | Keep these specified interface details; they preserve explicit unknowns and avoid inventing a negative public-route proof. |
| Make named-capture lookup conflict with explicit scopes and disabled storage; allow uncached current queries. | A named capture determines its own scope and requires retained storage. |
| Add Darkmatter's planned scope-read classification instead of pretending these functions take path arguments. | The existing input-reading registry needs an accurate dependency description. |
| Unify limitation tokens with the library's snake_case reasons and replace a generic unsupported category with specific reasons. | Preserves typed author-facing diagnostics. |
| Identify captures by database UUID plus monotonic sequence; distinguish another database from a capture no longer retained. | Prevents reuse of an old capture identity after clear or database replacement. |
| Return on-demand link-input coverage without writing link rows; separate damaged units from incompatible schemas. | Keeps persistence, coverage, and cache refusal independent. |
| Filter suggestion permissions before the cap. | Required to keep denied rows out of results and out of available slots. |
| Delete and rebuild damaged facts/instances during repair; use left joins to detect dangling suggestion endpoints. | Keep both corrections rather than preserve or silently hide damage. |
| Refuse syntactically malformed Cargo manifests with their location; represent parsable but unresolved configuration as coverage limits. | A failed discovery is distinguishable from a partial answer; degraded discovery need not be invented here. |
| Preserve written-order unknown-member diagnostics as a production requirement although the trial's JSON map sorts keys. | Implement ordered input handling in the production validator; no author ruling is needed to keep the published contract. |
| Treat already-landed search-loop and runnable-test work as contracts to preserve rather than duplicate implementations. | Their delivery is an observed fact; layout-2 adaptation remains in the inventory stage. |
| Remove trial code and drafts, retaining measurements and the uncommitted Phase 4 work as a reproducible patch. | Follows the plan's cleanup requirement. Continuous production tests are due when production code lands. |
| Deliver maintenance and language feature tiers, then inventory/layout 2, name surfaces, remaining predicates/relations, and cross-package routes. | A reasonable staged order; Rendezvous remains outside it. |

The explicitly flagged alternatives—glob qualification boundaries,
malformed-manifest refusal, unknown-member order, dormant tables, and a
separate search-adaptation step—have safe recommendations above. None
requires a change to an author ruling.

Deferred work is accounted for as follows:

- Production maintenance, language feature tiers, layout-2 integration,
  query APIs, CLI, Darkmatter/DMLS/Claudine wiring, and cross-package proof
  belong to the five delivery stages. The planned CLI wiring tests belong
  with that CLI, including valid input, invalid glob, and conflicting scopes.
- Unsupported public-route forms remain typed limits. Inheritance-body
  reuse remains disabled because the comparison had no actual site.
- Production supplies the syntax-tree body guard, filesystem-free Biscuit
  File path matcher, authored-order validator, real cache-writer integration,
  and bounded deletion chunks. The trial's substitutions are disclosed.
- The expensive equivalence run was not repeated after changing name-only
  collection to counting; proven-link comparison does not depend on that
  collection. Phase 4 reused the recorded performance samples.
- The removed trial has no continuously compiled SQL tests. Its historical
  source and retained patch preserve reproducibility. This review does not
  require shipping the disposable harness as library code.
- Unrelated slow tests on Windows and WSL2 were not repaired; their recorded
  measurements are repeated below. Cross-OS production proof remains CI work.

## Findings

### R1-F1 — Aggregate publication accepts inputs invalidated after its claim

**Authority: spec.** “Use guarded publication so overlapping workers cannot
publish an older capture over a newer one.” The designed publication contract
also says an observed change after the claim must fail the head update. The
[aggregate publication SQL](tree-hugger/docs/cache-design/symbol-index.md#publishing-an-area-or-checkout)
checks only the head serial, omitting the invalidation serial checked by the
package publication.

**Defect class:** a publication path omits part of the observation guard.
This is **high** priority because an ordinary watched listing change can
invalidate captured inventory while its worker still publishes that inventory.

Reproduction: create the documented schema, publish one complete member,
claim the aggregate, and record a checkout-anchored listing input. Execute
“Recording an observed change” for that input before publication. The scope's
invalidation serial becomes 1 while the claim records 0. The aggregate head
update still affects one row and commits. The same sequence for a package
affects zero rows and rolls back.

| Child ID | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Package declaration publication | Listing changed after claim | Head update affects 0 rows; rollback | Same; clean |
| R1-F1.2 | Area declaration publication | Same recorded change | Head update affects 1 row; commits | Refuse publication and preserve the earlier head |
| R1-F1.3 | Checkout publication through the aggregate transaction | Same recorded change | Head update affects 1 row; commits | Same refusal as package publication |
| R1-F1.4 | Early advisory batches | Incomplete staging capture | Contract exposes only explicitly partial advisory evidence and retains any complete head | Clean by that narrower contract; does not certify current inventory |
| R1-F1.5 | Candidate retention and current lookup | Result tied to observed input digest | Contract requires the request's exact input digest and endpoint marker | Clean by that invariant; retention does not move a scope head |
| R1-F1.6 | Dormant link publication | Measured persistence policy | No link writer executes this path | No active sibling; keep its stated “same as declarations” guard aligned when editing the design |

The downstream decision is the scope-head replacement, followed by trust in
its coverage marker. A late listing event need not move the head serial,
so the head comparison alone cannot reject it.

**Smallest repair:** include the captured invalidation serial in the
aggregate head predicate, check the affected-row count, and roll back on a
mismatch, as the package transaction already does. Add the listing-change
case for aggregate scopes to the preserved design-verification evidence;
no production feature or new concurrency layer is needed.

### R1-F2 — Changes to external inputs never invalidate their captures

**Authority: spec.** Scope membership must preserve ignore handling, and
“Changes to file membership, module paths, resolver revisions or relevant
configuration invalidate the affected scope even when no source bytes
changed.” The design explicitly stores external inputs such as global ignore
files with `capture_input.anchor = 'absolute'`, but its
[observed-change SQL](tree-hugger/docs/cache-design/symbol-index.md#recording-an-observed-change)
hard-codes `i.anchor = 'checkout'`.

**Defect class:** change routing drops a supported input-identity category.
This is **high** priority: editing a global ignore file is a realistic change
to which files belong in the answer.

Reproduction: use a normal staged capture with a recorded global-ignore input
anchored at an absolute path. Deliver a change for that exact native path
through the documented update. The scope's serial stays 0 and package
publication succeeds. A checkout-anchored ignore input increments the serial
and suppresses publication. No malformed database or bypassed trigger is
needed.

All input kinds use the same validator and change-routing query. The sweep
varied the anchor for each kind; the source/config/listing/probe variants
confirm the shared decision rather than imply every deployment has external
inputs of each kind.

| Child ID | Site | Shape tested | Observed serial change | Expected |
| --- | --- | --- | --- | --- |
| R1-F2.1 | Source-input routing | Checkout / absolute anchor | 1 / 0 | 1 for either recorded identity |
| R1-F2.2 | Configuration-input routing | Checkout / absolute anchor | 1 / 0 | 1 for either recorded identity |
| R1-F2.3 | Ignore-input routing | Checkout / absolute anchor | 1 / 0 | 1 for either recorded identity |
| R1-F2.4 | Listing-input routing | Checkout / absolute anchor | 1 / 0 | 1 for either recorded identity |
| R1-F2.5 | Probe-input routing | Checkout / absolute anchor | 1 / 0 | 1 for either recorded identity |
| R1-F2.6 | Package publication after the change | Recorded ignore input; checkout / absolute | Refused / accepted | Refuse both stale claims |
| R1-F2.7 | Advisory/named freshness classification | Serial unchanged by an external event | The stated serial-based rule cannot classify this event as stale | Classify a capture predating the event as stale |
| R1-F2.8 | Current query fallback | Newly captured inputs differ from stored inputs | Contract resolves on demand on digest mismatch | Clean by the independent current-capture check |

**Smallest repair:** route changes with both anchor and native path identity,
including every observing scope of a shared external input. Preserve the
checkout filter for checkout-relative paths. Add a global-ignore change
control proving both publication rejection and stale advisory classification.
This is a change to the existing lookup, not a new watcher framework.

### R1-F3 — Stored declaration projections cannot return the promised complete records

**Authority: spec.** “Emit one record per declaration with its name,
qualification, kind, repository-relative path and source span.” The
[record contract](tree-hugger/docs/cache-design/symbol-index.md#records)
includes both byte offsets. Every full-record lookup projects `start_byte`
but omits `end_byte`; it also omits the stored simple `name`.

**Defect class:** the stored projection and its verification discard required
result fields. This is **high** priority because the ordinary exact-name path
cannot construct the specified record from its returned columns, and the
retained parity tests do not prove complete record equality.

Reproduction: stage the documented `rust-control` declaration
`src/alpha.rs#parse`, with span bytes `[23, 71)`, and execute each record
projection. Each returns a matching row, but its column names contain neither
`end_byte` nor `name`. In the retained Phase 4 patch, `Found` contains only
path, qualification, kind, instance, file version, and ID; `decode` checks
some span coordinates then discards them. The parity assertions therefore
cannot catch a missing or wrong returned span.

| Child ID | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F3.1 | Exact-name record lookup | `parse` | Match without simple name or ending byte | Complete declared record |
| R1-F3.2 | Prefix-glob record lookup | `par*` | Same omissions | Complete declared record |
| R1-F3.3 | Kind/flag record lookup | One matching kind with a known flag | Same omissions | Complete declared record |
| R1-F3.4 | Authored-struct record lookup | A matching authored-struct fact | Same omissions | Complete declared record |
| R1-F3.5 | Whole-name scan, aliases, and retained-match endpoint materialization | Shared record body in the trial | Inherit the exact-name projection's omissions | Materialize the same full record |
| R1-F3.6 | Path-prefix narrowing | Candidate instance IDs only | Intentionally returns a narrow candidate row | Clean if the subsequent full-record projection is corrected |
| R1-F3.7 | Public suggestion projection | Selector strings rather than records | No span is promised | Clean by its result contract |
| R1-F3.8 | Fact staging | Simple name and both byte offsets | All required values are stored | Clean; no schema extension is needed |

**Smallest repair:** add the existing `f.name` and `f.end_byte` values to the
shared full-record projection and its copies. Have the disposable verification
compare complete records, including both byte offsets and line/column points,
against uncached fixture records. Recheck a span-shift variant and the
projection's lookup plans. This needs no source reads on the stored path and
no broader test matrix.

### R1-F4 — A verified empty aggregate is always marked partial

**Authority: spec.** “Record an actual empty scope only after inventory and
requested coverage have been established.” Current expression functions must
return an empty array or null for a verified empty result. The
[aggregate coverage expression](tree-hugger/docs/cache-design/symbol-index.md#publishing-an-area-or-checkout)
requires `count(*) > 0` before it can produce `complete`, even when capture
inventory is explicitly complete and contains no member scopes.

**Defect class:** aggregation conflates established empty membership with
missing member evidence. This is **medium** priority because it requires an
empty scope, such as a newly initialized checkout with no eligible source
files.

Reproduction: establish a complete empty aggregate inventory, claim it, and
execute the aggregate publication fence with `inventory = 'complete'` and
zero `capture_scope` rows. It publishes `partial`, with zero files, rows, and
limits. There is no missing input to explain that result, and an effectful
lookup cannot yield the verified empty value the spec permits.

| Child ID | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F4.1 | Area aggregate coverage | Complete inventory, zero members | Partial, zero limits | Complete, zero matches |
| R1-F4.2 | Checkout aggregate coverage | Complete inventory, zero members | Partial, zero limits | Complete, zero matches |
| R1-F4.3 | Aggregate with a missing member head | One member without a marker | Partial | Same; clean |
| R1-F4.4 | Aggregate with partial member coverage | One partial member | Partial | Same; clean |
| R1-F4.5 | Aggregate with complete member coverage | One complete member | Complete | Same; clean |
| R1-F4.6 | Aggregate with a complete empty member | Member marker complete, zero files/rows | Complete | Same; clean |
| R1-F4.7 | Direct empty package publication | Complete inventory and zero declaration rows | Package transaction permits a complete zero-row marker | Same; clean by its explicit publication contract |
| R1-F4.8 | Expression empty-result admission | Requires complete current evidence | Correctly refuses partial evidence | Clean; fix the aggregate marker rather than relax this rule |

**Smallest repair:** let established complete empty membership produce a
complete zero-row marker, while missing inventory or any missing/partial
member remains partial. Include empty and missing-member controls together
in the design verification so the two states cannot be conflated again.

## Verification and requirement coverage

This review read the spec, plan, complete implementation log, measurement
reports, fixture record, planned topic, and the retained Phase 4 harness
patch. It also inspected current manifest/test placement and confirmed that
`git diff b782b83ac^ -- tree-hugger/lib tree-hugger/cli` is empty. There is
no remaining compiled symbol-index implementation to run through nextest;
restoring disposable code is not a production acceptance requirement here.

The review executed the topic's inherited and index SQL blocks in private
in-memory SQLite 3.46.1 databases, with foreign keys enabled. The schema has
124 objects including automatic indexes. Claim, publication, observed-change,
coverage-witness, and record-selection statements were extracted from the
topic rather than rewritten. The small review driver at
`/tmp/symbol-index-review-1.py` exercised the controls and variations reported
above. It changed no production source and performed no shared-cache writes.
The reproduction descriptions above are retained here independently of that
temporary driver.

| Requirement | Appropriate level and strongest evidence | Review result |
| --- | --- | --- |
| Measured size, upkeep, and first-use/stored suggestions | Recorded single-host release trial; raw JSON and estimates | Present; inputs, deadlines, lower bounds, and measured versus estimated figures are disclosed. The review parsed all four raw JSON reports. |
| Layout definition and migration/rollback | L1 SQLite execution; preserved Rust trial cells for verified upgrade, refusal, rollback, and old clients | Executable schema present; no new migration defect established. Bundled SQLite evidence is recorded by the implementer, not independently rerun here. |
| Coherent publication, interruption, and stale workers | L1 independent connections/transaction trials; direct SQL controls in this review | Package guard works; aggregate guard fails as R1-F1 describes. |
| Configuration, source, listing, and missing-input observations | L1 capture and change-routing checks | External-anchor invalidation fails as R1-F2 describes. |
| Name/path selection, aliases, flags, and both relation directions | Preserved L1 control-fixture and indexed/uncached comparisons | Selected identities are checked; complete result records need the stronger comparison in R1-F3. |
| Scope coverage and verified empty answers | L1 marker and aggregation checks | Missing and partial members remain partial; established zero-member aggregates fail under R1-F4. |
| Eviction, damaged units, clear, shared analyses, and read-only recovery | Preserved L1 layout/loader tests and published deletion order | No additional realistic defect established in this review. |
| Permission isolation and passive editor behavior | Designed host contract and future production-stage L1 checks | Delivery obligation is stated; this design change does not claim those runtime behaviors are shipped. |
| CLI output and editor functions | Designed interfaces; L1 wiring and L2 terminal checks assigned to their shipping stage | Appropriate deferral. There is no new styled runtime view or keyboard behavior here requiring current L2/L3 evidence. |

The input-robustness matrix does not add a production parser gate: the final
change introduces no compiled configuration/file-format reader. The removed
trial's selector-shape and stored-row tests remain inspectable in the patch;
their location, reason, explicit-null, empty-list, wrong-type, and schema
refusal checks were reviewed. The findings above concern the delivered SQL
contracts and incomplete result verification, not hypothetical adversarial
payloads. No formatter, commit, or cross-OS run was performed for this review.

### Reported slow tests

These measurements come from the implementation log. This review ran no Rust
suite and made no speed-repair attempt. These tests were outside this
feature's trial changes or measured on another OS, so they are informational
and do not block readiness. The log records no optimization attempts for
them. An em dash means no measurement was reported; the two package columns
are observations at different implementation phases, not before/after repair
results.

| Test | OS | Phase 1 package | Phase 1 alone | Phase 4 package |
| --- | --- | --- | --- | --- |
| `resolution_rust::cargo_build_selection_controls_live_and_pinned_module_placement` | Windows | 12.3 s | 3.1 s | 8.1 s |
| `resolution_rust::cargo_target_binaries` | Windows | 12.0 s | 3.1 s | 6.9 s |
| `resolution_rust::cargo_target_examples` | Windows | 11.7 s | 3.3 s | 11.7 s |
| `resolution_damaged_alternatives::a_named_route_around_damage_and_a_competing_export_keep_their_results` | Windows | 9.4 s | 4.1 s | 8.0 s |
| `resolution_rust::inline_path_selects_the_authored_directory_at_each_nesting_level` | Windows | 7.9 s | 1.9 s | — |
| `resolution_rust::cargo_target_duplicate_authored_names_are_checked_after_path_inference` | Windows | 7.9 s | 2.0 s | 5.5 s |
| `resolution_rust::cargo_target_benchmarks` | Windows | 7.3 s | 3.2 s | 11.7 s |
| `resolution_rust::cargo_target_integration_tests` | Windows | 6.9 s | 3.0 s | 11.8 s |
| `resolution_go::go_invalid_workspace_disables_resolution` | Windows | 6.8 s | 2.3 s | 5.4 s |
| `resolution_rust::cargo_build_invalid_or_unsupported_pinned_selection_cannot_prove_dangling` | Windows | 6.6 s | 1.6 s | — |
| `resolution_rust::impl_availability_follows_module_gates_to_their_descendants` | Windows | 5.8 s | 1.7 s | 6.2 s |
| `resolution_damaged_alternatives::a_redirect_to_a_recovered_module_proves_no_dangling_use` | Windows | 5.1 s | 1.4 s | 5.6 s |
| `resolution_rust::inline_path_reads_outer_and_inner_attributes_as_rust_syntax` | Windows | — | — | 9.6 s |
| `resolution_swift::swift_nested_go_cargo_node_and_python_packages_are_outside_both_inventories` | Windows | — | — | 8.4 s |
| `resolution_swift::swift_layout_labels_limit_proof_in_any_spelling_1` | Windows | — | — | 5.7 s |
| `resolution_damaged_alternatives::a_recovered_wildcard_branch_proves_no_dangling_use` | Windows | — | — | 7.8 s |
| `resolution_damaged_alternatives::recovered_python_and_rust_glob_branches_prove_no_dangling_use` | Windows | — | — | 5.5 s |
| `symbols_relations::generic_boundary::csharp::fits_selective` | WSL2 | 6.5 s | 1.9 s | 6.0 s |
| `symbols_relations::generic_boundary::csharp::fits_selected_owner` | WSL2 | 6.5 s | 1.9 s | 6.2 s |
| `symbols_cache::a_damaged_section_or_coverage_is_a_miss_and_is_replaced` | WSL2 | — | — | 6.3 s |
| `symbols_cache::oversized_owner_warm_hits::csharp` | WSL2 | — | — | 5.7 s |
| `symbols_relations::generic_boundary::csharp::overflows_complete` | WSL2 | — | — | 5.0 s |

The implementation log reports no Linux L1 test at or above five seconds.
The Phase 4 tests have no reported isolated measurements; the record does
not establish that their durations changed because of any repair.

## Implementation record correction

Corrected the implementation log's Phase 3 claim that a retired capture
produces `capture_not_retained`. Executing two package publications and then
the named-capture witness returned the earlier capture in `retired` state
with its complete marker. The log now distinguishes retirement from eviction
and includes a dated verification note. This is a record correction, not a
finding or human-review item. The specification was not edited.

## Recurrence and author decisions

This is the first review; there are no previous finding outcomes to verify
and no recurring finding class. All four findings are unblocked. No item
requires an author ruling or a separate post-cycle human review.

## Repair

> **started at:** 2026-12-17T01:20:33-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Aggregate publication accepts inputs invalidated after its claim. Class: a head-moving publication checks the head serial but omits the invalidation serial recorded at claim. Scan: `grep -n "UPDATE scope_head SET" symbol-index.md` found 3 publication head updates, 1 visibility head update, and 2 advisory-pointer updates | fixed | All 7 children closed. Aggregate and link head updates now carry `(SELECT invalidation_serial …) = :base_invalidation_serial`, as the package update does. The `symbol_index_design` L1 module runs the documented SQL verbatim; against the pre-repair topic, the area, checkout and link guard tests fail |
| R1-F1.1 | Package declaration publication: listing changed after claim; head update affects 0 rows, rollback | clean | `symbol_index_design::a_package_publication_after_a_recorded_listing_change_is_refused`: listing input, routed change, serial 1, publication refused, earlier head kept (passes before and after the repair) |
| R1-F1.2 | Area declaration publication: same change must refuse and keep the earlier head | fixed | Publishing an area or checkout: CAS on `:scope` adds the invalidation predicate; `changes()`/rollback prose added. `symbol_index_design::an_area_publication_after_a_recorded_listing_change_is_refused` (control publishes; changed claim refused; earlier area head kept); fails on pre-repair topic |
| R1-F1.3 | Checkout publication through the aggregate transaction: same refusal | fixed | Same statement serves checkout scopes. `symbol_index_design::a_checkout_publication_after_a_recorded_listing_change_is_refused`; fails on pre-repair topic |
| R1-F1.4 | Early advisory batches: only explicitly partial advisory evidence; complete head retained | clean | The advisory pointer moves only while `head_capture_id IS NULL`, with a `partial` suggestions marker; readers classify it by the serial rule. `symbol_index_design::an_early_advisory_batch_never_replaces_a_complete_head` proves both the pointer set with no head and the pointer not set over a complete head |
| R1-F1.5 | Candidate retention and current lookup: bound to the exact input digest and endpoint marker | clean | Contract: `candidate_result` is unique by `(checkout, query_digest, input_digest, profile, revision)`; the lookup requires the exact `:inputs` digest and a complete endpoint marker (`Retaining a candidate result`, `Candidate results`). It moves no head, so it has no publication guard to omit |
| R1-F1.6 | Dormant link publication: the prose says "the same as declarations", but the shown head update omits the invalidation predicate; it must carry the same guard | fixed | Publishing links (dormant): head update adds the invalidation predicate; prose now says "including the invalidation-serial guard". `symbol_index_design::a_dormant_link_publication_carries_the_same_invalidation_guard` (control 1 row, after the serial moves 0 rows); fails on pre-repair topic |
| R1-F1.7 | Eviction visibility head update (`head_capture_id = NULL`): not a publication; it must still make in-flight publishers fail | clean | Visibility increments `head_serial`, so any earlier claim fails its CAS. `symbol_index_design::eviction_visibility_makes_an_in_flight_publication_fail` runs the documented visibility statement |
| R1-F2 | Changes to external inputs never invalidate their captures. Class: change routing matches a recorded input on only one identity category (anchor) and one checkout, which drops observers of a shared input. Scan: `grep -n "i.anchor\|anchor = "` found 1 routing query; the staging insert writes only `checkout` source inputs | fixed | All 10 children closed. `Recording an observed change` now routes by `:path` + `:checkout` for `checkout`-anchored inputs and by `:absolute_path` in every checkout for `absolute`-anchored inputs. A recursive step adds published aggregates that witnessed an affected capture. The real plan is documented and asserted (index seeks on `capture_input_path` and `capture_scope_witnessed`); the `scope.invalidation_serial` description is updated |
| R1-F2.1 | Source-input routing, checkout and absolute anchors: serial +1 for either | fixed | `symbol_index_design::every_input_kind_is_routed_for_either_anchor`, `source` row: serial 1 for both anchors; stale claim refused |
| R1-F2.2 | Configuration-input routing, both anchors: serial +1 | fixed | Same test, `config` row |
| R1-F2.3 | Ignore-input routing, both anchors: serial +1 | fixed | Same test, `ignore` row |
| R1-F2.4 | Listing-input routing, both anchors: serial +1 | fixed | Same test, `listing` row |
| R1-F2.5 | Probe-input routing, both anchors: serial +1 | fixed | Same test, `probe` row. Against the pre-repair topic this test fails on the absolute anchor |
| R1-F2.6 | Package publication after an ignore change, both anchors: refused | fixed | Same test asserts publication is refused for each kind and anchor. `symbol_index_design::an_unrelated_or_other_checkout_path_routes_nowhere` covers the missing-result direction: the same relative path in another checkout, an absolute key spelled like a relative one, and an unrelated path leave the serial at 0, and the claim publishes |
| R1-F2.7 | Advisory/named freshness: a capture predating an external event classifies `stale` | fixed | The serial rule in `When an answer is trusted` now sees external events. `symbol_index_design::a_published_capture_predating_an_external_change_reads_as_stale`: scope serial > the capture's `base_invalidation_serial` after a global-ignore change |
| R1-F2.8 | Current query fallback: digest mismatch resolves on demand | clean | Contract: a `Current` read compares the request's own observations with `capture_input` rows of both anchors and resolves on demand on any mismatch; it does not depend on the serial |
| R1-F2.9 | Shared external input (one global ignore file) observed by captures of two checkouts: both scopes invalidated, whichever checkout the watcher reports | fixed | The `absolute` branch has no checkout filter. `symbol_index_design::a_shared_global_ignore_change_invalidates_every_observing_checkout`: packages in checkouts 1 and 2 both reach serial 1 from one event |
| R1-F2.10 | Aggregate (area/checkout) captures that witnessed a member capture which read the changed input: the aggregate scope is invalidated too, so its advisory read reports `stale` | fixed | Recursive `affected` step through `capture_scope.witnessed_capture_id`. Decision: invalidate transitively (area, then the checkout that witnessed the area), because an aggregate answers from its witnessed captures. The alternative, leaving aggregates `unknown`, is not the spec's "classify as stale". `symbol_index_design::an_aggregate_that_witnessed_an_affected_member_reads_as_stale`: package, area and checkout serials all 1. An in-flight aggregate claim has no `capture_scope` rows until it publishes, so this affects only freshness, not publication |
| R1-F3 | Stored declaration projections cannot return the promised complete records. Class: a stored record projection returns fewer fields than the record contract, so the reader cannot build the record from stored columns. Scan: `grep -c "f.start_byte, f.start_line" symbol-index.md` = 4 full-record projections | fixed | All 10 children closed. The four full-record projections now select `f.name` and `f.end_byte`. A record projection by instance ID is added, with its join order pinned by `CROSS JOIN` (unpinned, SQLite scanned every `capture_file` row of the capture first). Every instance-ID path is routed through it |
| R1-F3.1 | Exact-name record lookup returns a complete record | fixed | `symbol_index_design::every_record_projection_returns_the_complete_record`, exact name: decodes by column name and compares the whole record (ID, name, qualified name, kind, path, both bytes, both points) with an independently stated `parse` record |
| R1-F3.2 | Prefix-glob record lookup returns a complete record | fixed | Same test, prefix glob `alpha::par*` |
| R1-F3.3 | Kind/flag record lookup returns a complete record | fixed | Same test, kinds `[0]` with `docblocked: false` |
| R1-F3.4 | Authored-struct record lookup returns a complete record | fixed | Same test, authored struct |
| R1-F3.5 | Whole-name scan, aliases, and retained-match endpoint materialization use the same full record | fixed | New by-instance projection; the whole-name-scan and alias prose now points to it. Same test, by-instance row with IDs from both captures: the `capture_file` join returns only the read capture's record |
| R1-F3.6 | Path-prefix narrowing returns candidate rows, then the full-record projection | clean | Path narrowing still returns candidate IDs; the prose now names the by-instance materialization. Same test runs the documented path-glob narrowing, then the by-instance projection: complete shifted record |
| R1-F3.7 | Public suggestion projection: selector strings only | clean | Contract: `get_public_symbols()` returns selector strings, not records (spec, `Public names and suggestions`) |
| R1-F3.8 | Fact staging stores the simple name and both byte offsets | clean | The test stages through the documented `Staging declarations` block verbatim; both projections read `name`, `start_byte` and `end_byte` back from the facts it wrote |
| R1-F3.9 | Relationship lookups (both directions) return instance IDs only; their records must be materialized through the full projection | fixed | The relationship lookups return owner/target instance IDs; the new paragraph names "either direction of a relationship" and candidate `match` rows as materialized through the by-instance projection |
| R1-F3.10 | The verification compares complete records (both byte offsets, line/column points, name) against independently stated fixture records, including a span-shift variant and the lookup plans | fixed | Durable, continuously compiled L1 verification instead of the removed disposable harness. Span-shift variant: a second capture at `[40, 88)`, lines 3–5, while the first capture still returns `[23, 71)`. `symbol_index_design::the_record_projections_use_their_documented_plans` asserts the documented `EXPLAIN QUERY PLAN` of the exact, glob, kinds, authored-struct, by-instance and change-routing statements under the bundled SQLite 3.45; Python SQLite 3.46.1 printed the same new plans |
| R1-F4 | A verified empty aggregate is always marked partial. Class: aggregate coverage derives completeness from member rows alone, which conflates "no members" with "missing member evidence" and ignores the aggregate's own inventory state. Scan: one aggregate coverage expression (`count(*) > 0`) and one membership source (`s.area_scope_id = :area`) | fixed | All 12 children closed. Coverage is `complete` only when `:inventory = 'complete'` and every recorded member is complete, so zero members give complete-empty. Members come from `:members` (the inventory), the aggregate's own limits are counted, and the CAS is keyed on `:scope` |
| R1-F4.1 | Area aggregate, complete inventory, zero members: complete, zero rows | fixed | `symbol_index_design::a_complete_inventory_with_no_members_is_a_verified_empty_aggregate`, area: `(complete, 0, 0, 0)`; fails on pre-repair topic |
| R1-F4.2 | Checkout aggregate, complete inventory, zero members: complete, zero rows | fixed | Same test, checkout scope |
| R1-F4.3 | Aggregate with a missing member head: partial | clean | `symbol_index_design::aggregate_coverage_follows_its_members_and_its_own_inventory` "missing member head": partial |
| R1-F4.4 | Aggregate with a partial member: partial | clean | Same test, "partial member": partial |
| R1-F4.5 | Aggregate with a complete member: complete | clean | Same test, "complete member": complete |
| R1-F4.6 | Aggregate with a complete empty member: complete | clean | Same test, "complete empty member": complete |
| R1-F4.7 | Direct empty package publication: complete zero-row marker permitted | clean | `symbol_index_design::an_empty_package_publishes_a_complete_zero_row_marker`: `(complete, 0, 0, 0)` |
| R1-F4.8 | Expression empty-result admission requires complete current evidence | clean | Contract unchanged: verified empty still requires a complete marker for every predicate family; the trust rule now names the aggregate case (F4.11) |
| R1-F4.9 | Aggregate whose own inventory is `incomplete` while every recorded member is complete: partial, never complete | fixed | Same table test, "incomplete inventory, complete member" and "incomplete inventory, no members": both partial. Before the repair the first would have been complete |
| R1-F4.10 | Membership source: `scope.area_scope_id` cannot name a checkout's members (a checkout would read as zero members and, once F4.1/F4.2 hold, as complete-empty), and keeps a removed package's lingering scope row; members must come from the capture's inventory | fixed | Membership from `json_each(:members)`; prose defines area and checkout members. Decision: the inventory's list, not `scope.area_scope_id`, which cannot name a checkout's members and keeps a removed package's row. `symbol_index_design::aggregate_membership_comes_from_the_inventory_and_counts_its_own_limits`: scope 4 still names the area but is not witnessed |
| R1-F4.11 | Trust rule "A zero-row answer is verified empty … for an area": must admit a zero-member complete aggregate | fixed | `When an answer is trusted` now states the aggregate rule: complete inventory and every recorded member complete; zero members is verified empty; a headless member stays partial |
| R1-F4.12 | Aggregate `limits` count omits the aggregate's own typed limits (for example its `missing_inventory`) | fixed | `limits` adds the aggregate's own `coverage_limit` count. Same test: own `missing_inventory` gives `(partial, 1, 1, 1)` |

> **inventory complete:** 42 rows

### Outcome

**Complete.** Elapsed: about 10 minutes (01:20 to 01:30).

Parent findings: 4 total = 4 fixed + 0 already fixed + 0 blocked + 0
unresolved + 0 disputed. No finding or child row remains open.

The repair is confined to the design topic and one new L1 test module, so
no cross-OS check was needed. None of the criteria applies: there is no
production path, file-system, process or terminal code, no OS-specific
code, and the blast radius is one package. The test runs SQL in an
in-memory database and compares no rendered paths.

Final verification, run on Linux:

- `just test-slice 'test(/^symbol_index_design::/)'`: 17 of 17 passed. Run
  against the pre-repair topic, the 12 tests covering repaired sites
  failed and the 5 clean-site controls passed.
- `just test` (tree-hugger): 7,393 run, 7,393 passed, 0 skipped. No L1
  test at or above 5 s.
- `just lint` (tree-hugger): passed.
- `just check-tier-coverage tree-hugger`: 0 stranded tests.
