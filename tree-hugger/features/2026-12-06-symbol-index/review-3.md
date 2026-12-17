---
$schema: feature-review.yaml
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: "2026-12-17T01:48:48-08:00"
spec: 2026-12-06-symbol-index/spec.md
implemented: false
description: "A **feature** review of `2026-12-06-symbol-index/spec.md`"
feature: 2026-12-06-symbol-index/review-3.md
previous: 2026-12-06-symbol-index/review-2.md
---

# Review 3: symbol index

**Ready for the deliverable this specification defines.** All three
findings carried by review 2 are verified fixed, and this review found no
new defect requiring repair.

The specification's “Delivery and acceptance” defines the deliverable as
the storage schema, query and refresh contracts, measurements, and staged
delivery plan. This assessment approves that design; it does not claim
that the planned production index, `hug index` commands, Darkmatter
functions, or editor worker have shipped. Their runtime checks remain
assigned to the delivery stages in the implementation log.

## Previous Finding Verification

The required instances are the child rows of the **Finding Ledger** in
[review-2.md](./review-2.md). I checked the SQL and assertions rather than
using `result: fixed` as evidence. All 27 continuously compiled design
tests passed in an independent Linux run. The table also records the
earlier findings that review 2 had already closed, so their relationship
to the carried findings is explicit.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R1-F2 — Aggregate observers of retired member captures miss recorded changes** | R1-F2.1–R1-F2.16: five input kinds, both anchors, direct/shared inputs, publication and freshness consumers, retired members and intermediate aggregates, replacement-head isolation, prose, and aggregate retirement | **verified fixed** | Both routing seeds include retained retired captures; recursion traverses published and retired aggregates; only active readers increment their scope serial. The input, shared-input, retired-member and retired-intermediate tests pass. The aggregate publication transaction now retires its previous head. Detailed checks below cover every child. | None. The previously partial repair is now complete; no new sibling was found. |
| **R2-F1 — Completion-marker withdrawal stops before enclosing checkout scopes** | R2-F1.1–R2-F1.19: eight withdrawal origins, three aggregate shapes, membership removal, candidate lookup and retention, coverage witnesses, retired-member eviction, family isolation, fact markers, and prose | **verified fixed** | The shared delete trigger explicitly traverses the entire witness chain in both statements. Tests check actual coverage and candidate lookup SQL after withdrawal, not just intermediate marker counts. The independent seven-family check also passes with recursive triggers off. | None. |
| **R2-F2 — First aggregate publication can certify an invalidated member** | R2-F2.1–R2-F2.12: first area/direct checkout/nested checkout, five kinds and both anchors, existing-witness controls, package and own-input guards, coverage admission, dormant links, candidate retention, retry, advisory batches, and prose | **verified fixed** | Aggregate publication checks each adopted member's captured serial against that member's scope serial. All 30 first-publication cases refuse stale adoption, leave no head or marker, and publish after refreshing the member chain. Replacement controls and both dormant-link tests pass. | None. |
| **R1-F1 — Aggregate publication accepts inputs invalidated after its claim** | R1-F1.1–R1-F1.7, already closed by review 2: package/area/checkout guards, advisory batches, candidate/current invariants, dormant links, eviction visibility | **verified fixed** | The corresponding package, area, checkout, advisory, link and eviction tests still pass. Current answers retain their independent input-observation comparison. R2-F2's formerly missing member check is now also repaired. | None. |
| **R1-F3 — Stored declaration projections cannot return the promised complete records** | R1-F3.1–R1-F3.10, already closed by review 2: all full-record projections and their ID-selecting consumers | **verified fixed** | `every_record_projection_returns_the_complete_record` compares all fields in old and shifted-span captures, including path narrowing and exclusion of the other capture's instance. The five complete projections retain simple name, both byte offsets and both points; the documented plans pass. | None. |
| **R1-F4 — A verified empty aggregate is always marked partial** | R1-F4.1–R1-F4.12, already closed by review 2: empty scopes, missing/partial/complete members, inventory membership, own limits, and admission rules | **verified fixed** | Empty package/area/checkout tests, the member/inventory matrix, and the inventory-derived membership/limit test pass. The trust contract distinguishes established empty membership from missing evidence. | None. |

There were no blocked findings or pending author rulings to unblock. The
author's layout-2 ruling in the specification remains unchanged.

### Required instance checks: R1-F2

