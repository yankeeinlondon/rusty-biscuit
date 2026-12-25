---
$schema: feature-review.yaml
ready: false
findings:
  - id: R1-F1
    priority: high
    description: Built-in namespace registration and source relocation are not implemented
    result: fixed
  - id: R1-F2
    priority: high
    description: Public error schemas do not enforce the selected event contract
    result: fixed
  - id: R1-F3
    priority: high
    description: Runtime handler checks omit the event types used by editor checks
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: 2026-12-05T23:27:52+00:00
spec: 2026-12-05-built-in-schema-registration/spec.md
implemented: true
description: A **fix** review of `2026-12-05-built-in-schema-registration/spec.md`
fix: 2026-12-05-built-in-schema-registration/review-1.md
next: 2026-12-05-built-in-schema-registration/review-2.md
implemented-by: claude/opus
repaired-on: "2026-12-11T08:16:18-08:00"
---

# Review 1: built-in schema registration

The fix is **not production ready**. The checkout still contains the aggregate
built-in catalog and the existing error-checking implementation. Both parts of
the specified fix remain incomplete. There are three high-priority findings;
none requires an author decision.

The requested fix directory contained only `spec.md` when review began. Two
independent agents read the spec and searched for its implementation log and
record in parallel; neither found one. There is no implementation decision list,
verification record, or factual statement in those records to correct. The
spec itself says `implemented: false`. This review evaluates the available code,
rather than assuming that an implementation exists elsewhere. Unrelated working
changes were left in place, and the spec was not edited.

## Implementation decisions (informational)

- No implementer decisions, author flags, or deferred work are recorded for this
  fix. Missing records do not constitute a request for a human ruling.
- The author already decided that each selected event template owns its closed
  detail contract, including facts retained for handlers through `detail-usage`.
  Keep that decision; no second declaration of detail types is needed.
- The author already required both parts to follow
  `2026-12-05-event-templates-own-their-messages`. This is required sequencing,
  not an implementer deferral or permission to omit either part.
- The spec supplies safe defaults: six compiled namespace declarations, an empty
  open `env` mapping, the existing passive event type catalog, and shared
  preparation at catalog or host lifetime. Internal organization is an ordinary
  implementation choice.
- Preserve the explicitly excluded changes: no installed `md` host bundle,
  third-party full-schema requirement, saved-diagnostic format change, broader
  guard-proof rules, additional UI tier, or new CI matrix.

## Findings

### R1-F1 — Built-in namespace registration and source relocation are not implemented

**Authority: spec**, acceptance criteria 1–3 and 8–9: “Every built-in source
formerly shipped from `darkmatter/schemas/` is represented in
`darkmatter/registration/`” and “Only the six namespace files supply declarations
for Darkmatter's globals.” The source-layout section also requires deleting the
aggregate source. `darkmatter/registration/` does not exist; the shipped catalog
still comes from `darkmatter/schemas/darkmatter.yaml`.

**Defect class:** the built-in source inventory and its consumers still implement
the old aggregate layout instead of the specified namespace registration.

The sweep followed each source role into its embedded reader, preparation,
artifact identity, and repository consumer. Missing source files were checked
directly; existing readers were inspected. The public catalog positive control
also proves that the old aggregate still prepares and equals the embedded view.
An absent namespace cannot be exercised through a new loading path because that
path has not been implemented.

