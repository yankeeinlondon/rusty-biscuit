---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/fixes/2026-12-05-built-in-schema-registration/spec.md"
plan: "darkmatter/fixes/2026-12-05-built-in-schema-registration/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
source_files_during_phase_1:
  - darkmatter/lib/src/config/widening.rs
  - darkmatter/lib/tests/l1/main.rs
  - darkmatter/lib/tests/l1/registration_baseline.rs
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
  - darkmatter
  - simplified-schema
  - claudine
message-to-agent: |-
  The sources now live in `darkmatter/registration/`; `darkmatter/schemas/` holds only the event-template trigger.

  - `finished_action`, `finished_routine`, and `err` are in `registration/partials/{user-event,error}.yaml`. `registration/err.yaml` is only the namespace that extends `err`.
  - After editing a source, run root `just shipped-schemas` (about 1.5 minutes). Increment the preparation revision when Phase 4 changes the payload's meaning; Phase 3 did not.
  - `DARKMATTER_CATALOG_PATH`, `CURRENT_BASE_PATH`, and `current_base_position` are gone. Read `GlobalDeclaration::provenance()`.
  - `tests/fixtures/aggregate_catalog.yaml` is the old one-file catalog, kept for the reader tests. `global_catalog.rs` compares what it resolves to with the built-in globals, through the real partials, so a Phase 4 change to `err` reaches both sides.
  - Hover on a built-in global now ends with "Declared in `<file>`."; hover goldens in `dmls/tests/fixtures/response_contracts/` show it. Adding `err` members will likely move `a3_fault_item_hovers.json` again.
  - `dmls/tests/l1/built_in_definitions.rs` finds keys in the real partials by text, so moving lines is safe; renaming `err.code` is not.
  - Only `err.json` among the Phase 1 goldens may change, with DARKMATTER_BLESS_REGISTRATION_BASELINE=1.
  - `scripts/ci/test_affected_scope.py` takes about 14 minutes; run the one test class you need. `just test-slice` refuses `--no-fail-fast`.
decisions-for-review:
  - |-
    The definition-free baseline was not switched to the `fm` namespace in Phase 2.
    The plan's Built-in assembly task says to derive it from there. The namespace files do not exist until Phase 3, so Phase 2 adds `inline_baseline`, proves it equals the published baseline, and leaves production on the aggregate catalog.
    Alternative: compile the fixture texts in now. That would keep two copies of the content for one phase. Reversing costs nothing once Phase 3 lands.
  - |-
    An error inside an imported library names that library's file, not the namespace file that imported it.
    The plan asks for file, field, reason, and position without saying which file. The author has to edit the library, so the position points there; the cost is that the namespace that reached it is not named.
    Reversing means changing `Namespace::refused` in `builtin_namespaces.rs` and its tests.
  - |-
    Go-to-definition of `fm.<key>` goes to the document's own key first, and nowhere when the document's schema retypes that key.
    The plan only says an inherited `fm` member reaches the library. Linking to the library in those two cases would show a declaration that does not apply.
    Reversing means removing the `document_root()` branch of `built_in_global_definition` in `dmls/src/providers/dsl.rs`.
  - |-
    Hover names the declaring file for every built-in global and member, in a matching checkout or not.
    The spec asks for embedded provenance outside a matching checkout. Hover does not check the checkout, so it says the same thing everywhere; the cost is one more line per hover. `current` members already did this.
    Reversing means removing the `declared_in` calls in `dmls/src/overlay/expressions.rs` and two pinned expectations.
  - |-
    `recursive_schema_golden/manifest.yaml` keeps the old paths.
    They name frozen fixture copies and where each was taken from, so the checkpoint's `rg` still lists them, beside two deliberate uses of the old identity in `shipped_artifacts.rs`.
