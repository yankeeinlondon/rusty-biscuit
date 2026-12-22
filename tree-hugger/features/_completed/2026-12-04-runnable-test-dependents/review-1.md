---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: high
      description: Same-file named imports silently hide affected tests
      result: fixed
    - id: R1-F2
      priority: high
      description: Removed declarations lose their per-placement historical proof
      result: fixed
    - id: R1-F3
      priority: high
      description: Reference JSON owners omit the required test flags
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: "2026-12-16T19:18:17-08:00"
spec: 2026-12-04-runnable-test-dependents/spec.md
implemented: true
description: "A **feature** review of `2026-12-04-runnable-test-dependents/spec.md`"
feature: 2026-12-04-runnable-test-dependents/review-1.md
implemented-by: claude/opus
repaired-on: "2026-12-16T19:26:45-08:00"
next: 2026-12-04-runnable-test-dependents/review-2.md
---

# Review 1: runnable test dependents

The feature is **not production ready**. Three findings remain. Two can hide
relevant tests; the third leaves a specified serialized-owner contract incomplete.
All three have a repair within the agreed scope and need no author decision.
This is the first review, so there are no previous findings to reconcile.

## Findings

### R1-F1 — Same-file named imports silently hide affected tests

**Authority: defect.** In the tree-hugger library,
[`occurrence_tier`](tree-hugger/lib/src/package/references/search.rs#L1446)
rejects an imported reference merely because the importing module and declaration
share a source file. Rust inline modules routinely import from their parent with
`use super::helper;`. Changing that helper produces `tests: []` and **all four
per-change limitation counters at zero**, although a test calls it. The log
acknowledges this pre-existing defect; documenting a workaround does not repair
its effect on this feature.

**Class:** a file-based exclusion discards a valid module binding before the
resolver can judge it, silently removing both direct tests and helper paths.

Reproduction: create and commit this `src/lib.rs` in a Cargo package named
`demo`, edition 2021, then change `x + 1` to `x + 2`:

```rust
pub fn helper(x: u32) -> u32 { x + 1 }
#[cfg(test)]
mod tests {
    use super::helper;
    #[test]
    fn t() { assert_eq!(helper(1), 2); }
}
```

Run `hug blast-radius --depth 3 --json` with a test-owned `TREE_HUGGER_DB`.
The changed `helper` has no dependents, no tests, and no reported limitation.
Replacing just the import with `use super::*;` selects `tests::t` at distance 1
with `established` evidence and a valid nextest filter.

The bounded sweep covered the shared occurrence reader, the test walk's direct
and helper decisions, and the resulting selection/coverage. Each row used the
same scratch-package setup and one changed helper body.

| Instance | Site / input shape | Observed | Expected |
|---|---|---|---|
| R1-F1.1 | `occurrence_tier`: `use super::helper; helper(1)` in inline test module | No dependent or test; zero limits | Select `tests::t` |
| R1-F1.2 | Same reader: `use crate::helper; helper(1)` | Same silent empty result | Select `tests::t` |
| R1-F1.3 | Same reader: `use super::helper as h; h(1)` | Same silent empty result | Select `tests::t` |
| R1-F1.4 | Same reader: `use super::{helper}; helper(1)` | Same silent empty result | Select `tests::t` |
| R1-F1.5 | Helper traversal: named import used by `indirect()`, called by `t()` | No test at depth 3; zero limits | Select `tests::t` at distance 2 |
| R1-F1.6 | Wildcard import control: `use super::*; helper(1)` | Correct test, established | Same; clean |
| R1-F1.7 | Qualified-call control: `super::helper(1)` | Correct test, established | Same; clean |
| R1-F1.8 | External module control: `src/tests.rs` imports `super::helper` | Correct test, resolved, runtime name `tests::t` | Same; clean |
| R1-F1.9 | Function-value use after named import, inside an assertion block | Correct candidate, name-only | Candidate retained; clean for selection |
| R1-F1.10 | Closure use after named import, inside an assertion block | Correct candidate, name-only | Candidate retained; clean for selection |
| R1-F1.11 | Unrelated import control: inline module imports `crate::other::helper` while root `helper` changes | No test selected | Same; clean |

**Repair:** let the Rust resolver judge same-file imported bindings before
excluding them; retain exclusion when the binding names another declaration.
Add public-API regression rows for direct, renamed/grouped, and helper-mediated
references, plus the unrelated-import control. Correct the inline comment that
claims every same-file import names something elsewhere, and remove the
workaround paragraph from the current behavior docs when repaired. This is a
bounded correctness repair, not a reason to preserve a known bug for baseline
output equality.

### R1-F2 — Removed declarations lose their per-placement historical proof

**Authority: spec.** “Identity includes the source declaration and its compatible
Cargo module placement, so shared files cannot join unrelated target-specific
paths.” The spec also requires surviving references to a removed declaration to
use pinned-base evidence and continue to current tests. The supplied plan makes
the required comparison explicit: “A current route must prove absence and the
compatible base route must prove the removed ID.”

**Class:** historical resolution is reduced to a package-wide answer before
current and base module placements are paired, losing valid per-target proof or
assigning one target's historical proof to another target.

In the tree-hugger library,
[`settle_lookup`](tree-hugger/lib/src/package/references/search.rs#L573) captures
only current placement pairs. It then asks `settle_answer` for an aggregate
historical answer. A proven aggregate assigns `(using, None)` to **every**
current context; disagreeing historical contexts provide no proven pairs at all.
The test walk cannot recover the missing distinction.

The main reproduction is a one-edit variant of the feature's existing
`a_shared_helper_file_never_joins_one_targets_use_with_anothers_test` fixture:

```rust
// tests/a.rs
mod common;
pub fn a_value() -> u32 { 1 }
#[test]
fn a_test() { common::shared(); }

// tests/b.rs
mod common;
pub fn a_value() -> u32 { 7 }
#[test]
fn b_test() { common::shared(); }

// tests/common/mod.rs
pub fn shared() -> u32 { crate::a_value() }
#[test]
fn in_common() { shared(); }
```

Commit it in `demo`, edition 2021, with an empty `src/lib.rs`. Remove only
`a_value` from `tests/a.rs`. Run `hug blast-radius --depth 3 --json`.
For removed `a_value`, the report returns **no tests** and counts one unfollowed
name-only helper site. The compatible `a` route actually proves a dangling use:
it should select `a_test` and `common::in_common` in target `a`, with a dangling
first witness step. With `--include name-only-test-paths`, the implementation
instead selects both targets' tests at `name_only`, including unrelated target
`b` whose own `a_value` survives.

The sweep covered all four evidence collectors feeding `settle_lookup`, the
walk's policy and fallback decisions, placement emission, and a valid unchanged
historical-route control. Each shared-target variant removes one declaration
or field only from target `a`; target `b` retains its own declaration.

| Instance | Site / shape tested | Observed | Expected |
|---|---|---|---|
| R1-F2.1 | Ordinary occurrence collector: shared helper calls `crate::a_value()` | Default search misses both affected `a` tests | Proven dangling route into `a` only |
| R1-F2.2 | Ordinary usage collector: shared helper mentions `Option<crate::Value>`; remove `a`'s struct | No tests; one unfollowed helper site | Follow the proven `a` route |
| R1-F2.3 | Field collector: shared helper initializes and reads `crate::Value.n`; remove only `a`'s field | No tests; two unfollowed helper sites | Follow the proven `a` route for both field sites |
| R1-F2.4 | Rust impl-clause collector: shared `Local` implements `crate::Value`; remove only `a`'s trait | No tests; one unfollowed helper site | Follow the `a` implementation/type/helper chain |
| R1-F2.5 | Declared-relation collector: `Local: crate::Value`, used through `shared(Option<&dyn Local>)` | No tests; one unfollowed helper site | Follow the proven `a` relation and helper chain |
| R1-F2.6 | Direct endpoint: shared `#[test]` calls removed `crate::a_value()` | Emits both targets at `name_only` | Emit `a` with proven dangling evidence; exclude `b` |
| R1-F2.7 | `advance` with uncertain-path option enabled on the helper fixture | Adds `b_test` and `b`'s `common::in_common` as name-only candidates | Preserve the route-specific proven `a` set |
| R1-F2.8 | Historical root compatibility: remove library function and move shared module from target `a` to `b` | Emits a proven resolved selector for new target `b`, zero unresolved sites | Withhold historical route proof and record the unmatched route |
| R1-F2.9 | Historical module compatibility: remove function and rename shared module `old` to `new` | Emits proven `new::t`, zero unresolved sites | Withhold historical route proof and record the unmatched route |
| R1-F2.10 | File fallback: remove library trait and move shared `impl demo::Value for ()` from `a` to `b` | Emits a placed fallback in `b`, zero unresolved sites | Do not transfer historical proof to the new target |
| R1-F2.11 | Unchanged single route: remove library `value`, retain helper/test module under target `a` | Correct resolved `a_test`, dangling first step | Same; clean |
| R1-F2.12 | Current-side placement control: existing shared-helper fixture with `a_value` modified, rather than removed | Only target `a` is selected; suite assertion passes | Same; clean |

For the relation control, `shared(_: Option<&dyn Local>)` is called with `None`;
no invalid generic call is needed. The field row checks both initializer and
member-access sites. The remount cases retain identical shared source bytes;
only the declaration removal and the authored mounting route change.

**Repair:** capture trusted current absence and pinned-base resolution per
module context, pair them by target kind/name/root and authored route, and pass
only matching pairs to the test walk. Keep the ordinary aggregate report
independent. Preserve unmatched routes as limitations, and do not substitute
whole-target compatibility for missing exact proof. Add public-API tests based
on these existing shared-file fixtures. This directly implements the chosen
contract; it needs no author ruling or new resolver framework.

### R1-F3 — Reference JSON owners omit the required test flags

**Authority: spec.** The spec requires both test flags on dependent owners and
says, “Update all serialized owners, schema examples, and affected consumers
together.” The supplied plan explicitly includes incoming `refs` owners. The
implementation intentionally leaves these owners unchanged, so a caller of
`hug refs --json` still cannot distinguish a runnable test from a helper.

**Class:** a CLI projection drops computed declaration flags while converting
owners to the smaller reference shape.

In tree-hugger-cli,
[`ResolvedRow`](tree-hugger/cli/src/refs.rs#L154) uses `SymbolRef` for its owner,
and the [package-owner projection](tree-hugger/cli/src/refs.rs#L641) discards both
Booleans. File-local [`Row`](tree-hugger/cli/src/refs.rs#L117) flattens an
`Occurrence` whose owner also has no flag fields.

Reproduction: put `pub fn helper() -> u32 { 1 }` and a module-level
`#[test] fn local() { helper(); }` in `src/lib.rs`, with `mod it;`. In `src/it.rs`,
write `use crate::helper; #[test] fn external() { helper(); }`. Run
`hug refs helper --json`. Both reference owners contain only `id`, `name`, and
`qualified_name`; both should expose `is_runnable_test: true` and their computed
`is_test` value. The same loss appears with `--callers` and `--callees`.

| Instance | Projection / shape tested | Observed | Expected |
|---|---|---|---|
| R1-F3.1 | `refs` local `occurrences[].owner`, ordinary incoming report | Both flags absent | Computed flags present |
| R1-F3.2 | `refs` other-file `resolved[].owner`, ordinary incoming report | Both flags absent | Computed flags present |
| R1-F3.3 | Same two projections with `--callers` | Both flags absent | Same owner facts retained |
| R1-F3.4 | Local occurrence owner with `--callees` | Both flags absent | Same owner facts retained |
| R1-F3.5 | `refs` file-coverage declaration owner for the same local test | Both flags absent | Computed flags present on the declaration owner |
| R1-F3.6 | Blast-radius dependent owners, test owners, and witness owners for equivalent test references | Both flags present | Same; clean |
| R1-F3.7 | Library `DependentOwner::from_record` and package-search queries | Constructor copies both flags; queries request Flags | Clean by explicit constructor/query invariant |

**Repair:** enrich reference-owner serialization from the existing source
records, including file-local and package-resolved rows and their declaration coverage owners. Keep candidates and
ordinary reference targets separate from owner enrichment; there is no need to
add test flags to every `SymbolRef` use. Update the reference JSON examples and
assert these values for tests and helpers through the shipped CLI. No change to
the reference search's meaning is required.

## Implementation decisions (informational)

Two independent sub-agents read the spec and implementation log in parallel.
They found the same 22 frontmatter decisions and no pending author ruling.
The spec supplies no separate bounded-autonomy clause. The following decisions
are assessed here rather than forwarded as an approval list. Even the choices
that require repair have a recommendation within the spec.

| # | Implementer decision | Review disposition |
|---|---|---|
| 1 | Keep pinned nextest parser and accept patch upgrades to `regex`, `regex-syntax`, and `winnow` | Keep; test fidelity justifies the recorded dependency resolution |
| 2 | Make target name optional when package identity is missing | Keep; preserves known facts without inventing a selector |
| 3 | Normalize raw identifiers/comments in test attributes but exclude leading `::` spellings | Keep within the stated literal-path recognizer; cheap to extend later |
| 4 | Read library `crate-type`/`proc-macro` only; accept empty and repeated crate-type entries | Keep within the planned library settings and Cargo validation boundary |
| 5 | Use nextest's compiled filter evaluator and existing transitive `guppy`/`nextest-metadata` as direct test dependencies | Keep; exercises the consumer's actual matching behavior |
| 6 | Add package-wide unresolved placements when existing graph state says macros or incomplete expansion may hide modules | Keep conservative coverage; the recorded 9,568 unresolved rows are noisy but do not invent exact names |
| 7 | Track limited routes by file/crate, including inline tests, and use the existing conditional-path reason for possible nodes | Keep; reflects the available graph precision |
| 8 | Classify an unusable Cargo manifest as `no_cargo_package` while preserving configuration limits | Keep; no runnable selector is invented, and the underlying configuration failure remains visible |
| 9 | Use the parent module as a module declaration's reference endpoint | Keep; matches the location of that declaration |
| 10 | Finish ordinary search before the test walk, sharing a memo | Keep; protects ordinary evidence from test-only recovered parses |
| 11 | Search a changed declaration again if another change later reaches it as a helper | Keep for now; bounded seed-form distinction, no demonstrated material performance defect |
| 12 | Fall back to target compatibility when exact binding contexts were not captured | Missing proof must remain unresolved under the placement contract; handle with the proof repair in R1-F2, without an author decision |
| 13 | Use aggregate historical dangling proof instead of matching current/base routes | Repair under R1-F2; direct reproductions show both missed and unjustified placement proof |
| 14 | Count an unresolved site only when no known route is followed | Keep; reached tests retain their additional unresolved placements and configuration/source limits |
| 15 | Retain all unresolved placements alongside the reached proven test placement | Keep; avoids hiding alternate unknown routes |
| 16 | Permit an origin's ownerless name-only site to produce terminal file fallback | Keep; remains explicitly a fallback, without claiming reference-path proof |
| 17 | Recover an owner from containing callable spans without extra checks for intervening item boundaries | Keep for this review; no realistic harmful reproduction established, and nested-item cases do not justify a speculative protection layer |
| 18 | Add `package_search_seeds` work counter | Keep; directly measures search reuse |
| 19 | Omit the Tests block for skipped/formatting-only changes | Keep; searched-empty remains explicit and structured output distinguishes states |
| 20 | Print only test-search source limits not already printed in ordinary coverage | Keep; JSON retains the complete block |
| 21 | Leave `refs` JSON owner flags unchanged because it uses a different serialized owner type | Repair under R1-F3; the differing owner representation is an implementation detail, not a reason to omit the specified facts |
| 22 | Document the named same-file import defect rather than repair it | Repair under R1-F1; realistic affected tests disappear silently |

Work deferred at completion consisted of the same-file import repair, exact
placement proof, historical context pairing, a combined frontier scheduler,
first-level search reuse, additional callable-boundary checks, reference-owner
serialization, Kitty verification, and further Windows slow-test work. The
findings identify the correctness work to perform. The remaining internal
choices are cheap to change, Kitty evidence can be obtained by CI, and the
recorded other-OS timing work does not block this review. Earlier phase moves
of Flags/owner wiring, documentation, scoped trust, and cross-OS checks were
completed later in the implementation; they are not outstanding deferrals.

None of these items needs a human stop or a post-cycle author interruption.
No verified false behavioral statement in the implementation log required an
in-place correction during this review. The spec was left unchanged.

## Verification and requirement coverage

Reviewed the spec, supplied plan, implementation log, changed source, tests,
current topic docs, and tree-hugger skill pages. All additional reproductions
used the built `hug` in scratch Git repositories, with test-owned databases;
no implementation source was edited.

| Requirement | Strongest appropriate verification present | Review result |
|---|---|---|
| Recognized Rust markers, nested-function exclusions, conditional markers, ignored tests, family names | L1 extraction tests and public-API/nextest-listing fixtures | Covered |
| Direct/helper traversal, depth, cycles, witness selection, changed tests, ownerless fallback | L1 public `blast_radius` fixtures and CLI output tests | Covered except R1-F1 and R1-F2 |
| Cargo settings, custom roots, shared files, target kinds, unsupported harnesses, unresolved placement | L1 loader/placement fixtures and frozen nextest parser oracle | Covered except removed-route proof in R1-F2 |
| Owner flags, JSON/JSONL/listing agreement, skipped/empty, count and exit status | L1 cache/schema/public-API/CLI tests | Reference-owner omission is R1-F3 |
| Cache projection, cold/warm/disabled equality, old extractor and wire rejection, bounded shared search | L1 cache and work-counter tests | Covered |
| Terminal test listing, witness indentation, styles, wrapping, and links | L2 shared terminal-view checks, executed in tmux here | Appropriate level; no L3 input requirement exists |
| Test placement in declared targets and active tiers | `just check-tier-coverage tree-hugger`; explicit L1 and terminal target declarations | No stranded tests |

Commands run from `tree-hugger/`:

- `just test --no-fail-fast`: **7,321 passed**, zero skipped, 75.847 seconds
  execution; 4,335 library and 2,986 CLI tests. No test reached five seconds.
- `just lint`: passed for both packages.
- `just test-l2`: 37 harness cases returned successfully; the tmux checks and
  headless ctags check exercised their assertions. Kitty and WezTerm cases
  returned through their unavailable-backend gates, so this is **not evidence
  that all three terminal backends ran**. The tmux blast-radius case took
  0.632 seconds and exercised the new test block. Spawns used the harness's
  background behavior.
- Root `just check-tier-coverage tree-hugger`: zero stranded tests.

The L1 run covers the new consolidated modules and the manifest matrix. The
independent scratch checks found contract gaps despite those passing tests.
No cross-OS rerun was required for this source review; implementation evidence
for other operating systems remains recorded in its log.

### Input robustness matrix

The changed configuration reader is the shared Cargo TOML loader. Its default
outcome for invalid shapes is a located `ManifestError::Invalid`; package
manifest discovery fails before report publication. Separately captured
configuration failures retain the existing report-limit contract.

The public-loader matrix in `manifest_loaders.rs` walks the shared Boolean
validator and the array-of-strings validator, then checks each new field's
wiring. It covers absent/default, wrong whole-field type, mixed and all-wrong
array elements, empty arrays and literal empty strings. `crate-type` adds
proc-macro precedence, mixed-kind rejection, duplicates and empty-list cases.
TOML has no null value. Existing document-level cases cover duplicate keys,
invalid/trailing text, invalid UTF-8 and unrelated valid fields. CLI tests
exercise the located malformed-target error and empty stdout.

The smell scan found no permissive element filtering or swallowed parse errors
in the changed Cargo validators. The new `unwrap_or_default` on
`required-features` follows a strict validator returning `None` only for an
absent field; absence defaults to an empty requirement list by contract. No
additional robustness finding was established.

### Reported slow tests

There were **no slow tests in this review's Linux L1 run**. The implementation
log reports the following other-OS results; these remain informational and are
not new readiness findings. Grouped names and missing measurements are retained
as reported rather than presented as complete individual measurements.

| Reported test or group | OS | Package-run time | Alone |
|---|---|---|---|
| `resolution_rust::cargo_target_{binaries,benchmarks,examples,integration_tests}` and `cargo_build_selection_controls_live_and_pinned_module_placement` | Windows | 7.3–8.4 s; earlier baseline 5.1–7.3 s | Binaries 1.96 s; benchmarks 1.93 s; others not separately listed |
| `resolution_damaged_alternatives::a_named_route_around_damage_and_a_competing_export_keep_their_results` | Windows | 7.38 s; earlier baseline 6.1–7.2 s | 2.24 s |
| `resolution_damaged_alternatives::a_recovered_wildcard_branch_proves_no_dangling_use` | Windows | 5.60 s | Not measured |
| `resolution_go::go_invalid_workspace_disables_resolution` | Windows | 5.29 s; earlier baseline 5.01 s | 1.33 s |
| `resolution_swift::swift_nested_go_cargo_node_and_python_packages_are_outside_both_inventories` | Windows | 5.05 s | 1.52 s |
| `changed::blast_radius::test_selectors_classify_a_removal_by_the_base_tree` (new in this feature) | Windows | 6.11 s | 1.65 s |
| `changed::blast_radius::annotated_and_defaulted_required_member_aliases_in_both_reports` | Windows | 6.71 s | 1.78 s |
| `changed::blast_radius::an_unusable_alias_map_is_a_located_limit_in_every_json_mode_for_jsconfig` | Windows | 5.04 s | 1.80 s |
| 44 `changed::ownership::*` cases, including `dot_parent_committed::functions` | Windows | 5.0–5.8 s; earlier baseline 5.0–5.3 s | Representative 1.46 s |
| Eight `changed::type_changes::file_type_replacements_report_current_declarations_in_every_mode::*` cases | Windows | 5.4–6.3 s | `file_to_symlink::types` 1.88 s |
| `symbols_relations::generic_boundary::csharp::fits_selected_owner` | WSL2 | 5.04 s | Not measured |
| `refs::producer_import_inventory_group_{role,source}`, `refs::commented_swift_generic_calls_survive_id_selected_reports`, `golden::json_full_over_multi_is_identical_with_one_thread` | WSL2 | 5.05–5.51 s | Not measured |

The recorded first attempt measured Windows group representatives alone and
attributed the difference to process-spawn contention. It made no test/code
change, no second attempt, and records no post-change package timing. WSL2
cases were unchanged and were not measured alone. Those are limits of the
record, not additional findings under this review's slow-test readiness rules.

## Repair

> **started at:** 2026-12-16T19:26:45-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Same-file named imports silently hide affected tests. **Class:** a rule that rejects a reference because it is import-bound and in the declaration's own file assumes the import names something elsewhere, so a binding that leads back to the declaration is dropped before the resolver judges it. Scan: `grep -rn -E "own_file\|same_file\|module_bound\|drop_alias\|import_span"` under `lib/src/package/references/` (30 hits; 1 defective arm) | fixed | All 15 children closed. `occurrence_tier` (`lib/src/package/references/search.rs`) takes `resolved` (a resolver is present); the arm is now `(None, true) if own_file && !resolved => None`, so the resolver judges own-file imports: Unique-on-seed → established, Unique-other → excluded, Limited → kept `name_only` with its limit (same as an import in another file, so the walk counts the site rather than dropping it). Without a resolver the exclusion remains. |
| R1-F1.1 | `use super::helper; helper(1)` in inline test module → selects `tests::t` | fixed | `blast_radius_tests::a_same_file_named_import_from_super_selects_its_inline_test`: ordinary dependent `Established src/lib.rs#tests::t`, test `reference_path` distance 1 established `test(=tests::t)`, limits all zero |
| R1-F1.2 | `use crate::helper; helper(1)` → selects `tests::t` | fixed | `blast_radius_tests::a_same_file_named_import_from_crate_selects_its_inline_test` |
| R1-F1.3 | `use super::helper as h; h(1)` → selects `tests::t` | fixed | `blast_radius_tests::a_same_file_renamed_import_selects_its_inline_test` (witness `h@11`) |
| R1-F1.4 | `use super::{helper}; helper(1)` → selects `tests::t` | fixed | `blast_radius_tests::a_same_file_grouped_import_selects_its_inline_test` |
| R1-F1.5 | Helper traversal: named import used by `indirect()`, called by `t()` → `tests::t` at distance 2 | fixed | `blast_radius_tests::a_same_file_named_import_in_a_test_helper_is_followed_to_its_test`: depth 3, `tests::t` at distance 2 via `tests::indirect` |
| R1-F1.6 | Control: `use super::*; helper(1)` → established `tests::t` | clean | `blast_radius_tests::a_same_file_glob_import_selects_its_inline_test` (added); established `tests::t` |
| R1-F1.7 | Control: `super::helper(1)` → established `tests::t` | clean | `blast_radius_tests::a_qualified_call_from_an_inline_test_module_selects_its_test` |
| R1-F1.8 | Control: external `src/tests.rs` imports `super::helper` → resolved `tests::t` | clean | `blast_radius_tests::a_named_import_in_an_external_test_module_file_selects_its_test`: resolved, `test(=tests::t)` |
| R1-F1.9 | Function-value use after named import inside an assertion block → candidate retained | fixed | `blast_radius_tests::a_same_file_imported_function_value_selects_its_inline_test`: candidate retained, now established rather than name-only |
| R1-F1.10 | Closure use after named import inside an assertion block → candidate retained | fixed | `blast_radius_tests::a_same_file_imported_call_in_a_closure_selects_its_inline_test`: ownerless closure region owned by `tests::t` for the walk, established, distance 1 |
| R1-F1.11 | Control: inline module imports `crate::other::helper` while root `helper` changes → no test | clean | `blast_radius_tests::a_same_file_import_of_another_declaration_selects_no_test`: no dependents, no tests (resolver Unique-other → `Excluded`) |
| R1-F1.12 | Sibling decisions in `search.rs` (impl clauses, relations, field uses, `settle_answer` tier, `file_targets`, `drop_alias`, unbound-alias drop) and `test_walk.rs` (`admissible`, import-site fallback skip, own-declaration guard) → each lets the resolver judge or only picks a tier | clean | Impl clauses and relations always reach `settle_lookup` (own-file only upgrades Unproven to lexical established); field uses always resolver-judged; `settle_answer` same-file only picks the tier; `file_targets` already resolves import-bound occurrences; `drop_alias` is `alias && !resolver`; unbound-alias drop requires `import_span.is_none()`; `test_walk.rs` `admissible` same-file fallback needs established (which the new sites have), import-site skip applies only to ownerless `use` statements, origin guard unchanged. The `Confidence::NameOnly if own_file` candidate check is not import-bound and drops only occurrences whose own-file candidates exclude the seed. |
| R1-F1.13 | Same arm for other languages with resolvers (own-file imports, e.g. Scala/Java static/PHP/TS namespace imports) → resolver judges; existing language suites unchanged | clean | No regression: `just test-slice` per module passed for resolution_{c,cpp,csharp,ecma,go,java,lua,perl,php,python,rust,rust_self_types,scala,shell,swift,relations,relation_clauses,damaged_*,recovered_scope,declaration_owners}, resolver_tests, blast_radius*, reexports_consumers, refs (split), lib `package::references` units |
| R1-F1.14 | Comment `search.rs` "An import in the seed's own file names something elsewhere" and `occurrence_tier` doc → corrected | fixed | Inline comment on the arm rewritten; `occurrence_tier` doc describes `resolved` |
| R1-F1.15 | Docs: `tree-hugger/docs/blast-radius.md` own-file import exclusion row and workaround paragraph; `docs/references/hug-refs.md` resolved own-file list → describe repaired behavior | fixed | `docs/blast-radius.md`: exclusion row removed, workaround paragraph replaced by current behavior; `docs/references/hug-refs.md`: own-file resolved list adds imports; `docs/release-notes.md` entry. Added dependents-level `resolution_rust::a_child_module_named_import_of_its_parent_is_established_in_the_same_file` and CLI `refs::a_same_file_named_import_in_an_inline_module_is_resolved`. No skill page stated the old rule. |
| R1-F1.16 | Found late: the `refs` boundary sentence (`cli/src/refs.rs` `BOUNDARY`, `docs/references.md`, `docs/references/hug-refs.md` twice, `cli/tests/level2_declarations.rs`) said own files resolve only by file-local lookup and written types → mention own imports | fixed | All five copies now read "file-local lookup, written types and its own imports"; no copy of the old wording remains (`grep -rln "lookup and written types"` empty) |
| R1-F2 | Removed declarations lose their per-placement historical proof. **Class:** pinned-base resolution for a removed declaration is reduced to one package-wide answer before each current module placement is paired with its own base placement. Scan: `grep -rn -E "settle_lookup\|settle_answer\|base_lookup\|trusted_pairs\|site_placements\|by_target"` under `lib/src/package/references/` (5/2/5/2/6/12 hits) | fixed | All 20 children plus three late rows closed. Per-context capture: Rust `across` records each context's own answer (missing / undecided / other); `settle_lookup` fills `Captured { pairs, excluded, unresolved }`; a removed seed's current context pairs `(C, None)` only when its absence is trusted and a base context with an equal `PlacementIdentity` proves the removed ID. Unmatched or undecided contexts become unplaced `unproven_module_route` (new `UnplacedReason`, documented). Decisions: new reason rather than reusing `incomplete_module_graph` (misleading); absence trusted only by the ordinary `Missing` rule rather than inherited from the aggregate; base lookup rerun for removed-seed sites so `settle_answer` stays unchanged. |
| R1-F2.1 | Ordinary occurrence collector: shared helper calls `crate::a_value()`, `a` removes it → proven dangling route into `a` only | fixed | `blast_radius_test_placements::a_removed_declaration_used_through_a_shared_helper_follows_only_the_route_that_lost_it`: depth 3, `a_test` and `common::in_common` in `binary(=a)`, dangling first step, no `b`, limits zero |
| R1-F2.2 | Usage collector: `Option<crate::Value>`, `a`'s struct removed → follow proven `a` route | fixed | `…::a_removed_type_used_in_a_shared_signature_follows_only_the_route_that_lost_it` |
| R1-F2.3 | Field collector: initializer and read of `crate::Value.n`, `a`'s field removed → follow `a` route for both sites | fixed | `…::a_removed_field_initialized_and_read_in_a_shared_helper_follows_only_the_route_that_lost_it` (both sites, limits zero) |
| R1-F2.4 | Impl-clause collector: shared `Local` implements `crate::Value`, `a`'s trait removed → follow `a` chain | fixed | `…::a_removed_trait_implemented_in_a_shared_helper_follows_only_the_route_that_lost_it` |
| R1-F2.5 | Declared-relation collector: `Local: crate::Value` used through `shared(Option<&dyn Local>)` → follow `a` relation and helper chain | fixed | `…::a_removed_supertrait_of_a_shared_trait_follows_only_the_route_that_lost_it` |
| R1-F2.6 | Direct endpoint: shared `#[test]` calls removed `crate::a_value()` → emit `a` with proven dangling evidence; exclude `b` | fixed | `…::a_shared_test_calling_a_removed_declaration_selects_only_the_route_that_lost_it`: only `a`, resolved, dangling (previously both targets `name_only`) |
| R1-F2.7 | `advance` with `name-only-test-paths` on the helper fixture → route-specific proven `a` set, no `b` tests | fixed | `…::the_name_only_opt_in_keeps_a_removed_declarations_route_specific_tests` |
| R1-F2.8 | Remove library fn and move shared module from target `a` to `b` → withhold proof, record unmatched route | fixed | `…::a_removed_declarations_use_moved_to_another_target_keeps_no_historical_proof`: unplaced `unproven_module_route`, unresolved 1 |
| R1-F2.9 | Remove fn and rename shared module `old` → `new` → withhold proof, record unmatched route | fixed | `…::a_removed_declarations_use_in_a_renamed_module_keeps_no_historical_proof` |
| R1-F2.10 | File fallback: remove library trait and move shared ownerless impl from `a` to `b` → no historical proof transferred to `b` | fixed | `…::a_removed_traits_ownerless_impl_moved_to_another_target_falls_back_nowhere`: no fallback into `b`, limits (0,0,1,1) |
| R1-F2.11 | Control: unchanged single route, removed library `value` → resolved `a_test`, dangling first step | clean | `…::a_removed_declarations_use_on_an_unchanged_route_is_followed_with_dangling_evidence` |
| R1-F2.12 | Control: existing shared-helper fixture with `a_value` modified → only target `a` selected | clean | Existing `…::a_shared_helper_file_never_joins_one_targets_use_with_anothers_test` passes |
| R1-F2.13 | `settle_lookup` removed-seed branch assigns `(using, None)` to every current context → only matched current/base pairs | fixed | Blanket `(using, None)` assignment removed from `settle_lookup` (`search.rs`) |
| R1-F2.14 | `base_lookup` uses the plain closure, discarding per-context base edges → capture per-context base resolution | fixed | `removed_pairs` (`search.rs`) runs the base lookup through `resolve_capturing`, filtered by base `trusted_pairs` |
| R1-F2.15 | Rust `across`/`resolve_capturing` discards per-context current answers (only `Unique` endpoints kept) → current absence per context available | fixed | `rust.rs` `across` keeps each context's answer; `rust/placement.rs` `scoped_result` emits absent and undecided keys; `Side::trusted_absence` gates trust |
| R1-F2.16 | `settle_answer` removed-seed arms (`Missing`, `CompetingModuleTargets`, `Outside`, `Limited(OutsideScope)`) decide on aggregates → per-context proof available where the aggregate competes | fixed | Test-walk pairs are built from per-context evidence for every aggregate arm: `Missing` → only matched contexts pair, rest unproven; `CompetingModuleTargets` → ordinary stays name-only, matched pairs raise the test tier; `Outside`/`Limited(OutsideScope)` → no absent context, no pairs; `Limited(other)` → only independently absent and matched contexts pair |
| R1-F2.17 | Decision 12: `site_tests` `by_target` fallback when a proven tier has no captured pairs → missing exact proof stays unresolved | fixed | `by_target` removed; `site_tests` records `unproven_module_route` contexts for a proven site without exact pairs. Only Rust captures placements; other languages remain `unsupported_language` as before |
| R1-F2.18 | Test walk consumers: `admissible` wildcard `None` endpoint and name-only all-contexts branch, `advance` dangling/unresolved counting, `fallback` placement → only matched routes admitted; unmatched routes counted | fixed | `admissible` uses pairs, or name-only contexts minus `excluded`; `advance` derives `dangling` from the site's test tier; `fallback` sees only matched places. `…::the_name_only_opt_in_skips_a_placement_proven_to_bind_another_declaration` fails without the `excluded` filter |
| R1-F2.19 | No API compares a current `PlacementKey` with a base one → identity by target kind/name/root and authored module route | fixed | `PlacementIdentity` + `PackageResolver::placement_identity` (default `None`) in `resolver.rs`; Rust implementation in `rust/placement.rs`: target kind, name, root file, and per-module declared name, file and inline index from the crate root |
| R1-F2.20 | Ordinary aggregate dependents report → unchanged by the repair | clean | `settle_answer` unchanged; R1-F2.1 test asserts the ordinary dependents equal the pre-repair capture `NameOnly tests/common/mod.rs#shared — Call crate::a_value@2:12 (ambiguous_module_route)` |
| R1-F2.21 | Found late: a context whose own answer is limited or untrusted, beside a proven context, was neither paired nor recorded (removed and live seeds), and the walk counted an unresolved site only when no placement was followable → record it as an unresolved placement while the proven tests stay selected | fixed | `rust.rs` per-context answers are three-way (missing / undecided / other); `trusted_pairs` returns undecided contexts; `settle_lookup` adds them as `unproven_module_route` when the site has a proven pair; `test_walk.rs` counts the site and lists a direct test unplaced. Tests `…::a_modified_declaration_keeps_its_proven_route_and_counts_an_undecided_one`, `…::a_removed_declaration_keeps_its_proven_route_and_counts_an_undecided_one`, `…::a_shared_test_using_a_declaration_one_route_cannot_decide_is_also_listed_unplaced` (limits (0,0,0,1) instead of all zero before the fix) |
| R1-F2.22 | Found late: under `--include name-only-test-paths`, a live seed's name-only site also admitted contexts trusted to bind another declaration → excluded per context | fixed | Same `Captured::excluded` filter in `admissible` applies to live seeds; `…::the_name_only_opt_in_skips_a_placement_proven_to_bind_another_declaration` |
| R1-F2.23 | Found late: the R1-F2.21 counting change also counted a followed site whose file merely carries graph-level unresolved contexts (macro or incomplete-graph uncertainty), overriding kept decision 14 → count beside proven placements only route-specific contexts | fixed | `SiteTests.route_unresolved` (`search.rs`) separates the site's own `unproven_module_route` contexts from the file's; `counted_unresolved` (`test_walk.rs`) counts every context when nothing is followed, none when followed into its unplaced source, and only route contexts beside proven placements; `select_unresolved(followed)` lists route contexts only. `blast_radius_test_placements::a_followed_site_is_not_counted_for_its_files_graph_level_unresolved_contexts` (`thread_local! {}` fixture): limits (0,0,0,0), fails with (0,0,0,1) under the union rule. Docs `blast-radius.md` counter row and skill page updated |
| R1-F3 | Reference JSON owners omit the required test flags. **Class:** a report converts declaration owners into a smaller reference shape and drops computed test flags (and the report never requests the flags capability). Scan: `grep -rn "Capability::Flags" lib/src cli/src` (18; none in `refs.rs`), `grep -rn is_runnable_test cli/src` (0) | fixed | All 11 children closed. `cli/src/refs.rs` serializes every owner through `OwnerMeta` (flattened `SymbolRef` + `is_test`, `is_runnable_test`, same order as blast-radius owners); the `--json` query requests `Capability::Flags`. Targets and candidates stay plain `SymbolRef`; terminal output unchanged. Decision: `REFS_REPORT_SCHEMA_VERSION` stays 2 (additive fields; refs v2 is unreleased and release notes already keep later refs changes at 2); alternative was a bump to 3. |
| R1-F3.1 | `refs` local `occurrences[].owner`, incoming → both flags present | fixed | `refs::reference_owners_carry_the_test_flags`: `local` (true, true), `fixture` (test-only: true, false), `user` (false, false) |
| R1-F3.2 | `refs` other-file `resolved[].owner`, incoming → both flags present | fixed | Same test: `src/it.rs` `resolved[].owner` `external` (true, true) |
| R1-F3.3 | Same projections with `--callers` → flags retained | fixed | Same test, with and without `--callers` |
| R1-F3.4 | Local occurrence owner with `--callees` → flags retained | fixed | `refs::a_tests_declaration_callees_and_own_file_resolved_rows_carry_the_test_flags`: `--callees` owners `local` (true, true) |
| R1-F3.5 | `coverage[].owner` for the local test → flags present | fixed | Both tests: coverage region owned by `local` (true, true) by default, `--callers` and `--callees` (new `CoverageRow`) |
| R1-F3.6 | Control: blast-radius dependent, test and witness owners → flags present | clean | `blast_radius::reached_tests_carry_their_selection_witness_and_placement_in_every_report` passes |
| R1-F3.7 | Control: `DependentOwner::from_record` and package-search queries request Flags | clean | `DependentOwner::from_record` copies both flags; package-search queries request Flags; `refs` resolved owners now read them |
| R1-F3.8 | `name_only_suggestions[].owner` (same `Row` shape) → flags present | fixed | `refs::name_only_suggestions_stay_separate_and_an_id_cannot_upgrade_them` asserts suggestion owner flags present (false, false) |
| R1-F3.9 | Declaring-file `files[0].resolved[].owner` and `attach_own_resolved` owner replacement → flags present after replacement | fixed | Declaring-file `resolved[]` owner `local` (true, true) in the `--callees` test; `attach_own_resolved` swaps `OwnerMeta`, and `refs::own_file_rows_have_the_owners_blast_radius_gives_them` compares the swapped owners' flags with blast-radius |
| R1-F3.10 | `refs` query lacks `Capability::Flags`, so top-level `declaration.visibility.is_test`/`is_runnable_test` read `false` → computed values | fixed | `--callees` test asserts `declaration.visibility.is_test` and `is_runnable_test` true for `local`; `completed_capabilities` now lists `flags`. Warm cache still hits: `refs::a_warm_run_hits_the_cache_with_the_same_report`, `cache_upgrade::` (74 with control), `cache_lexical` refs/callers/callees subset (198) |
| R1-F3.11 | Docs/examples: `docs/references/hug-refs.md` JSON example and owner prose, `.claude/skills/tree-hugger/cli-architecture.md`, release notes → show flags | fixed | `docs/references/hug-refs.md` JSON example and owner bullet; `docs/release-notes.md`; `.claude/skills/tree-hugger/cli-architecture.md`. `docs/references.md` describes the library `Occurrence.owner`, unchanged by design |

> **inventory complete:** 49 rows

### Outcome

**Complete.** Elapsed: 1 h 4 min (19:26–20:30).

- Parent findings: 3 = 3 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed.
- Ledger rows: 53, of which 4 were found late. 42 are fixed and 11 are clean; none are open.
- Open findings: none.
- Cross-OS check: required, because the repair adds path comparison (`PlacementIdentity`) and changes report text.
- Slow tests: none on Linux or macOS.
        - Windows and WSL2 recorded only tests this repair did not add, in the groups the review already reported.
        - Windows `tree-hugger`: 15, up to 8.1 s, led by `resolution_rust::inline_path_selects_the_authored_directory_at_each_nesting_level`, `resolution_rust::cargo_target_*` and `resolution_damaged_alternatives::*`.
        - Windows `tree-hugger-cli`: 58 at 5.0–6.5 s, in `changed::ownership::*`, `changed::type_changes::*` and similar spawn-heavy groups.
        - WSL2: 3 in `tree-hugger` (`symbols_relations::generic_boundary::csharp::*`, `symbols_cache::a_damaged_section_or_coverage_is_a_miss_and_is_replaced`) and 8 in `tree-hugger-cli` (`refs::producer_import_inventory_group_*`, `refs::commented_*`, `refs::corrupted_import_consumers_rs`, `golden::json_full_over_multi_is_identical_with_one_thread`).
        - None of these tests exceeds 0.6 s on Linux. No speed-up attempt was made this cycle; they are reported, not chased.

| Command | Result |
| --- | --- |
| `just test --no-fail-fast` (tree-hugger, Linux) | 7,352 passed, 0 skipped, 0 slow |
| `just lint` (tree-hugger) | clean |
| `just check-tier-coverage tree-hugger` | 0 stranded |
| `just test-l2` (tree-hugger) | 37 passed; Kitty and WezTerm cases returned through their availability gates |
| `just cross-check tree-hugger --os windows` / `tree-hugger-cli` | 4,357 passed / 2,969 passed, 37 skipped |
| `just cross-check tree-hugger --os wsl` / `tree-hugger-cli` | 4,363 passed / 2,989 passed, 37 skipped |
| `just cross-check tree-hugger --os macos` / `tree-hugger-cli` | 4,362 passed / 2,980 passed, 37 skipped |