| Instance | Site and shape checked | Observed result | Required result |
| --- | --- | --- | --- |
| R1-F1.1 | `fm`, `ctx`, `current`, `env`, `err`, and `timing` in the [Darkmatter catalog loader](darkmatter/lib/src/markdown/schemas/catalog.rs) and [embedded table](darkmatter/lib/src/markdown/schemas/embedded.rs) | All six still originate in the aggregate; none has a registration file. | Six namespace sources, shared passive preparation, preserved order and source positions. |
| R1-F1.2 | `env` admission in the [Darkmatter catalog kind check](darkmatter/lib/src/markdown/schemas/catalog.rs) | The source uses primitive `object`; the kind check rejects an empty inline shape before accepting open objects. | Accept `$schema: {}` for `env`, while rejecting empty shapes for roots requiring named members. |
| R1-F1.3 | Embedded libraries: `fm`, `style`, `context-variables`, `classification`, `user-event-template`, `user-event`, `error`, `timing`, `lifecycle`, and `md-lifecycle` | Every virtual path and compile-time include still names `schemas/partials/`. | Move these sources and embedded paths to `registration/partials/`; preserve reserved imports without disk fallback. |
| R1-F1.4 | `config` and `host` aliases and the separately loaded `list` kind in the [Darkmatter embedded table](darkmatter/lib/src/markdown/schemas/embedded.rs) | Still load the three definitions from `schemas/`. | Move the definitions while preserving alias behavior and the list definition's separate role. |
| R1-F1.5 | [Darkmatter expression catalog](darkmatter/lib/src/markdown/compose/expression/catalog/mod.rs), effect catalog, and four file-backed examples (`as_line_separated`, `as_ordered_list`, `as_tsv`, `as_unordered_list`) | Sources remain under `schemas/partials/`; the shipped source inventory still records that layout. | Relocate callable sources and examples without changing their independent loading roles. |
| R1-F1.6 | Generation, runtime acceptance, and fallback in the [Darkmatter shipped artifact module](darkmatter/lib/src/markdown/schemas/shipped.rs) | Catalog identity and preparation still use `DARKMATTER_CATALOG_PATH`, whose value is the aggregate file path. | Use logical identity `darkmatter:globals`, record all six real namespace identities, update preparation revision and dependencies, and regenerate dependent artifacts. |
| R1-F1.7 | [Repository event-template trigger](darkmatter/schemas/user-event-template.trigger.yaml) | Extends `user_event_template@./partials/user-event-template.yaml`. | Keep the matcher and import `user_event_template@darkmatter:user-event-template`. |
| R1-F1.8 | [Permission comparison inputs](.github/ci/permission-inputs.json) | Default schema still points at `darkmatter/schemas/darkmatter-config.yaml`. | Point at the moved source and verify equal resolved defaults using each revision's own layout; retain an unknown base-checker comparison if encountered. |
| R1-F1.9 | Navigation provenance, corpus fixtures, guides, and skills | They still describe or embed the old inventory; there is no moved declaration to navigate to. | Update active references and prove navigation to moved built-ins and the host's `current` extension, including embedded provenance outside a matching checkout. |
| R1-F1.10 | Existing base `ctx`/`current` parity and standalone aggregate API | Positive-control tests pass. | Preserve these working behaviors while changing the built-in loading path; the standalone aggregate API remains supported. |

**Repair:** implement the specified relocation and shared namespace preparation
as one consistent source-inventory change, then update consumers and generated
artifacts. Add the specified namespace admission, provenance, fallback, and
before/after parity tests. A compatibility copy of the aggregate is expressly
excluded by the spec.

### R1-F2 — Public error schemas do not enforce the selected event contract

**Authority: spec**, acceptance criteria 4–7: a record with classification
segments from another code must fail, detail members must follow the selected
closed contract, and “`shell/failed` rejects `exit_code: 1.5`.” The lifecycle
error-fields section also requires strict optional-null handling and a separate
contract for historical cancellation. These requirements are not satisfied by
the current shared error declarations.

**Defect class:** error validation uses broad common field types without the
required correlation between an exact code and its complete record contract.

The [Darkmatter `err` declaration](darkmatter/schemas/partials/error.yaml) still
uses strings for `subtype` and `kind`, an open object for `detail`, and optional
declarations for several always-present classified fields. The
[shared event and cause declarations](darkmatter/schemas/partials/user-event.yaml)
likewise leave classification segments and detail independent. The
[shell failure template](darkmatter/user-events/shell/failed/event.md) declares
`exit_code: number`, so even its stricter selected-template validator accepts a
fractional exit status.

The reproduction used Darkmatter's public `DarkmatterSchemas::validate` with
`user_event(required)@darkmatter:user-event` and
`user_event_cause(required)@darkmatter:user-event`. The positive record was:

```json
{"code":"shell/failed","type":"shell","subtype":"failed","severity":"error","app":"md","at":"2026-12-05T00:00:00Z","title":"Command failed","message":"Command exited.","origin":"environment","disposition":"correctable","trail":[],"related":[],"detail":{"exit_code":1}}
```

Each variant changed one field. Separately, the public prepared catalog selected
the real `shell/failed` template; its own example was cloned and only
`detail.exit_code` changed before calling `validate_facts`.

