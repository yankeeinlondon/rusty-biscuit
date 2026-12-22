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
created: "2026-12-16T21:19:37-08:00"
spec: 2026-12-04-runnable-test-dependents/spec.md
implemented: false
description: "A **feature** review of `2026-12-04-runnable-test-dependents/spec.md`"
feature: 2026-12-04-runnable-test-dependents/review-4.md
previous: 2026-12-04-runnable-test-dependents/review-3.md
---

# Review 4: runnable test dependents

The feature is **production ready under this review's criteria**. The previous
review's documentation finding is verified fixed across every required site.
The earlier runtime repairs remain intact. No new defect, required test gap,
or decision requiring the author was established.

## Previous Finding Verification

Read review 3 and its repair ledger before inspecting the implementation.
Also checked reviews 1 and 2 for remaining findings and author decisions.
None of these reviews has a Human rulings section or a pending blocked
finding. Their completion flags and repair results were treated as claims;
the evidence below comes from current source inspection and this review's
test runs.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R3-F1 — UnprovenModuleRoute Rustdoc still describes the superseded uncertain-binding behavior | R3-F1.1–R3-F1.7: public Rustdoc, capture/walk comments, CLI labels, topic docs/release notes, repo skill, and test comments/assertions | verified fixed | Checked every ledger child below against the current behavior. The shared-test, helper, glob, historical-route and fallback public-API fixtures passed in the full L1 run. | Nothing. The sole stale description is corrected; no runtime change was needed. |
| R2-F1 — Unrelated inline-module edits invalidate historical test routes | R2-F1.1–R2-F1.18, previously closed in review 3 | verified fixed | Current route construction and cross-snapshot lookup use authored module routes, rather than file-wide module indices. Inserted/deleted/reordered sibling, cfg-twin, helper/signature/field/impl/relation, fallback, renamed-route and warm-cache regression cases all passed again. | Nothing from the enumerated instances. |
| R2-F2 — A proven module context suppresses uncertain test paths | R2-F2.1–R2-F2.19, previously closed in review 3 | verified fixed | Capture retains undecided placements separately; admission gives each placement its own tier. The six collector cases, direct endpoints, ownerless fallback, modified/removed cases, exclusions, counters, dangling witnesses and CLI warm-cache checks passed again. | Nothing. R3-F1 was documentation left after this repair, and is now corrected. |
| R1-F1 — Same-file named imports silently hide affected tests | R1-F1.1–R1-F1.16, previously closed in reviews 2 and 3 | verified fixed | The eleven public import selection/control cases, Rust resolver import case and CLI same-file import case passed. Read the occurrence gate and current boundary documentation: named imports reach the resolver, including imports between inline modules in one file. | Nothing. |
| R1-F2 — Removed declarations lose their per-placement historical proof | R1-F2.1–R1-F2.23, previously closed in reviews 2 and 3 | verified fixed | Read current absence capture, pinned-base pairing, route identity and walk admission. Shared helper/type/field/impl/relation, direct test, moved/renamed target, fallback and ordinary-report controls passed again. The additional historical identity and uncertain-context instances were repaired under R2-F1 and R2-F2. | Nothing; no partial repair or newly found sibling. |
| R1-F3 — Reference JSON owners omit the required test flags | R1-F3.1–R1-F3.11, previously closed in reviews 2 and 3 | verified fixed | Read the Flags query and owner projections in `cli/src/refs.rs`. CLI owner-flag tests cover local/resolved, callers/callees, suggestion/coverage and own-file replacement paths; those and warm-cache tests passed again. Current JSON documentation includes both flags. | Nothing. |

Every required child of the immediately previous repair was checked:

