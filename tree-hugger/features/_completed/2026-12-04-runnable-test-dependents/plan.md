---
kind: plan
feature: 2026-12-04-runnable-test-dependents
total-phases: 5
created: 2026-12-06
status: planned
phase: 6
agent: codex/gpt-6.2-sol
yolo: true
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
source_files_during_phase_3:
    - tree-hugger/lib/src/analysis/counters.rs
    - tree-hugger/lib/src/blast_radius/mod.rs
    - tree-hugger/lib/src/package/references/mod.rs
    - tree-hugger/lib/src/package/references/resolver.rs
    - tree-hugger/lib/src/package/references/rust.rs
    - tree-hugger/lib/src/package/references/rust/crates.rs
    - tree-hugger/lib/src/package/references/rust/placement.rs
    - tree-hugger/lib/src/package/references/search.rs
    - tree-hugger/lib/src/package/references/test_walk.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/lib/tests/l1/blast_radius_tests.rs
    - tree-hugger/lib/tests/l1/blast_radius_test_placements.rs
    - tree-hugger/lib/tests/l1/blast_radius_reads.rs
    - tree-hugger/lib/tests/l1/blast_radius.rs
    - tree-hugger/lib/tests/l1/resolution_support.rs
    - tree-hugger/lib/tests/l1/historical_test_files.rs
    - tree-hugger/lib/tests/l1/cache_index_repair.rs
    - tree-hugger/cli/src/main.rs
    - tree-hugger/cli/src/blast_radius.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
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

# Report runnable test dependents

### Refreshed on 2026-12-08

Checked against the tree at `3b414a04b`. No Tree Hugger source, test, doc or recipe changed
after this plan was written; the one correction is a fixture name the plan had wrong.

| Change in the tree | Effect on this plan |
| --- | --- |
| None. `cli/tests/changed/` has never had a `Scratch` fixture; its tests use `Repo` from `cli/tests/changed/main.rs` (`Scratch` belongs to `cli/tests/symbols/main.rs`) | Phase 4 "Render test reports" now names the `Repo` fixture |

## Summary and Definition of Done

Extend Tree Hugger from changed declarations and ordinary dependents to candidate test
selections. Recognize Rust test entry points, follow references through compatible Cargo module
placements, and emit nextest selectors for tests with a known libtest name. Preserve the witness
and coverage limits a caller needs to interpret the result. The [functional
specification](./spec.md) defines the scope.

- `blast_radius` reports a deterministic test list and typed discovery coverage for each change.
  A changed runnable test selects itself, a removed test is never a current target, and a
  searched empty list is distinguishable from unavailable discovery. Each selected test carries
  a witness. Placement includes a nextest selector for a known libtest name and a typed reason
  for an unresolved result.
- `hug blast-radius` exposes the same facts in the plain and styled listings, JSON, and
  self-contained JSON Lines. The new include option expands uncertain test paths independently
  of ordinary dependent presentation. Counts, change filters, ordinary reference behavior, and
  exit statuses retain their contracts.
- The version 2 blast-radius envelope, symbol schema, and cache read/write paths agree. The
  feature passes the public library, CLI, strict loader, cache, and background terminal checks
  below. A frozen nextest listing verifies ordinary names and `rstest` families without
  compiling a fixture on each L1 run. The canonical docs explain how to reconcile these
  candidate selectors with a real build.

## Phase 1 — Source flags and manifest facts

### Necessary Rules

**Scope and starting point**

1. Build this feature on the completed implementation of `2026-12-06-blast-radius-search-loops`.
   Its specification is present and the checked-out `package/references/search.rs::search_level`
   still has the old loops at planning time. The implementation baseline is the prerequisite's
   batched candidate selection and per-file evidence index. Reuse that path for tests. The
   runnable-test spec explicitly skips performance spikes and persistent reference caching, and
   its measured workload supplies the rationale. Verify bounded work with deterministic counters
   in Phase 3. The one nextest listing in Phase 2 creates the test oracle.
2. Scope edits to Tree Hugger and its repository-level dependency record and skill. The only
   production Rust caller of `blast_radius` outside the library is
   `tree-hugger/cli/src/main.rs::run_blast_radius`; the `tree-hugger` dependency search finds
   only `tree-hugger-cli`. The Claudine consumer and CI scheduling belong to later work. The
   tree has no `tree-hugger/docs/use-skills/` or publication recipe, so update the repo skill
   pages in Phase 4.

**Source recognition and cache**

3. Add the required Boolean `VisibilityFacet::is_runnable_test`, default false, and set it in
   `file/tree_file.rs`'s Flags pass. Keep `is_test` independent, including the existing broader
   `has_test_attribute` heuristic and the path overlay in `SymbolQueryResult::finish`
   (`file/query.rs`). Consequently, an out-of-test-file `#[rstest]` can be runnable while
   `is_test` is false. `analysis/coverage.rs::project` clears the new flag without Flags.
   Request Flags on blast-radius's selected-record query in Search mode and in both package
   model and full-evidence queries used by `search_level`. Use the same flag for changes,
   helpers, and test owners. The flags already participate in capability widening, so there is
   no separate cache pass or new cache-key input.
