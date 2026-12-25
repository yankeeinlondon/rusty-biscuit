---
$schema: feature-review.yaml
ready: false
findings:
    - id: R3-F1
      priority: low
      description: UnprovenModuleRoute Rustdoc still describes the superseded uncertain-binding behavior
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: "2026-12-16T21:09:31-08:00"
spec: 2026-12-04-runnable-test-dependents/spec.md
implemented: true
description: "A **feature** review of `2026-12-04-runnable-test-dependents/spec.md`"
feature: 2026-12-04-runnable-test-dependents/review-3.md
previous: 2026-12-04-runnable-test-dependents/review-2.md
next: 2026-12-04-runnable-test-dependents/review-4.md
implemented-by: claude/opus
repaired-on: "2026-12-16T21:15:50-08:00"
---

# Review 3: runnable test dependents

The feature is **not production ready under this review's all-findings rule**:
one public Rustdoc description still states the behavior that the latest repair
removed. Both previous behavioral findings are verified fixed, including all
37 child instances. No additional runtime defect or required test gap was
established. The remaining repair is a documentation edit and needs no author
decision.

## Previous Finding Verification

Read both earlier reviews and their repair ledgers. Neither has a Human rulings
section or an open blocked finding. Review 2 already verified the three review 1
findings; their import, historical-route and owner-flag regression tests also ran
successfully here. No earlier finding remains open.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R2-F1 — Unrelated inline-module edits invalidate historical test routes | R2-F1.1–R2-F1.18, including the overlay, cfg twins, negative controls and same-snapshot readers added during repair | verified fixed | Read authored-route construction, base-context capture, overlay lookup, identity comparison and their consumers. All corresponding public-API and CLI tests passed in this review's full L1 run; individual checks follow. | None of the enumerated instances. |
| R2-F2 — A proven module context suppresses uncertain test paths | R2-F2.1–R2-F2.19, including per-placement admission, counts, dangling evidence, deduplication and cache consumers | verified fixed | Read scoped capture through state admission, traversal, selection and coverage. The mixed-context tests pass with the option off and on, including historical, direct-test and fallback cases. | None of the enumerated behavioral instances. R3-F1 is a newly identified stale Rustdoc description, not a partial repair of these runtime cases. |

The following checks account for every child in the previous ledger. Test names
without a module prefix are in
[blast_radius_test_placements](tree-hugger/lib/tests/l1/blast_radius_test_placements.rs).
Every named test ran in the full L1 invocation; code-based checks are identified
as such rather than attributed to the prior repair's temporary probes.