| Instance | Site and shape tested | Observed result | Required result |
| --- | --- | --- | --- |
| R1-F2.1 | Finished `user_event`: unchanged control; then wrong `subtype`, extra `kind`, fractional `detail.exit_code`, or an undeclared detail member | Control and all four invalid variants accepted. | Control accepted; each invalid variant rejected by the selected code's contract. |
| R1-F2.2 | Immediate `user_event_cause`: same control and four one-field variants | Same incorrect acceptance as the outer event. | Apply the cause's own selected contract and segment rules. |
| R1-F2.3 | Selected shell template: absent, integer, fractional, string, and null `exit_code` | Its unedited example without the field and integer `1` accepted; `1.5` also accepted; string and null rejected. | Keep omission and integer acceptance and the existing refusals; reject fractions. |
| R1-F2.4 | Finished event and immediate cause: omit `app`, or set it to `other` | Both rejected on both surfaces; clean controls. | Preserve required `app` and its finite domain. |
| R1-F2.5 | Finished event and immediate cause: optional `location` omitted versus explicitly null | Both forms accepted. | Omission accepted; explicit null refused unless the event declaration explicitly permits it. Do not change general SimplifiedSchema null semantics. |
| R1-F2.6 | Handler-facing `err` schema | Source inspection: `detail` remains open, `subtype`/`kind` remain strings, and required classified members are not modeled separately from historical records. | Share the selected event contract and the correlated classified envelope with validation and expression checking. |
| R1-F2.7 | Historical `composition.cancelled` and nested `detail.cause` | Source inspection: cancellation still uses the broad `err` detail object; no separate typed cancellation contract is supplied by the shared declarations or event type catalog. | Preserve the producer's public record while typing required `group`, `leg`, and the initiating record, including nested cancellation through shared references. |
| R1-F2.8 | Existing record serialization and template inheritance | L1 tests for segment derivation, facet pairing, immediate-cause depth, common record validation, and child contract preservation pass. | Keep these controls; extend them to active-code selection, strict detail and null checks, and all producer handling facts. |
| R1-F2.9 | Saved diagnostic format and external names-only metadata | Code inspection: the saved snapshot retains string facets and opaque detail; external metadata still has its names-only path. No format migration was found. | Preserve these compatibility boundaries; tighten live built-in contracts without requiring new external metadata or a saved-format change. |

**Repair:** prepare the spec's shared code-to-contract index from the selected
templates and active producer inventory, and use it at live and authoring
validation boundaries. Tighten declarations where producer types establish
integer values. Add the separate cancellation contract and the acceptance tests
for common presence, finite domains, nested detail, inherited templates,
inactive codes, and producer facts. Keep the tolerant stored format intact.

### R1-F3 — Runtime handler checks omit the event types used by editor checks

**Authority: spec**, “Guarded editor and runtime checking” and acceptance
criterion 6: “Composition preflight and DMLS agree on the handler's type errors.”
The spec explicitly identifies the runtime omission and requires carrying the
selected host's prepared contracts into that check. The identified omission is
still present.

**Defect class:** two callers of the shared passive checker provide different
type information, so an invalid handler is rejected in the editor but accepted
by runtime preparation.

In Darkmatter, [the runtime lifecycle checker](darkmatter/lib/src/lifecycle/validate.rs)
passes `None` to its catalog-aware implementation, and the rejection entry point
calls that wrapper. [DMLS handler diagnostics](darkmatter/dmls/src/diagnostics/frontmatter.rs)
instead supply the host's event types. The reproduction parsed a normal `failed`
handler with Darkmatter's public `md_host::parse_lifecycle`, then compared
`lifecycle_call_checks` against `lifecycle_call_checks_with_event_types` using
the selected real `data/malformed` template's detail schema. `keys` requires
an object; the guarded column is numeric.

| Instance | Site and shape tested | Observed result | Required result |
| --- | --- | --- | --- |
| R1-F3.1 | Runtime outer error: guard `err.code == 'data/malformed' && err.detail.data_location.column != null`, then `warn: "{{ keys(err.detail.data_location.column) }}"` | Zero rejection diagnostics. | Reject the object-only call on the guarded numeric field. |
| R1-F3.2 | Runtime cause: guard `err.code == 'lifecycle/failed' && err.cause.code == 'data/malformed' && err.cause.detail.data_location.column != null`, then the corresponding call on `err.cause.detail.data_location.column` | Zero rejection diagnostics. | Independently select the cause's contract and reject the call. |
| R1-F3.3 | Catalog-aware checker used by DMLS: same outer-error handler | One rejection diagnostic; clean control. | Preserve the rejection and make runtime preparation agree. |
| R1-F3.4 | Catalog-aware checker used by DMLS: same cause handler | One rejection diagnostic; clean control. | Preserve independent cause narrowing and make runtime preparation agree. |

**Repair:** pass the selected host's shared prepared contracts through runtime
preflight and its rejection entry point. Test both outer and cause handlers
through composition preparation and DMLS protocol requests, including the spec's
integer `exit_code` hover and invalid object-only call. Preserve complete nested
definitions, constraints, union alternatives, and nullability in the shared
index; existing top-level type labels alone are not the required compatibility
proof. Retain existing exact equality, conjunction, and independent-cause rules.

## Verification and acceptance coverage

The review ran these canonical L1 slices in `darkmatter/`:

```sh
just test-slice 'test(/^global_catalog::the_shipped_files_load_from_texts_alone_and_equal_the_embedded_catalog$/) | test(/^global_catalog::ctx_and_current_share_one_shape_projected_by_the_context_descriptors$/) | test(/^user_event_records::/) | test(/^user_event_catalog::child_preserves_inherited_detail_types_and_presence$/)'
just test-slice 'test(/^overlay::error_codes::tests::classification_guards_intersect_reachable_detail_and_keep_cause_independent$/) | test(/^overlay::error_codes::tests::nested_partial_guards_keep_only_common_compatible_children$/) | test(/^overlay::error_codes::tests::scope_projects_the_guarded_detail_from_the_host_templates$/)'
```

