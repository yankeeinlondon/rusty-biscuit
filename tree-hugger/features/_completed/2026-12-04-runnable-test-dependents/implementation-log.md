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
source_files_during_phase_2:
    - Cargo.lock
    - tree-hugger/lib/Cargo.toml
    - tree-hugger/lib/src/package/references/resolver.rs
    - tree-hugger/lib/src/package/references/rust.rs
    - tree-hugger/lib/src/package/references/rust/crates.rs
    - tree-hugger/lib/src/package/references/rust/members.rs
    - tree-hugger/lib/src/package/references/rust/placement.rs
    - tree-hugger/lib/src/package/references/rust/placement/tests.rs
    - tree-hugger/lib/src/package/references/search.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/lib/tests/l1/runnable_nextest.rs
    - tree-hugger/lib/tests/fixtures/runnable_nextest/Cargo.toml
    - tree-hugger/lib/tests/fixtures/runnable_nextest/Cargo.lock
    - tree-hugger/lib/tests/fixtures/runnable_nextest/listing.json
    - tree-hugger/lib/tests/fixtures/runnable_nextest/src/lib.rs
    - tree-hugger/lib/tests/fixtures/runnable_nextest/src/main.rs
    - tree-hugger/lib/tests/fixtures/runnable_nextest/tests/suite/main.rs
    - tree-hugger/lib/tests/fixtures/runnable_nextest/tests/suite/checks.rs
docs_updated_during_phase_2:
    - docs/dependencies.md
    - tree-hugger/docs/dependencies.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/tree-hugger/cli-architecture.md
source_files_during_phase_4:
    - tree-hugger/cli/src/blast_radius.rs
    - tree-hugger/cli/src/main.rs
    - tree-hugger/cli/tests/changed/blast_radius.rs
    - tree-hugger/cli/tests/level2_declarations.rs