| Previous child | Required instance and independent verification |
|---|---|
| R2-F1.1 | Shared external test under an inline ancestor: `a_removed_declarations_shared_use_keeps_its_route_when_an_unrelated_sibling_is_inserted_before_it` checks the unchanged control and insertion, the exact selector, dangling witness and zero limits. Passed. |
| R2-F1.2 | Test directly inside an edited inline module: `a_removed_declarations_use_in_an_inline_module_keeps_its_route_when_earlier_siblings_change` checks insertion and reorder. Passed with `checks::t` and zero limits. |
| R2-F1.3 | Removed-function call through a helper: `an_inserted_sibling_keeps_a_helper_call_of_a_removed_function` selects the test at distance 2. Passed. |
| R2-F1.4 | Removed-type signature use: `an_inserted_sibling_keeps_a_helper_signature_using_a_removed_type` selects the test at distance 2. Passed. |
| R2-F1.5 | Removed-field initializer: `an_inserted_sibling_keeps_a_removed_fields_initializer` preserves the historical route. Passed. |
| R2-F1.6 | Removed-field initializer and read: `an_inserted_sibling_keeps_a_removed_fields_initializer_and_read` selects the test once, with zero limits. Passed. |
| R2-F1.7 | Positive impl of removed trait: `an_inserted_sibling_keeps_an_impl_of_a_removed_trait` retains the distance-3 chain. Passed. |
| R2-F1.8 | Removed supertrait: `an_inserted_sibling_keeps_a_removed_supertrait` retains the distance-3 chain. Passed. |
| R2-F1.9 | Ownerless impl fallback: `an_inserted_sibling_keeps_the_file_fallback_of_a_removed_traits_ownerless_impl` retains `file_fallback`, null tier and zero limits. Passed. |
| R2-F1.10 | Delete/reorder an earlier sibling or nest another module inside it: `other_harmless_edits_of_earlier_siblings_keep_a_removed_declarations_shared_route` checks each edit. Passed. |
| R2-F1.11 | Modified-declaration control: `a_modified_declarations_shared_use_is_placed_beside_an_inserted_sibling` retains the resolved selector. Passed. |
| R2-F1.12 | Sibling added after the relevant route: the fourth case of `other_harmless_edits_of_earlier_siblings_keep_a_removed_declarations_shared_route` retains the selector. Passed. |
| R2-F1.13 | Rename/remount negative controls: the renamed-inline-module test beside an insertion and the existing moved-target, renamed-module and ownerless-impl tests withhold proof and preserve limitations. Passed. |
| R2-F1.14 | CLI/cache consumer: `changed::blast_radius::an_inserted_sibling_keeps_a_removed_declarations_test_uncached_and_warm` asserts the selector and decoded warm/uncached equality. Passed. |
| R2-F1.15 | Overlay `uses` lookup: read `rust/lookup.rs::uses`; it maps the base module into overlay facts by `inline_route`/`module_by_route`. `swapped_cfg_twins_keep_each_twins_own_historical_proof` passed. |
| R2-F1.16 | `module_at` feeding cross-snapshot capture: read `rust.rs::across`; it converts the site's local index to an authored route before looking in the base facts. The edited-inline-module tests above passed. |
| R2-F1.17 | Swapped same-named cfg twins: `swapped_cfg_twins_keep_each_twins_own_historical_proof` proves only the unix twin's dangling use; the ordinary result stays name-only. Passed. |
| R2-F1.18 | Same-snapshot readers: inspected `positions`, `index_members`, test/site/lexical placement readers, route compatibility, unresolved contexts, scope lookup and impl-member access. Their indices refer to their own graph/facts; historical `across` and `uses` now translate routes. Placement and Rust-resolution suites passed. |
| R2-F2.1 | Mixed-context helper call: `a_proven_target_keeps_the_uncertain_helper_call_of_another` checks proven-only default, the unfollowed count, and placed name-only candidates with opt-in. Passed. |
| R2-F2.2 | Mixed-context type use: `a_proven_target_keeps_the_uncertain_type_use_of_another` checks both modes. Passed. |
| R2-F2.3 | Mixed-context field initializer: `a_proven_target_keeps_the_uncertain_field_initializer_of_another` checks both modes. Passed. |
| R2-F2.4 | Mixed-context field read: `a_proven_target_keeps_the_uncertain_field_read_of_another` checks the two-site count and deduplicated test candidates. Passed. |
| R2-F2.5 | Mixed-context positive impl: `a_proven_target_keeps_the_uncertain_impl_of_another` checks both modes within depth 3. Passed. |
| R2-F2.6 | Mixed-context supertrait: `a_proven_target_keeps_the_uncertain_supertrait_of_another` checks both modes within depth 3. Passed. |
| R2-F2.7 | Direct shared test: both `a_shared_test_with_an_uncertain_binding_in_one_target_is_placed_there_at_name_only` and `a_shared_test_using_a_declaration_one_route_cannot_decide_is_a_name_only_candidate_there` retain selectors at their respective tiers. Passed. |
| R2-F2.8 | Ownerless impl: `an_ownerless_impl_with_an_uncertain_binding_in_one_target_falls_back_in_both` retains fallback rows in both targets with null tiers, in both modes. Passed. |
| R2-F2.9 | Modified and removed historical cases: `a_modified_declaration_keeps_its_proven_route_beside_an_undecided_one` and `a_removed_declaration_keeps_its_proven_route_beside_an_undecided_one` check both modes, exclusions and no dangling proof on uncertain witnesses. Passed. |
| R2-F2.10 | Uncertain-only control: `an_uncertain_binding_alone_is_followed_only_when_opted_in` checks empty/default plus one unfollowed site, and both placed candidates with opt-in. Passed. |
| R2-F2.11 | Definitely-other-binding control: `the_name_only_opt_in_skips_a_placement_proven_to_bind_another_declaration` excludes the other target even with opt-in. Passed. |
| R2-F2.12 | Ordinary/cache consumers: the mixed collector tests assert identical ordinary dependents off/on; CLI `changed::blast_radius::an_uncertain_target_beside_a_proven_one_keeps_its_name_only_tests_uncached_and_warm` checks expected selectors and warm/uncached equality. Passed. |
| R2-F2.13 | Capture: read `settle_lookup` and `site_tests`; trusted undecided contexts become `uncertain`, separate from route-unresolved facts. The direct and helper fixtures above passed. |
| R2-F2.14 | Per-placement strength: read `admissible` and `advance`; each admitted place supplies its tier, and state merging retains the strongest equal-distance path. Mixed-context and equal-path-strength fixtures passed. |
| R2-F2.15 | Opt-in/counting decision: `advance` removes name-only places for nonterminal default paths and counts each affected source site once. All six collector fixtures assert the expected counts. Passed. |
| R2-F2.16 | Coverage decision: undecided bindings no longer enter `counted_unresolved`; genuinely unproven routes still do. The direct, modified/removed, renamed/moved and graph-level uncertainty fixtures passed. |
| R2-F2.17 | Dangling decision: `advance` and `fallback` clear dangling proof for the name-only place. Historical mixed-context fixtures assert the witnesses, and passed. |
| R2-F2.18 | Same-start deduplication: inspected `collect_sites` and all four collector paths. Positive impl tokens are reserved for clause lookup; relation/occurrence overlap resolves the same written terminal in the same module contexts. The collector, relation and placement fixtures passed. The previous repair's removed instrumentation is not counted as independent evidence. |
| R2-F2.19 | Proven site without trusted pairs: inspected `site_tests`; undecided contexts are retained only beside a pair or an existing removed-route unresolved context. The empty-proof branch preserves unresolved placements, rather than inventing pairs. Negative-route and unresolved-placement fixtures passed. |