All 15 selected tests passed on Linux. The first slice's longest test was 0.086
seconds; the DMLS slice's longest was 1.429 seconds. None was slow. The tests are
compiled into the declared library or L1 integration targets and selected by
the normal L1 recipe. The DMLS tests additionally confirm existing independent
cause guards, nested common-member selection, and catalog-aware call rejection.
A temporary public-API example produced the validation and handler-check results
above and was removed after execution.

| Requirement group | Appropriate verification | Available evidence and remaining gap |
| --- | --- | --- |
| Namespace admission, source separation, baseline/default parity, provenance, artifacts, and reserved imports | L1 public APIs, generator checks, CLI invocations, and DMLS protocol requests | Existing aggregate and base-shape controls pass. The replacement namespace sources, move comparisons, and corresponding evidence are absent: R1-F1. |
| Selected classified record contracts, immediate causes, cancellation, producer handling facts, and external compatibility | L1 schema and producer APIs, including the real cancellation path | Existing common record controls pass; public reproductions demonstrate the selected-contract gaps: R1-F2. No completed per-producer contract proof exists for this fix. |
| Guarded completion, hover, nested compatibility, and runtime/editor agreement | L1 expression APIs, composition preparation, and DMLS protocol requests | Existing catalog-aware checker rejects the reproduced invalid calls; runtime checking does not: R1-F3. The full acceptance cases still need end-to-end protocol and preparation evidence. |

No new file/configuration reader was implemented in the reviewed work, so there
is no new loader robustness matrix to certify. The public event validation
variants above are evidence of the missing contract, not a claim that the full
required field/document matrix has passed. That matrix belongs with the actual
shared validators when implemented.

The full affected-area test/lint and artifact-generation checks have not been
established for this fix. Running generators against the unchanged layout would
not prove the required migration. No L2/L3 terminal or browser checks are needed
for these requirements, and cross-OS proof remains part of normal CI. There are
no previous review findings and no recorded unresolved slow tests for this fix.

## Repair