docs_updated_during_phase_4:
    - tree-hugger/README.md
    - tree-hugger/cli/README.md
    - tree-hugger/lib/README.md
    - tree-hugger/docs/blast-radius.md
    - tree-hugger/docs/cache-design/entry-format.md
    - tree-hugger/docs/cache-design/robustness.md
    - tree-hugger/docs/cli.md
    - tree-hugger/docs/library.md
    - tree-hugger/docs/overview.md
    - tree-hugger/docs/references/upgrading-from-schema-4.md
    - tree-hugger/docs/release-notes.md
    - tree-hugger/docs/symbol-kinds-and-visibility.md
    - tree-hugger/docs/symbol-kinds-and-visibility/documentation-flags-and-metrics.md
    - tree-hugger/docs/symbol-records.md
    - tree-hugger/docs/symbol-records/fields.md
    - tree-hugger/docs/symbol-records/versions.md
    - tree-hugger/docs/symbol-reports.md
    - tree-hugger/docs/symbol-reports/json-reports.md
    - tree-hugger/docs/testing.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/tree-hugger/api-reference.md
    - .claude/skills/tree-hugger/cache.md
    - .claude/skills/tree-hugger/cli-architecture.md
    - .claude/skills/tree-hugger/extraction.md
    - .claude/skills/tree-hugger/testing.md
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
    - |-
        The plan says to check selectors with `nextest-filtering`'s parsed expression and its `NameMatcher`s.
        Version 0.21.3 does not export the parsed-leaf type, so that evaluator cannot be written. I compile each
        filter with nextest's own `Filterset::parse` against a small package graph built in the test, and
        evaluate it with `Filterset::matches_test`. This needed two more test-only dependencies, `guppy` 0.17
        and `nextest-metadata` 0.14. They are the versions `nextest-filtering` already pulls in, so the lockfile
        gains no package. It is also closer to real nextest: for example, nextest rejects a `binary()` that
        names no target. The alternatives were matching `Debug` output (fragile), or giving up the real parser
        and writing my own matcher. Changing this means rewriting the two oracle helpers
        (`tests/l1/runnable_nextest.rs` and `rust/placement/tests.rs`) and removing the two dev dependencies.
    - |-
        If a package may contain modules the graph cannot see, every test in it gets an extra unresolved
        placement with no target (`incomplete_module_graph`), next to its known placements. This happens when
        an item-position macro call could generate a `mod`, a module path cannot be read, a file mounts itself,
        or the graph hit its size limit. The spec asks for this ("a file reached by a known root and potentially
        by a macro keeps the known placement and the unresolved impact"). The trigger is the graph's existing
        package-wide flag, so one `thread_local! {}` in a package marks every test in it. Alternatives: limit
        it to the crate where the macro sits (still noisy), or drop it and accept a missed placement in that
        rare case. Changing it is a few lines in `placement.rs::unresolved_contexts`, plus the two tests that
        expect it.
    - |-
        A limited route (competing or recursive `mod` declarations, a conditional `#[path]`) is tracked per
        crate and per file. It adds one unresolved placement for each target of that crate to every test in the
        file, including tests in the file's inline modules. The graph does not record which inline module the
        omitted route would reach, so per-file is the finest grain available without new graph state. The
        reason for a `possible` node is always `conditional_module_path`, even when its directory was unknown
        because an ancestor's inner path could not be read. Refining either needs a reason field on `ModNode`.
    - |-
        `no_cargo_package` covers three cases: no `Cargo.toml`, a workspace-only manifest with no `[package]`,
        and a manifest the resolver was given as a configuration limit (unusable). The plan lists the reasons
        but does not map the unusable-manifest case. The alternative is `incomplete_module_graph` for that case;
        the change is one condition in `RustResolver::build` (`cargo_package`).
    - |-
        A scoped edge for a use that binds to a module (`Res::Module`) has the module's parent as its endpoint,
        because that is where the `mod` declaration lives; a field's endpoint is its struct's module. The plan
        names the endpoint for items, variants, associated items and fields, but not for modules. The
        alternative is the module node itself. Changing it is one line in `placement.rs::endpoint_module`.
    - |-
        The plan asks for one batched scheduler that collects the ordinary and test frontiers together. I run the
        test walk after the ordinary dependent search has finished, sharing a per-run memo of searched declarations
        (the ordinary walk fills it, and also now searches a helper that several changes reach once per level). The
        reason: a search can discover a file that parsed with recovery, and that discovery changes what later
        lookups trust; running test-only searches last guarantees they can never change the ordinary report. The
        cost is one extra search call per level for declarations only the test walk needs (each still searched once,
        as the new `package_search_seeds` counter shows). Merging the two walks into one level loop would mean
        restructuring `deepen` and proving the ordinary output stays identical.
    - |-
        A changed declaration's own first-level search result is not reused when another change reaches that
        declaration as a helper at level 2; it is searched again as a helper. The first-level search seed is built
        from the change record and the deeper one from the owner record, and I did not want to assume the two always
        give identical sites. Reusing it would save one search per changed helper; changing it means keying the
        first level into the memo in `package/references/mod.rs`.
    - |-
        The Phase 3 implementation used target compatibility when exact placement pairs were missing.
        Correction, 2026-12-16 (review 2): this no longer describes the implementation. The first repair removed
        `by_target`; a proven site without captured pairs is unresolved with `unproven_module_route`.
        Verified by reading `search.rs::site_tests` and `test_walk.rs::admissible`, and by the passing
        moved-target and renamed-module public-API tests in `blast_radius_test_placements`.
    - |-
        The Phase 3 implementation paired all current contexts using aggregate historical proof.
        Correction, 2026-12-16 (review 2): the first repair replaced that behavior with per-context trusted
        absence and matching base `PlacementIdentity` values in `search.rs::removed_pairs`. Verified by the
        passing removed-call, usage, field, impl and supertrait shared-target fixtures. The statement that this
        only matters when routes move was wrong: the original shared-target fixture also needs per-context
        proof when target `b` retains its own declaration. Stable identity across unrelated inline-module edits
        is now repaired.
        Correction, 2026-12-16 (review 3): the statement that stable identity still needed repair was superseded
        by the second repair. Authored name/file routes replace file-wide ordinals, with written-attribute
        discriminators for repeated names. Verified by reading `rust/facts.rs::inline_route`/`module_by_route`,
        `rust.rs::across`, `rust/lookup.rs::uses`, and `rust/placement.rs::rust_placement_identity`, and rerunning
        the inserted/deleted/reordered-sibling and swapped-cfg-twin public-API tests.
    - |-
        `unresolved_placement_sites` counts unresolved contexts when no placement is followed, and also counts
        a reference's own unproven route beside a proven route (a changed historical route or proof without
        placement pairs). An undecided binding in a known placement is instead a `name_only` candidate;
        an unfollowed helper site counts under `name_only_helper_sites_unfollowed`. File graph-level uncertainty
        alone does not count a followed site; its selected tests retain their unresolved placements.
        Correction, 2026-12-16 (review 2): the earlier statement said the counter was always zero when any route
        was followed. The first repair refined that rule. Verified by the passing undecided-route and
        `a_followed_site_is_not_counted_for_its_files_graph_level_unresolved_contexts` public-API tests.
        Correction, 2026-12-16 (review 3): the second repair stopped classifying undecided bindings beside
        proven routes as unresolved placements. Verified by reading `search.rs::site_tests` and
        `test_walk.rs::admissible`/`counted_unresolved`, and rerunning the modified/removed mixed-context,
        direct-test, ownerless-fallback, and graph-level-uncertainty public-API tests.
    - |-
        A reached test lists, beside the placement the path proved, all of its own unresolved placements (the ones
        with no known module route). The alternative, listing only placements the path proved, would hide that the
        test may also run under a route the graph could not follow. Changing it is the key filter in
        `test_walk.rs::settle_level`.
    - |-
        By default, an ownerless site with only name-only evidence directly from the change still triggers file
        fallback (the fallback is terminal, like a test the change names directly). The plan says name-only evidence
        admits a terminal test at distance 1 but does not mention ownerless sites. Alternative: skip fallback for
        name-only ownerless sites and count them as unfollowed. Changing it is the `terminal` condition in
        `test_walk.rs::advance`.
    - |-
        The test-only owner of an ownerless site (a closure, for example) is the innermost function, method or
        constructor whose declaration span contains the site, mapped out of nested local functions to the nearest
        modeled declaration. The plan asks for syntax-proven containment "in the same syntax region"; declaration
        spans come from the syntax tree, but I do not check for intervening item boundaries such as a nested `impl`
        block inside a function body. Changing it is `search.rs::test_owner`.
    - |-
        I added a public work counter, `WorkCounters::package_search_seeds` (declarations a package search looked
        up, once per declaration per level), because no existing counter could show that a helper reached by several
        changes is searched once. Alternative: assert on `package_evidence_match_entries`, which changes with
        fixture size and is harder to reason about. Removing it is a field in `analysis/counters.rs` and the
        assertions in `blast_radius_reads.rs`.
    - |-
        In the terminal listing, a skipped change (`--no-dependents`) and a formatting-only change print no `Tests`
        block at all, while a searched change with no tests prints `(no tests found)`. The plan asks for distinct text
        for searched-empty and unavailable; the skipped/formatting cases already say (or imply, for
        `--no-dependents`) that nothing was searched, so I did not add a per-change line. JSON keeps the full
        distinction (`tests: null` with a status). Alternative: print `(tests not searched)` under every skipped
        change, which adds a line per change to `--no-dependents` listings. Changing it is a few lines in
        `cli/src/blast_radius.rs::write_tests` plus test expectations.
    - |-
        The listing's summary line is unchanged (it does not count tests), as the plan says to keep it. The test
        search's own coverage (`coverage.test_search`) prints in the listing only for entries the ordinary coverage
        did not already list, under a `Test search (also limited by)` heading; JSON always carries the full block.
        Alternative: always print it in full (duplicates in the common case). Changing it is in
        `cli/src/blast_radius.rs::write_terminal`.
    - |-
        `hug refs --json` owners now carry `is_test` / `is_runnable_test`, including local, resolved, suggestion
        and coverage owners and the callers/callees modes. Targets and candidates retain `SymbolRef`.
        Correction, 2026-12-16 (review 2): the previous statement described the initial omission. The first repair
        added `OwnerMeta` and requested Flags; the report version remains 2. Verified by the passing CLI tests
        `reference_owners_carry_the_test_flags` and
        `a_tests_declaration_callees_and_own_file_resolved_rows_carry_the_test_flags`, plus the owner projections.
    - |-
        Same-file named imports now reach the Rust resolver: `use super::helper`, `use crate::helper`, aliases
        and grouped imports select the affected inline tests. Imports of another declaration remain excluded.
        Correction, 2026-12-16 (review 2): the initial implementation documented a gap instead of repairing it.
        The first repair changed `occurrence_tier` and removed the workaround. Verified by all eleven import
        selection/control tests in `blast_radius_tests`, the library resolver test and the CLI refs test.
source_files_during_phase_5:
    - tree-hugger/lib/src/package/references/rust/placement.rs
    - tree-hugger/lib/src/package/references/rust/placement/tests.rs
    - tree-hugger/lib/src/file/parents.rs
    - tree-hugger/cli/tests/level2_declarations.rs
docs_updated_during_phase_5:
    - tree-hugger/docs/blast-radius.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/tree-hugger/analysis-pipeline.md