source_files_during_phase_2:
  - claudine/lib/generated/shipped.json
  - claudine/lib/src/composition/schema/shipped.rs
  - darkmatter/lib/generated/shipped.json
  - darkmatter/lib/src/config/registration.rs
  - darkmatter/lib/src/config/registration/locate.rs
  - darkmatter/lib/src/config/registration/namespaces.rs
  - darkmatter/lib/src/markdown/schemas/builtin_namespaces.rs
  - darkmatter/lib/src/markdown/schemas/catalog.rs
  - darkmatter/lib/src/markdown/schemas/mod.rs
  - darkmatter/lib/src/markdown/schemas/shipped.rs
  - darkmatter/lib/tests/l1/builtin_namespaces.rs
  - darkmatter/lib/tests/l1/global_catalog.rs
  - darkmatter/lib/tests/l1/main.rs
  - darkmatter/lib/tests/l1/shipped_artifacts.rs
  - simplified-schema/lib/src/lib.rs
  - simplified-schema/lib/src/resolve.rs
  - simplified-schema/lib/src/simplified/mod.rs
  - simplified-schema/lib/src/simplified/standalone.rs
  - simplified-schema/lib/src/simplified/types.rs
  - simplified-schema/lib/src/yaml_documents/semantic.rs
  - simplified-schema/lib/tests/l1/embedded_namespaces.rs
  - simplified-schema/lib/tests/l1/main.rs
docs_updated_during_phase_2:
  - simplified-schema/docs/topics/language/schema-documents.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
  - .claude/skills/simplified-schema/schema-documents.md