> **started at:** 2026-12-11T08:16:18-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Built-in namespace registration and source relocation | fixed | Class: a built-in source's declaration, consumer, or reference still follows the aggregate layout or its own preparation rule. Scan: `git grep -nE 'darkmatter/schemas/\|schemas/partials\|schemas/darkmatter\.yaml\|DARKMATTER_CATALOG_PATH'` outside specs and generated files; 81 hits read, 4 stale All 16 child rows closed: 9 already fixed, 6 fixed, 1 clean. |
| R1-F1.1 | Six namespace files, shared passive preparation, order and positions | already fixed | Built-in path `builtin_namespaces.rs`; `builtin_namespaces::{the_namespace_files_are_the_built_in_catalog, a_missing_or_unexpected_file_is_refused, a_current_that_differs_from_ctx_is_refused, every_global_and_member_is_located_where_it_is_authored, an_invalid_private_type_is_refused_and_a_valid_table_loads}` pass (108 in slice). The whole-YAML half of the shared check was missing: R1-F1.11 |
| R1-F1.2 | `env` admits `$schema: {}`; the other five roots refuse an empty shape | already fixed | `registration/env.yaml` is `$schema: {}`; `an_empty_env_is_an_open_object_naming_no_member`, `an_empty_root_other_than_env_is_refused` pass |
| R1-F1.3 | Ten libraries embedded from `registration/partials/`, no disk fallback | already fixed | `embedded.rs` `SHIPPED` names `registration/partials/`; a planted on-disk `zzz.yaml` is not found by `zzz@darkmatter:zzz`; `schema_validate_shipped_artifacts::shipped_schemas_resolve_outside_any_checkout` passes |
| R1-F1.4 | `config`, `host`, `list` moved; aliases and list role preserved | already fixed | `SHIPPED_ALIASES`, `KIND_DEFINITIONS`; `the_kind_definition_table_holds_the_list_definition_outside_the_reserved_namespace` |
| R1-F1.5 | Expression and effect catalogs and four examples moved | already fixed | `compose/expression/catalog/mod.rs`, `effects/types.rs`; all in `shipped::sources()` |
| R1-F1.6 | Artifact identity `darkmatter:globals`, six namespace identities, revision | already fixed | Artifact identity `darkmatter:globals`, six namespace sources and provenance, revision 9; `shipped_artifacts::{shipped_artifact_is_fresh, fresh_generation_is_deterministic_and_ignores_checked_in_artifacts, a_source_mismatch_falls_back, malformed_json_falls_back, another_preparation_revision_falls_back}` pass; `just shipped-schemas --check` passes in all three areas |
| R1-F1.7 | Event-template trigger imports the embedded payload | already fixed | `schemas/user-event-template.trigger.yaml` imports `@darkmatter:user-event-template`; CLI `event_template_authoring_uses_the_shipped_passive_contract`, DMLS `shipped_template_in_memory_edit_checks_detail_and_completes_facts_only`, discovery `the_package_area_schema_root_holds_the_trigger_and_no_registration_file` |
| R1-F1.8 | Permission comparison input points at the moved config schema | already fixed | `.github/ci/permission-inputs.json` names `darkmatter/registration/darkmatter-config.yaml`; the file is byte-identical to the pre-move source, so resolved defaults are equal; `test_permission_scope` 21/21. The base checker's report for the move itself can only appear in CI |
| R1-F1.9 | References, guides, skills, and navigation provenance | fixed | Navigation already worked: `built_in_definitions::{built_in_globals_define_in_the_files_of_a_matching_checkout, an_unrelated_file_at_the_same_path_is_no_definition, a_host_member_of_current_defines_in_the_hosts_file_beside_the_built_in_ones}`. The stale references are fixed in R1-F1.12–15; the repeated scan leaves only frozen fixtures, history, and deliberate old-identity tests |
| R1-F1.10 | Base `ctx`/`current` parity and the standalone aggregate API preserved | already fixed | `global_catalog::an_aggregate_catalog_loads_from_texts_alone_and_declares_the_built_in_globals`; Claudine `host_catalog::current_is_extended_with_the_two_pid_members` |
| R1-F1.11 | Whole-YAML validation (`md schema validate` and DMLS) refuses an unused invalid namespace `types` entry, through the preparation registration uses | fixed | `simplified_schema::resolve::prepare_namespace_document` now runs `check_declared_types`. Registration calls the new `resolve_namespace_document` and keeps its single located `declared_types` check, so nothing is checked twice. The error is located at the `types` entry, including through a non-canonical path (fixed in `yaml_documents/semantic.rs`). Tests: `kind_semantic_checks::{an_unused_namespace_type_that_does_not_resolve_is_located_at_its_declaration, an_unused_namespace_import_is_located_through_another_spelling_of_the_path, an_unused_namespace_type_that_resolves_is_accepted, preparing_a_namespace_checks_its_unused_types_and_resolving_it_does_not}`, CLI `schema_validate_yaml::a_namespace_with_an_unused_type_that_does_not_resolve_exits_1_at_its_declaration`, DMLS `yaml_document_editor::an_unused_namespace_type_that_does_not_resolve_is_published_at_its_declaration`, `host_registration_locations::an_unused_mistyped_declaration_refuses_the_host_at_it_in_every_member_kind`. Each fails with the repair reverted. Docs: `simplified-schema/docs/topics/language/schema-documents.md` and the simplified-schema skill |
| R1-F1.12 | `docs/topics/schemas/definition.md` names the moved callable catalog in its JSON output | fixed | Names `darkmatter/registration/partials/functions.yaml`, as `schema_validate_yaml.rs` pins |
| R1-F1.13 | `docs/inline/call-check.md` names the declarations that now exist | fixed | Names the six namespace files under `darkmatter/registration/` |
| R1-F1.14 | The comment in `registration/partials/context-variables.yaml` names the two namespace files | fixed | Comment corrected; artifacts regenerated with `just shipped-schemas`, `--check` passes in all three areas. Two stale test comments in `simplified-schema` corrected too |
| R1-F1.15 | `content_policy_baseline.rs` guard can fail again: it names sources that exist | fixed | The test client never enabled file watching, so the guard compared `[]`. It now watches, requires the trigger import folder, and refuses `darkmatter/registration` and `content-policy/schemas`; pointing the fixture at `darkmatter/registration` fails it |
| R1-F1.16 | Found late: an unused namespace type that only lowering refuses (for example a callable type) | clean | `md schema validate` refuses `u: "() -> string"`, `enum()`, and an unknown constraint, whether used or unused, at `types/u`; the parser refuses them before lowering |
| R1-F2 | Public error schemas enforce the selected event contract | fixed | Class: an error fact is validated, typed, or offered by something broader than the contract its exact code selects. Scan over 158 templates and 172 active codes: 24 direct and 25 nested integer facts declared `number`; no active code without a contract; no bare `object`/`array` All 20 child rows closed: 8 already fixed, 10 fixed, 2 clean. |
| R1-F2.1 | Finished `user_event`: four invalid one-field variants rejected | already fixed | `contracts.rs`; `error_record_contracts::{a_code_and_its_segments_agree, detail_follows_the_codes_own_declaration}`, CLI `schema_error_records::*`; `md schema validate` refuses a wrong subtype and `1.5` |
| R1-F2.2 | `user_event_cause`: the same four variants rejected | already fixed | `error_record_contracts::an_immediate_cause_has_its_own_contract`, which also covers `cause.cause` and a cause given the outer code's field |
| R1-F2.3 | Shell template: fractional `exit_code` rejected, other outcomes kept | already fixed | `shell/failed` declares an integer; `detail_follows_the_codes_own_declaration` covers 1.5, string, null, and omitted |
| R1-F2.4 | `app` required with a finite domain on event and cause | already fixed | `error_record_contracts::the_envelope_fields_hold_*` and the cause test |
| R1-F2.5 | Optional `location`: omission accepted, null refused | already fixed | `contracts.rs` envelope null check; null refused and omission accepted; SimplifiedSchema null rules unchanged |
| R1-F2.6 | Handler-facing `err` shares the selected contract | already fixed | `inspection.rs` index, `scope/mod.rs`; `error_contract_guards::a_code_guard_selects_its_own_records_detail_and_no_other`, DMLS `record_types::the_calls_preflight_rejects_are_flagged`. `error.yaml` `detail` stays an open shape on purpose; the index narrows it by code |
| R1-F2.7 | Typed `composition.cancelled` contract, including nesting | already fixed | `user-event.yaml` `cancellation_error`; `error_record_contracts::a_cancellation_record_wraps_*`; Claudine `container_regressions::a_sibling_failure_reaches_every_cancelled_descendant*` and `container_runtime::cancellation_records` through the real runner, with nesting |
| R1-F2.8 | Record serialization and template inheritance controls kept and extended | fixed | Controls pass; extended by R1-F2.10–15 and R1-F2.18 |
| R1-F2.9 | Saved diagnostic format and names-only metadata unchanged | already fixed | `lifecycle/envelope.rs` is unchanged; Claudine snapshot round-trip tests pass; `error_contract_index::an_external_host_publishes_codes_and_names_only` passes |
| R1-F2.10 | 24 direct detail facts with integer producers declare an integer | fixed | All 24 are `number(integer)`; every producer value is a Rust integer. Guarded by `error_contract_handlers::every_declared_fact_has_a_precise_type` |
| R1-F2.11 | 25 nested `keyword.limit` facts declare an integer | fixed | All `keyword.limit` lines are integers, edited in place (templates have no shared-type mechanism); same guard |
| R1-F2.12 | Finite detail domains (`failure`, `resolution.kind`/`effective_kind`, `keyword.*`) are enums in every template | fixed | Enums for `failure`, `resolution.*`, `keyword.*`, `via`, `construct`, `consequence`, validation `code`, and grant `kind`/`scope`. Two resolver vocabularies (kebab-case and snake_case) are both listed rather than renaming public values. Host-owned or open strings stay `string`. New `error_contract_domains.rs` in Darkmatter and Claudine compares each enum with its Rust source. Consequence: `user_event_sentences` lost 16 allowlist rows for `failure`, which is now an enum, and its floor is 80 |
| R1-F2.13 | DMLS does not complete a planned, inactive code in a `user_event` property | fixed | `Classification::as_schema` emits only active codes and segments for `code`/`type`/`subtype`/`kind`; `prefix` keeps the planned ones, and planned templates still check through `template/schema.rs`. `registered_error_codes::a_record_property_completes_no_planned_classification` covers `user_event`, `user_event_cause`, and `err`; regenerated `registration_baseline/err.json` and `a3_fault_item_hovers.json` |
| R1-F2.14 | Format-4 host state codes are typed the same by DMLS and by preflight | fixed | The Claudine runtime maps legacy state codes to classifications, so nothing raises them. DMLS no longer merges sequence-state codes into a built-in host's table; this also stopped them replacing real contracts such as `sequence/not-allowed`. External hosts and the artifact format are unchanged. `lifecycle_host_profile::sequence_state_codes_do_not_type_a_built_in_hosts_error`, `error_codes::tests::an_external_documents_state_errors_join_that_documents_table_only` |
| R1-F2.15 | A test holds every active built-in code to typed, producer-proven handling facts | fixed | (a) `every_declared_fact_has_a_precise_type` walks every active contract; its 9-entry allowlist fails on an unused entry. (b) `producer_contracts::check_occurrence` validates the finished record as `user_event` and `user_event_cause`, and `check_record` does the same for CLI JSON rows; the 11 producer IDs no test quoted are now exercised (`frontmatter.rs`, `render_style.rs`, `icmp.rs`, `get_set_rm.rs`, Claudine tests). `just user-event-catalog --check` fails on an unquoted ID. Found late: `darkmatter.icmp_refusal` and `darkmatter.expression_glob` now claim `certain`, which both producers send. Found late: Claudine `runtime_facts` kept fractional values for integer facts, so the message was lost; they are now dropped (`a_fraction_where_an_integer_is_declared_is_dropped`) |
| R1-F2.16 | Live producer refusal path (`finished()` fallback) | clean | `EventOccurrence::finished` publishes the original facts when preparation refuses, so the author still sees the error; `user_event_catalog::preparation_failure_preserves_original_facts_and_severity`. The live check still applies, and the producer tests (R1-F2.15) prove every producer passes it, so this path is never reached by a built-in producer |
| R1-F2.17 | Envelope scalars in an authored document are converted before the record check | clean | A document's frontmatter follows the general conversion rule (`error_record_contracts::a_scalar_written_*`). Captured facts go through `validate_facts` and then `validate_strict`; `user_event_templates::facts_lists_nulls_closed_detail_and_derived_fields_are_checked` refuses `{"name": 123}` |
| R1-F2.18 | Child templates keep parent constraints; `/resume-setting` is covered | fixed | `user_event_templates::a_child_keeps_every_inherited_value_constraint`; `error_contract_index` asserts `lifecycle/not-allowed/resume-setting` beside `/resume` and `/shell` |
| R1-F2.19 | Found late: Claudine `runtime_facts` kept a fraction for an integer fact, so the message was lost | fixed | Integer facts keep only `i64`/`u64`; `diagnostics::user_events::tests::agent_session_proofs::a_fraction_where_an_integer_is_declared_is_dropped` |
| R1-F2.20 | Found late: the `icmp_refusal` and `expression_glob` producer claims omitted `certain` | fixed | Both claims now list it; their occurrence tests pass through `check_occurrence` |
| R1-F3 | Runtime handler checks use the host's event contracts | fixed | Class: a reader of a lifecycle handler reaches a verdict without the event contracts (or without the check at all), so editor and runtime disagree. Scan: every caller of `lifecycle_call_checks*` and `reject_incompatible_calls`, and every lifecycle parse that calls neither All 17 child rows closed: 4 already fixed, 11 fixed, 2 clean. |
| R1-F3.1 | Runtime outer error: object-only call on a numeric field rejected | already fixed | `validate.rs` selects `EventTypeCatalog::builtin(host)`; `error_contract_guards::preflight_rejects_a_call_the_guarded_record_can_never_satisfy`, CLI `compose_call_warnings::a_call_the_guarded_error_can_never_satisfy_is_refused_before_anything_runs` (proves `initialize` never ran) pass |
| R1-F3.2 | Runtime cause: the same, selected independently | already fixed | Same tests' cause rows, and Claudine `call_check::a_call_the_guarded_error_can_never_satisfy_fails_preparation` |
| R1-F3.3 | Editor checker, outer error: rejection preserved | already fixed | `registered_error_codes::record_types::the_calls_preflight_rejects_are_flagged` |
| R1-F3.4 | Editor checker, cause: rejection preserved | already fixed | Same test's cause row; `a_guarded_cause_number_is_an_integer_in_hover_completion_and_calls` |
| R1-F3.5 | A sequence file reached by `sequence: ./x.yaml` is call-checked before anything runs | fixed | `prepare_container_events` runs the shared check through the new `darkmatter::lifecycle::reject_incompatible_calls_at` and Claudine `reject_incompatible_container_calls`, located at the authoring file and property; warnings become dry-run rows, reported once per container. `preflight/tests/container_calls.rs` (4 tests, 8 placements); CLI `sequence_errors_cli::a_referenced_containers_impossible_handler_is_refused_before_any_task_runs` (live and dry run, with an accepting control). Found late: a rejected lifecycle call's event had no line; fixed in `report_diagnostics/failure.rs` |
| R1-F3.6 | A group file reached by `group: ./g.yaml` is call-checked before anything runs | fixed | Same check, group branch; `container_calls` group placements |
| R1-F3.7 | Inline nested sequence and group events are call-checked by the runtime | fixed | Same check, inline sequence and group placements |
| R1-F3.8 | Inline nested events: DMLS types `err`, with no false undeclared-property warning | fixed | `overlay/event_views.rs` finds nested stacks only where the host schema types a key as lifecycle actions (no Claudine hard-coding). Tests: `registered_error_codes::container_events::{reads,judged}::*` (one test per place: inline group, inline sequence, group file, task file, catalog file, catalog document), `a_key_named_like_an_event_is_no_stack` |
| R1-F3.9 | A called Markdown sequence is call-checked | fixed | `load_markdown_sequence` passes its events to the same check |
| R1-F3.10 | A `$( … )` value in `set:` gets one verdict from runtime and DMLS | fixed | DMLS reports the runtime's `expression/not-allowed` for an `err` read in a preflight shell text (`set:` `$( … )`, `shell:`, `on_error`) instead of a fallback call check; `registered_error_codes::an_error_read_in_a_preflight_shell_text_is_refused`. Found late: `shell:` texts were silent in DMLS; covered by the same change |
| R1-F3.11 | A null check written before the code guard narrows like one written after it | fixed | A fact is retyped once a later conjunct proves its record; `error_contract_guards::the_order_of_true_conditions_does_not_matter`. A fact already typed another way (for example `is_string`) keeps its looser type, which avoids an exponential pass |
| R1-F3.12 | A family guard claims no constraint only one of its codes states | fixed | `shared_definition` and `shared_object` keep only rules, nested members, and nullability that every definition states; 3 tests in `user_events::inspection::tests`, including a pair where neither is a subset of the other |
| R1-F3.13 | DMLS request tests: host with no inventory; family guard with differing nested members | fixed | `registered_error_codes::a_host_without_an_inventory_judges_no_code_or_member`; `overlay::error_codes::tests::a_family_guard_offers_and_types_only_the_nested_members_every_code_declares`. No shipped pair has the shape, so the test adds synthetic members to a copy of the `md` catalog |
| R1-F3.14 | `loop.while` / `loop.until` | clean | `err` is not bound in loop conditions: `LoopExpressionLookup::get` never binds it, and `LifecycleSignal::can_carry_error` excludes `Loop`. DMLS reports it as unavailable, so both sides agree |
| R1-F3.15 | Every other caller: `md compose`, compose, inline-compose, root sequences, state rows, loop gate, `with` sites | clean | `md compose`, `claudine compose`/`inline-compose`, root sequences, Markdown state rows, the loop gate, and `set`/`proxy`/`prep`/`retry` `with` values all reach `reject_incompatible_calls` with the host's contracts (traced, and run for compose, inline-compose, and sequence). A referenced group file gets no document schema at runtime, while DMLS types it by its kind. A probe showed only category 3 warnings for reading a file's own structural keys, never an `err` verdict, because error typing is independent of the document schema |
| R1-F3.16 | Found late: a rejected lifecycle call's event named no line | fixed | `claudine/lib/src/composition/report_diagnostics/failure.rs` copies the check's location; the `sequence_errors_cli` test asserts it |
| R1-F3.17 | Found late: DMLS said nothing about `err` in `shell:`/`on_error` text, which runtime refuses | fixed | Covered by the R1-F3.10 change and test |