4. Put a shared AST classifier `rust_test_marker` in `file/extract/flags.rs`, returning
   `Option<RustTestMarker>` with `Exact` and `Rstest` variants. A `function_item` qualifies only
   with a source-file parent or a `mod_item` declaration list and a chain of those module
   ancestors to the source root. This excludes a function in a local module as well as methods,
   trait items, and nested functions. Use `attributes.rs::rust_outer_attribute_nodes` and
   `rust_attribute` for outer paths, and share the token-tree grouping used by
   `conditional_module_attributes` for payloads. Match `::` path segments as tokens before each
   attribute’s optional argument tree. Walk each `cfg_attr` payload after its predicate,
   recursively for nested `cfg_attr`. Match the literal paths `test`, `tokio::test`, `rstest`,
   and `rstest::rstest`, including parenthesized arguments. A family marker takes precedence
   over an exact marker when both are written, including conditional ones. `ignore` never
   suppresses recognition. Other languages keep false. Use this same classifier on the
   resolver's captured tree for nextest name matching, memoized per declaration for the
   invocation. Persist only the Boolean. `RustResolver::site_syntax` already caches syntax by
   source hash.
5. Add both Boolean fields to `DependentOwner`, including `refs` owners. Use one
   `DependentOwner::from_record` constructor in `package/references/search.rs::owned_by` and the
   test collector. Compute Flags in the record query that supplies owners to incoming `refs` as
   well. `cli/src/refs.rs` serializes public owners directly and its schema envelope already
   reads `SchemaVersion::CURRENT`. Keep independent report schema versions for `refs` and
   ordinary symbol exports. In the CLI, `BlastRadiusReport` alone moves from report version 1 to
   2.
6. Set `SchemaVersion::CURRENT` to `V5_4`, `EXTRACTOR_REVISION` to `72`, and
   `SECTION_WIRE_VERSION` to `4` from the observed `5.3`, `71`, and `3`. Use the immediate
   predecessor values in the stale-entry fixture. These increments follow the prerequisite’s
   explicit requirement to preserve all three versions. Append the Boolean next to `is_test` in
   both conversions of `StoredVisibility` in `cache/storage/records.rs`. Keep the database
   layout and name-index marker revisions. Old positional sections are refused, and the old
   schema and extractor produce another key. `schema_v2::{types,mod,facets}.rs`,
   `cache_upgrade.rs::OldKey::ComputedSchema`, and the existing section-wire corruption tests
   supply the migration pattern. Require the flag on deserialization of the new report shape.

**Cargo settings and validation**

7. Extend `package/manifest.rs::CargoTarget` with `kind: CargoTargetKind`, `test: bool`,
   `harness: bool`, `required_features: Vec<String>`, and `proc_macro: bool`. Keep `name`,
   `path`, and `edition` as declared optional values. Add `CargoTargetKind::{Lib, ProcMacro,
   Bin, Test, Example, Bench}` with fixed order in that sequence and snake_case wire values
   except `proc-macro`. Pass the target kind into `TomlCx::target` instead of `needs_name`, and
   through the `targets` calls in `load_cargo_manifest`. Use `TomlCx::flag` for Boolean settings
   and a single strict array-of-strings validator with indexed error pointers for
   `required-features` and library `crate-type`. Retain feature strings in manifest order,
   including an empty string element as a literal requirement. Cargo deserializes these lists as
   strings, and Tree Hugger leaves feature viability to the consumer.