source_files_during_phase_3:
  - .github/ci/permission-inputs.json
  - claudine/lib/generated/shipped.json
  - claudine/lib/tests/l1/shipped_artifacts.rs
  - claudine/registration/action.yaml
  - darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
  - darkmatter/cli/tests/l1/schema_validate_yaml.rs
  - darkmatter/dmls/src/overlay/expressions.rs
  - darkmatter/dmls/src/overlay/mod.rs
  - darkmatter/dmls/src/providers/dsl.rs
  - darkmatter/dmls/src/providers/frontmatter.rs
  - darkmatter/dmls/tests/fixtures/response_contracts/a3_fault_item_hovers.json
  - darkmatter/dmls/tests/l1/built_in_definitions.rs
  - darkmatter/dmls/tests/l1/config_contracts.rs
  - darkmatter/dmls/tests/l1/content_policy_baseline.rs
  - darkmatter/dmls/tests/l1/current_members.rs
  - darkmatter/dmls/tests/l1/lsp_session.rs
  - darkmatter/dmls/tests/l1/main.rs
  - darkmatter/dmls/tests/l1/user_event_templates.rs
  - darkmatter/dmls/tests/l1/yaml_document_catalog_editor.rs
  - darkmatter/dmls/tests/l1/yaml_document_editor.rs
  - darkmatter/justfile
  - darkmatter/lib/benches/fixtures/claudine-schemas/action.yaml
  - darkmatter/lib/examples/expression_doc_generator.rs
  - darkmatter/lib/examples/lifecycle_schema_generator.rs
  - darkmatter/lib/examples/user_event_catalog.rs
  - darkmatter/lib/generated/shipped.json
  - darkmatter/lib/src/config/registration/manifest.rs
  - darkmatter/lib/src/config/schema.rs
  - darkmatter/lib/src/config/widening.rs
  - darkmatter/lib/src/effects/types.rs
  - darkmatter/lib/src/lib.rs
  - darkmatter/lib/src/lifecycle/schema_projection.rs
  - darkmatter/lib/src/markdown/cleanup/rules.rs
  - darkmatter/lib/src/markdown/compose/context/catalog.rs
  - darkmatter/lib/src/markdown/compose/expression/catalog/mod.rs
  - darkmatter/lib/src/markdown/compose/expression/catalog/tests.rs
  - darkmatter/lib/src/markdown/schemas/builtin_namespaces.rs
  - darkmatter/lib/src/markdown/schemas/catalog.rs
  - darkmatter/lib/src/markdown/schemas/embedded.rs
  - darkmatter/lib/src/markdown/schemas/mod.rs
  - darkmatter/lib/src/markdown/schemas/resolve.rs
  - darkmatter/lib/src/markdown/schemas/shipped.rs
  - darkmatter/lib/src/markdown/schemas/tests/baseline_grammar.rs
  - darkmatter/lib/src/markdown/schemas/tests/embedded_sources.rs
  - darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs
  - darkmatter/lib/src/user_events/classification.rs
  - darkmatter/lib/tests/content_policy_fixtures/mod.rs
  - darkmatter/lib/tests/fixtures/aggregate_catalog.yaml
  - darkmatter/lib/tests/l1/base_schema_end_to_end.rs
  - darkmatter/lib/tests/l1/builtin_namespaces.rs
  - darkmatter/lib/tests/l1/callable_catalog_validation.rs
  - darkmatter/lib/tests/l1/config_widening.rs
  - darkmatter/lib/tests/l1/content_policy_disk_baseline.rs
  - darkmatter/lib/tests/l1/content_policy_embedded_baseline.rs
  - darkmatter/lib/tests/l1/global_catalog.rs
  - darkmatter/lib/tests/l1/host_functions.rs
  - darkmatter/lib/tests/l1/host_registration_companions.rs
  - darkmatter/lib/tests/l1/lifecycle_schema_generation.rs
  - darkmatter/lib/tests/l1/meta_schema_phase1.rs
  - darkmatter/lib/tests/l1/meta_schema_phase5.rs
  - darkmatter/lib/tests/l1/meta_schema_phase6.rs
  - darkmatter/lib/tests/l1/recent_commits_shared_type.rs
  - darkmatter/lib/tests/l1/schema_enhancements_matrix/envelope.rs
  - darkmatter/lib/tests/l1/shipped_artifacts.rs
  - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
  - darkmatter/lib/tests/l1/user_event_authoring.rs
  - darkmatter/lib/tests/l1/user_event_catalog.rs
  - darkmatter/lib/tests/l1/user_event_records.rs
  - darkmatter/lib/tests/l1/yaml_document_selection.rs
  - darkmatter/lib/tests/l1/yaml_kind_registry.rs
  - darkmatter/registration/ctx.yaml
  - darkmatter/registration/current.yaml
  - darkmatter/registration/darkmatter-config.yaml
  - darkmatter/registration/darkmatter-host.yaml
  - darkmatter/registration/env.yaml
  - darkmatter/registration/err.yaml
  - darkmatter/registration/fm.yaml
  - darkmatter/registration/list.yaml
  - darkmatter/registration/partials/classification.yaml
  - darkmatter/registration/partials/context-variables.yaml
  - darkmatter/registration/partials/error.yaml
  - darkmatter/registration/partials/fm.yaml
  - darkmatter/registration/partials/function-examples/as_line_separated.yaml
  - darkmatter/registration/partials/function-examples/as_ordered_list.yaml
  - darkmatter/registration/partials/function-examples/as_tsv.yaml
  - darkmatter/registration/partials/function-examples/as_unordered_list.yaml
  - darkmatter/registration/partials/functions.yaml
  - darkmatter/registration/partials/lifecycle.yaml
  - darkmatter/registration/partials/md-lifecycle.yaml
  - darkmatter/registration/partials/mutations.yaml
  - darkmatter/registration/partials/style.yaml
  - darkmatter/registration/partials/timing.yaml
  - darkmatter/registration/partials/user-event-template.yaml
  - darkmatter/registration/partials/user-event.yaml
  - darkmatter/registration/timing.yaml
  - darkmatter/schemas/darkmatter-config.yaml
  - darkmatter/schemas/darkmatter-host.yaml
  - darkmatter/schemas/darkmatter.yaml
  - darkmatter/schemas/list.yaml
  - darkmatter/schemas/partials/classification.yaml
  - darkmatter/schemas/partials/context-variables.yaml
  - darkmatter/schemas/partials/error.yaml
  - darkmatter/schemas/partials/fm.yaml
  - darkmatter/schemas/partials/function-examples/as_line_separated.yaml
  - darkmatter/schemas/partials/function-examples/as_ordered_list.yaml
  - darkmatter/schemas/partials/function-examples/as_tsv.yaml
  - darkmatter/schemas/partials/function-examples/as_unordered_list.yaml
  - darkmatter/schemas/partials/functions.yaml
  - darkmatter/schemas/partials/lifecycle.yaml
  - darkmatter/schemas/partials/md-lifecycle.yaml
  - darkmatter/schemas/partials/mutations.yaml
  - darkmatter/schemas/partials/style.yaml
  - darkmatter/schemas/partials/timing.yaml
  - darkmatter/schemas/partials/user-event-template.yaml
  - darkmatter/schemas/partials/user-event.yaml
  - darkmatter/schemas/user-event-template.trigger.yaml
  - prompts/_add/add-context-variables.md
  - prompts/_add/add-expressions.md
  - scripts/ci/test_affected_scope.py
  - scripts/ci/test_permission_scope.py
  - simplified-schema/lib/src/embedded.rs
  - simplified-schema/lib/src/resolve.rs
  - simplified-schema/lib/src/simplified/source.rs
  - simplified-schema/lib/tests/l1/scanner_corpus.rs
  - simplified-schema/lib/tests/l1/shipped_artifacts.rs
  - simplified-schema/lib/tests/l1/shipped_corpus.rs
