---
$schema: feature-review.yaml
ready: false
findings:
    - id: R2-F1
      priority: high
      description: Unrelated inline-module edits invalidate historical test routes
      result: fixed
    - id: R2-F2
      priority: high
      description: A proven module context suppresses uncertain test paths
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: true
created: "2026-12-16T20:30:39-08:00"
spec: 2026-12-04-runnable-test-dependents/spec.md
implemented: true
description: "A **feature** review of `2026-12-04-runnable-test-dependents/spec.md`"
feature: 2026-12-04-runnable-test-dependents/review-2.md
previous: 2026-12-04-runnable-test-dependents/review-1.md
next: 2026-12-04-runnable-test-dependents/review-3.md
implemented-by: claude/opus
repaired-on: "2026-12-16T20:41:31-08:00"
---

# Review 2: runnable test dependents

The feature is **not production ready**. The previous review's enumerated
reproductions are repaired, but two additional module-placement defects remain.
Both lose candidate selectors for ordinary source edits. Their repairs fit the
specification and require no author decision.

## Previous Finding Verification

The previous review has three findings and 50 child instances in its repair
ledger, including the late additions. There is no earlier review or pending
human ruling in this feature directory. The outcomes below concern those
enumerated instances; the new instances are distinguished under Recurrence.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R1-F1 — Same-file named imports silently hide affected tests | R1-F1.1–R1-F1.16: named, renamed and grouped imports; helper traversal; glob, qualified and external controls; function values and closures; unrelated imports; sibling decisions; other languages; comments and documentation | verified fixed | Read the repaired resolver gate and consumers. The eleven public `blast_radius_tests` import cases, the Rust package-reference test, the CLI refs import test, and the other-language resolver suites passed in the full L1 run. The five boundary-text copies now include own-file imports; the obsolete exclusion and workaround are removed. | None from this finding. |
| R1-F2 — Removed declarations lose their per-placement historical proof | R1-F2.1–R1-F2.23: all five evidence forms, direct tests, opt-in traversal, moved and renamed routes, fallback, unchanged/live controls, capture/trust/identity consumers, ordinary report independence, undecided routes and graph-level counting | verified fixed | Read capture, current absence, base pairing, route admission and coverage decisions. Every corresponding public placement test passed, including the three late counting/exclusion tests and the ordinary dependent assertion. The detailed instance checks are listed below. | New historical-identity inputs fail under R2-F1. Mixed proven/uncertain contexts fail under R2-F2. These are additional instances, not failed reruns of the earlier reproductions. |
| R1-F3 — Reference JSON owners omit the required test flags | R1-F3.1–R1-F3.11: local and resolved owners, callers/callees, coverage, suggestions, own-file owner replacement, declaration flags, blast-radius controls, query capability and docs | verified fixed | Read every `OwnerMeta` projection and the Flags query. The CLI tests `reference_owners_carry_the_test_flags`, `a_tests_declaration_callees_and_own_file_resolved_rows_carry_the_test_flags`, suggestion-owner and own-file parity assertions, and warm-cache tests passed. JSON examples and the repo skill show the flags. | None from this finding. |

The previous placement finding received a large repair. These checks account for
every child row rather than relying on its completion flags:

| Previous instance IDs | Independently checked evidence |
|---|---|
| R1-F2.1–R1-F2.5 | Passing removed-declaration call, signature type, field initializer/read, positive impl and supertrait fixtures. Each retains only target `a` and a dangling first witness step. |
| R1-F2.6–R1-F2.7 | Passing direct shared-test and uncertain-path-option fixtures; target `b`, whose declaration survives, stays excluded. |
| R1-F2.8–R1-F2.10 | Passing moved-target, renamed-module and moved ownerless-impl fixtures. They withhold historical proof and report unresolved impact. |
| R1-F2.11–R1-F2.12 | Passing unchanged historical-route and modified shared-helper controls. |
| R1-F2.13–R1-F2.15 | `settle_lookup` no longer assigns every current context a blanket historical pair; `removed_pairs` captures base answers; `across`, `scoped_result` and `trusted_absence` retain and judge current absence. |
| R1-F2.16 | Per-context capture runs before ordinary aggregate settlement; only trusted absent contexts can receive historical pairs. The aggregate `Missing` and competing-context fixtures pass. Current outside/local answers cannot supply absence. |
| R1-F2.17–R1-F2.18 | The target-only fallback is gone. `admissible` uses exact pairs for proof, excludes captured other declarations for uncertain paths, and `advance`/`fallback` retain the reported limitation. Passing moved-route and opt-in exclusion fixtures exercise the consumers. |
| R1-F2.19 | The cross-side `PlacementIdentity` API exists and distinguishes the tested target and module changes. The additional requirement that unchanged authored routes survive shifted inline indices is the new R2-F1 reproduction. |
| R1-F2.20 | The original ordinary aggregate remains name-only on the shared-target fixture, even when the test walk proves target `a`; the test asserts this explicitly. |
| R1-F2.21 | Both modified and removed fixtures retain their proven tests and count the undecided context. A directly reached test also retains an unplaced row. The missing mixed-strength traversal is separately demonstrated in R2-F2. |
| R1-F2.22 | The name-only opt-in fixture excludes a placement proven to bind another declaration. |
| R1-F2.23 | The graph-level `thread_local!` control retains an extra unresolved test placement without counting the followed site. `route_unresolved` and `counted_unresolved` implement that distinction. |

