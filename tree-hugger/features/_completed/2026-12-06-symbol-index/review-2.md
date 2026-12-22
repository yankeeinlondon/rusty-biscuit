---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F2
      priority: high
      description: Aggregate observers of retired member captures miss recorded changes
      result: fixed
    - id: R2-F1
      priority: high
      description: Completion-marker withdrawal stops before enclosing checkout scopes
      result: fixed
    - id: R2-F2
      priority: high
      description: First aggregate publication can certify an invalidated member
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: true
created: "2026-12-17T01:30:28-08:00"
spec: 2026-12-06-symbol-index/spec.md
implemented: true
description: "A **feature** review of `2026-12-06-symbol-index/spec.md`"
feature: 2026-12-06-symbol-index/review-2.md
previous: 2026-12-06-symbol-index/review-1.md
next: 2026-12-06-symbol-index/review-3.md
implemented-by: claude/opus
repaired-on: "2026-12-17T01:39:40-08:00"
---

# Review 2: symbol index

The design is **not production ready**. Three unblocked findings remain:
change notifications miss aggregates that still read a retired member,
completion-marker withdrawal stops after one membership step, and a first
aggregate publication can adopt a member invalidated after its claim. These
are ordinary refresh and maintenance sequences, not malformed inputs.
An aggregate here is an area or checkout snapshot assembled from member
snapshots rather than a copy of their declaration rows.

The specification's “Delivery and acceptance” defines this feature's
output as a measured storage design, query and refresh contracts, and a
staged delivery plan. The production index, CLI, expression functions and
editor worker remain planned. Their absence is not a finding here. The
layout-2 ruling and measurement-driven choice to keep relationships on
demand remain accepted; no author decision needs reopening.

## Previous Finding Verification

The required instances below come from the **Finding Ledger** in
[review-1.md](./review-1.md), including the children added during repair.
The repair's `result: fixed` entries were treated as claims. All 17
continuously compiled design tests were independently run; the additional
SQL reproductions below check the uncovered cases.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R1-F1 — Aggregate publication accepts inputs invalidated after its claim** | R1-F1.1–R1-F1.7: package, area and checkout head guards; early advisory batches; candidate/current digest invariants; dormant link guard; eviction visibility | **verified fixed** | Package, area, checkout and dormant-link SQL now compare both serials. The corresponding four design tests pass. `an_early_advisory_batch_never_replaces_a_complete_head` and `eviction_visibility_makes_an_in_flight_publication_fail` pass. Candidate retention requires the exact input digest and complete endpoint marker and moves no scope head. | None of those required instances remains. **R2-F2** is a newly found sibling: member inputs absent from an in-flight aggregate's own change-routing records. The corrected guard cannot reject a change that never reaches its scope serial. |
| **R1-F2 — Changes to external inputs never invalidate their captures** | R1-F2.1–R1-F2.10: five input kinds and both anchors; package rejection; advisory/named freshness; independent current fallback; shared external inputs; aggregate observers | **partially fixed** | R1-F2.1–R1-F2.9 pass the tests and contract checks described below. R1-F2.10 works while the witnessed member remains `published`; the new SQL driver verifies package → area → checkout for every kind and anchor. After the package publishes a replacement, the same event increments only the package serial, leaving its observing aggregates at zero. | R1-F2.10 still fails for an aggregate reading a now-`retired` member. Carried under **R1-F2**. This is a remaining case of the required observer contract, not a regression introduced by the repair. |
| **R1-F3 — Stored declaration projections cannot return the promised complete records** | R1-F3.1–R1-F3.10: exact, prefix, kinds/flags, authored struct, instance materialization, path narrowing, suggestions, fact staging, relationship consumers and complete-record verification | **verified fixed** | All five full-record projections include `name`, both byte offsets and both points. `every_record_projection_returns_the_complete_record` stages through the topic's SQL and compares all record fields in captures at bytes `[23,71)` and `[40,88)`; it also exercises path narrowing and excludes the other capture's instance. `the_record_projections_use_their_documented_plans` passes. Alias, whole-name, relationship and candidate ID consumers are explicitly routed through that complete projection. Suggestions promise strings only. | None. |
| **R1-F4 — A verified empty aggregate is always marked partial** | R1-F4.1–R1-F4.12: empty area/checkout, missing/partial/complete/empty members, empty package, expression admission, incomplete own inventory, inventory-derived membership, trust rule and own limits | **verified fixed** | Empty aggregates and packages return `(complete,0,0,0)`. The six-case `aggregate_coverage_follows_its_members_and_its_own_inventory` matrix preserves partial results for missing/partial members and incomplete inventory. `aggregate_membership_comes_from_the_inventory_and_counts_its_own_limits` excludes the lingering removed-package scope and counts the aggregate's own limitation. The trust rule now admits established empty membership. All these tests pass. | None of these publication-time coverage cases remains. R2-F1 concerns a later withdrawal of a member's evidence. |