docs_updated_during_phase_3:
  - darkmatter/docs/functions/load-data.md
  - darkmatter/docs/functions/try.md
  - darkmatter/docs/schemas/darkmatter-schema.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
---

# Implementation Log for 2026-12-05-built-in-schema-registration (6 phases)

## Phase 1

### Dependency gate (R1): passes

| Check | Result |
| --- | --- |
| `spec.md` of `2026-12-05-event-templates-own-their-messages` (in `darkmatter/fixes/`) | `implemented: true` |
| `rg LEGACY_DETAIL_USAGE darkmatter/lib/src/` | no match (exit 1) |
| Producer contract index | `PRODUCER_CONTRACTS` in `darkmatter/lib/src/user_events/producer_contracts.rs` |
| Templates | all 158 `darkmatter/user-events/**/event.md` files name `detail` in their frontmatter |

### Baseline goldens

No production code changed. The goldens are under
`darkmatter/lib/tests/fixtures/registration_baseline/`, and no golden may name
a source path: the test fails if one does.

| Behavior a move must preserve | Test |
| --- | --- |
| Catalog order of the six globals | `registration_baseline::the_catalog_declares_the_goldens_globals_in_order` |
| Document baseline, lowered with shared types and definition-free (defaults included) | `registration_baseline::the_document_baseline_is_unchanged` |
| Each global's name, description, lowered definition, and availability in every `md` event | `registration_baseline::the_{fm,ctx,current,env,err,timing}_global_is_unchanged` |
| 30 frontmatter verdicts with their problems and applied defaults, and 7 verdicts for arbitrary `env` values | `registration_baseline::the_validation_verdicts_are_unchanged` |
| The four default permission probes | `config::widening::tests::the_shipped_permission_defaults_are_unchanged` |

- Tier and fidelity: all L1, in-process through the public API. The permission
  test is a unit test because the probe is private.
- The permission golden was extracted from
  `git show HEAD:darkmatter/schemas/darkmatter-config.yaml` by a separate
  script, not copied from the code under test.
- The expanded `fm` lowering is 2 MB, so it is pinned by length and BLAKE3
  digest; the shared form is stored in full.
- Globals are lowered with their acyclic types expanded, so those goldens do
  not pin which types the resolver stores.
- Negative control: changing one type in `timing.json` failed its test at the
  changed line; the file was then restored.
- The input robustness matrix does not apply: this phase reads no new format.

### Verification (Linux)

- Bracket 1: `just test-slice` over the new tests plus the
  `context_construction_guard` and `test_layout` guards: 18 passed.
- Bracket 2: `just test --no-fail-fast` in `darkmatter/`: 20555 passed, 10
  skipped by the tier filter, none slow. `just lint` passes.
  `just check-tier-coverage darkmatter`: no stranded test.
- Bracket 3: skipped. Only test code and fixtures were added, so nothing a
  dependent package can observe changed.
- Cross-OS: no OS-specific, path, or process code changed, so the check is
  left to the final phase.
- The test and lint runs included the uncommitted work of
  `2026-12-04-dmls-perf-part2` that was already in the tree.

## Phase 2

The built-in globals can now be assembled from one namespace file each, and
each declaration records where it is authored. Production still reads the
aggregate `darkmatter.yaml`; Phase 3 switches it when the files move.

### What landed

- **Embedded namespaces** (`simplified-schema`):
  `prepare_embedded_namespace_document` and
  `parse_namespace_schema_document_with_mode`. The whole private `types` table
  is lowered, used or not.
- **Open object**: `check_kind` accepts an empty, unconstrained object for
  `OpenObject` only.
- **Built-in assembly**: `markdown/schemas/builtin_namespaces.rs`, reached
  through `GlobalCatalog::from_namespace_sources`.