source-code:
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
    - tree-hugger/lib/src/package/references/resolver.rs
    - tree-hugger/lib/src/package/references/rust.rs
    - tree-hugger/lib/src/package/references/rust/crates.rs
    - tree-hugger/lib/src/package/references/rust/members.rs
    - tree-hugger/lib/src/package/references/rust/placement.rs
    - tree-hugger/lib/src/package/references/rust/placement/tests.rs
    - tree-hugger/lib/src/package/references/search.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/lib/tests/l1/runnable_nextest.rs
    - tree-hugger/lib/tests/fixtures/runnable_nextest/Cargo.toml
    - tree-hugger/lib/tests/fixtures/runnable_nextest/Cargo.lock
    - tree-hugger/lib/tests/fixtures/runnable_nextest/listing.json
    - tree-hugger/lib/tests/fixtures/runnable_nextest/src/lib.rs
    - tree-hugger/lib/tests/fixtures/runnable_nextest/src/main.rs
    - tree-hugger/lib/tests/fixtures/runnable_nextest/tests/suite/main.rs
    - tree-hugger/lib/tests/fixtures/runnable_nextest/tests/suite/checks.rs
    - tree-hugger/lib/src/analysis/counters.rs
    - tree-hugger/lib/src/package/references/mod.rs
    - tree-hugger/lib/src/package/references/test_walk.rs
    - tree-hugger/lib/tests/l1/blast_radius_tests.rs
    - tree-hugger/lib/tests/l1/blast_radius_test_placements.rs
    - tree-hugger/lib/tests/l1/blast_radius_reads.rs
    - tree-hugger/lib/tests/l1/blast_radius.rs
    - tree-hugger/lib/tests/l1/resolution_support.rs
    - tree-hugger/lib/tests/l1/historical_test_files.rs
    - tree-hugger/lib/tests/l1/cache_index_repair.rs
    - tree-hugger/cli/src/main.rs
    - tree-hugger/cli/src/blast_radius.rs
    - tree-hugger/cli/tests/changed/blast_radius.rs
    - tree-hugger/cli/tests/level2_declarations.rs
    - tree-hugger/lib/src/file/parents.rs
documentation:
    - docs/dependencies.md
    - tree-hugger/docs/dependencies.md
    - tree-hugger/docs/symbol-records.md
    - tree-hugger/docs/symbol-records/versions.md
    - tree-hugger/docs/symbol-records/fields.md
    - tree-hugger/docs/symbol-records/file-index.md
    - tree-hugger/docs/references/hug-refs.md
    - tree-hugger/docs/cache-design/robustness.md
    - tree-hugger/docs/symbol-kinds-and-visibility/documentation-flags-and-metrics.md
    - .claude/skills/tree-hugger/extraction.md
    - .claude/skills/tree-hugger/analysis-pipeline.md
    - .claude/skills/tree-hugger/cli-architecture.md
    - tree-hugger/README.md
    - tree-hugger/cli/README.md
    - tree-hugger/lib/README.md
    - tree-hugger/docs/blast-radius.md
    - tree-hugger/docs/cache-design/entry-format.md
    - tree-hugger/docs/cli.md
    - tree-hugger/docs/library.md
    - tree-hugger/docs/overview.md
    - tree-hugger/docs/references/upgrading-from-schema-4.md
    - tree-hugger/docs/release-notes.md
    - tree-hugger/docs/symbol-kinds-and-visibility.md
    - tree-hugger/docs/symbol-reports.md
    - tree-hugger/docs/symbol-reports/json-reports.md
    - tree-hugger/docs/testing.md
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/tree-hugger/api-reference.md
    - .claude/skills/tree-hugger/cache.md
    - .claude/skills/tree-hugger/testing.md
completed-phase: 5
implemented: true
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

## Phase 2

### Freeze nextest listing

- Fixture: `tree-hugger/lib/tests/fixtures/runnable_nextest/` (package `hug-selector-fixture`, edition 2024,
  `autotests = false`, `[lib] name = "fixture_lib"`, `[[bin]] name = "fixture_lib"`, `[[test]] name = "l1"` at
  `tests/suite/main.rs` declaring `checks`; `rstest = "=0.25.0"` dev dependency with default features off). It
  carries its own `[workspace]` table so it is never a member of the monorepo workspace.
- Lock: `cargo generate-lockfile --offline --manifest-path <temp>/Cargo.toml` in a scratch copy; saved as
  `Cargo.lock` beside the fixture.
- Capture (host: Linux, `cargo-nextest 0.9.140 (a9fef2964 2026-07-05)`), stdin closed, `timeout 180`:
  `cargo nextest list --manifest-path <temp>/Cargo.toml --target-dir <temp>/target --locked --all-targets --message-format json`.
  Exit 0; the build took 2.85 s. Normalized into `listing.json` (package, kind, binary, binary id, test, ignored;
  sorted by package, kind in rule 7 order, binary, test; no paths).
- Observed runtime names confirm rule 21's raw-identifier printing: `mod r#type` stays `r#type`, `fn r#match`,
  `fn r#gen` (2024) and `fn r#async` stay raw; `fn r#ordinary` prints `ordinary`, `mod r#plain` prints `plain`.
  `rstest` cases are `checks::parses::case_1`/`case_2`; a nonparameterized `#[rstest] fn single` is `checks::single`.
- Departure from the plan: `nextest-filtering 0.21.3` does not export `ParsedLeaf`, so the planned evaluator
  ("`ParsedExpr::parse` plus the four parsed `NameMatcher`s") cannot be written. `tests/l1/runnable_nextest.rs`
  instead compiles each filter with nextest's own `Filterset::parse` against a two-package `guppy` graph built in
  the test (the fixture's declared targets plus a second package so `package()` can miss) and evaluates
  `Filterset::matches_test` on every listing row. That needs dev dependencies `guppy = "0.17.26"` and
  `nextest-metadata = "0.14.1"`, the versions `nextest-filtering` already pulls in (no new crates in the lock).
  A side effect: nextest also validates that `binary()` names an existing target, as the real tool does.

### Model module placements (rules 10–12, 21)

- `rust/crates.rs`: `RootInput` now carries the Cargo targets it builds (`TargetDescriptor`: kind, name as Cargo
  spells it, `test`, `harness`, effective `required-features`, `proc-macro`; Cargo defaults for inferred targets).
  Inputs with the same `(root path, RootKind, edition)` still merge into one crate, now merging their targets, so
  two explicit targets on one file are two descriptors on one crate and ordinary resolution sees no new node or
  ambiguity. `Graph` gains `targets`, `package_name` and `limited_mounts` (per crate and file: competing hits and
  recursive mounts → `ambiguous_module_route`; every `possible` node → `conditional_module_path`). The build script
  stays its own `RootKind` with no targets.
- `rust/placement.rs` (new): `test_placements` takes the module nodes of the declaration's own module
  (`Graph::at[(file, local)]`, so one shared source yields every route, even within one target), names each from
  the parents' declared child names (never file names; the root contributes nothing), prints each segment and the
  function as rustc does for the crate's edition (raw only when reserved; names are the resolver's NFC name keys),
  and builds the nextest filter. A known placement is `Placed`, or `Unplaced` with `unsupported_harness`
  (`harness = false`: package and target kept, no name) or `missing_package_name`. Per-target unresolved routes come
  from `limited_mounts`; a package-wide `incomplete_module_graph` (no target) when the graph hit its budget or may
  reach unmounted modules (an item macro, a module path with no candidates, a recursive mount). No placement at all
  is `no_crate_root` (or `ambiguous_module_route` for an ambiguous conventional root); no `[package]` in a usable
  manifest is `no_cargo_package`; a build-script crate is `build_script`.
- Filters (rule 21): `package(=P) & kind(K) & binary(=B) & test(=T)` or `test(/^T($|::)/)`. Exact arguments escape
  `\ / ) ,`, `\n \r \t`, other controls and leading/trailing whitespace as `\u{…}` (nextest trims whitespace around
  a matcher). Family names go through `regex_syntax::escape` then `/` → `\/`.