| Ledger children | Checked sites and evidence | Result |
| --- | --- | --- |
| R1-F2.1–R1-F2.5 | `every_input_kind_is_routed_for_either_anchor` exercises source, configuration, ignore, listing and probe observations through both routing arms. The predicates match path identity independently of presence state. | Expected serial increment for all ten combinations. |
| R1-F2.6 | The same matrix refuses publication after the event; `an_unrelated_or_other_checkout_path_routes_nowhere` checks unrelated and other-checkout controls. | Affected publication refused; unrelated claim remains publishable. |
| R1-F2.7–R1-F2.8 | Direct published freshness test and “When an answer is trusted”: advisory/named reads use serial evidence; current queries independently compare admitted observations and resolve on demand on a mismatch. | Stale direct read; current-query proof remains independent. |
| R1-F2.9 | `a_shared_global_ignore_change_invalidates_every_observing_checkout`. | Both observing checkouts invalidate. |
| R1-F2.10 | `an_aggregate_reading_a_retired_member_is_invalidated_by_its_change`: five kinds × two anchors × area, direct checkout and checkout through area. The active-member control also passes. | All 30 retired-member cases increment every observing aggregate and satisfy its stale-read comparison. |
| R1-F2.11–R1-F2.12 | `a_retired_capture_does_not_make_its_replacement_read_stale` and `routing_passes_through_a_retired_intermediate_aggregate`. | A replacement that never read the path stays unaffected; a checkout still reading the retired chain invalidates. |
| R1-F2.13–R1-F2.14 | Those tests compare observing scopes' serials with the captures' base serials. The editor flow queues refresh on that same stale result. | Freshness and its planned refresh consumer agree. |
| R1-F2.15–R1-F2.16 | Scope/routing prose, the explicit retire statement in aggregate publication, and the retired-intermediate test's state assertions. | Prose matches routing; replaced package and area heads are actually retired. |

### Required instance checks: R2-F1

| Ledger children | Checked sites and evidence | Result |
| --- | --- | --- |
| R2-F1.1–R2-F1.8 | `every_withdrawal_reaches_every_aggregate_that_reads_the_member`: analysis deletion, file-version invalidation, instance repair, capture-file removal, input replacement, limit insertion, eviction visibility and direct marker deletion. | All eight origins withdraw every dependent marker in every supported aggregate shape. |
| R2-F1.9–R2-F1.10 | One-edge controls in that matrix and `removing_an_area_membership_row_withdraws_the_area_and_its_checkout`. | Both direct aggregate shapes work; removing area membership withdraws area/checkout proof while preserving the package's proof. |
| R2-F1.11–R2-F1.15 | Each origin checks package/area/checkout candidates through “Candidate results,” the top scope through “Coverage witness,” and the retention admission statement. | Old candidate lookup misses, top coverage is no longer complete, and new retention is refused. |
| R2-F1.16 | `evicting_a_retired_member_withdraws_the_aggregates_still_reading_it`. | Observing area and checkout lose proof; replacement package keeps its marker. |
| R2-F1.17 | `another_family_withdrawal_leaves_aggregate_declarations_alone`, plus independent execution for all seven coverage families. | Same-family withdrawal propagates transitively; other families' declaration proof remains intact. |
| R2-F1.18 | The three `symbol_fact_*` triggers and fact staging. Fact markers belong to individual analyses; aggregates witness capture coverage rather than holding fact markers. | Separate per-analysis contract remains intact. |
| R2-F1.19 | Trigger table, aggregate-publication paragraph and eviction visibility instructions. | All describe transitive withdrawal with recursive triggers off. |

### Required instance checks: R2-F2

| Ledger children | Checked sites and evidence | Result |
| --- | --- | --- |
| R2-F2.1–R2-F2.3 | `a_first_aggregate_publication_refuses_a_member_changed_after_its_claim`: first area, first direct checkout and first checkout through an existing area, for all five input kinds and both anchors. | All 30 stale adoptions refused. |
| R2-F2.4–R2-F2.6 | Direct package input matrix, own-listing package/area/checkout tests, and `a_replacement_aggregate_refuses_a_member_changed_after_its_claim`. | Existing guards still refuse changed inputs and preserve earlier heads. |
| R2-F2.7 | First-publication matrix checks rollback leaves neither a head nor the refused capture's declarations marker. | No coverage/freshness consumer can certify the refused publication. |
| R2-F2.8 | `a_links_publication_refuses_declarations_already_stale_at_its_claim` and the existing dormant-link guard control. | Both already-stale endpoint and post-claim change are refused. |
| R2-F2.9 | Candidate retention/lookup SQL and unchanged exact-input-digest contract; R2-F1's tests exercise endpoint-marker loss through retention and lookup. | Retained answers adopt no independent serial-based freshness and cannot use withdrawn endpoint proof. |
| R2-F2.10 | Each first-publication case refreshes its member chain and retries with a fresh claim. | All 30 retries publish complete. |
| R2-F2.11–R2-F2.12 | Early-advisory test and aggregate publication's member-check/retry explanation. | Advisory batches still preserve a complete head; prose explains the repaired first-publication window. |