## Unblocked Findings

### R2-F1 — Unrelated inline-module edits invalidate historical test routes

**Priority: high. Authority: spec.** Surviving references to a removed declaration
must use pinned-base evidence and continue through current helpers to current
tests. Identity includes the declaration and its “compatible Cargo module
placement.” Adding an unrelated sibling module does not change that placement,
but the implementation discards its valid historical route.

**Class:** an ordinal local to one syntax snapshot is used to identify or locate
an authored module route across two different snapshots.

In the tree-hugger library,
[rust_placement_identity](tree-hugger/lib/src/package/references/rust/placement.rs#L324),
which identifies a module route for historical pairing, includes `ModNode.local`
in every route segment. That number is an index in the file's preorder list of
inline modules. Inserting, deleting or moving an unrelated earlier module shifts
it. The base capture has a second occurrence of the same assumption:
[across](tree-hugger/lib/src/package/references/rust.rs#L722), which captures each
module's resolution answer, indexes the base graph using the current source's
`facts.module_at(byte)`. Ordinary historical lookup instead follows the authored
inline names through `positions`, so ordinary dependents can remain correctly
dangling while test discovery loses the route.

Reproduction, based on the existing unchanged-route placement fixture: commit a
package `demo`, edition 2021, with these sources. Create `tests/checks/` as well,
so the explicit relative path is usable by Rust itself.

```rust
// src/lib.rs
pub fn value() -> u32 { 1 }

// tests/a.rs
mod checks {
    #[path = "../common/mod.rs"]
    mod common;
}

// tests/common/mod.rs
#[test]
fn t() { demo::value(); }
```

Remove `value`, and insert `mod unrelated {}` before `mod checks` in
`tests/a.rs`. Run `hug blast-radius --depth 3 --json` with a scratch database.
The target, root, file and authored route `checks::common` are unchanged. The
ordinary report correctly shows a resolved dangling use, but the test becomes
`unplaced: unproven_module_route`, with no filter and one unresolved site.
Removing `value` without that unrelated insertion emits:

```text
package(=demo) & kind(test) & binary(=a) & test(=checks::common::t)
```

For the helper variant, put the use in `shared()` and call it from `t()`. The
insertion now makes `tests` empty instead of selecting `t` at distance 2.
This is a plausible refactor, and a consumer must unnecessarily widen its run.

The bounded sweep covered both ordinal readers, all collectors that feed
historical pairing, and the selection and coverage decisions that consume it.
Each failing collector had a positive control with the same removal and no
unrelated module insertion. Controls emitted the expected filter with zero
limits. The edited collector fixtures kept the shared source unchanged.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R2-F1.1 | `rust_placement_identity` → `removed_pairs` | Shared test file under an inline ancestor; insert a sibling before the ancestor | Valid route becomes unproven; direct test loses its filter | Preserve `checks::common::t` and dangling evidence |
| R2-F1.2 | `across` base-context capture → `removed_pairs` | Test directly inside an inline module of an edited target root; insert or reorder an earlier sibling | Ordinary historical use is proven; captured test route is unavailable | Capture the same named inline module in each snapshot |
| R2-F1.3 | Ordinary call collector → helper traversal | `shared()` calls removed `demo::value()` | No tests; one unresolved site | Select its current test at distance 2 |
| R2-F1.4 | Ordinary usage collector → helper traversal | `shared(_: Option<demo::Value>)`; remove `Value` | No tests; one unresolved site | Follow the type use to its current test |
| R2-F1.5 | Field collector, initializer | `demo::Value { n: 1 }`; remove `n` | No tests; initializer contributes an unresolved site | Preserve the initializer's historical route |
| R2-F1.6 | Field collector, read | The same helper reads `v.n` | No tests; read contributes another unresolved site, two total | Preserve the read's route and select the test once |
| R2-F1.7 | Positive impl collector → type/helper traversal | `impl demo::Value for Local`; remove trait `Value` | No tests; one unresolved site | Follow the proven trait/type/helper chain within depth 3 |
| R2-F1.8 | Declared-relation collector → helper traversal | `Local: demo::Value`, then `shared(Option<&dyn Local>)` | No tests; one unresolved site | Follow the proven supertrait chain within depth 3 |
| R2-F1.9 | Ownerless impl → `fallback` | `impl demo::Value for () {}` and an unrelated test in that file | No fallback test; one ownerless and one unresolved site | Keep the compatible file fallback, with no reference-path claim |
| R2-F1.10 | Identity comparison for other harmless edits | Delete or reorder an earlier sibling; add a nested module to an earlier sibling | Each makes the unchanged route unproven | All three preserve the route |
| R2-F1.11 | Current placement and runtime-name projection | Modify rather than remove `value`, with the same sibling insertion | Correct placed `checks::common::t`; zero limits | Same; clean |
| R2-F1.12 | Identity/lookup controls | Insert a sibling after the relevant inline module; leave route unchanged | Correct historical filter; zero limits | Same; clean |
| R2-F1.13 | Incompatible-route controls | Rename the mounting module, or move it to another target | No proven historical selector; unresolved impact retained | Same; clean, including the earlier moved-target fixture |
| R2-F1.14 | JSON and cache consumers | Repeat the failing external-file case warm and with `--no-cache` | Byte-equivalent decoded reports with the same missing selector | Cache policy must not change the result; clean for equivalence, defect remains in route construction |

**Recommended repair:** identify cross-snapshot routes by target kind/name/root
and the authored name/file chain. If repeated conditional declarations need a
discriminator, use one scoped to that same authored declaration, rather than
the file-wide index. Map current inline names to base graph nodes before
capturing historical answers, as ordinary `positions` already does. Add the
control/edit cases through the public API for the collectors above. Retain the
existing renamed/remounted negative controls. This needs no new resolver or
persisted format.

### R2-F2 — A proven module context suppresses uncertain test paths

**Priority: high. Authority: spec.** The author's ruling says
“`--include name-only-test-paths` follows `name_only` references through helpers,”
and every later edge keeps that path's tier at `name_only`. The spec also retains
directly reached uncertain tests. A shared file can have both a proven reference
in one target and a feature-dependent reference in another. The implementation
keeps the proven route but drops the uncertain candidates even when requested.

**Class:** reference strength is collapsed to one value for a source site before
the walk decides separately for its different module placements.

In the tree-hugger library,
[site_tests](tree-hugger/lib/src/package/references/search.rs#L1290), which prepares
reference facts for test discovery, raises the entire site's tier when any
captured pair is proven. Then
[admissible](tree-hugger/lib/src/package/references/test_walk.rs#L251), which chooses
the placements the walk may follow, takes only the proven-pair branch. The
uncertain-context branch is no longer reachable, regardless of the option.
Recording an unresolved counter does not implement the requested traversal.

Reproduction uses the existing two-target shared-helper fixture, with a feature
switch that can legitimately make either binding active. Declare
`[features] use-demo = []` in package `demo`, edition 2021:

```rust
// src/lib.rs
pub fn value() -> u32 { 1 }

// tests/a.rs
mod common;
pub use demo::value;
#[test]
fn a_test() { common::shared(); }

// tests/b.rs
mod common;
#[cfg(feature = "use-demo")]
pub use demo::value;
#[cfg(not(feature = "use-demo"))]
pub fn value() -> u32 { 7 }
#[test]
fn b_test() { common::shared(); }

// tests/common/mod.rs
pub fn shared() -> u32 { crate::value() }
#[test]
fn in_common() { shared(); }
```

Commit, change the library body's `1` to `2`, and run:

```text
hug blast-radius --depth 3 --include name-only-test-paths --json
```

Only `a_test` and `common::in_common` in target `a` are selected, both resolved.
Target `b`'s two tests are absent. They should remain candidates at `name_only`
when the option is enabled, while target `a` retains its proven evidence.
In the control package containing only target `b`, the very same option emits
both of its selectors at `name_only`. Adding a proven target must not erase
those existing uncertain candidates. No feature evaluation is needed.

The sweep used the same conditional-binding fixture for every collector, with
one source change per fixture. The type-use control changes `Value` from a unit
struct to an empty named struct; the trait controls add the `Send` supertrait;
the field control changes `n` from `u32` to `u64`. These edits select the intended
declaration, rather than accidentally testing only an added child member.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R2-F2.1 | Occurrence capture → helper admission | Conditional `crate::value()` in a shared helper; option off and on | Only target `a`; option on adds no `b` tests | Off follows proven helpers only; on additionally follows `b` at `name_only` |
| R2-F2.2 | Usage capture → helper admission | `Option<crate::Value>` under the same conditional binding | Only target `a` in both modes; one unresolved site | With the option, retain `b`'s candidate paths too |
| R2-F2.3 | Field initializer capture | Conditional `crate::Value { n: 1 }` | Only target `a` in both modes | Preserve uncertain initializer routes when requested |
| R2-F2.4 | Field read capture | The same helper reads `v.n as u32` | Only target `a`; two unresolved sites for the two field uses | Preserve uncertain read routes; deduplicate the eventual tests |
| R2-F2.5 | Positive impl capture → type/helper admission | `impl crate::Value for Local` | Only target `a` in both modes | Follow the uncertain `b` chain at `name_only` within depth 3 |
| R2-F2.6 | Declared-relation capture → helper admission | `Local: crate::Value` | Only target `a` in both modes | Same for the supertrait chain |
| R2-F2.7 | Direct-test selection → `select_unresolved` | Put `crate::value()` directly in shared `#[test] fn in_common` | Proven `a` selector plus an unplaced row with tier `resolved`, no `b` selector, in both modes | Keep the directly reached `b` test as a `name_only` candidate with its known Cargo name; do not transfer `a`'s strength to it |
| R2-F2.8 | Ownerless impl → file fallback | Conditional `impl crate::Value for () {}` and an unrelated test | Only target `a`'s fallback, in both modes | Retain compatible terminal fallbacks for the uncertain context too; fallback tier remains null |
| R2-F2.9 | Historical/current capture → admission | Original two-target fixture with an ambiguous `b` context; modify or remove only `a`'s declaration | Proven `a` tests survive; option on still cannot traverse the undecided context | Preserve per-context strength and exclusions for both live and removed seeds, without upgrading uncertain historical evidence |
| R2-F2.10 | Uncertain-only control | Remove target `a` from the conditional fixture | Off: no tests and one unfollowed helper. On: both `b` tests at `name_only` | Same; clean |
| R2-F2.11 | Proven/excluded controls | Earlier shared-target fixture where `b` definitely binds its own declaration | Only affected target `a`, including with the option | Same; clean. The repair must preserve the earlier exclusion fix |
| R2-F2.12 | Ordinary-report and cache consumers | Compare option off/on in the same scratch tree; repeat enabled report warm and uncached | Ordinary dependents unchanged; warm/uncached test reports equal the cold report | Same; clean for independence/equivalence, traversal defect remains |

**Recommended repair:** retain proven pairs and uncertain compatible contexts
separately through admission, with a tier for each resulting path. Follow the
uncertain helper contexts only when opted in; retain directly reached uncertain
tests and terminal fallbacks under the existing policy. Continue excluding
contexts proven to bind another declaration. An uncertain binding does not
make a syntactically known Cargo module path unknown: candidate selectors may
carry `name_only` without claiming a proven reference. Preserve genuine graph
limitations and the shortest-path/strongest-tier rules when merging selections.
Add public-API controls covering both mixed and uncertain-only placements.

## Blocked Findings

None. Neither repair changes the public contract or needs an author ruling.
The accepted decisions about recognized attribute spellings, graph-level
uncertainty, terminal coverage and ordinary-report independence remain intact.

## Recurrence

Both findings belong to the module-context information-loss class of
**review-1.md, R1-F2 — Removed declarations lose their per-placement historical
proof**.

- **R2-F1 is a regression introduced by the repair's identity machinery.** The
  repair added a file-wide inline index to cross-snapshot identity and captured
  historical contexts through that index. Its sweep tested route renaming and
  target changes, but missed insertions, removals and reordering of unrelated
  inline modules. Both identity construction and base-context lookup need the
  same stable authored-route rule.
- **R2-F2 is a sibling the earlier sweep missed.** The single-tier promotion in
  `site_tests` already existed. The repair retained it while adding undecided
  contexts as limitations. The earlier sweep checked option-enabled exclusion
  of definitely unrelated bindings and default-mode undecided-route counting,
  but missed the option-enabled mixed proven/uncertain paths through every
  collector and the direct/fallback consumers. The instance table now includes
  those sites and their clean controls.

These failures have a bounded repair: stable authored routes and per-context
path strength. No arbitrary-input protection layer or new syntax is required.

## Verification and requirement coverage

Read the spec and plan, the previous review and full repair ledger, the
implementation log, the relevant library/CLI changes, the current docs and repo
skill pages. All new reproductions used the built `hug`, scratch Git
repositories and test-owned databases. No production or test source was edited.

| Requirement | Appropriate verification present | Result |
|---|---|---|
| Rust test markers, nesting exclusions, conditional/ignored tests, exact and family names | L1 extraction and public-API fixtures | Existing cases passed |
| Direct/helper discovery, depth, cycles, changed tests, shortest witnesses and ownerless fallback | L1 public API and CLI | Existing cases passed; new mixed-context and historical cases fail as above |
| Cargo roots/settings, shared modules, target kinds, harness limits and escaped selectors | L1 manifest/placement fixtures and frozen nextest parser/listing oracle | Existing cases passed; R2-F1 identifies the cross-snapshot route gap |
| Flags on all serialized owners, JSON/JSONL/listing facts, null versus empty, count and exit behavior | L1 library and CLI | Existing cases passed, including the repaired refs owners |
| Old extractor/wire rejection, projection, cold/warm/disabled equality and bounded shared searches | L1 cache and work-counter fixtures; extra scratch equivalence checks | Passed; cache policy does not explain either finding |
| Styled test listing, wrapping, witness indentation and links | L2 terminal-report checks | tmux blast-radius and refs checks exercised successfully; unavailable backends returned through their gates |
| Compiled targets and executing tiers | Explicit L1/L2 declarations and tier audit | No stranded tests |

Commands run from `tree-hugger/`, except the root tier audit:

- `just test --no-fail-fast`: **7,352 passed**, zero skipped; 4,363 library and
  2,989 CLI tests. Nextest execution took 76.020 seconds. No L1 test reached
  five seconds.
- `just lint`: passed for both packages.
- `just test-l2`: 37 cases returned successfully. The tmux blast-radius case
  took 0.924 seconds and refs took 0.771 seconds. Kitty and WezTerm cases
  returned through availability gates; this run does not prove those backends
  rendered the output. The harness uses background panes.
- `just check-tier-coverage tree-hugger`: zero stranded tests.

This feature handles reports rather than keyboard interaction, so no L3
verification requirement applies. Cross-OS evidence remains the responsibility
of CI and is not a readiness finding here.

### Input robustness matrix

The changed file-format reader is the shared Cargo TOML loader. Invalid
load-bearing shapes produce a located `ManifestError::Invalid`; a malformed
scope manifest stops report publication. Separately captured configuration
failures retain the existing report-limit behavior.

Read the shared validators and the public-loader matrix in
`manifest_loaders.rs`; all its tests ran in the full L1 invocation. The Boolean
validator covers absent/default, true/false and wrong whole-field types. The
string-array validator covers absent/default, empty, wrong whole-field type,
mixed elements, all-invalid elements and empty-string rejection. Each target
setting is wired to those validators with control and invalid cases.
Library `crate-type` also checks its decided empty/duplicate/precedence rules.
TOML has no null value; the matrix checks attempted null syntax as invalid.
Document-level cases cover duplicate keys, trailing invalid content, invalid
UTF-8 and valid unrelated fields. The CLI malformed-target case verifies the
located error and empty stdout.

The smell scan of the changed manifest reader found no `#[serde(default)]`,
`filter_map`, or `.ok()` suppressing load-bearing failures. The
`required-features` `unwrap_or_default()` runs only after the strict validator
returns absent. No new configuration-shape finding was established. Rust
source syntax and the frozen nextest test oracle do not add production
configuration loaders.

### Reported slow tests

There were no slow tests in this review's Linux L1 run. The previous review
and its repair report other-OS results below. They are informational; figures
missing from those records were not independently measured here.

| Reported test or group | OS | Package-run time | Alone / recorded attempt |
|---|---|---|---|
| `resolution_rust::cargo_target_{binaries,benchmarks,examples,integration_tests}` and `cargo_build_selection_controls_live_and_pinned_module_placement` | Windows | 7.3–8.4 s; earlier baseline 5.1–7.3 s | Binaries 1.96 s; benchmarks 1.93 s. Other names not separately measured. |
| `resolution_damaged_alternatives::a_named_route_around_damage_and_a_competing_export_keep_their_results` | Windows | 7.38 s; earlier baseline 6.1–7.2 s | 2.24 s |
| `resolution_damaged_alternatives::a_recovered_wildcard_branch_proves_no_dangling_use` | Windows | 5.60 s | Not measured |
| `resolution_go::go_invalid_workspace_disables_resolution` | Windows | 5.29 s; earlier baseline 5.01 s | 1.33 s |
| `resolution_swift::swift_nested_go_cargo_node_and_python_packages_are_outside_both_inventories` | Windows | 5.05 s | 1.52 s |
| `changed::blast_radius::test_selectors_classify_a_removal_by_the_base_tree` | Windows | 6.11 s | 1.65 s |
| `changed::blast_radius::annotated_and_defaulted_required_member_aliases_in_both_reports` | Windows | 6.71 s | 1.78 s |
| `changed::blast_radius::an_unusable_alias_map_is_a_located_limit_in_every_json_mode_for_jsconfig` | Windows | 5.04 s | 1.80 s |
| 44 `changed::ownership::*` cases | Windows | 5.0–5.8 s; earlier baseline 5.0–5.3 s | Representative `dot_parent_committed::functions`: 1.46 s |
| Eight `changed::type_changes::file_type_replacements_report_current_declarations_in_every_mode::*` cases | Windows | 5.4–6.3 s | `file_to_symlink::types`: 1.88 s |
| `symbols_relations::generic_boundary::csharp::fits_selected_owner` | WSL2 | 5.04 s | Not measured |
| `refs::producer_import_inventory_group_{role,source}`, `refs::commented_swift_generic_calls_survive_id_selected_reports`, `golden::json_full_over_multi_is_identical_with_one_thread` | WSL2 | 5.05–5.51 s | Not measured |

The implementation log calls its representative Windows measurements “Attempt
1,” but records no code/test change or post-change timing, and no second
attempt. Preserve that limitation rather than treating it as completed tuning.
The later repair reports 15 Windows library cases up to 8.1 seconds, including
`resolution_rust::inline_path_selects_the_authored_directory_at_each_nesting_level`,
and 58 CLI cases at 5.0–6.5 seconds in the same spawn-heavy groups. Its WSL2
report lists three library cases, including
`symbols_cache::a_damaged_section_or_coverage_is_a_miss_and_is_replaced`, and
eight CLI cases, including `refs::commented_*` and
`refs::corrupted_import_consumers_rs`, without individual timings. No new tuning
attempt was recorded by that repair. Those gaps are reported here, not raised
as findings. No additional slow test was measured during this review.

## Implementation-record corrections

Corrected superseded behavioral statements in `implementation-log.md` in place,
with dated notes and verification evidence: same-file named imports now work;
refs JSON owners now carry both flags; target-only and aggregate historical
pairing were replaced; and route-specific uncertainty can count beside proven
routes. The original Phase 5 baseline-equality measurement is explicitly
historical, since the import repair intentionally adds ordinary dependents.
These record corrections are not findings or human-review items. The spec was
not edited.

## Repair

> **started at:** 2026-12-16T20:41:31-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R2-F1 | Unrelated inline-module edits invalidate historical test routes. Class: an ordinal local to one syntax snapshot identifies or locates an authored module route across two snapshots | fixed | Every child below is fixed or clean. Cross-snapshot routes are now (declared name, file, twin key) chains: `FileFacts::inline_route`/`module_by_route`/`twin` in `rust/facts.rs`; `rust_placement_identity` drops `ModNode.local`; `across` maps the current site route into the base graph; `uses` maps the overlay by route. Design decision: the twin key is `None` for a name declared once, else the written outer attributes plus position among same-named, same-attribute siblings. A plain same-name ordinal was tried and lost the unix twin's proof on a swap. Refusing every twin route (as `positions` does) was rejected because it loses proofs that work today. Cost: editing a twin's attributes reports its route unresolved rather than proven. `across` deliberately keeps no `graph.ambiguous` check: its contract captures definite contexts even beside a limited route, and the combined answer still goes through `positions`. With the old index behavior temporarily restored, the new F1.1–F1.10, F1.14 and twin tests failed; the F1.11 and F1.13 controls passed both ways |
| R2-F1.1 | `rust_placement_identity` → `removed_pairs`: shared test file under an inline ancestor, sibling inserted before the ancestor; preserve `checks::common::t` and dangling evidence | fixed | `blast_radius_test_placements::a_removed_declarations_shared_use_keeps_its_route_when_an_unrelated_sibling_is_inserted_before_it` passes: control and insertion both give `test(=checks::common::t)`, dangling evidence, zero limits |
| R2-F1.2 | `across` base-context capture: test directly inside an inline module of an edited target root, earlier sibling inserted or reordered; capture the same named inline module in each snapshot | fixed | `blast_radius_test_placements::a_removed_declarations_use_in_an_inline_module_keeps_its_route_when_earlier_siblings_change` passes for insertion and reorder: `test(=checks::t)`, zero limits |
| R2-F1.3 | Call collector → helper traversal: `shared()` calls removed `demo::value()`; select the current test at distance 2 | fixed | Macro table `an_inserted_sibling_keeps_*`: `…_a_helper_call_of_a_removed_function` passes, test at distance 2, zero limits |
| R2-F1.4 | Usage collector → helper traversal: `shared(_: Option<demo::Value>)`, remove `Value`; follow to the test | fixed | `…_a_helper_signature_using_a_removed_type` passes, distance 2, zero limits |
| R2-F1.5 | Field initializer `demo::Value { n: 1 }`, remove `n`; preserve the historical route | fixed | `…_a_removed_fields_initializer` passes, distance 2, zero limits |
| R2-F1.6 | Field read `v.n`; preserve the route and select the test once | fixed | `…_a_removed_fields_initializer_and_read` passes, distance 2, test listed once, zero limits |
| R2-F1.7 | Positive impl `impl demo::Value for Local`, remove trait; follow trait/type/helper chain within depth 3 | fixed | `…_an_impl_of_a_removed_trait` passes, distance 3, zero limits |
| R2-F1.8 | Declared relation `Local: demo::Value`; follow the supertrait chain within depth 3 | fixed | `…_a_removed_supertrait` passes, distance 3, zero limits |
| R2-F1.9 | Ownerless `impl demo::Value for () {}` → `fallback`; keep the compatible file fallback | fixed | `…_the_file_fallback_of_a_removed_traits_ownerless_impl` passes: `file_fallback` row kept, zero limits |
| R2-F1.10 | Other harmless edits: delete or reorder an earlier sibling, add a nested module to an earlier sibling; route preserved | fixed | `blast_radius_test_placements::other_harmless_edits_of_earlier_siblings_keep_a_removed_declarations_shared_route` passes for deletion, reorder and a nested module added to an earlier sibling |
| R2-F1.11 | Control: modify rather than remove `value` with the sibling insertion; placed `checks::common::t`, zero limits | clean | `blast_radius_test_placements::a_modified_declarations_shared_use_is_placed_beside_an_inserted_sibling` passes: placed `checks::common::t`, zero limits |
| R2-F1.12 | Control: sibling inserted after the relevant inline module; historical filter, zero limits | clean | The sibling-added-after case in `other_harmless_edits_of_earlier_siblings_keep_a_removed_declarations_shared_route` passes with the historical filter and zero limits |
| R2-F1.13 | Negative controls: renamed mounting module, or moved to another target; no proven historical selector, unresolved impact retained | clean | New `blast_radius_test_placements::a_removed_declarations_use_under_a_renamed_inline_module_keeps_no_historical_proof_beside_an_inserted_sibling` gives `unproven_module_route` and one unresolved site. The existing moved-target, renamed-module and moved ownerless-impl tests still pass |
| R2-F1.14 | JSON and cache consumers: failing external-file case warm and `--no-cache` equal, with the expected selector | fixed | CLI `changed::blast_radius::an_inserted_sibling_keeps_a_removed_declarations_test_uncached_and_warm` passes: the `--no-cache` JSON carries the expected selector and the warm JSON equals it |
| R2-F1.15 | Sweep: `lookup.rs` `uses` overlay maps a base module to the site's facts with first-match `module_by_inline`, so repeated same-named inline modules (cfg twins) all take the first current twin's `use` items; must map by the same stable authored-route rule | fixed | `swapped_cfg_twins_keep_each_twins_own_historical_proof` passes. Its proof depends on the overlay supplying the unix twin's own `use demo::value as v`. With first-match mapping restored, it fails |
| R2-F1.16 | Sweep: `module_at` tie-breaking feeds `across`/`uses` with a snapshot-local index; the stable rule must cover the module it selects | fixed | `across` reads the `module_at` index only within its own checkout and converts it to a route before touching the base graph. Inline module spans do not overlap, so a tie needs malformed input |
| R2-F1.17 | Sweep: cfg-twin swap (two same-named `#[cfg]` inline siblings reordered) must not move one route's historical proof onto the other (false-positive side of the class) | fixed | `swapped_cfg_twins_keep_each_twins_own_historical_proof`: twins swapped, only the unix twin imports `value`. The ordinary report stays `name_only (conditional_declaration)`. The test gets `resolved`, with dangling evidence proven from the unix twin only; the other twin yields no site. Zero limits |
| R2-F1.18 | Sweep: same-snapshot ordinal readers (`positions`, `index_members`, `rust_test_placements`/`placements_at`, `rust_site_placements`, `rust_lexical_pairs`, `route_root`/`same_file_route`/`name_only_compatible`, `unresolved_for`, `scope_lookup`, `impl_member_access`) pair ordinals from one snapshot only | clean | Each pairs ordinals from one checkout only. `positions` walks names. `index_members` and `unresolved_for` read the resolver's own facts. `rust_test_placements`/`placements_at`, `rust_site_placements` and `rust_lexical_pairs` are called only on the current resolver with current sources (`test_walk.rs`, `search.rs` call sites). `route_root`/`same_file_route`/`name_only_compatible` walk graph nodes. `scope_lookup` compares site facts with site bytes. `impl_member_access` already skips pinned spans under an overlay |
| R2-F2 | A proven module context suppresses uncertain test paths. Class: reference strength is collapsed to one value per source site before the walk decides separately for its module placements | fixed | Every child is fixed or clean. `SiteTests::uncertain` keeps undecided placements beside proven pairs (`settle_lookup` no longer relabels them). `admissible` returns `(Place, Tier)`: pairs at the site tier, uncertain placements at `name_only`, minus `excluded`; a place admitted twice keeps its strongest tier. `advance` and `fallback` compute tier and dangling per place. Decisions: one `uncertain` list rather than a tier per pair, since proven placements share the site tier. A mixed site with the option off counts once as an unfollowed helper site, the counter's existing unit. A known Cargo route under an uncertain binding stays placed at `name_only`, not unplaced. Before the change, 8 of the 9 new tests failed; the uncertain-only control already passed |
| R2-F2.1 | Occurrence capture → helper admission: conditional `crate::value()` in a shared helper; off follows proven only, on also follows `b` at `name_only` | fixed | Macro `a_proven_target_keeps_the_uncertain_paths_of_another`: `…_helper_call_of_another` passes. Off: only target `a` tests, unfollowed = 1. On: adds `b_test` and `common::in_common` in `b` at `name_only` with placed selectors, no `name_only` witness through `tests/a.rs`, zero limits |
| R2-F2.2 | Usage capture: `Option<crate::Value>` under the conditional binding; retain `b`'s paths with the option | fixed | `…_type_use_of_another` passes, same off/on assertions |
| R2-F2.3 | Field initializer capture `crate::Value { n: 1 }`; preserve uncertain routes when requested | fixed | `…_field_initializer_of_another` passes, same off/on assertions |
| R2-F2.4 | Field read capture `v.n as u32`; preserve uncertain read routes, deduplicate tests | fixed | `…_field_read_of_another` passes. Off: unfollowed = 2 (two sites). On: `b` tests deduplicated |
| R2-F2.5 | Positive impl capture `impl crate::Value for Local`; follow uncertain `b` chain at `name_only` | fixed | `…_impl_of_another` passes within depth 3, off/on |
| R2-F2.6 | Declared relation `Local: crate::Value`; same for the supertrait chain | fixed | `…_supertrait_of_another` passes within depth 3, off/on |
| R2-F2.7 | Direct test in shared `in_common`: keep the `b` test as a `name_only` candidate with its Cargo name; do not transfer `a`'s strength | fixed | `a_shared_test_with_an_uncertain_binding_in_one_target_is_placed_there_at_name_only` passes in both modes. The rewritten `a_shared_test_using_a_declaration_one_route_cannot_decide_is_a_name_only_candidate_there` passes; the unplaced row with tier `resolved` is gone |
| R2-F2.8 | Ownerless impl → file fallback: retain compatible fallback for the uncertain context; tier null | fixed | `an_ownerless_impl_with_an_uncertain_binding_in_one_target_falls_back_in_both` passes: `file_fallback` rows for `a` and `b`, null tier, both modes |
| R2-F2.9 | Historical/current capture → admission: ambiguous `b` context with modified or removed `a` declaration; per-context strength and exclusions, no upgrade of uncertain historical evidence | fixed | `a_modified_declaration_keeps_its_proven_route_beside_an_undecided_one` and `a_removed_declaration_keeps_its_proven_route_beside_an_undecided_one` (shared `assert_undecided_in_b`) pass. Target `a` survives. Off: one unfollowed site. On: `b` at `name_only` with no dangling step, while `a`'s first step is dangling only for the removed seed |
| R2-F2.10 | Control: uncertain-only package; off no tests and one unfollowed helper, on both `b` tests at `name_only` | clean | `an_uncertain_binding_alone_is_followed_only_when_opted_in` passed before and after the change |
| R2-F2.11 | Control: `b` definitely binds its own declaration; only `a`, including with the option | clean | `the_name_only_opt_in_skips_a_placement_proven_to_bind_another_declaration` passes; `excluded` is still filtered in `admissible` |
| R2-F2.12 | Ordinary report and cache consumers: ordinary dependents unchanged off/on; warm/uncached equal cold with expected tests | fixed | Every mixed-case test asserts identical ordinary dependents off and on. CLI `changed::blast_radius::an_uncertain_target_beside_a_proven_one_keeps_its_name_only_tests_uncached_and_warm` passes: `b`'s selectors present with `--include name-only-test-paths --json`, and warm equals uncached |
| R2-F2.13 | Sweep: `settle_lookup` relabels every undecided context as `UnprovenModuleRoute` once any pair exists, so the uncertain context is never retained as a `name_only` candidate | fixed | Undecided placements go to `Captured::undecided` and then `SiteTests::uncertain`, no longer to `UnprovenModuleRoute`. Covered by the R2-F2.1–F2.9 tests |
| R2-F2.14 | Sweep: `advance` applies one tier (`max(from.tier, tests.tier)`) to every place of a site; must be per place (proven for pairs, `name_only` for uncertain contexts) through state merge and `select_unresolved` | fixed | `advance` derives each new state's tier from its own place tier; covered by the on-mode `name_only` assertions beside resolved `a` rows |
| R2-F2.15 | Sweep: opt-in gate and unfollowed-helper counter decide per site; a mixed site's uncertain helper context must count as unfollowed when the option is off | fixed | With the option off, a non-terminal site drops its `name_only` places and counts once if it dropped any; asserted as unfollowed = 1 (2 for field read) in the R2-F2.1–F2.6 tests |
| R2-F2.16 | Sweep: `counted_unresolved` coverage counts the uncertain context as an unresolved placement site instead of producing candidates | fixed | `counted_unresolved` is unchanged but no longer receives uncertain placements, so they are not counted unresolved. Genuine limits (changed removed routes, proofs without pairs, graph-level contexts) still count: `a_followed_site_is_not_counted_for_its_files_graph_level_unresolved_contexts` and the renamed/moved-route tests pass |
| R2-F2.17 | Sweep: `dangling` marking per site; an uncertain context's step must not take the proven context's strength | fixed | `dangling` is per place in `advance` and `fallback`; R2-F2.9 asserts no dangling step on `b`'s `name_only` witnesses |
| R2-F2.18 | Sweep: `collect_sites` deduplicates sites by start byte using the ordinary tier and discards the other site's `SiteTests` | clean | A temporary probe across the placement, blast-radius, depth, `resolution_rust` and CLI slices found collisions only between a relation site and an occurrence site on the same written path. Both sides always had identical `SiteTests` (tier, pair count, uncertain count), since both resolve the same text in the same module contexts. The probe was removed |
| R2-F2.19 | Sweep: proven site with no trusted pair turns all contexts into `route_unresolved` (documented design) | clean | In that branch `undecided` is always empty: it is filled only beside pairs or removed-route unresolved contexts. The remaining contexts are genuinely unprovable placements, so `route_unresolved` is the contract's limitation |

> **inventory complete:** 39 rows

### Outcome

**Complete.** Elapsed: 2026-12-16T20:41:31-08:00 to 2026-12-16T21:10-08:00, about 29 minutes.

Parent findings: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. Instance rows: 37, of which 29 fixed and 8 clean. No row is open.

Verification, after the final change:

- `just test` in `tree-hugger/`: 7,376 passed, 0 skipped (4,385 library, 2,991 CLI); none at or above 5 s.
- `just lint` in `tree-hugger/`: passed for both packages.
- `just test-l2` in `tree-hugger/`: 37 passed; tmux cases rendered, and Kitty/WezTerm cases returned through their availability gates.
- `just check-tier-coverage tree-hugger`: zero stranded tests.
- Cross-OS check: not required. The repair changes only which test rows are selected, in two packages (`tree-hugger`, `tree-hugger-cli`); it touches no path handling, file-system access, process spawning, output format or OS-specific code.

