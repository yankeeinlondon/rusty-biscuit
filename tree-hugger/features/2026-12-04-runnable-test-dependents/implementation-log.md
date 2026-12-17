---
spec: tree-hugger/features/2026-12-04-runnable-test-dependents/spec.md
plan: tree-hugger/features/2026-12-04-runnable-test-dependents/plan.md
implemented-by: claude/opus
started-phase: 1
source_files_during_phase_1:
    - Cargo.lock
    - tree-hugger/lib/Cargo.toml
    - tree-hugger/lib/src/analysis/coverage.rs
    - tree-hugger/lib/src/blast_radius/mod.rs
    - tree-hugger/lib/src/blast_radius/tests_report.rs
    - tree-hugger/lib/src/cache/storage/mod.rs
    - tree-hugger/lib/src/cache/storage/records.rs
    - tree-hugger/lib/src/cache/symbol_cache.rs
    - tree-hugger/lib/src/file/extract/attributes.rs
    - tree-hugger/lib/src/file/extract/flags.rs
    - tree-hugger/lib/src/file/mod.rs
    - tree-hugger/lib/src/file/tree_file.rs
    - tree-hugger/lib/src/lib.rs
    - tree-hugger/lib/src/package/manifest.rs
    - tree-hugger/lib/src/shared/schema_v2/facets.rs
    - tree-hugger/lib/src/shared/schema_v2/mod.rs
    - tree-hugger/lib/src/shared/schema_v2/types.rs
    - tree-hugger/lib/tests/l1/manifest_loaders.rs
    - tree-hugger/lib/tests/l1/symbols_flags.rs
    - tree-hugger/cli/tests/symbols/cache_upgrade.rs
    - tree-hugger/cli/tests/symbols/refs.rs
    - tree-hugger/cli/tests/symbols/report.rs
    - tree-hugger/cli/tests/symbols/reports.rs
    - tree-hugger/cli/tests/symbols/wiring.rs
    - tree-hugger/cli/tests/fixtures/golden/symbols.json
    - tree-hugger/cli/tests/fixtures/golden/symbols.jsonl
docs_updated_during_phase_1:
    - docs/dependencies.md
    - tree-hugger/docs/dependencies.md
    - tree-hugger/docs/symbol-records.md
    - tree-hugger/docs/symbol-records/versions.md
    - tree-hugger/docs/symbol-records/fields.md
    - tree-hugger/docs/symbol-records/file-index.md
    - tree-hugger/docs/references/hug-refs.md
    - tree-hugger/docs/cache-design/robustness.md
    - tree-hugger/docs/symbol-kinds-and-visibility/documentation-flags-and-metrics.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/tree-hugger/extraction.md
    - .claude/skills/tree-hugger/analysis-pipeline.md
packages:
    - tree-hugger
    - tree-hugger-cli