> **inventory complete:** 51 rows

### Outcome

**Complete**, in 3 h 36 min (08:16 to 11:52, 2026-12-11).

The review predates the implementation: its observed defects had all landed in the committed phases, and every reproduced instance was verified as already fixed. The class sweeps then found further instances in each class, and those are repaired above.

- **Parent findings:** 3 = 3 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed.
- **Child rows:** 53 (48 from the inventory, 5 found late) = 21 already fixed + 27 fixed + 5 clean.
- **Open findings:** none.

| Check | Result |
| --- | --- |
| `just lint` in `simplified-schema/`, `darkmatter/`, `claudine/` | pass |
| `just test` in `simplified-schema/` | pass |
| `just test` in `darkmatter/`, after the final change | 20,664 passed, none slow |
| `just test` in `claudine/` | 17,851 passed, none slow |
| `just shipped-schemas --check` in all three areas; `just user-event-catalog --check`; `just check-tier-coverage` for all three areas | pass |
| `just cross-check` for `simplified-schema`, `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine`, `claudine-cli` on macOS, Windows, and WSL2 | every package suite passes on every OS |

Notes on the runs:

- **A load-sensitive test.** The first full `darkmatter` run failed `router::logging_tests::a_slow_hover_logs_one_warn_slow_request`, in code this repair did not touch. It passed alone three times and in the next three full runs.
- **One slow test, fixed.** `registered_error_codes::container_events::a_container_handler_reads_the_error_like_a_root_one`, new in this repair, took 5.2 s in a Linux package run and 3.9 s alone. Attempt 1 split it into one test per place (`container_events::{reads,judged}::*`). The largest is now 3.0 s alone, and the following package runs had no slow test.
- **WSL2 rig ran out of disk.** The rig filled during `claudine`; all 8,232 tests had already passed. `just sweep build-wsl` freed 35 GiB, after which `claudine` and `claudine-cli` passed in full.
- **Remaining slow tests are rig load.** `claudine-cli` recorded slow tests on Windows (279 of 7,896) and WSL2 (423 of 9,298); macOS and Linux had none.
    - The same rigs recorded 572 (Windows) and 835 (WSL2) slow tests for this suite earlier today, before this repair, and 1 in the next Windows run.
    - Attempt 1 measured the worst module, `dry_run_task_turn_writes`, alone on Windows: 240 tests, 87 s. Only the first ten, the cold start of a fresh binary, took 5.1–5.4 s, against 11.3 s and 8.9 s in the package run.
    - Per the two-attempt rule, no further attempt was made.

No performance measurement was deferred.