- Rule 12, resolver side: `resolver.rs` adds `PlacementKey`, `TestPlacementFact`, `UnresolvedContext`,
  `PlacedEdge`, `LookupResult`, and two `PackageResolver` methods with non-Rust defaults (`resolve_scoped` = the
  ordinary answer with no edges; `test_placements` = `unsupported_language`). In Rust, `resolve_scoped` runs the
  ordinary `resolve` inside a thread-local `scoped` frame: the outermost `across` then also resolves every definite
  module context of the site (even when the file has another, limited route or the contexts disagree, which keeps
  the ordinary answer limited), reusing those answers for the ordinary reduction, so the ordinary `Lookup` is
  byte-identical. `conclude` (and `conclude_field`, which takes the struct's module for a field) records the
  endpoint module of a unique answer; `capturing_endpoint` keeps it only when it names the context's answer. Same-crate
  edges are expanded per target of that crate (never across targets); a crate-name binding into the library pairs
  each using target with each library target.
- Not done here (Phase 3, where the walk consumes it): `Side::judged`/`Side::trusted` and `search.rs::settle_lookup`
  still call `resolve`; applying `trusted` to scoped answers, the lexical-evidence join and the removed-origin
  pairing (rule 13) belong with the search changes.
- Tests (`package::references::rust::placement::tests`, 14): the frozen fixture read through the real
  inventory/analysis path, every runnable test's emitted filter compiled by nextest and matched against the listing
  (all 14 rows covered: lib/bin same name, raw identifiers, `rstest` families, the neighboring prefix, ignored);
  explicit custom lib/bin/test paths with `autotests = false`; inferred bins, `tests/<name>/main.rs` with a child
  module, examples and benches (`test = false` default), proc-macro lib naming; two targets on one root; `test = false`,
  `required-features`, `harness = false`, build script; one source mounted twice by literal `#[path]` and a
  feature-gated module; conditional `#[path]` beside a known route, competing `m.rs`/`m/mod.rs`, a recursive mount;
  an item macro and an exhausted budget (2^13 placements); no Cargo package; a nameless package; an inline
  conditional redirect; edition-aware raw printing and NFC; escaping round trips through nextest's parser for every
  special character; scoped edges staying in their target, a library crossing, and per-context edges when two
  targets disagree (ordinary answer `CompetingModuleTargets`).

### Verify target contracts and gates

- The oracle module is registered (`tests/l1/main.rs`: `mod runnable_nextest;`); placement unit cases sit under
  `package::references::rust::placement::tests`.
- Bracket 1: `hug blast-radius` (uncommitted changes) listed 92 changed declarations and 346 dependents, because
  `RustResolver::across` and `conclude` sit under every Rust lookup. That is wider than a 200-test slice, so I went
  straight to bracket 2.
- Bracket 2: `just test --no-fail-fast` in `tree-hugger/`: 7276 tests run, 7276 passed, none slow (no `🐌` line),
  75.9 s of tests. This includes `resolution_rust`, `resolution_rust_self_types`, the shared-module, damaged-source
  and removed-declaration `blast_radius`/`refs` baselines, and the CLI suites, all unchanged. After the one lint fix
  (a type alias in `crates.rs::roots`, no behavior change) I reran the placement, oracle and `resolution_rust` slice:
  193 passed.
- Bracket 3 skipped: `hug blast-radius --exported --exclude-tests --no-dependents` reports only crate-visible items
  (`--class signature`: `search.rs::in_file_name` widened from private to `pub(super)`; `--change added --change
  removed`: eight `pub(crate)` items in `resolver.rs`, `rust/crates.rs` and `rust/placement.rs`). No public item,
  CLI output or serialized shape changed, and no existing test needed a new expected value.
- `just lint`: passed after replacing a `clippy::type_complexity` tuple in `crates.rs::roots` with a local alias.
- `just check-tier-coverage tree-hugger`: nothing stranded.
- `affected_scope.py` over the working tree: packages `tree-hugger`, `test-toolkit`, `darkmatter`, `sniff`,
  `tree-hugger-cli` (`change_class: package`), so the gates were required and were run. `sniff repo packages` does
  not list the fixture package (it has its own `[workspace]`, like the existing `darkmatter` and `scripts/ci`
  fixture manifests).
- Cross-OS: this phase adds no `#[cfg]` code, OS-specific crate, path handling, file-system access or process
  spawning in production code. Placement copies the resolver's existing file identities, and the new unit tests use
  temp dirs through the existing inventory API. So the check is left to the final phase.
- Requirement → test: target descriptors and defaults (rules 7, 8 and 10) → `targets_follow_explicit_paths_…`,
  `inferred_targets_…`, `targets_sharing_a_root_…`. Declared module names and literal `#[path]` (rule 10) →
  `shared_source_has_one_placement_per_module_route`, the fixture test (`tests/suite/main.rs` → `checks`). Typed
  unresolved placements beside known ones (rule 11) → `limited_routes_…`, `a_possible_generated_module_…`,
  `an_inline_conditional_redirect_…`, `a_source_outside_a_cargo_package_…`, `a_package_without_a_name_…`, the build
  script and harness rows. Scoped edges and target identity (rule 12) → `scoped_lookups_keep_edges_inside_their_target`
  (shared helper in two targets, a library crossing, ordinary answer unchanged) and
  `scoped_lookups_keep_per_context_edges_when_contexts_disagree`. Selectors and escaping (rule 21) →
  `fixture_selectors_select_exactly_their_listed_tests`, `selector_arguments_escape_filter_and_regex_syntax`,
  `runtime_names_are_raw_only_where_…`. Oracle discrimination (package, kind, binary, test, family boundary) →
  `runnable_nextest::*` (5).

## Phase 3

Started 2026-12-16 (claude/opus). Phase 2 was still uncommitted in the working tree when this phase began, so
the working-tree diff holds both phases.

### Design as built

- **Site capture.** `search.rs::Side::capture_tests` makes `collect_sites` attach a `SiteTests` to every kept
  raw site: the trusted placement pairs of the lookup (`PackageResolver::resolve_capturing`, which wraps any
  lookup form, so occurrences, fields, impl paths and relations all record their module contexts), the
  same-file lexical pairs for established evidence (`lexical_pairs`, paired by the authored route into the
  file), the site's own placements and unresolved contexts (`site_placements`), the test-only owner of an
  ownerless site (innermost function/method/constructor whose declaration span contains it, mapped out of
  locals by `owned_by`), and whether the site is inside a `use` declaration (`in_import`). Capture never
  changes the ordinary answer: `resolve_capturing` returns the same `Lookup`.
- **Trust.** Scoped pairs are kept only for the seed's own target, only when the ordinary judged answer was
  not withheld for incomplete sources, and only when each pair's declaration passes `Side::trusted` as a
  route-less unique answer. When some contexts prove the seed while the ordinary answer is name-only, the
  test tier is the proven tier for those placements.
- **Walk.** `package/references/test_walk.rs` runs one breadth-first walk per change over
  (declaration, placement) states, after the ordinary search is final (so test-only searches and the
  recoveries they find never touch the ordinary report). A level batches every declaration no earlier search
  covered into one `search_level` call; results are memoized per invocation in a `SearchMemo` that the
  ordinary `deepen` also fills (and `deepen` now searches a helper reached by several walks once per level).
- **Selection.** One result per test declaration and placement (known `PlacementKey`, or the unplaced
  placement value): `changed_test` before `reference_path` before `file_fallback`, then distance, then tier;
  the first found wins a tie. Report order (rule 20) is `test_walk::order`.
- **Public wiring.** `blast_radius` requests Flags on the selected-record query in Search mode only (a changed
  test's record needs `is_runnable_test`), and the model and full-evidence queries of the search always
  request Flags now, so every `DependentOwner` (`from_record`) carries `is_test`/`is_runnable_test`, `refs`
  owners included. `Skip` runs no placement, flags or traversal.

### Bug found and fixed during the phase

- File fallback first compared exact module nodes, so an ownerless site at file level did not select the
  tests of the file's own `#[cfg(test)] mod tests` (the usual Rust layout). Fallback now admits a test whose
  placement is the same target and the same authored route into the file (`same_file_route`). Regression:
  `blast_radius_tests::an_ownerless_site_selects_the_tests_of_an_inline_test_module_in_its_file`.

### Requirement → test mapping (all L1, public `blast_radius` API, scratch Git repositories)

- Rules 12–17 (walk): `blast_radius_tests::*` — depth 1/2 and the unexpanded counter
  (`depth_one_…`, `depth_two_…`), a helper with two tests reached from two changes, mutual recursion and a test
  calling a test, duplicate references, equal-length paths with different weakest tiers (witness asserted),
  precise path over a shorter fallback, inline-module fallback, changed test at distance 0 (added and modified),
  removed test never self-selected, removed helper followed from dangling uses (dangling on the first step
  only), name-only direct test vs unfollowed helper, opt-in path staying `NameOnly`, ordinary dependents and
  coverage identical under both settings, the five-file threshold not changing tests, each limit counter
  asserted alone beside a selector, owner flags with a declaration selector that excludes the reached tests,
  recovered and unreadable sources in `test_search` coverage without failing.
- Rules 10–12, 16, 19–21 (placements and ownerless sites): `blast_radius_test_placements::*` — library to
  integration route, a shared `tests/common/mod.rs` never joining targets, gated module next to a conditional
  path, conditional-only site counted unresolved, harness/test/required-features settings and lib vs bin of
  the same name, `rstest` prefix family, the frozen nextest oracle selecting exactly the expected rows
  (`emitted_selectors_select_exactly_the_frozen_nextest_rows`), closures in a test and a helper, an ownerless
  import, a genuine fallback, a file without tests, no Cargo package and no crate root.
- Rules 14 and 18 (sharing, Skip, cache): `blast_radius_reads::a_helper_two_changes_reach_is_searched_once`
  (`package_search_seeds` 2 for one change, 3 for two), `…a_skipped_search_discovers_no_tests_and_unavailable_entries_say_why`
  (Skip, formatting-only, file-level, searched-empty; 0 search seeds and 0 occurrence loads under Skip),
  `…tests_are_the_same_uncached_cold_warm_narrowed_and_widened` (warm hit proven by zero parser, definition,
  reference and occurrence work), `…a_manifest_only_change_moves_the_selector_without_reanalysis`.
- Ordinary output unchanged: the existing `resolution_rust` (174), `resolution_rust_self_types` (157),
  `blast_radius`, `blast_radius_reads`, `blast_depth`, `historical_test_files` and `cache_index_repair` slices
  pass unchanged apart from the mechanical `include_name_only_test_paths: false` and `FileBlast` edits.
- The ownerless-`use` guard (`SiteTests::import`) is not reachable for Rust through the public API: the
  ordinary search records no site inside a `use` declaration, so `an_ownerless_import_never_falls_back_…`
  asserts the required outcome rather than the guard.

### Test scope and gates

- Bracket 1 was skipped: the changed symbols (the search, resolver and walk) are reached by most of the
  library's reference suites, so the package run was the narrowest meaningful set.
- Bracket 2: from `tree-hugger/`, `just test --no-fail-fast` → 7315 tests run, 7315 passed, none at or above
  5 s (`🐢 L1 run recorded: 7315 test(s), none at or above 5.0s`). `just lint` clean (run again after the last
  doc-comment edit). `just check-tier-coverage tree-hugger`: 0 stranded.
- Bracket 3 was not needed: the only package depending on `tree-hugger` is `tree-hugger-cli`, inside the area
  and covered by bracket 2 (its compile fixes are in `cli/src/{main,blast_radius}.rs`).
- `affected_scope.py` over the working tree lists `tree-hugger`, `tree-hugger-cli`, `test-toolkit`,
  `darkmatter`, `sniff` (`change_class: package`); the last three come from Phase 2's still-uncommitted root
  `Cargo.lock` and dependency-doc changes, not from this phase. Gates were run, not skipped.
- Cross-OS: this phase adds no `#[cfg]` code and no path handling, file-system access or process spawning
  (paths are compared as captured file identities), so the cross-OS check is left to the final phase.
- No slow tests; no load-sensitive reruns were needed.

## Phase 4

### CLI wiring (orchestrator)

- `cli/src/blast_radius.rs`: report version 1 → 2. One `change_meta` encoder serves `--json` and `--jsonl`; each
  symbol entry gains `tests` (null unless searched) and `test_discovery`; file-level entries carry `tests: null` and
  `test_discovery.status = file_level`. The shared `CoverageMeta` gains `test_search` (null when nothing was
  searched), so every JSON Lines line carries it. Every nested path (test file, evidence step file, route hop,
  target root) goes through `portable_relative`. Placement serializes as `{state, reason, nextest}`.
- Listing: a `Tests (depth N[, name-only paths followed])` block after each searched change's dependents, one
  list item per test (linked location, selection, steps, tier) with hard-break continuation lines for the witness
  (`via …`) and `nextest: <filter>` or `unplaced: <reason> [in <kind> <name>]`; `(no tests found)` for a searched
  empty list; nonzero discovery counters on one `Limits:` line. Test-search coverage not already listed by the
  ordinary coverage prints under a `Test search (also limited by)` heading. The summary line is unchanged.
- `cli/src/main.rs`: `--include name-only-test-paths` (`IncludeArg::NameOnlyTestPaths`) with the same
  `--count` / `--no-dependents` usage conflict as `name-only`.

### Tests (subagent, `cli/tests/changed/blast_radius.rs`)

Requirement → test map (all L1, binary `changed`, scratch `Repo` with its own `TREE_HUGGER_DB`):

| Requirement | Test |
| --- | --- |
| all three selection kinds, unplaced row (`unsupported_harness`, target kept, filter null), rstest family (`prefix`, `test(/^cases($\|::)/)`), witness order, JSON vs JSON Lines per-entry equality incl. `coverage.test_search`, relative paths only | `reached_tests_carry_their_selection_witness_and_placement_in_every_report` |
| cold / warm / uncached and 1 vs 4 workers give identical `tests` and stdout | `reached_tests_are_identical_across_workers_and_cache_states` |
| name-only helper unfollowed by default vs followed with `--include name-only-test-paths`; ordinary `dependents` identical; all four limit counters and their listing text; `no_crate_root` unplaced with `nextest: null` | `name_only_test_paths_are_followed_on_request_and_limits_are_listed` |
| searched/empty vs skipped/null vs formatting_only vs file_level; `--count` unchanged | `unsearched_and_empty_test_lists_are_told_apart` |
| help lists the new value; usage conflicts with `--count`/`--no-dependents` (exit 2) | `name_only_test_paths_is_documented_and_needs_a_dependent_search`, `argument_errors_exit_two_before_discovery` |
| rule 9 CLI wiring: malformed `[[test]] harness` and `[[bin]] required-features` give located stderr, empty stdout, exit 1 | `a_malformed_package_manifest_is_a_located_request_failure` |
| report version 2 | `json_carries_versions_full_ids_both_sides_and_errors_last` (updated) |

Two exact-listing tests gained the new `Tests` block. The subagent found and fixed one CLI pluralization bug in
`write_tests` ("2 site without a declaration owners" → "2 sites without a declaration owner …").

### L2 (subagent, `cli/tests/level2_declarations.rs`)

`check_blast_radius` now also runs `check_blast_radius_tests` on a Rust scratch package (unit test, two-step
integration test, `harness = false` target): row order, bold owner, dim linked location, italic selection, dim
labels, placed filter and `unplaced: unsupported_harness in test custom`, and at `COLUMNS=50` the hanging indent and
the rejoined filter text. `just test-l2 blast_radius`: tmux passed (~0.6 s); WezTerm and Kitty skipped on this host
(no `WEZTERM_UNIX_SOCKET` / `KITTY_LISTEN_ON`), so their OSC 8 link assertions have not run yet. Background
broker only; no focused panes.

### Docs (subagent)

Canonical docs, READMEs and the repo skill updated (see frontmatter lists); every example came from real `hug`
runs, and the nextest reconciliation steps were checked with nextest 0.9.140. Stale versions fixed along the way:
several JSON examples still said schema 5.1/5.3, `cache.md` said wire 3 and extractor 62, and
`references/upgrading-from-schema-4.md` called 5.1 current. Reviewer notes from that pass: a non-Rust change reports
`tests: []` with status `searched` because no other language recognizes tests yet (documented);
`lib/tests/l1/runnable_nextest.rs`'s module doc names this feature by date (a test comment, not a docs page; left).

### Gates and brackets

- Bracket 1 folded into bracket 2: the package run is cheap (~75 s).
- Bracket 2: `just test --no-fail-fast` in `tree-hugger/`: 7320 run, 7320 passed, none at or above 5 s. `just lint`
  clean. `just check-tier-coverage tree-hugger`: 0 stranded.
- Bracket 3 skipped: nothing outside `tree-hugger/` depends on `tree-hugger`/`tree-hugger-cli` (workspace
  `Cargo.toml` search), and this phase changed no library code. The scope calculator also selects `darkmatter` because
  `current_root_migration_guard` scans `.claude/skills`; `just test-slice 'test(/^current_root_migration_guard::/)'`
  in `darkmatter/`: 8 passed. `test-toolkit` is selected only for its lint-only `archive-path-guard` suite.
- Scope command: `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3
  scripts/ci/affected_scope.py` → `packages: [tree-hugger-cli, test-toolkit, darkmatter]`, `change_class: package`,
  so the gates ran.
- Cross-OS: not needed in this phase. No `#[cfg]`, path handling, file-system or process-spawning code changed
  (the CLI only serializes library facts through the existing `portable_relative`); left to the final phase.

## Phase 5

Integrated verification on Linux (`build` host), 2026-12-16. Phase 4's changes were still uncommitted in the working
tree, so every gate below covers Phases 4 and 5 together.

### Gates on Linux

| Gate | Result |
| --- | --- |
| `just test --no-fail-fast` (`tree-hugger/`), first run | 7320 run, 7320 passed, 0 skipped; no test at or above 5 s (0 `SLOW`) |
| `just test --no-fail-fast`, after the Phase 5 fixes | 7321 run, 7321 passed (the one new test); no slow test |
| `just lint` | clean (both runs) |
| `just check-tier-coverage tree-hugger` (repo root) | 0 stranded |
| `just test-l2` | 37 run, 37 passed; only tmux renders on this host (see below) |
| `darkmatter`: `just test-slice 'test(/^current_root_migration_guard::/)'` | 8 passed (selected because a skill page changed) |
| `archive-path-guard` companion suite (`test-toolkit` lint cell) | failed, then passed after the fix below |
| `git diff --check` and `git diff --check 4899d56d7 -- tree-hugger .claude` | clean |

### Terminal backends (L2)

- **tmux**: ran and passed, all 12 `level2_declarations_in_tmux::*` cases, `blast_radius` included.
- **WezTerm**: no WezTerm GUI was running and this session runs in a Rex terminal, so the normal `just test-l2`
  skipped it. I started a headless mux server with no window (`wezterm-mux-server --daemonize` with its own
  `unix_domains` socket in a private `/tmp` directory, so nothing could take focus) and ran
  `WEZTERM_UNIX_SOCKET=<that socket> just test-l2 wezterm`. `blast_radius` passed, including the OSC 8 link
  assertions on the new `Tests` rows. `refs` failed. That failure predates this feature: the assertion dates from
  2026-11-27, and it checked a 101-column row with `has_row`, while WezTerm's capture splits soft-wrapped rows at
  the pane's 80 columns (`UNWRAPPED` only sets `COLUMNS` for `hug`). Fixed in
  `cli/tests/level2_declarations.rs::check_refs`: the row check now uses the existing `has_logical` helper, and the
  style check uses the row's first part as a list-item needle. After the fix: 12 of 12 WezTerm cases passed, tmux
  `refs` passed again, and the mux server was stopped.
- **Kitty**: not installed on this host (`kitty` is not on `PATH`), so it did not run. Kitty evidence comes from CI's
  `tree-hugger-cli` L2 policy (`l2_backends: tmux, wezterm, kitty`) or a run from inside Kitty.

### Release-contract checks

Baseline: commit `4899d56d7`, the tree with the prerequisite fix (`2026-12-06-blast-radius-search-loops`) and none of
this feature's code. I built its `hug` from a `git archive` export in `/tmp` with a separate `CARGO_TARGET_DIR`, so
no second worktree was created, then deleted both afterward. Both binaries ran
`hug blast-radius --base 4899d56d7` in `tree-hugger/lib` over this working tree: a real diff of 508 changes. Each
binary used its own `TREE_HUGGER_DB`.

- **Versions**: JSON envelope `report_schema_version: 2` and `schema_version: {major: 5, minor: 4}` (baseline 1
  and 5.3). Every JSON Lines line carries the same `2` and `5.4`.
- **Ordinary output unchanged at Phase 5**: I removed `tests`, `test_discovery`, `coverage.test_search`, the owner
  `is_test`/`is_runnable_test` fields and the version fields. After that the JSON equals the baseline exactly: 508
  changes, 1989 dependents. In `--plain`, with the `Tests` blocks and the `Test search (also limited by)` blocks
  removed, all 3998 non-blank lines match the baseline. `--count` prints `508` from both binaries. A bad `--change`
  value exits 2 from both. Correction, 2026-12-16 (review 2): this is historical evidence for the initial
  implementation, not a claim about the repaired tree. The first repair intentionally adds ordinary dependents
  for same-file named imports; the passing import regression tests verify that difference.
- **JSON / JSON Lines parity**: 508 lines; each line's `change` equals the JSON `changes[i]`, and each line's
  `coverage`/`scope`/`base` equals the JSON envelope.
- **Owner Booleans**: present on every blast-radius owner (dependents, test owners, evidence owners) and on
  `hug refs --json` owners. Correction, 2026-12-16 (review 2): the refs omission recorded here was repaired;
  the CLI owner-flag tests and serialization code verify the current behavior described above.
- **No host-absolute paths in new facts**: I scanned every string under `tests`, `test_discovery` and
  `coverage.test_search`; none contains the checkout path, a drive prefix or a backslash. `root_dir` is absolute in
  both versions, so it is not new.
- **Selectors against a real build**: this run placed 1491 distinct tests (1342 in `test l1`, 149 in
  `lib tree_hugger`). `cargo nextest list -p tree-hugger --message-format json` (nextest 0.9.140, 4335 tests)
  contains every placed name; family matches were checked by prefix. A union of 40 sampled emitted filters
  (10 library, 30 integration) passed to `cargo nextest list -E` matched exactly 40 tests. The frozen-listing oracle
  tests (`placement::tests::fixture_selectors_select_exactly_their_listed_tests`, `tests/l1/runnable_nextest.rs`)
  passed in both full runs.
- **What the real run selected**: 19142 test rows (12061 `reference_path`, 6945 `file_fallback`, 136
  `changed_test`). 9568 of them are `unplaced: incomplete_module_graph`. Every test in `tree-hugger` gets that extra
  row because the package contains `thread_local!` and other item-position macros (Phase 2's decision on
  package-wide `incomplete_module_graph`). On a real package this doubles the `Tests` block; the reviewer should
  weigh that against the decision.
- **Only source-derived recognition is cached; old wire and old extractor miss and refill**:
  `cache_upgrade::entry_from_extractor_revision_seventy_one_is_not_served_after_runnable_tests_are_recognized`,
  `symbols_cache::sections_of_another_wire_version_are_misses_never_served_or_widened` and
  `symbols_cache::a_declaration_fact_analysis_of_an_older_wire_version_is_a_miss` passed in both full runs. Placement
  and runtime names are not in any stored record (`TestPlacement` exists only in the report types).
- **Manifest matrix, rechecked**: `tests/l1/manifest_loaders.rs` covers each Cargo field through the public loader:
  absent, wrong type, wrong element (one and every), empty, and escaping or absolute paths, plus the document shapes
  (duplicate key, trailing content, TOML has no null, non-UTF-8, unrelated fields). The `strings` validator is
  walked fully through `required-features`; `crate-type` is wired with a control, one invalid shape, and its own
  mixed, duplicate and empty rows. Smell scan of `package/manifest.rs`: no `#[serde(default)]`, `.ok()` or
  `filter_map`. Every `unwrap_or`/`unwrap_or_default` applies to `Ok(None)` from a validator that returns `None`
  only when the key is absent (`test`, `harness`, `proc-macro`, `required-features`, `autolib`). The Node loader
  was not changed.
- **Comments at changed public contracts**: I read the `blast_radius/tests_report.rs` type and field docs against
  the behavior above and found no drift.

### Performance defect found and fixed

The real 508-change run took **165 s** against the baseline's **9.8 s** (debug builds, warm cache). I sampled the
main thread ten times with `gdb` under a timer. All ten samples were in `file::parents::with_parent_index`, building
a whole-file parent index. `RustResolver::rust_test_placements` wrapped `rust_test_marker` in it once per placed
test, and that marker only climbs a few ancestors and reads the function's attributes.
`package/references/rust/placement.rs` now calls `rust_test_marker` directly; `Node::parent` gives the same answer
without an index, as `file/parents.rs` documents. After the fix: JSON 11.5 s, plain 14.1 s, against the baseline's
9.8 s for both. The JSON was otherwise unchanged; the only difference was one owner in the edited file itself, which
is analyzed too.

- Regression test: `package::references::rust::placement::tests::placing_a_test_builds_no_whole_file_parent_index`
  places a `#[rstest]` and a `#[tokio::test]` test, checks `prefix`/`exact` matching, and asserts no parent index
  was built. It counts builds with a new `#[cfg(test)]` counter, `file::parents::builds_on_this_thread`. With the old
  code it failed (3 builds instead of 1); it passes now.
- The repo skill (`analysis-pipeline.md`) now records the opposite trap: never install a whole-file index around
  a few climbs that run once per item.

### Archive path guard

The `test-toolkit` lint cell's `archive-path-guard` suite failed on the two `concat!(env!("CARGO_MANIFEST_DIR"), …)`
fixture roots that Phase 2 added in `placement/tests.rs`. A compile-time path does not survive an archived (WSL2 or
Windows CI) run. Phase 4 had not run this suite. Both now use `biscuit_test_harness::manifest_dir!().join(…)`; the
guard passes and the placement slice passes (15 of 15). I ran the suite directly with the resolved plan:
`affected_scope.py --plan-out <plan>` and then
`BISCUIT_ARCHIVE_GUARD_PLAN=<plan> scripts/ci/companion_suites.py --suites '["archive-path-guard"]' --environment
ubuntu-latest --gate lint`.

### Pre-existing gap found (repaired after review 1)

In the initial implementation, a same-file named import from an inline test module hid both the dependent and
the test. Correction, 2026-12-16 (review 2): the first repair fixed the exclusion in
`package/references/search.rs::occurrence_tier`. Named, renamed and grouped imports now select the affected test,
as do the existing glob and qualified-call controls. Imports of another declaration still select nothing.
Verified in this review's full L1 run by the corresponding `blast_radius_tests` fixtures and the library and CLI
reference regression tests. The current docs describe the repair and no longer give the workaround.

### Representative output

A scratch package (`demo`): `helper` changed; `src/lib.rs` has `mod tests { use super::*; #[test] fn plain …
#[rstest::rstest] #[case(1)] fn family … }`, and `tests/custom.rs` is a `harness = false` target that calls
`demo::helper`.

```text
Modified (body)
  public function helper(x: u32) -> u32  src/lib.rs:1:1
    established
      - src/lib.rs#tests::plain 10:5 — Call helper 11:21
      - src/lib.rs#tests::family 17:5 — Call helper 18:21
    resolved
      - tests/custom.rs#main 1:1 — Usage demo::helper 2:22
      - tests/custom.rs#custom_case 6:1 — Usage demo::helper 7:22
    Tests (depth 1)
      - src/lib.rs#tests::plain 10:5 reference path, 1 step, established
        via src/lib.rs#tests::plain Call helper 11:21
        nextest: package(=demo) & kind(lib) & binary(=demo) & test(=tests::plain)
      - src/lib.rs#tests::family 17:5 reference path, 1 step, established
        via src/lib.rs#tests::family Call helper 18:21
        nextest: package(=demo) & kind(lib) & binary(=demo) & test(/^tests::family($|::)/)
      - tests/custom.rs#custom_case 6:1 reference path, 1 step, resolved
        via tests/custom.rs#custom_case Usage demo::helper 7:22
        unplaced: unsupported_harness in test custom
      Limits: 1 helper at the depth bound not expanded.
```

The JSON for the unplaced test (a placed family has `state: placed`, `name_match: prefix` and the filter shown
above):

```json
{
  "selection": "reference_path", "distance": 1, "tier": "resolved",
  "placement": {
    "state": "unplaced", "reason": "unsupported_harness",
    "nextest": {
      "package": "demo",
      "target": { "kind": "test", "name": "custom", "root": "tests/custom.rs", "test": true,
                  "harness": false, "required_features": [], "proc_macro": false },
      "test_name": null, "name_match": null, "filter": null
    }
  }
}
```

The envelope's `test_discovery` for that change: `status: searched`, `depth: 1`, `unexpanded_helpers: 1`, every
other counter 0.

### Work counters and fixture provenance

- The deterministic work counters for the test search are asserted in `tests/l1/blast_radius_reads.rs`
  (`package_search_seeds`: a helper reached by two changes is searched once per level). The new
  `#[cfg(test)]` parent-index counter covers the fix above. `hug blast-radius` does not print work counters, so
  the real-diff measurements above are wall-clock times.
- The frozen nextest listing (`lib/tests/fixtures/runnable_nextest/listing.json`) is unchanged since Phase 2 (one
  maintainer `cargo nextest list` of that fixture with nextest 0.9.140). This phase reconciled live selectors
  against a fresh `cargo nextest list` of `tree-hugger` (above).

### Cross-OS check

Needed: across all phases this plan changed file-system and path handling (manifest target paths, crate roots,
portable report paths), terminal output, and serialized reports that contain paths. I ran
`just cross-check <package> --os <os>` for `tree-hugger` and then `tree-hugger-cli`, with the three OSes
concurrently. These runs started after the placement performance fix and before the archive-guard and WezTerm-test
edits; both later edits are test-only, and the guard edit makes archived runs more robust.

| OS (rig) | `tree-hugger` L1 | `tree-hugger-cli` L1 | Slow (≥ 5 s) |
| --- | --- | --- | --- |
| macOS (bolt) | 4334 run, 4334 passed | 2977 run, 2977 passed, 37 skipped (L2) | none |
| WSL2 (build-wsl) | 4335 run, 4335 passed | 2986 run, 2986 passed, 37 skipped (L2) | 1 + 4, all 5.0–5.5 s |
| Windows (build-win) | 4329 run, 4329 passed | 2966 run, 2966 passed, 37 skipped (L2) | 9 + 55 |

No failures on any OS, so no fix rounds were needed and `os-failing` is not set.

#### Slow tests

| Test | OS | Package run | Alone |
| --- | --- | --- | --- |
| `resolution_rust::cargo_target_{binaries,benchmarks,examples,integration_tests}`, `resolution_rust::cargo_build_selection_controls_live_and_pinned_module_placement` | Windows | 7.3–8.4 s (5.1–7.3 s on 2026-11-28, before this feature) | binaries 1.96 s, benchmarks 1.93 s |
| `resolution_damaged_alternatives::a_named_route_around_damage_and_a_competing_export_keep_their_results` | Windows | 7.38 s (6.1–7.2 s on 2026-11-28) | 2.24 s |
| `resolution_damaged_alternatives::a_recovered_wildcard_branch_proves_no_dangling_use` | Windows | 5.60 s | not measured (same group) |
| `resolution_go::go_invalid_workspace_disables_resolution` | Windows | 5.29 s (5.01 s on 2026-11-28) | 1.33 s |
| `resolution_swift::swift_nested_go_cargo_node_and_python_packages_are_outside_both_inventories` | Windows | 5.05 s | 1.52 s |
| `changed::blast_radius::test_selectors_classify_a_removal_by_the_base_tree` (this feature) | Windows | 6.11 s | 1.65 s |
| `changed::blast_radius::annotated_and_defaulted_required_member_aliases_in_both_reports` | Windows | 6.71 s | 1.78 s |
| `changed::blast_radius::an_unusable_alias_map_is_a_located_limit_in_every_json_mode_for_jsconfig` | Windows | 5.04 s | 1.80 s |
| 44 `changed::ownership::*` cases (for example `dot_parent_committed::functions`) | Windows | 5.0–5.8 s (the same cases were 5.0–5.3 s on 2026-11-26) | `dot_parent_committed::functions` 1.46 s |
| 8 `changed::type_changes::file_type_replacements_report_current_declarations_in_every_mode::*` | Windows | 5.4–6.3 s | `file_to_symlink::types` 1.88 s |
| `symbols_relations::generic_boundary::csharp::fits_selected_owner` | WSL2 | 5.04 s | not measured |
| `refs::producer_import_inventory_group_{role,source}`, `refs::commented_swift_generic_calls_survive_id_selected_reports`, `golden::json_full_over_multi_is_identical_with_one_thread` | WSL2 | 5.05–5.51 s | not measured |

Attempt 1 measured representatives of each Windows group alone. I ran
`cargo nextest run -p <pkg> --target x86_64-pc-windows-msvc -j 1 -E …` in the cross-check clone through an
uploaded PowerShell script, because `just cross-check` cannot pass a parenthesized `-E` filter through its
remote `just` layer. Every representative took 1.3–2.2 s alone. The slowness is contention in the full-package
run on that 4-core rig: Git and `hug` process spawns under nextest's parallelism. The test bodies are not the
cost, and the resolution and ownership groups were already slow before this feature. I made no second attempt,
because no change to these tests would lower their 1.3–2.2 s solo cost enough to matter under that load. The
WSL2 entries are within 0.5 s of the threshold and outside this feature's tests; I did not measure them alone.
Linux and macOS have no slow tests.

### Test-scope brackets

- **Bracket 1** was folded into bracket 2: the whole area run takes about 75 s. The new regression test and the
  placement slice (`just test-slice 'test(/placement::tests::/) | test(/file::parents::/)'`, 20 passed) ran first.
- **Bracket 2**: `just test --no-fail-fast` in `tree-hugger/` three times (7320, 7321 and 7321 passed; no slow
  test). `just lint` was clean, `just test-l2` passed 37 of 37, and the WezTerm L2 run passed 12 of 12 after its
  fix.
- **Bracket 3** was skipped. Only `tree-hugger-cli` depends on `tree-hugger`, and it is already in bracket 2. This
  phase changed no exported signature or type: the fix is inside `rust_test_placements`, and the new parents
  counter is `#[cfg(test)]` and `pub(crate)`. No public-surface test needed a new expected value. The scope
  calculator (`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3
  scripts/ci/affected_scope.py`) reports `packages: [tree-hugger, tree-hugger-cli, test-toolkit, darkmatter]`,
  `change_class: package`. `darkmatter` is selected only because a guard test scans `.claude/skills` (its slice
  passed 8 of 8), and `test-toolkit` only for its lint-only `archive-path-guard` suite, which passes after the fix
  above.

Phase 5 is complete. The feature is implemented and ready for review.