decisions-for-review:
    - |-
        Adding the pinned test-only parser `nextest-filtering = "=0.21.3"` (the plan's rule 23) forced three
        workspace-wide patch upgrades in the shared root `Cargo.lock`: `regex` 1.12.3 -> 1.12.4, `regex-syntax`
        0.8.10 -> 0.8.11 and `winnow` 1.0.2 -> 1.0.3, because that crate declares those minimums. The plan did
        not mention this. I kept the plan's pin and accepted the upgrades. Alternatives: pin an older
        `nextest-filtering` that accepts the current versions (it would no longer match the installed nextest
        0.9.140's parser, which is the point of the oracle), or drop the parser and hand-write a matcher for
        the four predicates (less faithful to nextest). Choosing another option means reverting the lock and
        the dev-dependency and changing how Phase 2's listing tests evaluate selectors.
    - |-
        The plan lists the nextest target facts as (kind, name, root, ...). I made the target's `name`
        optional (`NextestTarget::name: Option<String>`), so a library or inferred binary whose name would
        come from a missing package name still keeps its kind and root, next to the `missing_package_name`
        reason. The alternative is a required name and dropping the whole target (`target: null`) in that
        case. Reversing it changes one field type in `blast_radius/tests_report.rs` and the Phase 2 code that
        fills it.
    - |-
        The test-entry-point rule matches the literal attribute paths by tokens, with each identifier
        normalized the way the rest of the Rust analysis compares names. So `#[r#test]` and `#[tokio /* c */
        :: test]` count, while a leading-`::` path (`#[::tokio::test]`) does not. The spec says "the literal
        paths" without settling these spellings. Alternative: also accept the leading `::` form, which rustc
        treats as the same macro. Changing it is a one-line pattern change in `flags.rs::collect_test_marker`
        plus its unit-test row, and an extractor-revision bump.
    - |-
        The manifest loader reads `crate-type` and `proc-macro` only on `[lib]`, as the plan says ("library
        `crate-type`"). Cargo also documents `crate-type` for examples, which this release ignores; an example
        stays kind `example`. Edge cases I decided: `crate-type = []` is an ordinary library, and
        `["proc-macro", "proc-macro"]` is a proc-macro (a repeated type is not "another" type). The
        alternatives (rejecting an empty or duplicated list) would each be a two-line change in
        `manifest.rs::library_kind` plus a matrix row.
message-to-agent: |-
    Phase 1 is in. Three things for Phase 2 onward:
    (1) Rule 3's "request Flags on blast-radius's queries" is NOT done yet. The flag is extracted and cached,
    but `search.rs::{model_query,full_query}` and the selected-record query (`change/compare.rs::analyze_side`,
    shared with `hug changed`) do not ask for `Capability::Flags`, so blast radius still sees
    `is_runnable_test == false` everywhere. Wire it in Phase 3, where the plan also proves `Skip` never
    computes Flags. Rule 5 (owner Booleans on `DependentOwner`) is also Phase 3's.
    (2) The shared classifier is `file/extract/flags.rs::rust_test_marker(function_item, source) ->
    Option<RustTestMarker>` (`Exact` < `Rstest`). It uses `indexed_parent`, which falls back to
    `Node::parent` when no parent index is installed, so it also works on the resolver's captured trees.
    Cargo target settings are on `package::manifest::CargoTarget` (`kind`, `test`, `harness`,
    `required_features`, `proc_macro`, `effective_required_features()`); `CargoTargetKind` sorts in rule 7
    order, and `as_str()` gives nextest's spelling. The report types are in `blast_radius/tests_report.rs`,
    re-exported, but nothing constructs them yet (`BlastEntry::FileLevel` still carries `FileLevelChange`).
    (3) `tree-hugger/docs/blast-radius.md` (its 5.3 envelope example), `docs/cache-design/entry-format.md`
    (wire version `3`) and `.claude/skills/tree-hugger/cache.md` (`SECTION_WIRE_VERSION` (3)) still state the
    old versions. They held another job's uncommitted edits when Phase 1 ran, so they were left for Phase 4.
---

# Implementation Log for 2026-12-04-runnable-test-dependents (5 phases)

## Phase 1

Phase 1 delivers the source-derived test flag with its cache and schema
versioning, the Cargo target settings in the strict manifest loader, and the
public report types the walk and placement phases share. Nothing consumes the
new facts yet; `blast_radius` output is unchanged apart from the symbol
schema version its records carry.

### Test flags (rules 3, 4, 6)

- `VisibilityFacet::is_runnable_test` (required on deserialization, default
  `false`) is set in `TreeFile::records_from`'s Flags pass by
  `file/extract/flags.rs::rust_test_marker`, independent of `is_test`
  (whose `has_test_attribute` heuristic and the `finish` path overlay are
  untouched). `analysis/coverage.rs::project` clears it without Flags, and
  the cache's "flag set without the flags capability" consistency check now
  includes it.
- `rust_test_marker` returns `Option<RustTestMarker>` (`Exact` < `Rstest`,
  family wins). It accepts only a `function_item` whose parent chain is
  `declaration_list`→`mod_item` up to `source_file`, so methods, trait items,
  foreign items, nested functions and functions in a block-local `mod` are
  excluded. Outer path tokens (`attributes.rs::rust_attribute_path_tokens`,
  identifiers keyed by `name_identity`, so `r#test` reads as `test`, comments
  skipped) must equal `test`, `tokio::test`, `rstest` or `rstest::rstest`;
  `::tokio::test`, `test_log::test` and `my::rstest` do not count.
  `cfg_attr` payloads are walked recursively through the new shared
  `attributes.rs::rust_cfg_attr_payload` grouping, which
  `conditional_module_attributes` now also uses (same behavior: the closing
  delimiter that the old loop skipped by name is stripped instead).
- Versions: `SchemaVersion::CURRENT` = `V5_4`, `EXTRACTOR_REVISION` = `72`,
  `SECTION_WIRE_VERSION` = `4` (from 5.3 / 71 / 3). `StoredVisibility` gains
  the Boolean after `is_test` in both conversions. Database layout and
  name-index marker revisions are unchanged.

### Manifest target settings (rules 7–9)

- `CargoTarget` gains `kind: CargoTargetKind`, `test`, `harness`,
  `required_features` (authored, manifest order, `""` kept) and
  `proc_macro` (the authored library setting). `CargoTargetKind` is
  `Lib, ProcMacro, Bin, Test, Example, Bench` in that order, serialized
  snake_case except `proc-macro`, with `as_str()`.
  `CargoTarget::effective_required_features()` is empty for libraries.
- `TomlCx::target` takes the kind instead of `needs_name`; `[lib]` resolves
  its kind in `library_kind`: an explicit `crate-type` decides
  (`["proc-macro"]` → proc-macro, mixed with another type → located error at
  `/lib/crate-type`), otherwise `proc-macro = true` does. Booleans use
  `flag`; `required-features` and `crate-type` share the new strict
  `strings` validator with indexed pointers. Defaults: `test` true except
  example and bench; `harness` true.

### Report types (rules 18, 19, 23)

- `lib/src/blast_radius/tests_report.rs`: `TestDependent`, `TestSelection`,
  `TestEvidenceStep`, `TestPlacement` (`Placed(RunnerPlacement::Nextest)` /
  `Unplaced { reason, nextest }`), `NextestPlacement`, `NextestTarget`,
  `NameMatch`, `UnplacedReason`, `TestDiscoveryCoverage`,
  `TestDiscoveryStatus`, `FileBlast`, `TestSearchCoverage`. Re-exported from
  `blast_radius` and the crate root. Enums carry their wire names (serde
  snake_case) and the fixed sort orders of rules 11 and 20.
- `regex-syntax = "0.8"` (runtime) and `nextest-filtering = "=0.21.3"`
  (dev) added to `lib/Cargo.toml`; the root `Cargo.lock` was updated by
  `cargo metadata`. The pinned parser requires `regex` 1.12.4,
  `regex-syntax` 0.8.11 and `winnow` 1.0.3, so those three moved up one
  patch release workspace-wide (no other existing version changed).
  Documented in `tree-hugger/docs/dependencies.md` and `docs/dependencies.md`.

### Tests (requirement → test)

| Requirement | Test |
|---|---|
| marker spellings, arguments, `#[ignore]`, nested and compound `cfg_attr`, `rstest`/qualified, inline modules set the flag; cfg-test helper, fixture, serial/tracing decorators, look-alike paths, method, trait item, nested fn, block-local module do not; projection without Flags clears it | `symbols_flags::runnable_test_flags_mark_module_level_entry_points_only` (L1, public `SourceFile::query`) |
| non-Rust control (Python `test_` in a test file, Java `@Test`) | `symbols_flags::runnable_test_flags_are_not_inferred_for_other_languages` |
| `Exact` vs `Rstest` and family precedence (also conditional), raw identifiers, comments in paths, trailing comma, `cfg_attr` without payload, `path =` payload, leading `::` | `file::extract::flags::tests::test_markers_distinguish_exact_names_from_rstest_families` (unit: the marker kind is not persisted, so it has no public surface yet) |
| module-level requirement through nested inline modules | `file::extract::flags::tests::test_markers_need_a_module_level_free_function` |
| obsolete key (schema 5.3, revision 71) misses cold, refills, is hit warm; control proves the stale payload is servable under the current key | `cache_upgrade::entry_from_extractor_revision_seventy_one_is_not_served_after_runnable_tests_are_recognized` (CLI) |
| previous section wire version refused and refilled | existing `symbols_cache::sections_of_another_wire_version_are_misses_never_served_or_widened` and `a_declaration_fact_analysis_of_an_older_wire_version_is_a_miss` (they test `current - 1`, now 3) |
| schema/flag/provenance golden change | `golden::{json,jsonl}_symbols_over_multi_match_the_golden` (refreshed with `HUG_UPDATE_GOLDEN=1`; the diff holds only `minor: 4`, `rev.72` and `is_runnable_test: false`); `report.rs`, `reports.rs`, `wiring.rs`, `refs::the_json_envelope_is_versioned_and_ends_with_errors` schema assertions moved to 5.4 |
| target settings: defaults per kind (control), `test`/`harness`/`proc-macro` positive and bad type against `flag`'s full matrix, `required-features` full list matrix (control, absent, wrong type, mixed array, all-wrong first index, `[]`, `""` element, library wiring), `crate-type` positive/invalid/precedence/mixed/duplicate/empty | `manifest_loaders::targets_*` (22 cells over a new usable `CARGO_TARGETS` control fixture, guarded by `manifest_target_cells_cover_the_matrix_exactly`), `manifest_library_required_features_are_kept_but_not_effective`, `manifest_target_kinds_sort_and_spell_as_nextest_does` |
| report enum wire names and orders | `blast_radius::tests_report::tests::enums_keep_their_wire_names_and_report_order` |

The prose golden was rewritten by `HUG_UPDATE_GOLDEN=1` only with a host
temp path; it was restored (that test passed before and after).

Input robustness: the target-setting validators are `flag` (existing full
matrix in the `autolib` cells) and the new `strings`; TOML has no null.
Document shapes (duplicate key, trailing content, invalid UTF-8, unrelated
fields) are the existing `cargo_document_*` cells of the same loader. Smell
scan of the new loader code: no `#[serde(default)]`, no `filter_map`/`.ok()`
on a load-bearing parse; the only `unwrap_or_default()` turns a validated
absent `required-features` into Cargo's default empty list, and the
`unwrap_or(...)` calls apply Cargo defaults only to validated absence.
The CLI malformed-manifest wiring case is Phase 4's (plan).

### Slices run (serial, from `tree-hugger/`)

- `test(/^manifest_loaders::/)`: 158 passed
- `test(/^symbols_flags::/) | test(/file::extract::flags::tests::/) | test(/file::extract::attributes::tests::/)`: 39 passed after one fix (the test first compared file-prefixed qualified names)
- `binary(symbols) & test(/^cache_upgrade::/)`: 73 passed
- `binary(symbols) & (test(/^golden::/) | test(/^report::/) | test(/^reports::/) | test(/^wiring::/) | test(=refs::the_json_envelope_is_versioned_and_ends_with_errors))`: 136 passed after the golden refresh and the four schema assertions
- `test(/^symbols_cache::.*wire/)`: 2 passed
- `test(/blast_radius::tests_report::tests::/)`: 1 passed

### Deferred within the plan

- Rule 3's "request Flags on blast-radius's selected-record query in Search
  mode and in `search_level`'s model and full-evidence queries" is left to
  Phase 3. Nothing reads the flag there yet. The selected-record query lives
  in `change/compare.rs::analyze_side`, which `hug changed` shares, so the
  change needs the Search/Skip mode threaded through, and Phase 3 is where
  the plan proves that `Skip` never computes Flags.
- Rule 5 (owner Booleans on `DependentOwner`) is Phase 3's "owner flags".
- `docs/blast-radius.md` (its 5.3 envelope example) and
  `docs/cache-design/entry-format.md` (wire version `3`), plus the skill's
  `cache.md` (`SECTION_WIRE_VERSION` (3)), already held uncommitted edits
  from the `2026-12-06-blast-radius-search-loops` work when this session
  started. They were not edited here, to keep that work's diff separate;
  Phase 4 updates them.

### Gates and test scope

- Gate-skip check: `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`
  gave `packages: [tree-hugger, tree-hugger-cli, test-toolkit, darkmatter, sniff]`, `change_class: package`,
  so both gates ran.
- `just lint` (tree-hugger): passed (exit 0, no warnings).
- `just test --no-fail-fast` (tree-hugger, library and CLI): 7257 run, 7257 passed, none at or above 5 s
  (no slow tests).
- `just check-tier-coverage tree-hugger` (repo root): no stranded test.
- Bracket 1 was not narrowed with `hug blast-radius`: the targeted slices above already covered every
  changed symbol's tests, and bracket 2 (the whole area) ran next.
- Bracket 2: the full area run above.
- Bracket 3: the seam changed (new public fields on `VisibilityFacet` and `CargoTarget`, new public
  types, schema 5.4). The only package depending on `tree-hugger` is `tree-hugger-cli`, already in
  bracket 2. The scope calculator also scheduled narrowed cells from shared files; each was run alone:
  sniff `filesystem::repo::manifest_index::tests::cargo_lock_typed_parse_matches_reference_on_workspace_lockfile`
  (reads the root `Cargo.lock`), test-toolkit `the_ci_documentation_states_the_implemented_behavior`
  (reads `docs/dependencies.md`; run with `cargo nextest run -p test-toolkit` because the `tools` area has
  no `test-slice`), and darkmatter
  `shipped_schema_corpus::shipped_markdown_{inline_schemas_parse_passively,named_type_references_resolve}::skills`
  (read `.claude/skills`). All passed.
- Cross-OS: not needed for this phase. It adds no `#[cfg]` OS code (only `#[cfg(test)]`), and no path
  handling, file-system access or process spawning; the manifest change validates TOML values only. Left
  to the final phase.