## Unblocked Findings

### R3-F1 — UnprovenModuleRoute Rustdoc still describes the superseded uncertain-binding behavior

**Priority: low. Authority: defect.** The public documentation for the
tree-hugger library's
[UnplacedReason::UnprovenModuleRoute](tree-hugger/lib/src/blast_radius/tests_report.rs#L152),
which tells callers why a candidate has no selector, still includes “a route
whose own binding the resolver cannot decide while another route of the same
reference is proven.” For an ordinary shared-file reference with a feature-gated
binding in one target, that description is now false: uncertainty about the
binding does not make its known Cargo placement unplaced.

The existing public-API reproduction
[a_shared_test_with_an_uncertain_binding_in_one_target_is_placed_there_at_name_only](tree-hugger/lib/tests/l1/blast_radius_test_placements.rs#L862)
passed in this review. Its shared test calls `crate::value()`; target `a`
imports the changed library function, while target `b` chooses between that
import and its own function through `cfg(feature = "use-demo")`. In both modes,
the result is a placed, resolved test in `a` and a placed, name-only test in `b`,
with selectors and zero unresolved sites. The Rustdoc describes the second row
as an example of an unplaced reason instead. The helper and ambiguous-glob
variants also pass with the repaired candidate behavior.

**Smallest repair:** remove the obsolete undecided-binding clause from this
variant's Rustdoc. Keep the descriptions of changed historical routes and
proven bindings without captured placement proof. The current topic docs,
release notes, repo skill, `SiteTests` comments and walk comments already
describe the distinction correctly. No runtime change or new test is needed;
the existing public-API tests demonstrate the correct behavior.

## Blocked Findings

None. The sole finding is a factual documentation correction with an existing
behavioral test; it does not require a contract choice or human-only evidence.

## Recurrence

No behavioral finding recurred. All review 2 instances are verified fixed.
R3-F1 is a new documentation-drift finding left by the second repair, rather
than a remaining instance of cross-snapshot ordinal identity or per-placement
reference-strength loss. It does not reopen any accepted decision.

## Verification and requirement coverage

Read the specification, plan, implementation log, both earlier reviews and
repair ledgers, relevant library and CLI implementation, registered test
targets, current topic docs and repo skill pages. No production or test source
was changed during this review.

| User-facing requirement | Appropriate level and evidence checked | Result |
|---|---|---|
| Recognized Rust test markers; nested/method/fixture exclusions; conditional and ignored tests | L1 `symbols_flags` public extraction tests and marker tests | Passed; existing `is_test` semantics remain independent. |
| Exact names, nonparameterized and expanded rstest families, raw identifiers and escaping | L1 placement/public blast-radius tests evaluated by the nextest filter parser against the frozen listing | Passed; family boundaries and package/kind/binary restrictions are checked. |
| Direct/helper paths, cycles, distance bounds, duplicate references and deterministic strongest shortest witnesses | L1 `blast_radius_tests`, placement and depth fixtures | Passed, including both repaired classes. |
| Changed tests, removed declarations, closure attribution, ownerless imports and conservative fallback | L1 public blast-radius tests and CLI fixtures | Passed; removed origins retain route-specific dangling evidence. |
| Cargo roots, custom names/paths, discovery switches, shared files/roots, target settings and unresolved reasons | L1 strict loader, placement and frozen-listing fixtures | Passed; R3-F1 concerns only one public Rustdoc description. |
| JSON/JSONL/listing facts, owner flags, skipped versus searched-empty, count and exit behavior | L1 library and CLI tests, including refs owner projections and suggestions | Passed; JSON version 2 and symbol schema 5.4 are exercised. |
| Projection, old wire/extractor refusal, cold/warm/disabled/narrowed/widened equivalence and captured-byte/search reuse | L1 cache, cache-upgrade and work-counter fixtures | Passed, including manifest-only placement recomputation. |
| Styled test listing, witness indentation, wrapping and links | L2 registered terminal-view checks | tmux blast-radius and refs checks exercised successfully; unavailable backend cases returned through their gates. |
| Tests compiled and selected by live recipes | Explicit consolidated L1 and feature-gated L2 targets; tier audit | Zero stranded tests. |

Commands and results for this review on Linux:

- `just test` from `tree-hugger/`: **7,376 passed, zero skipped**;
  4,385 library and 2,991 CLI tests. Nextest execution: 76.535 seconds.
  No test reached five seconds.
- `just lint` from `tree-hugger/`: passed for both packages.
- `just test-l2` from `tree-hugger/`: 37 cases returned successfully;
  2,991 L1 cases filtered out. The tmux blast-radius check took 0.641 seconds
  and refs took 0.734 seconds. Kitty and WezTerm cases returned through their
  availability gates; those returns do not prove rendering on those backends.
  The canonical recipe uses background harness panes and takes no focus.
- Root `just check-tier-coverage tree-hugger`: zero stranded tests.
- `git diff --check`: passed before writing this review; checked again after
  the review and record edits.

No requirement here concerns keyboard/mouse encoding or interaction, so L3 is
not required. Cross-OS evidence belongs to CI and is not a readiness finding.

### Input robustness matrix

The feature changes one configuration loader: the shared Cargo TOML reader.
Its default invalid-shape outcome is a located `ManifestError::Invalid`; a
malformed scope manifest stops report publication. A separately captured
configuration failure retains the existing report-limit behavior. Source
syntax and the frozen nextest oracle are not additional production
configuration loaders.

Read the validators and the public `manifest_loaders` matrix, which ran in
full. The shared Boolean validator covers omitted defaults, true/false and
wrong whole-field types. Each new Boolean has valid and invalid wiring cases.
The shared string-array validator covers absent, empty, wrong whole-field
type, one invalid element and every element invalid, with the first bad
element's location. Exceptions to rejection are deliberate: `[]` is accepted;
an empty string element is retained as a literal requirement, not silently
discarded. A library's authored requirements are validated and retained in
the manifest model, while its effective requirements are empty. Library
`crate-type` has its control and invalid wiring cases plus precedence, mixed
proc-macro rejection, duplicate and empty-list checks. TOML has no null value;
attempted null syntax is rejected by the loader.

The same loader's document controls check duplicate keys, trailing/invalid
text, invalid UTF-8 and valid unrelated fields. CLI fixtures check successful
wiring and a located malformed-target error with empty stdout. The smell scan
found no permissive `serde(default)`, element filtering or swallowed parse in
the changed Cargo field validators. Their `Option` values represent validated
absence; `required-features.unwrap_or_default()` follows that strict
validation. No new input-shape defect was established.

### Reported slow tests

This review measured no slow Linux L1 test. The following other-OS results are
carried from the implementation log and earlier repair/review records; they
were not remeasured here and are not readiness findings.

| Reported test or group | OS | Package-run time | Alone / attempts recorded |
|---|---|---|---|
| `resolution_rust::cargo_target_{binaries,benchmarks,examples,integration_tests}` and `cargo_build_selection_controls_live_and_pinned_module_placement` | Windows | 7.3–8.4 s; baseline 5.1–7.3 s | Binaries 1.96 s; benchmarks 1.93 s; other individual figures absent. |
| `resolution_damaged_alternatives::a_named_route_around_damage_and_a_competing_export_keep_their_results` | Windows | 7.38 s; baseline 6.1–7.2 s | 2.24 s. |
| `resolution_damaged_alternatives::a_recovered_wildcard_branch_proves_no_dangling_use` | Windows | 5.60 s | Not measured alone. |
| `resolution_go::go_invalid_workspace_disables_resolution` | Windows | 5.29 s; baseline 5.01 s | 1.33 s. |
| `resolution_swift::swift_nested_go_cargo_node_and_python_packages_are_outside_both_inventories` | Windows | 5.05 s | 1.52 s. |
| `changed::blast_radius::test_selectors_classify_a_removal_by_the_base_tree` | Windows | 6.11 s | 1.65 s. |
| `changed::blast_radius::annotated_and_defaulted_required_member_aliases_in_both_reports` | Windows | 6.71 s | 1.78 s. |
| `changed::blast_radius::an_unusable_alias_map_is_a_located_limit_in_every_json_mode_for_jsconfig` | Windows | 5.04 s | 1.80 s. |
| 44 `changed::ownership::*` cases | Windows | 5.0–5.8 s; baseline 5.0–5.3 s | Representative `dot_parent_committed::functions`: 1.46 s. |
| Eight `changed::type_changes::file_type_replacements_report_current_declarations_in_every_mode::*` cases | Windows | 5.4–6.3 s | Representative `file_to_symlink::types`: 1.88 s. |
| `symbols_relations::generic_boundary::csharp::fits_selected_owner` | WSL2 | 5.04 s | Not measured alone. |
| `refs::producer_import_inventory_group_{role,source}`, `refs::commented_swift_generic_calls_survive_id_selected_reports`, `golden::json_full_over_multi_is_identical_with_one_thread` | WSL2 | 5.05–5.51 s | Not measured alone. |
| Later repair: 15 library cases, including `resolution_rust::inline_path_selects_the_authored_directory_at_each_nesting_level`, Cargo-target and damaged-alternative cases | Windows | Up to 8.1 s; individual figures absent | No additional tuning recorded. |
| Later repair: 58 CLI cases in ownership/type-change and related process-spawn groups | Windows | 5.0–6.5 s; individual figures absent | No additional tuning recorded. |
| Later repair: three library cases, including C# generic-boundary cases and `symbols_cache::a_damaged_section_or_coverage_is_a_miss_and_is_replaced` | WSL2 | Individual figures absent | No additional tuning recorded. |
| Later repair: eight CLI cases, including import inventories, commented references, `refs::corrupted_import_consumers_rs` and the golden full-JSON case | WSL2 | Individual figures absent | No additional tuning recorded. |

The implementation log labels isolated measurement as “Attempt 1,” but records
no tuning change or post-change timing and no second attempt. That is evidence
of measurement, not a completed optimization attempt under this prompt's
definition. The gaps are stated here rather than converted into new findings.
The review 2 repair and this review report no Linux test at or above five
seconds.

## Implementation-record corrections

Corrected two superseded statements in `implementation-log.md` in place, with
dated review-3 notes and verification evidence. Stable authored-route identity
is now repaired; it is no longer outstanding work. An undecided binding in a
known placement now remains a name-only candidate rather than contributing an
unresolved-placement count beside a proof; changed historical routes and
proof without captured placement remain unresolved. These record corrections
are not findings or human-review items. The specification was not edited.

## Repair

> **started at:** 2026-12-16T21:15:50-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R3-F1 | UnprovenModuleRoute Rustdoc still describes the superseded uncertain-binding behavior. Class: prose (Rustdoc, comments, topic docs, skills, release notes, test comments) that still says an undecided binding in a known placement is unplaced or counted as an unresolved placement, although it now stays a placed `name_only` candidate | fixed | Sweep: `grep -rniE "unproven_module_route\|UnprovenModuleRoute\|unresolved_placement\|cannot decide\|undecided\|uncertain binding\|feature-gated\|ambiguous glob\|unresolved placement"` over `lib/src`, `cli/src`, `docs`, `lib/tests`, `cli/tests` and the repo skill: 90 hits in 21 files (2 unrelated Lua/relations files); a second wording grep gave 24 hits, a `docs/` reason/counter grep 5. One stale site (R3-F1.1); every sibling below is clean. Closed: R3-F1.1 fixed, R3-F1.2–R3-F1.7 clean. `docs/use-skills/` does not exist in this area. |
| R3-F1.1 | `UnplacedReason::UnprovenModuleRoute` Rustdoc in `lib/src/blast_radius/tests_report.rs`: drop the undecided-binding clause, keep changed historical routes and proof without captured placement | fixed | Removed the undecided-binding clause from `UnplacedReason::UnprovenModuleRoute` (`lib/src/blast_radius/tests_report.rs`); kept the changed-historical-route and proof-without-module-contexts cases, and stated that an undecided route beside a proven one stays a placed `name_only` candidate. Matches `search.rs` (`uncertain` from `TrustedPlacements::undecided`) and `test_walk.rs::counted_unresolved`, which counts only `unresolved`/`route_unresolved`. Comment-only change; no new test needed: `a_shared_test_with_an_uncertain_binding_in_one_target_is_placed_there_at_name_only` and its helper/glob variants already assert the placed name-only row with zero unresolved sites, and passed in the full L1 run. |
| R3-F1.2 | `UnplacedReason` siblings and the `unresolved_placement_sites` field Rustdoc in `tests_report.rs` | clean | Other variants describe graph or package limits only; the `unresolved_placement_sites` field doc is generic ("could not be proved") and makes no undecided-binding claim. |
| R3-F1.3 | Capture/walk comments: `search.rs` `uncertain`/`route_unresolved`/`TrustedPlacements::undecided`/`Captured::undecided`; `test_walk.rs` dangling and `select_unresolved`/`counted_unresolved` comments; `rust/placement.rs` and its tests' unresolved-route comments | clean | `SiteTests::uncertain` says each undecided placement is a name-only candidate of its own; `route_unresolved` lists only changed removed routes and proof without contexts; `counted_unresolved` reads only those, matching its code. `rust/placement.rs` comments cover graph-level unfollowed routes (conditional path, competing mounts), a different case. |
| R3-F1.4 | CLI consumer: `cli/src/blast_radius.rs` reason labels and the `unproven_module_route` mapping | clean | The CLI maps the enum to `unproven_module_route` and the counter label "with an unproved module placement" only; neither describes when the reason applies. |
| R3-F1.5 | Topic docs and release notes: `docs/blast-radius.md` (moved-module section, unplaced-reason table, `unresolved_placement_sites` row, placement-limit paragraph), `docs/library.md`, `docs/release-notes.md` | clean | `docs/blast-radius.md` reason-table row and `unresolved_placement_sites` row name only moved/renamed/remounted removed routes and unnamed proven placement; the placement section gives the glob and feature-gated target-`b` example as `name_only` with selectors in both modes. `release-notes.md` describes the same split; `library.md` is a field list. |
| R3-F1.6 | Repo skill: `.claude/skills/tree-hugger/cli-architecture.md` placement-trust section and `api-reference.md` field list | clean | `cli-architecture.md` says an undecided context becomes `SiteTests::uncertain` (name-only, own placement) and `UnprovenModuleRoute` comes only from `removed_pairs` or a proof without pairs; `api-reference.md` is a field list. |
| R3-F1.7 | Test docs/assertions: `blast_radius_test_placements.rs` `undecided_in_b`/`assert_undecided_in_b`/`conditional` and `UnprovenModuleRoute` assertions; `blast_radius_tests.rs`, `blast_radius_reads.rs`, CLI `changed/blast_radius.rs` counter reads | clean | `UnprovenModuleRoute` assertions are all moved/renamed/remounted removed routes; `undecided_in_b` helpers assert limits with zero unresolved sites; other files only read counter values. |

> **inventory complete:** 8 rows

### Outcome

**Complete.** Elapsed about 4 minutes (21:15:50 to 21:19:30 -08:00).

Parent findings: 1 total = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. No finding or child row remains open.

Verification on Linux, run once after the final change from `tree-hugger/` with no subagent running:

- `just test`: 7,376 passed, 0 skipped, none at or above 5 s (4,385 library, 2,991 CLI).
- `just lint`: passed for both packages.
- Root `just check-tier-coverage tree-hugger`: 0 stranded tests.
- `git diff --check`: passed.

L2 was not rerun: the change is one Rustdoc comment and changes no rendering. No cross-OS check applies, since the change touches no paths, processes, terminal output, compared text or OS-specific code, and affects one package.