- **Provenance**: `GlobalProvenance` and `MemberOrigin` on the declaration and
  its record. Darkmatter's preparation revision is 8 and Claudine's is 10; both
  artifacts are regenerated.

### Requirement to test

All are L1, in-process through the public API, except the one unit test named.

| Requirement | Test |
| --- | --- |
| R4: `$extends` into an embedded partial; `Sharing` honored | `embedded_namespaces::{a_namespace_composes_from_an_embedded_library, sharing_decides_whether_a_structured_member_is_stored}` |
| R4: an unused type that is unknown or unresolvable | `embedded_namespaces::an_unused_type_that_does_not_resolve_is_refused` |
| R4: uncached mode reads no artifact; no disk access | `embedded_namespaces::{uncached_preparation_reads_no_shipped_artifact, nothing_outside_the_supplied_documents_is_read}` |
| R5: same globals and order as the aggregate catalog | `builtin_namespaces::the_namespace_files_declare_the_aggregate_catalogs_globals` |
| R5: the `fm` namespace is the document baseline | `builtin_namespaces::the_fm_namespace_is_the_document_baseline` |
| R5: definition-free baseline | unit test `markdown::schemas::builtin_namespaces::tests::the_fm_namespace_resolves_inline_to_the_published_baseline` |
| R5: missing, duplicate, unknown name; `extend`; `current` differs from `ctx` | `builtin_namespaces::{a_missing_or_unexpected_file_is_refused, an_extension_is_refused_and_an_ordinary_declaration_loads, a_current_that_differs_from_ctx_is_refused}` |
| R6: empty open `env`, closed empty `env`, empty named root | `builtin_namespaces::{an_empty_env_is_an_open_object_naming_no_member, an_empty_root_other_than_env_is_refused}` |
| R7: every global and member located at its key | `builtin_namespaces::{every_global_and_member_is_located_where_it_is_authored, a_member_written_in_the_namespace_is_located_in_it}` |
| R7: record round trip; null for other catalogs | `builtin_namespaces::provenance_round_trips_through_a_record` |
| Loader A: document, `kind`, `namespace`, `extend`, `description`, `$schema`, unknown key, `types` | the remaining `builtin_namespaces::a*_refused`, `*_verdict`, and `*_loads` tests |
| Loader C: provenance absent, wrong type, unknown member, bad member position; null and valid load | `shipped_artifacts::{an_absent_provenance, a_provenance_of_the_wrong_type, an_unknown_provenance_member, a_member_position_of_the_wrong_type, a_recorded_position_is_served_and_a_null_one_is_none}` |

Four mutations of the new code (ignore a closed `env`, skip the duplicate
check, accept `extend: true`, misname a failing `types`) each failed exactly
the test that covers them; they were reverted.

### Verification (Linux)

| Gate | Result |
| --- | --- |
| Bracket 1: `hug blast-radius` per package | 63, 324, and 3 dependents listed; over the limit for Darkmatter, so only the changed tests were sliced (174 passed) and bracket 2 followed |
| Bracket 2: `just test --no-fail-fast` | `simplified-schema` 2819 + 2341, `darkmatter` (lib, CLI, DMLS, Zed CLI) 20578, `claudine` 17839: all passed |
| `just lint` in all three areas | passes; `simplified-schema` first failed on `result_large_err` in the new test file, fixed by boxing the error in its helpers and rerun |
| `just shipped-schemas --check` in all three areas | passes |
| `just check-tier-coverage` | passes; no stranded test |
| Bracket 3: dependents | the crates that use this seam are Darkmatter's CLI and DMLS and Claudine, all run in full in bracket 2; the other dependents only render Markdown |

The Phase 1 goldens pass unedited. No test took 5 s or more. The change adds
no OS-specific code and handles paths only as virtual strings, so the
cross-OS run is left to the final phase.

### Departures and notes

- `prepare_embedded_namespace_document` builds on `lower_embedded_schema`, not
  on `prepare_embedded_inline_with_types`, which wraps it without a sharing
  parameter.
- Provenance reads the declaring site that composition already records
  (`SchemaShape::composed_member_site`) instead of walking each library's YAML
  again.
- `CatalogErrorReason::WrongKind` is now a struct variant, because two formats
  expect different kinds. `NamespaceDocumentError` gained `UnresolvedTypes`.