8. Cargo defaults are `test = true` for lib, proc-macro, bin and integration test, and `false`
   for example and bench. Every Cargo test target defaults to `harness = true`; library
   `proc-macro` defaults to false. Validate and retain authored library `required-features` in
   `CargoTarget` and report an empty effective list for libraries, where Cargo ignores the
   setting. Accept a `[lib] crate-type = ["proc-macro"]` as proc-macro kind. Explicit
   `crate-type` determines the artifact kind ahead of `proc-macro`; mixing `proc-macro` with
   other crate types is a located manifest error. Retain the Boolean setting independently. Read
   the documented `proc-macro` and `crate-type` keys. Deprecated underscore aliases remain
   outside this target-settings change, like other legacy target settings the shared loader does
   not model. Cargo 0.100.0's `workspace/manifest.rs::{example_target,bench_target}` and
   `workspace/parser/targets.rs::{lib,configure}` show the defaults and kind precedence. Nextest
   maps library artifacts to `lib` or `proc-macro`. [Cargo target
   reference](https://doc.rust-lang.org/cargo/reference/cargo-targets.html) · [Nextest binary
   classification](https://github.com/nextest-rs/nextest/blob/cargo-nextest-0.9.140/nextest-runner/src/list/binary_list.rs)
9. Every invalid target field produces `ManifestError::Invalid` with the manifest path, JSON
   Pointer, line and column through `load_cargo_manifest`. An invalid document keeps the
   existing document pointer, with line and column when the bytes permit a location. Package
   discovery returns the error before search or report publication. For a separately
   captured configuration failure, preserve `PackageConfig::cargo_manifest`'s existing
   `ConfigLimit` contract. Omission of the new Booleans uses rule 8. Omitted string arrays use
   their Cargo defaults, and authored `[]` is accepted by the shared validator. TOML has no null
   value. Keep its existing document-level controls for duplicate keys, trailing content,
   invalid UTF-8, syntax and unrelated fields in `lib/tests/l1/manifest_loaders.rs`. Add
   positive and bad-type wiring rows for each new Boolean against `flag`'s existing full matrix.
   Cover all applicable list shapes through `required-features` once, including a mixed array
   and an all-wrong array with the first bad index. Add working and malformed `crate-type`
   wiring cases, plus proc-macro kind precedence and illegal mixed crate types. Exercise omitted
   defaults for each kind in one control and test accepted empty arrays and literal empty
   strings. Extend the malformed-manifest CLI fixture with one malformed target field and assert
   located stderr, empty stdout and exit 1. The existing good manifest CLI case is the loader
   wiring control.

**Placement and reference identity**

10. Extend `package/references/rust/crates.rs::{RootInput,CrateRoot,roots,build}`. A selected
    root has identity `(kind, name, root source)` and effective settings. Keep the existing
    separate build-script variant for resolution and exclude it from nextest targets. Preserve
    distinct target descriptors for explicit targets with the same file. Share graph nodes for
    descriptors with the same old `(root path, RootKind, edition)` so equivalent roots do not
    increase ordinary ambiguity or graph budget use. Key test placements by the target
    descriptor plus the module node and expand an internal same-crate edge only within the same
    descriptor. Retain explicit claims, automatic-discovery switches, edition defaults and
    ambiguity handling. Use Cargo library-name normalization already in `build`; keep displayed
    bin, test, example and bench names as Cargo spells them. Use `Graph::at` and parent
    `ModNode`s, with each edge's declared name from `FileFacts::modules`/`ModFacts::mods`, to
    construct module names. Do not derive them from filenames or strip them from record display
    names. The root contributes no module segment. An unconditional literal `#[path]` only
    remaps the source. Feature or platform `cfg` alone leaves a definite authored name.
11. Add `rust/placement.rs` beneath the existing Rust resolver for placement enumeration and
    runtime names. Maintain route-scoped unresolved facts alongside definite routes. Use reasons
    `no_cargo_package`, `no_crate_root`, `conditional_module_path`, `ambiguous_module_route`,
    `incomplete_module_graph`, `missing_package_name`, `build_script`, `unsupported_harness`,
    and `unsupported_language`, and reuse resolution limits in witnesses. Emit separate
    unresolved candidates per affected target and reason and one targetless candidate for a
    package-wide unknown route. Do not label every mounted declaration ambiguous because one
    different route is limited. Keep graph limits on the relevant branch, using `ModulePath`,
    `Child::Limit`, `possible`, competing declarations, and expansion state in
    `crates.rs::build`. An inline conditional directory redirect leaves that inline module's own
    name definite and makes the external descendants reached through the redirect uncertain. A
    file reached by a known root and potentially by a macro keeps the known placement and the
    unresolved impact. A custom harness retains package and target metadata but has null
    `test_name`, `name_match`, and `filter`. A `test = false` or feature-gated target with a
    standard harness retains its selector. For Rust without Cargo, a source candidate still
    appears unplaced. An unsupported-language entry point uses the generic placement reason;
    this release adds no such language's recognizer.
12. Carry placement pairs on internal reference evidence without replacing ordinary `Target` or
    `Lookup` identity. In Rust, preserve the using module and endpoint module from
    `Res::{Item,Variant,Assoc,Module}` before `RustResolver::target` drops that context. For
    `Res::Field`, derive the endpoint from the resolved receiver/type route while that context
    is available. Wrap scoped answers and the existing aggregate in an internal `LookupResult`
    used by `RustResolver::across` and `Side::judged`. Keep `Lookup` as the aggregate, with
    `LookupResult` carrying the supplemental module pairs and unresolved contexts. In scoped
    mode collect every definite context before reducing the aggregate, so an ordinary
    disagreement cannot short circuit the per-placement facts. Keep `positions` as the ordinary
    view and use the graph’s definite positions and scoped limitations for the supplemental
    view. Provide a default adapter on `PackageResolver` for non-Rust resolvers. Capture scoped
    facts only for blast-radius test searches. Apply `Side::trusted` to the scoped answers using
    their source, context and route, including a trusted absence before a pinned-base proof. For
    established lexical evidence, join through the same compatible module context proven by
    captured syntax. Without such proof, retain an unresolved candidate or limitation and omit a
    proven placed edge. A directory or truly unmounted source can follow same-file lexical
    evidence by source identity, yielding an unplaced test. Each placed edge connects the
    specific source and destination placements. Explicitly resolved library bindings can cross
    target roots. Merely sharing a file, declaration ID, or root file is insufficient.
    `RustResolver::positions`, `across`, `members.rs::resolve_field`, `resolve_impl_path`, and
    `search.rs::{settle_lookup,occurrence_tier}` are the places where that evidence exists or is
    narrowed today.
13. For removals, seed from the same pinned base ID already passed through
    `package_references_with_base_ids`. In `settle_lookup`, pair current and base use contexts
    by target kind, name and root, and the authored module route (module names and mounted
    sources). Ignore byte offsets for this cross-snapshot pairing. A current route must prove
    absence and the compatible base route must prove the removed ID. Preserve `dangling` on that
    first evidence step. Expand from the actual current owner placement from that point forward.
    The report never projects a base test or base Cargo selector into the current test list.

**Walk and output**

14. Add `include_name_only_test_paths: bool` to `DependentSearch::Search`. Keep public
    `PackageReferenceRequest` and `package_references` as the ordinary-reference entry point.
    Add a crate-private `package_references_with_tests` entry point taking the request, aligned
    base IDs and the test option. Share the existing driver in `package/references/mod.rs`, and
    put the additional traversal in `package/references/test_walk.rs`. Collect both frontiers in
    one batched scheduler over `search_level`. Memoize each unique `LevelSeed` per invocation by
    source declaration and side: a removed origin uses base and current at the first hop, all
    current keys share the same results. Keep the search's ordinary seed inputs, winners and
    coverage independently identifiable. In particular, a test-only candidate's recovery status
    can limit a test proof and must not alter the ordinary report. Test-specific raw facts are
    kept before ordinary same-position consolidation, alias presentation and five-file
    suppression. The package evidence index remains the one supplied by the prerequisite.
15. Use a per-change, breadth-first test traversal keyed by current declaration and module
    placement. Carry the weakest tier so far and one predecessor and `EvidenceSite` per retained
    state. For equal distance retain the stronger weakest tier. Break remaining ties by first
    encounter in stable frontier order and source-site order, using declaration/placement
    identity for the frontier and portable path, span start/end, evidence kind and route order
    for sites. Retain the witness associated with the winning tier. Deduplicate before enqueue
    and stop cycles. A runnable endpoint can also be expanded inside the depth bound so another
    test referring to it is reachable. Default `name_only` evidence admits a terminal test at
    distance 1 and never expands that edge. The opt-in admits name-only edges at every level,
    and later edges cannot strengthen the path. A name-only edge uses compatible known
    placements in the same crate or a documented resolver route to the package library. An
    unknown or incompatible pairing contributes an unresolved impact and never bridges two
    mounted helper states. Ordinary `--include name-only` changes only the presentation of
    ordinary rows.
16. For test attribution only, keep an ordinary owner where one exists. For ownerless sites, use
    the captured AST and declaration spans to find the innermost already modeled callable whose
    body contains the site in the same syntax region. A block-scoped callable that has no
    independent package target maps to its nearest modeled callable ancestor only when syntax
    proves containment. Treat an ownerless site inside a `use_declaration` as import evidence
    and skip fallback there. `Occurrence::import_span` on a reference using an import is
    insufficient to classify the actual site as an import. All remaining ownerless sites select
    recognized tests in their own file and compatible placement, at the site's distance. Keep
    the ownerless witness exactly once per fallback and leave its tier null. File fallback never
    adds a reference hop. Count ownerless sites without a compatible local test, including
    missing placement proof. Use `search.rs::{attribute,owned_by,enclosing_declaration}` and the
    existing captured Rust syntax. Preserve those functions' ordinary attribution.
17. Compute per-change limitations even where a different path selects the test. Deduplicate
    unfollowed name-only helper sites and ownerless sites by `(file, span, kind)` and count
    depth-boundary helpers once per declaration and compatible placement. Count a name-only
    helper site in the policy counter when opt-in is off. With opt-in on, a helper reached at
    the bound contributes to the depth counter instead. Count a boundary helper only when an
    admissible frontier reaches it and the walk leaves it unexpanded, excluding the seed and
    states expanded earlier. Coverage includes a separate count of
    reference sites where placement could not be proved. Use `BlastCoverage::test_search:
    Option<TestSearchCoverage>` for test lookup coverage, populated during any searched symbol
    change. `TestSearchCoverage` contains `limited_files: Vec<LimitedFile>`, `inaccessible:
    Vec<InaccessibleSource>` and `config_limits: Vec<ConfigLimit>`, independent of the existing
    ordinary coverage. Embed that block in JSON Lines' existing per-line report coverage.
    Preserve original ordinary outputs under both test uncertainty settings.
18. Put public report types in `blast_radius/tests_report.rs`, re-exported by
    `blast_radius/mod.rs` and `lib/src/lib.rs`. `SymbolBlast` adds `tests:
    Option<Vec<TestDependent>>` and `test_discovery: TestDiscoveryCoverage`. Change
    `BlastEntry::FileLevel` to `FileLevel(FileBlast)` carrying `change: FileLevelChange` and
    `test_discovery`. `TestDiscoveryCoverage` exposes `status` (`searched`, `skipped`,
    `formatting_only`, `file_level`), `depth: Option<usize>`, `include_name_only_test_paths`,
    `name_only_helper_sites_unfollowed`, `unexpanded_helpers`, `ownerless_sites_without_tests`,
    and `unresolved_placement_sites`. Non-search entries have zero counters. Depth is null and
    the option false for `Skip`; other unavailable entries retain the requested Search settings.
    File-level takes precedence over formatting and skip; formatting takes precedence over skip
    for symbols. Only `searched` has a list, including the empty list. Update all
    `BlastEntry::FileLevel` matches in `cli/src/blast_radius.rs` and library tests
    `blast_radius.rs`, `blast_radius_reads.rs`, `historical_test_files.rs`,
    `resolution_support.rs`. Update `DependentSearch::Search` literals in `cli/src/main.rs` and
    `lib/tests/l1/{blast_radius,blast_radius_reads,historical_test_files,resolution_support,cache_index_repair}.rs`,
    defaulting the extra option to false in existing fixtures.
19. `TestDependent` exposes current `file: PathBuf`, `owner: DependentOwner`, `span: TextSpan`,
    `selection: TestSelection`, `distance: usize`, `tier: Option<Tier>`, `evidence:
    Vec<TestEvidenceStep>` and `placement: TestPlacement`. `TestEvidenceStep` carries file, the
    reported or recovered owner, region span, `EvidenceSite` and dangling flag. Steps run from
    change toward test. A changed test has empty evidence, distance zero and null tier. A
    fallback includes the prefix leading to it and the terminal ownerless site. Represent
    placement as `Placed(RunnerPlacement::Nextest(NextestPlacement))` or `Unplaced { reason,
    nextest: Option<NextestPlacement> }`; unavailable nextest facts in the latter are nullable.
    `NextestPlacement` holds `package`, `target` (kind, name, root, test, harness,
    required_features, proc_macro), `test_name`, `name_match` (`exact` or `prefix`) and
    `filter`. On the wire use `placement: { "state": "placed" | "unplaced", "reason": ...,
    "nextest": ... }`, with `reason: null` for placed and `nextest: null` when there are no
    runner facts. Keep runner-specific facts under their runner key. Place `tests` and
    `test_discovery` beside `dependents` in each symbol entry, and carry null `tests` and
    `file_level` coverage on file-level entries. `change_meta` supplies the same conversion to
    `Envelope` and `JsonLine`, using `portable_relative` for all paths, including evidence,
    route hops, and target roots.
20. Select one result per declaration and placement with precedence `changed_test`,
    `reference_path`, `file_fallback`. A precise path wins over fallback even at a greater
    distance. Known and unresolved placements have distinct keys. Sort by distance, selection in
    that precedence, tier `established`, `resolved`, `name_only`, null, then checkout-relative
    portable file, declaration start/end, target kind in rule 7 order, target name, and runtime
    name. Sort missing target facts last. Break remaining ties by target root and typed reason
    in rule 11 order. `Tier` is already ordered strongest first, and ordinary `search::order`
    uses shortest-first grouping.
21. Construct nextest filters in `rust/placement.rs` as `package(=P) & kind(K) & binary(=B) &
    test(=T)` and replace the test matcher with `test(/^T($|::)/)` for a family. Escape exact
    arguments per nextest's equality grammar, including `\\`, `\/`, `\)`, `\,`, whitespace
    control escapes and leading/trailing whitespace as Unicode escapes. Escape family names as
    regex literals using `regex_syntax::escape`, then escape the `/` delimiter. Reproduce
    rustc's edition-aware identifier printing for module segments and the function,
    NFC-normalizing with the existing Rust name identity support. A reserved identifier such as
    `r#type` stays raw in the runtime name. A redundant `r#ordinary` prints `ordinary`. Use the
    chosen target edition, including `gen` in 2024 and `async`, `await`, `dyn` and `try` from
    2018. Weak keywords keep their usual spelling. Rustc's `item_path` omits the root crate and
    uses `Ident::guess_print_mode`. Compare both kinds of raw identifiers with the real listing.
    [Nextest matcher grammar](https://nexte.st/docs/filtersets/reference/#escape-sequences) ·
    [Rust test
    expansion](https://github.com/rust-lang/rust/blob/main/compiler/rustc_builtin_macros/src/test.rs)
    · [Rust identifier
    printing](https://github.com/rust-lang/rust/blob/main/compiler/rustc_span/src/symbol.rs)
22. Add `IncludeArg::NameOnlyTestPaths` in `cli/src/main.rs`, with the same `--count` and
    `--no-dependents` usage-conflict behavior as `NameOnly`. Keep the default nonzero depth 1
    and the existing change selectors. Render a `tests` section with a linked declaration
    location, selection, distance/tier, witness locations, target and selector or typed
    unresolved reason. Give searched empty and unavailable states distinct text. Print nonzero
    limits and the discovery mode alongside the list; keep the ordinary dependent rows and
    existing summary. Use `Renderer`, `Prose` and `UnorderedList`, neutralizing all source
    strings. A path or filter is data in all formats. `BlastFormat::Count` continues to write
    only the entry count.
23. Verify selectors with a single bounded nextest listing of the fixture in Phase 2 and L1
    tests using the parsed expression from `nextest-filtering = "=0.21.3"` as a dev dependency.
    That version is the parser shipped by the installed nextest 0.9.140 and exposes
    `ParsedExpr::parse` and `NameMatcher::is_match`; evaluate the four parsed predicate matchers
    against all frozen listing rows. Add `regex-syntax = "0.8"` as the only new direct runtime
    dependency. Document both dependencies in `tree-hugger/docs/dependencies.md` and
    `docs/dependencies.md`. Use the root `Cargo.lock`, which Cargo selects for all current
    workspace members. The tracked `tree-hugger/Cargo.lock` belongs to the old standalone layout
    and is unused by the current area recipes. [Nextest parser
    source](https://github.com/nextest-rs/nextest/blob/cargo-nextest-0.9.140/nextest-filtering/src/parsing.rs)

### Wave 1 — Independent source and manifest changes

- [x] Extract test flags
  - Implement rules 3–4 and the symbol/cache changes of rule 6 in extraction, capability
    projection and storage. Use the layer that builds the `VisibilityFacet`, so the result
    reaches both the selective and complete APIs.
  - Extend `lib/tests/l1/symbols_flags.rs` with module-level ordinary, ignored, Tokio argument,
    nested and compound `cfg_attr`, `rstest` and qualified `rstest` examples. Include a cfg-test
    helper, a method, a nested function and locally nested module, a fixture, serial/tracing
    decorators and a lookalike macropath. Verify exact flags from a Flags query and false in a
    projection without Flags. Exercise a non-Rust control.
  - Update `cli/tests/symbols/cache_upgrade.rs` for an obsolete key with schema 5.3 and the
    preceding extractor revision, using the existing `OldKey::ComputedSchema` mechanism. Assert
    cold recomputation, a new hit and equality with disabled cache. Prove refusal of the
    previous section wire and successful refill. Refresh the schema assertions and intentional
    goldens in `cli/tests/symbols/{report,reports,refs,wiring,golden}.rs` and
    `cli/tests/fixtures/golden/` for the global symbol-shape change. Verify that only the
    expected schema, flag and provenance fields changed.
- [x] Read target metadata
  - Implement rules 7–9 in `lib/src/package/manifest.rs` and its existing callers. Reuse the
    strict TOML path, `locate_toml` and `child` so `/bin/0/required-features/1` and comparable
    pointers are located.
  - Extend the declared matrix and generated cases in `lib/tests/l1/manifest_loaders.rs`. Build
    one real, usable control fixture for new fields, apply one edit per row, and assert success
    or the exact error pointer through `load_cargo_manifest`. Reuse the existing Boolean and
    document-shape rows. Phase 4 owns the CLI error wiring case.

### Integration

- [x] Define report types
  - Add `blast_radius/tests_report.rs` with the types in rules 18–19 so placement and traversal
    share one contract. Wire the public re-exports and add the two dependencies from rule 23 to
    `lib/Cargo.toml`, updating the root lockfile and dependency docs together. Phase 3 wires the
    new fields into `blast_radius` and its callers.
- [x] Verify source contracts
  - From `tree-hugger/`, run separate `just test-slice` invocations selecting
    `test(/^symbols_flags::/) | test(/^manifest_loaders::/) | test(/^symbols_cache::.*wire/)`,
    then `binary(symbols) & test(/^cache_upgrade::/)`, then `binary(symbols) &
    (test(/^golden::/) | test(/^report::/) | test(/^reports::/) | test(/^wiring::/) |
    test(=refs::the_json_envelope_is_versioned_and_ends_with_errors))`. Keep the runs serial on
    the host, and prove an actual cache hit and disabled/cold equality. Finish with strict
    loaders and versioned source flags usable independently of the walk.

## Phase 2 — Cargo placements and nextest oracle

### Wave 2 — Graph implementation and fixture capture

- [x] Model module placements
  - Implement rules 10–12 and 21 at the resolver boundary in
    `package/references/{resolver.rs,rust.rs,rust/crates.rs,rust/placement.rs,rust/members.rs}`
    and the placement-aware resolver tests. Continue working from `PackageInventory` and
    `PackageConfig` captured data. Use its existing manifest and Rust syntax, including pinned
    base data for removed origins. Keep root selection and ordinary Rust reference semantics
    independently testable.
  - Cover explicit/custom library, bin and integration paths, automatic discovery off, inferred
    `tests/<name>/main.rs`, example, bench and proc-macro roots, a bin and lib of the same name,
    multiple targets with one root file, and shared source mounted at multiple module paths in
    one target. Test literal and conditional `#[path]`, competing and recursive routes, budget
    exhaustion, an unreachable file, macro-generated modules, and cfg-only paths. Assert known
    placements coexist with unresolved ones. Cover test-disabled, required-feature and
    custom-harness settings and the build-script exclusion.
  - Use target identity on contextual reference facts in fixtures that mount the same helper in
    two targets. A binding in target A and a helper user in target B must never form a proven
    path. Include the positive case of a distinctly resolved library dependency from an
    integration root to prove that valid cross-target evidence still works.
- [x] Freeze nextest listing
  - Place the small standalone workspace under `lib/tests/fixtures/runnable_nextest/`. Use
    package `hug-selector-fixture`, library name `fixture_lib`, a binary of the same name, and
    `[[test]] name = "l1"` whose `tests/suite/main.rs` declares `checks`. Set edition 2024 and
    `autotests = false`, use `rstest = "=0.25.0"` as a fixture dev dependency, and include an
    ordinary test, an ignored test, a nonparameterized `rstest`, expanded cases for
    `checks::parses`, the neighboring `checks::parses_more`, and raw module and function names.
    Put any library references to dev-only macros under `#[cfg(test)]`. Assert source and
    runtime names for both reserved and unnecessary raw spelling. Generate the fixture lock with
    `cargo generate-lockfile --manifest-path <temp>/Cargo.toml` in a scratch copy and save it
    beside the fixture for reproducibility.
  - Copy the fixture to a temp directory and run one maintainer `cargo nextest list
    --manifest-path <temp>/Cargo.toml --target-dir <temp>/target --locked --all-targets
    --message-format json` on the implementation host, with a supervising 180-second timeout and
    closed stdin. Normalize its listing into `listing.json` alongside the fixture, preserving
    suite package names, kinds, binary names, test names and ignored flags while stripping
    absolute paths and host artifacts. Sort the normalized rows by package, kind, binary and
    test name. Record the nextest version and invocation in the implementation log. Treat
    capture errors as failed fixture verification and fix the command, environment, or fixture
    before recording a successful observation.
  - Include the frozen file with `include_str!` in `lib/tests/l1/runnable_nextest.rs`,
    registered in the L1 binary after the wave. Use actual parsed `NameMatcher`s over its rows.
    Assert exact family boundaries and kind discrimination for the duplicate lib/bin name, and
    share this evaluator with the public report fixture in Phase 3. The placement task owns
    serializer escaping tests, including synthetic exact and family names with filter or regex
    delimiters.

### Integration

- [x] Verify target contracts
  - Register the fixture module and integrate the graph and listing work. Put graph placement
    unit cases under `package::references::rust::placement::tests`. Verify canonical
    crate-root selections and typed limitations with targeted L1 tests and the existing
    `resolution_rust` and `resolution_rust_self_types` tests. Use the existing expected ordinary
    dependent and incoming `refs` evidence as the baseline on shared-module, removed-declaration
    and damaged-source fixtures. Prove that the nextest fixture data and parser checks
    discriminate the package, kind, target and test name. The full public discovery pipeline
    consumes this oracle in Phase 3.

## Phase 3 — Test discovery in the library

- [x] Share reference search
  - Implement rules 12–17 in `package/references/{mod.rs,search.rs,test_walk.rs}`. Feed
    potential test endpoints and helper states from the candidate index that already serves
    ordinary dependents. Reuse search results per invocation, including duplicate helpers
    reached from distinct first seeds and at different levels. Keep ordinary aggregation,
    presentation, and coverage insulated from test-only inputs.
  - Implement test-only site attribution, owner flags and pinned-base evidence without losing
    the ordinary owner. Add source-independent work-counter assertions with the project's
    `WorkCounters`: adding multiple original seeds that meet a common helper may add distinct
    incoming sites, but searches that helper once. Verify `Skip` never runs placement, model
    Flags, or traversal, using `blast_radius_reads.rs`'s capture accounting.
- [x] Expose test results
  - Wire the Phase 1 report types into `blast_radius/mod.rs` and implement the state mapping and
    ordering in rules 18–20. Align each walked result by seed index, retaining the selected
    current or pinned-base declaration identity. Expose unplaced candidates and limits without
    changing `ChangeRequestError` or ordinary dependency classification.
  - Add `lib/tests/l1/blast_radius_tests.rs`, registered in `lib/tests/l1/main.rs`, using
    `resolution_support::Repo` and a test-owned cache. Exercise the full `blast_radius` public
    API, including the Phase 2 frozen listing against emitted selectors. Use a same-package
    library-to-integration route and an incompatible shared-file route. Include a
    feature/platform-gated definite path alongside an unresolved placement and assert both
    appear.
- [x] Verify graph cases
  - Pin depths 1 and 2, a helper with two tests, shared helper reuse, cycles, duplicate
    references and equally short paths with different weakest tiers. Use a longer precise route
    and a shorter fallback for one test and assert the precise result survives. Include a
    changed self-test at zero distance, a removed test that never selects itself, and a removed
    non-test followed through a dangling base origin and current helpers. Assert deterministic
    witnesses, including the tier and location of each retained edge.
  - Cover name-only direct tests, opt-in helper traversal, later proof retaining the weak tier,
    no default uncertain traversal, the five-file threshold independent of discovery, and
    byte-equivalent ordinary dependent rows and limits between both test settings. Cover a
    closure in a test, a closure in a helper, ownerless use evidence, genuine file fallback and
    ownerless impact with no file test. Assert depth-boundary, unfollowed-site and no-local-test
    counts independently, including a change with both a selector and a limit. Verify
    recovered/inaccessible sources and unknown placement are visible without fatal errors.
  - Verify searched empty versus formatting, file-level and skipped discovery. Exercise a file
    or declaration selector that excludes the reached test from the changed entries but still
    finds it in the package. Compare complete public results across disabled, cold, warm,
    narrowed and widened cache runs, prove warm hits and prove that manifest-only placement
    changes recompute selectors without invalidating unchanged source analysis. Run focused
    slices for `blast_radius_tests`, `blast_radius_reads`, and the prerequisite's reference
    regressions.

## Phase 4 — CLI and documentation

### Wave 3 — Output wiring and caller documentation

- [x] Render test reports
  - Implement rules 18–22 in `cli/src/{main.rs,blast_radius.rs}`. Use the same per-change
    encoder for JSON and JSON Lines and keep coverage for test-only extra work in the report
    envelope. Include relative paths for every nested evidence and target. Add a help assertion
    for the new include value. Update `cli/tests/changed/blast_radius.rs` and its existing
    `Repo` fixture (`cli/tests/changed/main.rs`) to compare listing facts and JSON/JSON Lines
    per-entry equivalence.
    Include all three selection kinds, unplaced rows, coverage limits, separate include modes,
    skipped/null and searched/empty, and count and existing exit behavior. Verify the located
    malformed-manifest CLI case from rule 9. Run with an isolated `TREE_HUGGER_DB` and control
    cache/worker parity using the existing fixture helpers.
  - Extend `cli/tests/level2_declarations.rs::check_blast_radius` with a small Rust scratch
    package. Capture linked role/locations, styling, limited-width wrapping, and the unplaced
    reason in the existing tmux, WezTerm and Kitty backend cases. Use `run_scoped`,
    `require_level!` and the existing `shared_or_spawn` background broker and
    `cli/tests/support/terminal_report.rs` capture helper. Use no newly focused panes or GUI
    windows.
- [x] Document test discovery
  - Update `docs/{blast-radius,cli,library,symbol-records}.md`,
    `docs/symbol-records/versions.md`,
    `docs/symbol-kinds-and-visibility/documentation-flags-and-metrics.md` and the wire version
    passages in `docs/cache-design/{entry-format,robustness}.md`. Update schema examples and
    record snippets where the generated versions or the owner shape appear. Give runnable macro,
    gating, target-default, depth, ambiguity, fallback, and skipped-versus-empty examples.
    Explain how to compare the filter against the intended nextest listing and report zero
    matches as unresolved. Include a small Mermaid diagram of the reference and helper traversal
    in `docs/blast-radius.md`.
  - Update `tree-hugger/{README.md,cli/README.md,lib/README.md}` where they summarize blast
    radius, and the repo skill entry, `cli-architecture.md`, `extraction.md`, `cache.md` and
    `testing.md` under `.claude/skills/tree-hugger/`. Keep the complete usage examples in the
    canonical docs. Use the contracts in Phase 1 as the shared input while the CLI task runs.
    After the wave, reconcile the docs and help with the integrated CLI output.

## Phase 5 — Integrated verification

- [x] Verify release contracts
  - From `tree-hugger/`, run `just test --no-fail-fast`, `just lint`, and `just test-l2` using
    background visibility. Record which terminal backends ran using the harness results. Record
    actual host evidence. Additional platform evidence follows the existing CI schedule. Keep
    fixture source paths native in the library, portable in reports, and use runtime path
    resolution for archived nextest fixtures on Linux, macOS, native Windows and WSL2. Follow
    the repository `os` and `rust-testing` skills when diagnosing a platform-specific failure.
    Make no CI workflow or scope changes.
  - Recheck the manifest matrix through public results, including the neighboring field and
    document shapes, and scan the changed loader validation for `#[serde(default)]`, `Option<T>`
    conflating absent and null, `filter_map` discarding bad elements, `.ok()` swallowing parse
    failure, and `unwrap_or_default()` hiding invalid shapes. Existing fallback defaults must
    act on validated absence only.
  - Verify JSON and JSON Lines report version 2, symbol schema 5.4, selector parity with the
    immutable nextest listing, and no host-absolute paths in new serialized facts. Compare count
    and ordinary dependents with the post-prerequisite baseline after omitting the intentional
    version/owner additions. Confirm both new owner Booleans are present, only source-derived
    recognition is stored, and old-wire and old-extractor fixtures miss and refill. Check `git
    diff --check` and review changes to comments and examples at every changed public contract.
- [x] Record implementation evidence
  - Write the commands, measured work counters, fixture provenance, actual platform/backend
    results and final checks in `./implementation-log.md`. Include representative plain and JSON
    results for a placed family and an unplaced test, plus any spec departure with the behavior
    actually implemented. Complete the plan checkboxes after verification. Leave the feature
    active and ready for review after the last phase.