There are no earlier reviews or author rulings in this directory beyond
review 1, and no previously blocked finding to unblock.

## Unblocked Findings

### R1-F2 — Aggregate observers of retired member captures miss recorded changes

**Authority: spec.** “Changes to file membership, module paths, resolver
revisions or relevant configuration invalidate the affected scope even
when no source bytes changed.” Review 1's required instance R1-F2.10 also
requires an aggregate that witnessed an affected member to become stale.
The repaired [observed-change query](tree-hugger/docs/cache-design/symbol-index.md#recording-an-observed-change)
in Tree Hugger starts only from `staging` and `published` captures. It
cannot follow an aggregate's retained witness to a member that a normal
package refresh has made `retired`.

**Defect class:** input-change routing excludes a retained dependency
state that published consumers still read. **Priority: high.**

Reproduction, using the documented claim and publication SQL:

1. Publish package capture P1 with a recorded source or global-ignore input.
2. Publish an area A1 witnessing P1, and a checkout C1 witnessing A1.
3. Publish package replacement P2 with the same recorded input. The package
   transaction retires P1; A1 and C1 continue to read P1's rows by design.
4. Deliver a change for that input through “Recording an observed change.”

Observed serials are **package 1, area 0, checkout 0**. The event starts
from P2, but A1's `capture_scope` row points to P1. P1 is excluded before
traversal. The same failure occurs for a checkout witnessing the package
directly. An advisory or named read of A1/C1 has neither a newer head nor
a moved serial, so the documented freshness rule returns `unknown`
instead of `stale`. The editor's stale-result refresh decision loses this
notification too. Current queries retain their separate digest check.

The sweep used the same fixture and one changed observation for all five
input kinds, both anchors and all three aggregate shapes. Ordinary
published-member controls also exercised every kind and anchor.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F2.1 | Source routing | Checkout and absolute input; active member | Serial increments for either anchor | Same; clean |
| R1-F2.2 | Configuration routing | Same, `config` | Serial increments for either anchor | Same; clean |
| R1-F2.3 | Ignore routing | Same, `ignore` | Serial increments for either anchor | Same; clean |
| R1-F2.4 | Listing routing | Same, `listing` | Serial increments for either anchor | Same; clean |
| R1-F2.5 | Missing-path/probe routing | Same, `probe` | Serial increments for either anchor | Same; clean; path identity is independent of recorded presence state |
| R1-F2.6 | Package publication | Change after package claim; each kind and anchor | Publication refused; unrelated/other-checkout paths do not invalidate | Same; clean |
| R1-F2.7 | Direct package advisory/named freshness | Published package observes an external event | Scope serial exceeds capture's base serial | Stale; clean |
| R1-F2.8 | Current-query decision | Request observations differ from stored input digest | Contract requires the whole query to resolve from the captured inputs | Clean by that independent invariant |
| R1-F2.9 | Shared global-ignore observers | Two checkouts record one absolute path | Both scope serials increment | Same; clean |
| R1-F2.10 | Aggregate routing and its freshness/refresh consumers | **All five kinds × both anchors × area, direct checkout, checkout through area**, after replacing the witnessed package | Only package serial increments; aggregate reads remain `unknown`. All 30 cells fail. Before replacement, both aggregate levels invalidate correctly. | Invalidate every still-observing aggregate, including through retained retired captures; classify those reads stale and make refresh eligible |

**Recommended repair:** include retained witnessed captures in the
input-routing seed and traversal. Preserve the repaired checkout/absolute
identity distinction and shared-input behavior. The existing recursive
query can traverse those dependencies; no new public format is needed.
Keep the active-member control and add the replacement sequence through
two aggregate levels, including the final freshness decision.

### R2-F1 — Completion-marker withdrawal stops before enclosing checkout scopes

**Authority: spec.** “Removing bytes that support a snapshot must
invalidate or remove its affected rows together,” and interrupted refresh
or eviction must leave “a coherent answer or a recoverable miss.” Tree
Hugger's [index_coverage_delete trigger](tree-hugger/docs/cache-design/symbol-index.md#index-block)
deletes the immediate aggregate's marker and invalidates immediate
candidate consumers. The [connection contract](tree-hugger/docs/cache-design/symbol-index.md#conventions)
keeps `PRAGMA recursive_triggers` off, so that deletion does not invoke
the same trigger again for an enclosing checkout.

**Defect class:** completion-evidence withdrawal propagates through only
one dependency edge while readers consume two edges. **Priority: high.**
This affects ordinary analysis eviction and declaration repair.

Reproduction: stage the documented one-file declaration, publish its
package P, area A witnessing P, and checkout C witnessing A. Retain one
candidate answer against each capture. Delete P's analysis through the
schema's normal `analysis_evict_index` path, with foreign keys enabled
and the documented default trigger setting.

P and A lose their declarations markers, and their candidate results
become `staging`. **C retains a `complete` marker and its candidate stays
`complete`.** Executing “Coverage witness” for C still returns a
published capture with complete inventory, complete declarations and no
limits. Executing “Candidate results” still returns C's candidate with
`endpoint_state = complete`. Thus the same transaction that withdraws
the underlying evidence leaves both checkout admission decisions open.
When the normal eviction chunks subsequently remove P's `capture_file`
rows, a selective name lookup can return no rows while C's marker still
permits a verified negative: the trust contract counts rows only for a
whole-scope `*` query.

The sweep exercised eight withdrawal origins on the same staged fixture,
with package → area, package → checkout, and package → area → checkout.
Every origin succeeds through one edge and fails through two. The table
also follows the marker into its candidate and query consumers.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F1.1 | Analysis-eviction trigger chain | Delete the staged analysis | Package/area markers withdrawn; checkout remains complete | Withdraw checkout evidence in the same transaction |
| R2-F1.2 | File-version invalidation | Set analysis to NULL and state to `evicted` | Same two-edge failure | Same transitive withdrawal |
| R2-F1.3 | Instance-repair invalidation | Update the instance's ID | Same two-edge failure | Same transitive withdrawal |
| R2-F1.4 | Capture-file invalidation | Remove package membership row | Same two-edge failure | Same transitive withdrawal |
| R2-F1.5 | Capture-input invalidation | Replace recorded input digest | Same two-edge failure | Same transitive withdrawal |
| R2-F1.6 | Coverage-limit invalidation | Insert an `unreadable_file` limit before re-certification | Same two-edge failure | Same transitive withdrawal |
| R2-F1.7 | Capture withdrawal | Eviction visibility changes package state to `invalidated` | Same two-edge failure | Same transitive withdrawal |
| R2-F1.8 | Shared completion-marker deletion | Delete package declarations marker directly | Same two-edge failure | Same transitive withdrawal |
| R2-F1.9 | One-edge aggregate consumers | Package → area and package → direct checkout, for all eight origins | Both endpoint markers withdrawn | Same; clean controls |
| R2-F1.10 | Aggregate-membership invalidation | Remove area `capture_scope` row; area → checkout | Area and checkout markers withdrawn | Same; clean one-edge control |
| R2-F1.11 | Package candidate admission | Candidate's declaration endpoint is P | Candidate becomes `staging` | Same; clean |
| R2-F1.12 | Area candidate admission | Endpoint is A | Candidate becomes `staging` | Same; clean |
| R2-F1.13 | Checkout candidate admission | Endpoint is C through A | Candidate stays complete; stored lookup returns complete endpoint | Candidate becomes untrusted; stored lookup must miss |
| R2-F1.14 | Checkout coverage/negative-answer admission | Execute the actual coverage witness after eviction | Complete marker survives with no limitation | Missing/partial evidence, never complete based on that withdrawn member |

The other marker-writing triggers (`public_name`, `public_route_step`,
`public_suggestion`, and the dormant reference tables) feed the same
`index_coverage_delete` rule for their families; they contain no
alternative transitive propagation. The shared trigger matches
`family = OLD.family`, so the same repair must preserve same-family
withdrawal for them. Link writers remain dormant. Fact-marker triggers
are separate per-analysis evidence, not aggregate completion markers.

**Recommended repair:** make the shared withdrawal explicitly traverse
all `capture_scope` witnesses and invalidate candidate results whose
endpoint captures lie anywhere in that closure. Keep it atomic and keep
the documented trigger setting. Test the two-edge hierarchy through
analysis eviction and check the actual checkout witness and retained
candidate lookup, alongside the clean one-edge control. This is a small
repair to the shared rule, not a new protection layer.

### R2-F2 — First aggregate publication can certify an invalidated member

**Authority: spec.** “Use guarded publication so overlapping workers
cannot publish an older capture over a newer one,” and refresh captures
“the eligible paths, source versions and resolver inputs together for
the scope.” Tree Hugger's [aggregate publication transaction](tree-hugger/docs/cache-design/symbol-index.md#publishing-an-area-or-checkout)
checks the aggregate's own serial but adopts member heads without
checking their observation serials. Its `capture_scope` witnesses are
inserted only during that final transaction, too late for earlier change
notifications to reach a first-time aggregate claim.

**Defect class:** publication validates its own claim but omits the
freshness dependency of member captures it adopts. **Priority: high.**
This is a newly found sibling of R1-F1's observation-guard defect; the
explicit aggregate-input guard required in review 1 is repaired.

Reproduction:

1. Publish package P with a recorded input. No aggregate has published yet.
2. Claim the first area A that will include P.
3. Observe a change to P's recorded input before A publishes. P's serial
   increments; A's does not, since no witness connects them yet.
4. Execute the aggregate publication SQL with P as its member.

The final head update affects **one row** and commits a **complete**
aggregate. P's marker remains the valid marker of its old captured data;
it does not establish freshness after the event. The aggregate's base
serial and scope serial are both zero, so the existing guard passes and
its advisory freshness is not stale. A source edit during first-use
background refresh is a realistic way to reach this sequence.

The sweep repeated this for every recorded input kind and both anchors,
with all aggregate membership shapes supported by the design.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F2.1 | First area publication | Package member changes after area claim; five kinds × both anchors | Commits with complete marker in all ten cases | Refuse the stale adoption and refresh/retry the affected member |
| R2-F2.2 | First checkout publication with direct package | Same event before the checkout records witnesses | Same ten failures | Same refusal |
| R2-F2.3 | First checkout publication through an existing area | Package event invalidates P and A, but the checkout has no witness yet | Checkout still commits complete in all ten cases | Refuse the invalidated area member |
| R2-F2.4 | Direct package publication | Its own recorded input changes after claim | Refused | Same; clean R1-F1 control |
| R2-F2.5 | Aggregate's own recorded input guard | Listing input recorded directly on the aggregate, then changed | Refused; earlier head retained | Same; clean R1-F1 control |
| R2-F2.6 | Aggregate with an existing witness to the active member | Claim a replacement aggregate, then observe the member change | Area, direct checkout and nested checkout reject publication | Same; clean controls explaining why the first-use case was missed |
| R2-F2.7 | Aggregate coverage and freshness consumers | Read the just-published aggregate's marker and compare serials | Complete marker; no serial evidence of the known member change | Do not certify the stale adoption; preserve the earlier readable state or retry |

**Recommended repair:** capture the member witnesses and their
observation guards as part of the aggregate's captured inputs, then
validate them in the final publication transaction. Reject a member
whose current invalidation serial no longer matches its captured proof,
and compare the member head witness as needed to preserve that captured
input set. Route changes to pending dependencies or perform this final
member check so the first publication has the same protection as later
ones. Reuse the existing rollback and one-retry contract; no author
decision is needed.

## Blocked Findings

None. All repairs fit the existing specification and layout ruling.
There are no pending human review items or rulings.

## Recurrence

- **R1-F2** is a partial repair of review 1's input-routing class, specifically
  R1-F2.10. The original five input kinds, both anchors and shared external
  inputs are fixed. The observer sweep stopped before replacing a witnessed
  package head, so it did not follow a retained `capture_scope` dependency
  through the member's transition to `retired`. The current review checks all
  three aggregate shapes, both anchors, every kind, and the freshness consumer.
- **R2-F1** is a newly found sibling in the aggregate invalidation paths
  touched by review 1's R1-F2.10 sweep. The repair made observed-change
  propagation recursive but did not sweep the completion-marker withdrawal
  trigger and its candidate-result consumers. This review carries the
  complete active declaration chain, including the two-level checkout.
- **R2-F2** is a newly found sibling of review 1's R1-F1 publication-guard
  class. The repaired sites validate observations recorded directly by the
  aggregate. The earlier sweep did not check adoption of a member invalidated
  before the aggregate inserts its first witnesses. All package/area/checkout
  shapes and their downstream coverage/freshness decisions are checked here.

These failures are existing dependency cases, not edge cases created by a
new layer added in the repair. The boundary is the designed two-level
package/area/checkout hierarchy and its retained and pending witnesses.

## Verification and requirement coverage

Reviewed the specification, prior review and complete repair ledger,
implementation log, plan, measurement summary, raw reports, retained Phase 4
patch, design SQL, and the new test module and its target declaration. The
four raw measurement reports parse successfully. Their deadlines, estimates
and measured persistence choices remain disclosed; no large trial was rerun.

| Requirement | Appropriate level and evidence | Result |
| --- | --- | --- |
| Size, upkeep and cold/stored suggestions | Recorded single-host release measurements and raw JSON | Present; production remains staged and no new measurement claim was inferred |
| Layout, upgrade, refusal, rollback, clear and named-capture retention | Retained Phase 4 L1 SQLite harness and executable design contracts | Reviewed; no additional migration or retention finding established |
| Publication guards | L1 execution of the actual SQL fences | Existing direct guards pass; first-time member adoption fails as R2-F2 reports |
| Observed inputs and freshness | L1 SQL routing for five kinds, both anchors and three aggregate shapes, plus freshness decisions | Direct/shared-input repair works; retired member observers fail under R1-F2 |
| Complete records and lookup plans | Bundled-SQLite L1 tests comparing every record field and actual plans | Pass, including old/new spans and by-instance membership filtering |
| Empty and partial scope coverage | Bundled-SQLite L1 marker matrix | Publication-time empty, missing-member, partial-member and inventory cases pass |
| Eviction and dependent evidence | L1 analysis eviction, marker withdrawal and actual coverage/candidate lookup SQL | Two-level withdrawal fails under R2-F1 |
| CLI output, permission host and passive editor behavior | Designed contracts and stage-specific verification requirements | Remain planned; no new runtime UI ships here. L1 is appropriate for this change; L2 styled-output checks are assigned to the shipping CLI stage and no keyboard behavior calls for L3 here |

Commands independently run on Linux:

- From `tree-hugger/`: `just test-slice 'test(/^symbol_index_design::/)'`
  — **17 passed**, 7,376 tests outside the slice not selected. Individual
  durations were 0.013–0.067 s; no selected test reached five seconds.
- From the repository root: `just check-tier-coverage tree-hugger`
  — **zero stranded tests**. `lib/Cargo.toml` declares the `l1` target;
  `lib/tests/l1/main.rs` declares `symbol_index_design`; no feature or tier
  marker excludes these tests from L1.
- `/tmp/symbol-index-review-2.py` — isolated in-memory SQLite **3.46.1**, foreign
  keys on and `recursive_triggers = 0`, extracting the schema, claims,
  publications, observation routing and lookup statements from the topic.
  It checks the controls and sweeps recorded above. Reproduction steps and
  outcomes are included here so the temporary driver is not required to
  understand or repair the findings.

No production code, shared database, spec frontmatter or test fixture was
changed. No formatter, commit, cross-OS run or terminal window was used.
The package-wide suite and lint were already run by the prior repair;
this review independently reran the relevant slice and coverage selection,
not those broader checks.

### Input robustness matrix

No production configuration loader or file-format parser is added by the
final design deliverable. The new test reads fenced SQL from a repository
document; it does not introduce a runtime selector or configuration loader.
The input-robustness matrix therefore adds no shipping-parser gate here.
The design retains explicit selector refusals, unknown/null flags and
stored-row decode refusals, and the removed harness's shape cases remain
in the patch. None of the three findings depends on malformed stored data
or an adversarial selector.

### Implementation record correction

Corrected the implementation log's statement that no test would exercise
the topic's SQL until production stage 2. The first repair added 17
continuously compiled tests; their declared target, selection and passing
run were verified here. A dated note at the original statement records
the correction. The phase's historical trial-removal result is preserved.
This correction is not a finding or a human-review item.

### Reported slow tests

No selected test in this review was slow. The earlier implementation
measurements below are repeated from review 1; they concern other suites
or other operating systems and do not block readiness. No speed-repair
attempt is recorded for them, and this review made none. An em dash means
no measurement was reported. The phase columns are separate observations,
not before/after optimization measurements; Phase 4 has no reported
isolated measurements.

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

The earlier record reports no Linux L1 test at or above five seconds.
No performance repair was inferred from the measurements above.

## Repair

> **started at:** 2026-12-17T01:39:40-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F2 | Aggregate observers of retired member captures miss recorded changes. **Class:** input-change routing (and the freshness derived from it) starts only from captures in a "live" state, so a dependency that a published reader still reads in another state is never followed. Sweep: `grep -n "state IN\|state = 'published'\|'retired'"` over the topic, 3 routing filters (two seed arms, one recursion step) plus their prose and freshness consumers | fixed | All required children .1–.15 verified and the late find .16 fixed. Routing seeds both identity arms from `staging`, `published` and `retired` captures and recurses through `published` and `retired` aggregates; only `reader` captures (`staging`/`published`) bump their scope. No new public format; checkout/absolute identity and shared-input behavior unchanged (the existing four routing tests still pass). |
| R1-F2.1 | Source routing, both anchors, active member: serial increments | clean | `symbol_index_design::every_input_kind_is_routed_for_either_anchor` passes (`source`, both anchors) with the repaired statement; the seed arms keep their identity predicates. |
| R1-F2.2 | Configuration routing, both anchors: serial increments | clean | Same test, `config`, both anchors. |
| R1-F2.3 | Ignore routing, both anchors: serial increments | clean | Same test, `ignore`, both anchors. |
| R1-F2.4 | Listing routing, both anchors: serial increments | clean | Same test, `listing`, both anchors. |
| R1-F2.5 | Missing-path/probe routing, both anchors: serial increments | clean | Same test, `probe`, both anchors; routing matches on path identity only, never on `capture_input.state`. |
| R1-F2.6 | Package publication after a change to its own claim's input: refused; unrelated/other-checkout paths do not invalidate | clean | Same test asserts each stale claim is refused; `symbol_index_design::an_unrelated_or_other_checkout_path_routes_nowhere` keeps serial 0 and publishes. |
| R1-F2.7 | Direct package advisory/named freshness: serial exceeds base, reads stale | clean | `symbol_index_design::a_published_capture_predating_an_external_change_reads_as_stale` passes. |
| R1-F2.8 | Current-query decision: independent input-digest check | clean | Contract unchanged: a `Current` read compares the request's observations with `capture_input`/`observation` ("When an answer is trusted"), independent of serials. |
| R1-F2.9 | Shared global-ignore observers in two checkouts: both serials increment | clean | `symbol_index_design::a_shared_global_ignore_change_invalidates_every_observing_checkout` passes (both serials 1). |
| R1-F2.10 | Aggregate routing after the witnessed package is replaced (now `retired`): five kinds × both anchors × area, direct checkout, checkout through area; every still-observing aggregate invalidated | fixed | New `symbol_index_design::an_aggregate_reading_a_retired_member_is_invalidated_by_its_change`: 5 kinds × 2 anchors × 3 shapes (30 cells) replace the witnessed package, then observe; package serial 1 and every observing aggregate serial 1 and past its base. Fails against the pre-repair statement. Active-member control `symbol_index_design::an_aggregate_that_witnessed_an_affected_member_reads_as_stale` still passes. |
| R1-F2.11 | Routing seed arms (checkout and absolute identity) admit a `retired` capture for traversal only; its own scope is not bumped, so a replacement head that never read the input does not read stale | fixed | `reader` column added to the recursive CTE: a `retired` seed is traversed but its own scope is not bumped. `symbol_index_design::a_retired_capture_does_not_make_its_replacement_read_stale`: replacement that no longer reads the path keeps serial 0 while the area reading the retired capture goes to 1. Fails pre-repair. |
| R1-F2.12 | Recursion step through a `retired` intermediate aggregate (published checkout → retired area → retired package) | fixed | Recursion step admits `a.state IN ('published','retired')`, `reader = (a.state = 'published')`. `symbol_index_design::routing_passes_through_a_retired_intermediate_aggregate`: published checkout → retired area → retired package gives serials (0, 0, 1). Fails pre-repair with (0, 0, 0). |
| R1-F2.13 | Freshness consumer: advisory/named read of the observing aggregate reports `stale` (scope serial past base) | fixed | Freshness rule (serial past `base_invalidation_serial` ⇒ `stale`) asserted for every aggregate in the R1-F2.10 and R1-F2.12 tests. |
| R1-F2.14 | Editor stale-result refresh decision (Editor flow, step 3) consumes that freshness | clean | Editor flow step 3 refreshes on `pending` or `stale` from the same freshness value; no separate decision site exists, so R1-F2.13 covers it. |
| R1-F2.15 | Topic prose for `invalidation_serial` and "Recording an observed change" describes retained witnesses | fixed | `scope` table prose names retired members and the nested path; "Recording an observed change" gains the retained-witness paragraph and a Mermaid diagram. The documented `EXPLAIN QUERY PLAN` is unchanged and `symbol_index_design::the_record_projections_use_their_documented_plans` passes against the new statement. |
| R1-F2.16 | Found late: aggregate publication never retired the previous aggregate head (package publication does), so a replaced area stayed `published` and routing bumped its scope as a live reader, making the replacement read falsely `stale` and the capture lifecycle diagram untrue for aggregates | fixed | Added the package's retire statement to "Publishing an area or checkout" (rolled back with the transaction on refusal). `symbol_index_design::routing_passes_through_a_retired_intermediate_aggregate` asserts the replaced package and area heads are `retired`; it failed with serials (0, 1, 1) before this repair. |
| R2-F1 | Completion-marker withdrawal stops before enclosing checkout scopes. **Class:** withdrawal of completion evidence (markers and dependent candidate trust) propagates through one witness edge while readers consume the whole witness closure. Sweep: every writer that deletes an `index_coverage` row funnels into the one `index_coverage_delete` trigger (24 marker-deleting triggers in the index block, `grep -c "DELETE FROM index_coverage"`), so the class has one propagation site with two statements | fixed | All children .1–.19 fixed or clean. Both statements of the shared `index_coverage_delete` trigger now walk the whole `capture_scope` witness closure with a recursive CTE (verified accepted inside a trigger body by the bundled SQLite and 3.46.1); `recursive_triggers` stays off and withdrawal stays atomic. Same-family matching unchanged. |
| R2-F1.1 | Analysis eviction (`analysis_evict_index`): withdraw checkout evidence in the same transaction | fixed | New `symbol_index_design::every_withdrawal_reaches_every_aggregate_that_reads_the_member` (8 origins × 3 shapes): every marker in the chain removed, every retained candidate missing from the actual "Candidate results" lookup, the top "Coverage witness" not complete, and retention against the top endpoint refused. Fails pre-repair on the first two-edge case. Origin 1 is analysis eviction. |
| R2-F1.2 | File-version invalidation (analysis NULL, `evicted`) | fixed | Origin `file-version invalidation` in `symbol_index_design::every_withdrawal_reaches_every_aggregate_that_reads_the_member` (8 origins × 3 shapes): every marker in the chain removed, every retained candidate missing from the actual "Candidate results" lookup, the top "Coverage witness" not complete, and retention against the top endpoint refused. Fails pre-repair on the first two-edge case. |
| R2-F1.3 | Instance repair (instance ID update) | fixed | Origin `instance repair` in `symbol_index_design::every_withdrawal_reaches_every_aggregate_that_reads_the_member` (8 origins × 3 shapes): every marker in the chain removed, every retained candidate missing from the actual "Candidate results" lookup, the top "Coverage witness" not complete, and retention against the top endpoint refused. Fails pre-repair on the first two-edge case. |
| R2-F1.4 | Capture-file removal | fixed | Origin `capture-file removal` in `symbol_index_design::every_withdrawal_reaches_every_aggregate_that_reads_the_member` (8 origins × 3 shapes): every marker in the chain removed, every retained candidate missing from the actual "Candidate results" lookup, the top "Coverage witness" not complete, and retention against the top endpoint refused. Fails pre-repair on the first two-edge case. |
| R2-F1.5 | Capture-input digest replacement | fixed | Origin `capture-input replacement` in `symbol_index_design::every_withdrawal_reaches_every_aggregate_that_reads_the_member` (8 origins × 3 shapes): every marker in the chain removed, every retained candidate missing from the actual "Candidate results" lookup, the top "Coverage witness" not complete, and retention against the top endpoint refused. Fails pre-repair on the first two-edge case. |
| R2-F1.6 | Coverage-limit insertion | fixed | Origin `coverage-limit insertion` in `symbol_index_design::every_withdrawal_reaches_every_aggregate_that_reads_the_member` (8 origins × 3 shapes): every marker in the chain removed, every retained candidate missing from the actual "Candidate results" lookup, the top "Coverage witness" not complete, and retention against the top endpoint refused. Fails pre-repair on the first two-edge case. |
| R2-F1.7 | Eviction visibility (`invalidated`) | fixed | Origin `eviction visibility (topic's "Deleting rows" statements)` in `symbol_index_design::every_withdrawal_reaches_every_aggregate_that_reads_the_member` (8 origins × 3 shapes): every marker in the chain removed, every retained candidate missing from the actual "Candidate results" lookup, the top "Coverage witness" not complete, and retention against the top endpoint refused. Fails pre-repair on the first two-edge case. |
| R2-F1.8 | Direct deletion of the package declarations marker | fixed | Origin `direct marker deletion` in `symbol_index_design::every_withdrawal_reaches_every_aggregate_that_reads_the_member` (8 origins × 3 shapes): every marker in the chain removed, every retained candidate missing from the actual "Candidate results" lookup, the top "Coverage witness" not complete, and retention against the top endpoint refused. Fails pre-repair on the first two-edge case. |
| R2-F1.9 | One-edge controls: package → area, package → direct checkout, all eight origins | clean | Package → area and package → direct checkout shapes of the same test pass for all eight origins. |
| R2-F1.10 | Area membership row removal: area and checkout markers withdrawn | clean | `symbol_index_design::removing_an_area_membership_row_withdraws_the_area_and_its_checkout`: area and checkout markers withdrawn, candidates missing, package marker kept. |
| R2-F1.11 | Package candidate admission: candidate becomes `staging` | clean | Package candidate in the withdrawal test becomes untrusted (lookup returns no row). |
| R2-F1.12 | Area candidate admission: candidate becomes `staging` | clean | Area candidate (endpoint A, one edge from the package) untrusted in every origin of the withdrawal test. |
| R2-F1.13 | Checkout candidate (through area): becomes `staging`; stored lookup misses | fixed | Checkout candidate (endpoint C through A) untrusted; "Candidate results" lookup returns no row. |
| R2-F1.14 | Checkout coverage witness after withdrawal: no `complete` marker | fixed | "Coverage witness" for the top scope returns a head with a NULL marker state (pending, never complete). |
| R2-F1.15 | Retaining a candidate result: its endpoint-marker admission check sees the transitive withdrawal | fixed | Withdrawal test runs the retention admission `SELECT` against the top endpoint after withdrawal: no row, so no new answer can be retained on withdrawn evidence. |
| R2-F1.16 | Age-pass eviction of a `retired` member that a published aggregate still witnesses withdraws the whole chain (coherent miss) | fixed | `symbol_index_design::evicting_a_retired_member_withdraws_the_aggregates_still_reading_it`: eviction visibility on a retired package withdraws area and checkout markers, keeps the replacement's marker. Fails pre-repair. |
| R2-F1.17 | Same-family rule: withdrawing a package's `public` marker leaves aggregate `declarations` markers and candidates alone | clean | `symbol_index_design::another_family_withdrawal_leaves_aggregate_declarations_alone`: deleting the package's `public` marker leaves all `declarations` markers and candidates complete. |
| R2-F1.18 | Fact-marker triggers (`symbol_fact_*`) are per-analysis evidence, not aggregate markers | clean | `symbol_fact_*` triggers delete only `symbol_fact_marker` of one analysis; aggregates never hold fact markers, and staging re-checks those markers per analysis. |
| R2-F1.19 | Topic prose: invalidation-trigger table, aggregate publication paragraph and eviction visibility step describe the closure | fixed | Invalidation-trigger table row rewritten for the closure; new paragraph explaining why the trigger walks the chain itself with `recursive_triggers` off, plus a Mermaid diagram; "Publishing an area or checkout" and "Deleting rows" visibility step updated. |
| R2-F2 | First aggregate publication can certify an invalidated member. **Class:** a publication validates its own claim but not the freshness of evidence it adopts from another capture. Sweep: every head-moving publication that adopts another capture's rows (aggregate members via `capture_scope`, links via `declarations_capture_id`, candidate retention via its endpoint, advisory batches) | fixed | All children .1–.12 fixed or clean. The aggregate head compare-and-swap also requires that no witnessed member capture's scope serial has moved past the member's `base_invalidation_serial` (the member reads `stale`); this is the review's "final member check" and reuses the rollback/one-retry contract. The dormant links publication gets the matching endpoint check. Prose explains the first-publication case with an example. |
| R2-F2.1 | First area publication, package member changed after area claim; five kinds × both anchors: refused | fixed | `symbol_index_design::a_first_aggregate_publication_refuses_a_member_changed_after_its_claim`: first area, 5 kinds × 2 anchors: refused, no head, no marker left. Fails pre-repair. |
| R2-F2.2 | First checkout publication with a direct package member: refused | fixed | Same test, first checkout over the package directly: refused in all ten cells. |
| R2-F2.3 | First checkout publication through an existing area invalidated by the event: refused | fixed | Same test, first checkout over an existing area that the event invalidated: refused in all ten cells (the area member reads stale). |
| R2-F2.4 | Direct package publication after its own input changes: refused (R1-F1 control) | clean | `symbol_index_design::every_input_kind_is_routed_for_either_anchor` and `symbol_index_design::a_package_publication_after_a_recorded_listing_change_is_refused` pass. |
| R2-F2.5 | Aggregate's own recorded input changed: refused, earlier head retained (control) | clean | `symbol_index_design::an_area_publication_after_a_recorded_listing_change_is_refused` and the checkout variant pass; earlier heads retained. |
| R2-F2.6 | Aggregate with an existing witness: area, direct checkout and nested checkout reject (controls) | clean | `symbol_index_design::a_replacement_aggregate_refuses_a_member_changed_after_its_claim`: area, direct checkout and nested checkout refuse, earlier head kept. |
| R2-F2.7 | Coverage/freshness consumers: no complete marker certifies the stale adoption; earlier readable state preserved | fixed | First-publication test asserts no head and no `declarations` marker for the refused capture (rollback), so neither the coverage witness nor freshness can certify it. |
| R2-F2.8 | Dormant links publication adopting a declarations capture that was already stale at the links claim | fixed | Links head update also requires `base_invalidation_serial` of `:declarations_capture_id` to equal the links claim's base. `symbol_index_design::a_links_publication_refuses_declarations_already_stale_at_its_claim` changes 0 rows; fails pre-repair. Existing control `symbol_index_design::a_dormant_link_publication_carries_the_same_invalidation_guard` still passes. |
| R2-F2.9 | Candidate retention adopting its endpoint capture | clean | A retained candidate is keyed by the request's exact `input_digest` and admitted only while its endpoint has a complete marker; it adopts no serial-based freshness, and R2-F1 now withdraws that marker transitively. |
| R2-F2.10 | Retry contract: after refreshing the member, a new aggregate claim publishes `complete` | fixed | First-publication test refreshes the member chain, then a new aggregate claim publishes with a `complete` marker in all 30 cells. |
| R2-F2.11 | Early advisory batch adopting nothing and never moving a complete head | clean | `symbol_index_design::an_early_advisory_batch_never_replaces_a_complete_head` passes; batches adopt no other capture. |
| R2-F2.12 | Topic prose for aggregate publication describes the member guard and retry | fixed | "Publishing an area or checkout" now lists both refusal causes, explains the first-publication window with an example and the refresh-then-retry contract. |

> **inventory complete:** 50 rows

### Outcome

**Complete**, in about 9 minutes (01:39:40 to 01:48:28 -08:00).

Parent findings: 3 total = 3 fixed + 0 already fixed + 0 blocked + 0
unresolved + 0 disputed. Instance rows: 48 children (47 inventoried plus
one late find, R1-F2.16), each fixed or clean. No finding or child
remains open.

Every new test was confirmed load-bearing: run against a copy of the
topic with the pre-repair SQL restored, each one failed, and each passed
again once the repaired topic was restored.

Final verification on Linux:

- `just test` (tree-hugger): **7,403 passed**, none at or above 5 s.
- `just lint` (tree-hugger): passes. The first run flagged two
  `type_complexity` lints in the new tests. They were fixed with a
  `type Aggregate` alias, which changes no behavior.
- `just test-slice 'test(/^symbol_index_design::/)'` after that alias
  change: **27 passed** (17 existing plus 10 new).
- `just check-tier-coverage tree-hugger`: zero stranded tests.

No cross-OS check was needed. The change edits one design topic and one
L1 test module that runs in-memory SQLite. It touches no paths,
processes, terminal output, compared diagnostics or `#[cfg]` code, and its
blast radius is a single package.