## Unblocked Findings

None.

## Blocked Findings

None. No decision requires interrupting the author.

## Recurrence

No finding recurs in this review. The retired-member routing defect was a
partial repair in review 2 and is now verified fixed. The two siblings
newly identified in review 2—transitive evidence withdrawal and first-time
member adoption—are also verified fixed. No additional sibling was found
in the reviewed publication, routing, marker, freshness or candidate sites.

## Verification and requirement coverage

Reviewed the specification, plan, both earlier reviews and their repair
ledgers, implementation decisions and delivery record, design topic, test
module and target registration, spike summary, fixture/input records, and
retained trial evidence. The four raw measurement reports still parse as
JSON. The expensive historical measurements were not rerun; estimates and
deadline-limited measurements remain labeled as such.

| Requirement | Appropriate verification and evidence | Assessment |
| --- | --- | --- |
| Storage size, upkeep and first/stored suggestions | Recorded single-host release trials and raw reports | Measurements support the decided declarations-only policy, bounded suggestions and conservative body guard. No new performance claim is made. |
| Layout upgrade, refusal and rollback | Retained Phase 4 L1 trial evidence and documented transaction/compatibility rules | The coordinated layout-2 ruling is preserved; foreign/unknown files remain untouched and old tools retain uncached fallback. |
| Publication and observed-input invalidation | L1 execution of the topic's SQL on bundled SQLite | All direct and aggregate guards, retired-member routes and retry cases pass. |
| Complete records, ordering and query paths | L1 complete-field comparisons, old/new spans, membership narrowing and actual query plans | Pass; the shared projections preserve the record contract. Native-path ordering remains an explicit production-stage requirement. |
| Empty and partial scopes | L1 package/aggregate coverage matrices | Verified empty and missing evidence remain distinct. |
| Maintenance and retained evidence | L1 withdrawal matrix and independent SQLite execution | Transitive invalidation and candidate admission pass; seven-family withdrawal and clear controls also pass. |
| Selector, permission host, passive editor and author-facing errors | Designed contracts, retained trial checks, and named shipping-stage tests | Remain planned with explicit refusals, read admission, passive no-effects behavior and typed error registration. No runtime parser or editor feature ships in this deliverable. |
| Terminal behavior | L2 checks assigned to the shipping CLI stages | This change emits no new terminal UI. No key handling requires L3 verification here. |

Commands independently run on Linux:

- From `tree-hugger/`, `just test-slice 'test(/^symbol_index_design::/)'`:
  **27 passed**, 7,376 tests outside the slice not selected. The longest
  selected test took **0.306 s**; none reached five seconds.
- From the repository root, `just check-tier-coverage tree-hugger`:
  **zero stranded tests**. `lib/Cargo.toml` declares `tests/l1/main.rs`,
  which declares `symbol_index_design`; no feature or tier marker
  excludes these tests.
- Independent one-shot Python execution against SQLite **3.46.1**,
  foreign keys on and recursive triggers off: extracted the schema,
  claim, publication and clear SQL verbatim from the topic; published
  package → area → checkout; withdrew each of the seven marker families
  separately; verified transitive same-family removal and declaration
  isolation for the other six families. Then executed `clear` for each
  case: captures removed, capture-ID allocator preserved at 4, and
  `foreign_key_check` empty. All seven cases passed.

The broader suite and lint results in review 2's repair remain reported
evidence, not reruns claimed by this review. This review changes only its
own report and review 2's `next` link. The specification, production
source, test module and shared cache were not changed.

### Input robustness matrix

No production configuration loader, deserializer or file-format reader
is added by this design deliverable. The SQL-fence reader is a test helper,
not a runtime configuration boundary. The production matrix therefore
does not add a gate here. The planned shared selector validator and
stored-row decoder retain the explicit absent/null/type/empty outcomes
and refusal locations reviewed previously; the removed trial's checks
remain recorded in the implementation log and retained patch.

### Implementation record accuracy

The dated corrections already in the implementation log correctly
separate the removed trial from the continuously compiled design tests.
This review found no additional verified false behavior statement in the
implementation record requiring an in-place correction. The earlier
17-test run remains a historical measurement; this review independently
ran the current 27 tests.

### Reported slow tests

No selected test was slow in this review. The earlier reported tests below
are repeated from review 2. They concern unchanged suites on other operating
systems and do not block readiness. No speed-repair attempt is recorded,
and this review made none. A dash means no measurement was reported. The
phase columns are separate observations, not before/after repair timings;
Phase 4 has no reported isolated measurements.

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