| Child | Site and verification evidence | Result |
|---|---|---|
| R3-F1.1 | [UnplacedReason::UnprovenModuleRoute](tree-hugger/lib/src/blast_radius/tests_report.rs#L152) retains changed historical routes and bindings proven without module contexts, and explicitly says an undecided route beside a proven route stays a placed `name_only` candidate. `a_shared_test_with_an_uncertain_binding_in_one_target_is_placed_there_at_name_only` passed, with selectors for both targets and zero unresolved sites. | Corrected. |
| R3-F1.2 | Read every sibling `UnplacedReason` variant and `TestDiscoveryCoverage::unresolved_placement_sites` in `tests_report.rs`. They describe package/module/harness limitations and make no obsolete uncertain-binding claim. | Clean. |
| R3-F1.3 | Read `SiteTests`, `Captured`, `settle_lookup` and `site_tests` in `search.rs`, admission/dangling/unresolved comments and decisions in `test_walk.rs`, and module-graph comments in `rust/placement.rs`. Undecided bindings enter `uncertain`; changed historical routes and proofs without pairs enter `route_unresolved`. `counted_unresolved` uses unresolved contexts, separately from uncertain candidates. | Clean. |
| R3-F1.4 | `cli/src/blast_radius.rs` maps the reason to `unproven_module_route` and renders the counter as references with an unproved module placement. Neither label assigns undecided bindings to that reason. CLI JSON/listing parity tests and the tmux blast-radius view passed. | Clean. |
| R3-F1.5 | Checked `docs/blast-radius.md` historical-route and mixed-context examples, unplaced-reason table, coverage-counter table and placement discussion; `docs/library.md`; and `docs/release-notes.md`. They distinguish known placements with uncertain bindings from unproved routes. The documented helper and direct-test cases agree with passing fixtures in both include modes. | Clean. |
| R3-F1.6 | Checked `.claude/skills/tree-hugger/cli-architecture.md` placement-trust description and `api-reference.md` field list. The former describes per-placement name-only candidates, route-specific unresolved contexts and their consumers consistently with the implementation. | Clean. |
| R3-F1.7 | Read the shared-target helpers and generated six-collector cases in `blast_radius_test_placements.rs`, including their comments and limit assertions. Unproven-route assertions concern moved/renamed historical routes; undecided-binding cases assert placed name-only candidates or unfollowed helpers. Checked counter consumers in `blast_radius_tests.rs`, `blast_radius_reads.rs` and CLI `changed/blast_radius.rs`. These registered tests passed in this review. | Clean. |

## Unblocked Findings

None.

## Blocked Findings

None. No repair depends on an author decision or human-only evidence.

## Recurrence

No finding recurs in this review. Earlier historical-route and uncertain-binding
defects were rechecked through their regression fixtures and current decision
paths; no remaining instance was established. No accepted decision was reopened.

## Verification and requirement coverage

Reviewed the specification and plan, implementation log, all three earlier
reviews and repair ledgers, extraction and capability projection, manifest
validation, placement and test traversal, report/owner consumers, registered
test targets, and corresponding current docs and skill pages. Review edits
are limited to this report and the previous review's `next` property.

| User-facing requirement | Appropriate verification level and evidence | Outcome |
|---|---|---|
| Supported Rust test attributes, arguments, conditional/ignored tests, nested/method/fixture exclusions, independent test-only flag | L1 public `symbols_flags` extraction/projection cases and marker unit tests | Passed. Other-language flags remain unchanged. |
| Exact runtime names, rstest families, raw identifiers and escaped nextest expressions | L1 public placement reports and `runnable_nextest` fixtures, evaluated with nextest's actual filter parser against the frozen listing | Passed. Includes nonparameterized and expanded rstest, prefix-neighbor exclusion, and package/target discrimination. No nested Cargo build is performed by each L1 test. |
| Direct/helper references, shared helpers, depth, cycles, shortest paths, tier preference, deterministic witnesses and duplicate suppression | L1 `blast_radius_tests`, placement and depth fixtures | Passed. The two review-2 repair classes remain covered. |
| Self-selection, removed declarations/tests, closures, ownerless imports, conservative file fallback and limits beside successful selections | L1 public blast-radius and CLI fixtures | Passed. Fallback remains distinct from a proven reference path; dangling proof is placement-specific. |
| Cargo targets, names/paths, discovery switches, shared roots/modules, harness/test/feature settings and typed unplaced reasons | L1 manifest, module placement and public report fixtures | Passed. No Cargo execution or feature evaluation is required by discovery. |
| Proven-only defaults, optional uncertain helper paths and unchanged ordinary dependents | L1 default/opt-in collector matrix, mixed-context tests and CLI reports | Passed. Uncertain direct tests retain candidates; helper traversal requires opt-in. |
| Skipped/null versus searched/empty; JSON/JSONL/listing agreement; count and exit behavior; serialized owner flags | L1 library/CLI report fixtures and owner projections | Passed. Report version 2 and symbol schema 5.4 are exercised. |
| Cache disabled/cold/warm/narrowed/widened equality, old wire/revision refusal, manifest-only recomputation and captured-source/search reuse | L1 cache-upgrade, cache, `blast_radius_reads` and placement work-counter tests | Passed. Warm hits and avoided work are asserted, not inferred from equal output alone. |
| Styled Tests block, witnesses, indentation, wrapping and links | L2 registered blast-radius terminal view; current tmux capture plus existing WezTerm/Kitty checks | tmux exercised successfully. Other backends returned through availability gates in this run; these returns do not prove rendering there. OSC 8 assertions remain in the backend-capable checks; the implementation log also records the prior headless WezTerm verification. |
| Test compilation and tier selection | Explicit consolidated library L1 module registrations; CLI test targets; `terminal-tests` CI feature; live L2 recipe and tier audit | Zero stranded tests. |

No requirement concerns keyboard, mouse or input encoding, so Level 3 is not
needed. Additional cross-OS evidence belongs to CI and does not block this review.

Commands run on Linux:

- `just test` from `tree-hugger/`: **7,376 passed, zero skipped**
  (4,385 library and 2,991 CLI); nextest execution 76.580 seconds.
  No test took five seconds or longer.
- `just lint` from `tree-hugger/`: passed for both packages.
- `just test-l2` from `tree-hugger/`: 37 successful returns, with 2,991
  L1 cases filtered out; no slow cases. tmux exercised the real-terminal
  assertions. Kitty and WezTerm returned through availability gates.
- Root `just check-tier-coverage tree-hugger`: zero stranded tests.
- `git diff --check`: passed before writing the review and after its edits.

### Input robustness matrix

The changed production configuration reader is the shared Cargo TOML loader.
Invalid syntax or field shapes return a located `ManifestError::Invalid`;
a malformed scope manifest prevents successful report publication. Existing
captured configuration failures retain their documented report limitations.
Source syntax and test-only frozen nextest data are not additional production
configuration loaders.

Checked the validators in `package/manifest.rs` and the complete public
`manifest_loaders` matrix, which ran in the full L1 suite. Shared validators
are exercised once, with control and invalid wiring cases for the other fields:

- Boolean fields use `flag`: absence preserves Cargo defaults, both Boolean
  values are valid, and other whole-field types fail with a location.
- String arrays use `strings`: absent, empty, wrong whole-field type, one
  invalid element and every element invalid are covered. Invalid elements
  fail at their index. `[]` is valid; an empty string element remains literal
  data. Library requirements are validated and retained as authored while
  their effective requirements are empty. `crate-type` adds precedence,
  mixed proc-macro rejection, duplicate and empty-list cases.
- The one TOML loader rejects duplicate keys, trailing/invalid content,
  invalid UTF-8 and attempted null syntax, while accepting valid unrelated
  fields. TOML has no explicit null value to conflate with absence.

CLI fixtures verify the valid path and located malformed-target error with
empty stdout. The loader smell scan found no `serde(default)`, discarded
string elements or swallowed parse errors in the changed validators.
`required-features.unwrap_or_default()` operates on validated absence only.
No new input-shape defect was established.

### Reported slow tests

This review measured no slow Linux L1 test. The following results are carried
from the implementation log and earlier repair/review records, without a new
measurement on those operating systems. They are not readiness findings.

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

As review 3 observed, the implementation log's “Attempt 1” measured isolated
cases but records no tuning change, post-change timing or second attempt.
Those are measurement results rather than a completed optimization attempt
under this prompt's definition. The missing details are preserved here;
they do not create a finding about another OS's timings.

## Implementation-record corrections

No additional behavior statement in the implementation record was verified
false. The prior corrections distinguish historical measurements from current
behavior and describe the repaired imports, owner flags, stable authored routes
and uncertain candidates correctly. No record correction was needed in this
iteration. The specification and its frontmatter were left unchanged.