- `DARKMATTER_CATALOG_PATH` stays until Phase 3, because the aggregate catalog
  is still read.
- An open object is one with no constraint at all; the plan says "non-closed".
- Smell grep over the diff (sleeps, ignored tests, feature names in comments):
  one `#[allow(clippy::too_many_arguments)]`, matching its neighbors.
- The agent skill and language page for namespace files describe the new
  function; the remaining documentation is Phase 6.

## Phase 3

Darkmatter's shipped sources moved to `darkmatter/registration/`. Six
namespace files replace `darkmatter.yaml`, and the runtime, fallback, and
generation paths all assemble the built-in catalog from them. The Phase 1
goldens pass unedited.

### Requirement to test

| Requirement | Test |
| --- | --- |
| Six namespace files are the built-in catalog, with positions | `builtin_namespaces::the_namespace_files_are_the_built_in_catalog`, `embedded::…::the_namespace_files_cover_every_global_outside_the_import_table` |
| Baseline, globals, and permission defaults unchanged | `registration_baseline::*`, `config::widening::tests::the_shipped_permission_defaults_are_unchanged` |
| The old one-file catalog means the same | `global_catalog::an_aggregate_catalog_loads_from_texts_alone_and_declares_the_built_in_globals` |
| The area's schema root finds the trigger and no registration file | `user_event_authoring::the_package_area_schema_root_holds_the_trigger_and_no_registration_file` |
| `@darkmatter:config`, `:host`, a partial stem, and `kind: list` outside a checkout | `schema_validate_shipped_artifacts::shipped_schemas_resolve_outside_any_checkout` |
| Each namespace file validates | `schema_validate_shipped_artifacts::each_built_in_namespace_file_validates_in_a_checkout` (`md`), `yaml_document_editor::the_built_in_namespace_files_are_valid_namespace_documents` (DMLS) |
| A host may not declare a built-in root | `host_namespaces::a_reserved_or_malformed_namespace_name_is_refused_at_the_name` (existing; names all six) |
| Claudine's `current` extension is admitted | `claudine` `host_catalog::current_is_extended_with_the_two_pid_members` (existing) |
| Generation over a stale or malformed artifact | `shipped_artifacts::the_generator_checks_emits_and_writes` |
| A stale identity is refused, and the fallback equals the artifact | `shipped_artifacts::a_catalog_of_another_identity` |
| Navigation to `ctx`, `current`, `fm`, `err`, `timing`, `env`; CRLF checkout | `built_in_definitions::built_in_globals_define_in_the_files_of_a_matching_checkout` |
| A Claudine `current` member reaches Claudine's file | `built_in_definitions::a_host_member_of_current_defines_in_the_hosts_file_beside_the_built_in_ones` |
| An unrelated file at the same path gets no link | `built_in_definitions::an_unrelated_file_at_the_same_path_is_no_definition` |

### Verification

| Area | `just test` | `just lint` |
| --- | --- | --- |
| `darkmatter` | 20585 passed | pass |
| `claudine` | 17839 passed | pass |
| `simplified-schema` | 2341 + 2819 passed | pass |
| `content-policy` | 177 passed | pass |

`just shipped-schemas --check` passes in all three areas, and
`just user-event-catalog --check` passes. `test_permission_scope.py` (21) and
`test_affected_scope.py` (494) pass.

Cross-OS, because navigation now reads and compares files:

| Package | Windows | WSL2 | macOS |
| --- | --- | --- | --- |
| `darkmatter-lsp` | 2658 | 2664 | 2665 |
| `darkmatter` | 14457 | 14524 | 14525 |
| `darkmatter-cli` | 3352 | 3374 | 3376 |

All passed in the first round.

Slow: the full runs reported 5 slow tests in `darkmatter` and 42 in
`claudine`, all existing, while both suites shared the host. No new test is
slow.

### Departures and notes

- The checkpoint's `rg` also lists `recursive_schema_golden/` (frozen copies
  that record where they came from) and two uses of the old identity in
  `shipped_artifacts.rs` (the value being refused).
- `prompts/_add/add-context-variables.md` named a file that did not exist,
  `darkmatter/docs/schemas/darkmatter.yaml`, so its launch check always
  failed. It now names `context-variables.yaml`.
- `a3_fault_item_hovers.json` changed for the new "Declared in" line.
