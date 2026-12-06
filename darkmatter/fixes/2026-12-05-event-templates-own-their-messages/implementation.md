# Migration ledger: event templates own their messages

This is the record the plan asks for: which templates are migrated, which
prose fields each removed, what replaced them, who produces each code, and
which tests prove it. It is not a message snapshot store; the rendered
examples live in `darkmatter/lib/tests/fixtures/user_event_gallery.md`.

## Inventory

- Starting inventory: 154 templates in 30 families (2026-12-05, commit `dde17074b`).
- Final target: 156 templates (adds `lifecycle/not-allowed/resume` and
  `lifecycle/not-allowed/shell`).
- Every unmigrated template is named in `LEGACY_DETAIL_USAGE`
  (`darkmatter/lib/src/user_events/catalog.rs`). A template leaves that set in
  the change that migrates it; the set is removed in Phase 6.

## Family checklist

| Phase | Family | Templates | State |
| --- | --- | ---: | --- |
| 1 | `lifecycle/not-allowed` (+ `resume`, `shell`) | 1 → 3 | strict |
| 2 | `parameters`, `schema`, `list`, `frontmatter` | 29 | strict |
| 2 | `config`, `integration` | 10 | strict |
| 3 | `expression`, `interpolate`, `condition`, `collection` | 16 | legacy |
| 3 | `directive`, `transclude`, `data`, `link`, `image`, `code-block`, `heading`, `style`, `body` | 43 | legacy |
| 4 | remaining `lifecycle`, `sequence`, `loop`, `command`, `changes`, `output` | 22 | legacy |
| 5 | `agent`, `session`, `shell`, `system`, `internal` | 33 | legacy |

## Mechanical changes applied to every template (Phase 1, Wave 2)

- Every template expression read `detail.*` at the root. They now read
  `err.detail.*`; no old-root alias exists in the evaluator. Wording and
  declarations are unchanged until each family's own migration.

## `lifecycle/not-allowed` family (Phase 1)

### Removed prose fields

| Removed field | Replacement facts | Readers updated |
| --- | --- | --- |
| `detail.reason` (whole native `Display` text) | `detail.reason` is now a snake_case refusal token (see below) | template body; lifecycle handlers reading `err.detail.reason` |
| `detail.hint`, `detail.notes` | template wording selected by `reason`, `action`, `event` | none read them |
| 80 other declared fields (`host`, `chain`, `signatures`, …) | none: no producer of this code sent them | none |
| `facets` on `CompositionError::LifecycleResumeIncompatible` (human labels) | `changed: [{property, before?, after?}]` (typed tokens) | native `Display`, `render/lifecycle.rs`, user-event projection |

### Parent refusal tokens (`detail.reason`)

Derived from the native variants that produce `lifecycle/not-allowed`:

| Token | Darkmatter producer | Claudine producer |
| --- | --- | --- |
| `action_placement` | `LifecycleError::LifecycleActionPlacement` (not `shell`@`initialize`) | `CompositionError::LifecycleActionPlacement` |
| `action_order` | `LifecycleError::LifecycleActionOrder` | `CompositionError::LifecycleActionOrder` |
| `with_unsupported` | `LifecycleError::LifecycleWithUnsupported` | `CompositionError::LifecycleWithUnsupported` |
| `function_key_values_unsupported` | `LifecycleError::LifecycleExpressionFunctionKeyValueUnsupported` | `CompositionError::LifecycleExpressionFunctionKeyValueUnsupported` |
| `before_preflight` | `ShellRunError::BeforePreflight` | — |
| `break_outside_loop` | `LifecycleRunFailure::BreakWithoutLoop` | `CompositionError::LifecycleBreakWithoutLoop` |
| `prep_unavailable` | `LifecycleRunFailure::PrepUnavailable` | `CompositionError::LifecyclePrepUnavailable` |
| `edit_unsupported` | `LifecycleRunFailure::EditFailed { EditError::Unsupported }` | — |
| `cancellation_recovery` | `LifecycleRunFailure::CancellationRecovery` | — |
| `no_live_session` | — | `CompositionError::LifecycleResumeWithoutSession` |
| `setup_recovery_unsupported` | — | `CompositionError::LifecycleSetupPhaseRecoveryUnsupported` |
| `defer_unsupported` | — | `CompositionError::LifecycleDeferNotImplemented` |
| `proxy_without_coordinator` | — | `CompositionError::LifecycleProxyWithoutOwningCoordinator` |
| `misplaced_when` | — | `CompositionError::WhenMisplaced` |
| `loop_write_refused` | — | `CompositionError::LoopActionWriteRefused` |

Child tokens: `resume_incompatible` (`lifecycle/not-allowed/resume`) and
`initialize_shell` (`lifecycle/not-allowed/shell`).

### Producer index entries

Recorded in `darkmatter/lib/src/user_events/producer_contracts.rs`. Each
entry is proven by a test in the owning crate that calls the real producer.

| Producer ID | Code | Supplied detail paths | Proving test |
| --- | --- | --- | --- |
| `darkmatter.lifecycle_error` | `lifecycle/not-allowed`, `…/shell` | `reason`, `property`, `action`, `event`, `certain` | `darkmatter::l1 user_event_lifecycle_refusals::{the_lifecycle_parser_supplies_only_its_claimed_facts, an_initialize_shell_names_its_action_event_and_property}` (real `md_host::parse_lifecycle`) |
| `darkmatter.attach_run_failure` | `lifecycle/not-allowed` | `reason`, `property`, `action`, `certain` | `…::runtime_refusals_supply_only_their_claimed_facts` (real `LifecycleRunFailure` values) |
| `darkmatter.shell_run` | `lifecycle/not-allowed` | `reason`, `action`, `certain` | `…::a_shell_before_preflight_stays_on_the_parent_and_names_the_md_event` |
| `claudine.composition_error` | `lifecycle/not-allowed`, `…/shell`, `…/resume` | `reason`, `property`, `action`, `event`, `certain`, `changed[].property`, `changed[].before`, `changed[].after` | `claudine composition::error::execution_user_events::lifecycle_refusals::*` (real `parse_lifecycle_config`, real `SessionCompatibilityKey::incompatibilities`) |

No producer supplies `verb`, `target` or `command`. Claudine names the
refused action (`resume`, `defer`, `break`, `prep`, `proxy`, or the verb of a
`with`/function-key refusal) in `action`. `WhenMisplaced` no longer carries
its native hint: the template states the remedy.

### Phase 1, Wave 4 (migrate refusals)

- `document::attach_with_origin` inserts an optional evidence field
  (`data_location`, `grants_needed`, `schema_default`, `hint`, `notes`,
  `reference_details`, `expected_type`, `actual_type`, and the reference
  evidence's `reference`/`property`) only when the selected embedded template
  declares it (`document::declares_detail`, a per-template lazy scan of the
  frontmatter's `$schema.detail` keys; the catalog is not prepared at
  runtime).
- Claudine `classification` selects `lifecycle/not-allowed/shell` for a
  `shell` placed in `initialize` and `lifecycle/not-allowed/resume` for
  `LifecycleResumeIncompatible`.
- Every occurrence Claudine delivers is attributed `app: claudine`
  (`diagnostics::user_events::attributed`, applied in `capture`, `selected`,
  `user_event_occurrence`, the lifecycle context and bindings, and the
  default emitter); `with_app` keeps the terminal-delivery claim.
- Darkmatter's executor no longer replaces a `before_preflight` refusal's
  detail with the prose `reason`/`stage` pair, which the closed template
  refused (fallback message). The template names the unlocking event per app.
- Template wording corrected where tests proved it wrong: `before_preflight`
  names `composed` for `md` and `start` for Claudine; `defer_unsupported` no
  longer reads an absent `event`; `loop_write_refused` describes the refused
  key, not a file write.
- The gallery example builder now honors an example's `app`
  (`lifecycle/not-allowed/resume` declares `app: claudine`).
- L1 CLI assertions now read the template wording and code
  (`compose_lifecycle`, `compose_initialize_staged_boot`,
  `lifecycle_initialize_zero_attempts`, `sequence_containers`,
  `lifecycle_traces`, `retry_resume`).
- L2 (`claudine/cli/tests/level2/level2_lifecycle_control.rs`): the
  initialize-shell cases assert `(lifecycle/not-allowed/shell)` and
  `Initialization is shell-free`; the six resume cases assert the
  `lifecycle/not-allowed/resume` title, each case's changed-setting bullet
  (with before/after values where shown), and the template's `retry` remedy.
- A `dm.check.not_checked` row blocked by a migrated refusal quotes the
  rendered sentence, not the `reason` token (`findings/sink.rs::blocking_reason`,
  proven by `user_event_lifecycle_refusals::a_check_blocked_by_a_refusal_quotes_its_rendered_sentence_not_its_token`).

## `schema`, `list`, `frontmatter` families (Phase 2)

### Removed prose fields

| Removed field | Replacement facts |
| --- | --- |
| `detail.reason` = `SchemaError`'s `Display` | a snake_case token per `SchemaError` variant (`document_schema.rs::schema_detail`), plus typed operands (`name`, `property`, `reference`, `file`, `limit`, `expression`, `expected_type`, `actual_type`, `triggers[]`, `field`, `importer`) and named quotations `parser_message`, `validator_message`, `os_error` |
| slot refusal `refusal.message` | `slot_*` token from the registered slot code (`admission_reason`); an `expression/*` slot refusal keeps the host sentence until Phase 3 (`admission_detail_reason`) |
| `list/*` `explanation` (`ListError::message()`) | `ListReason` token in `reason`, plus `suggestion` (rows key) and, for `Requirement`/`State` only, `validator_message`; `data_location.*` kept for reports |
| `frontmatter/malformed` `reason` (parser/merge prose) | `yaml_syntax` (+`parser_message`), `fence_mismatch` (+`value`), `merge_conflict`, `unsafe_text_edit` (+`indent`) |
| `hint`, `notes`, `reference_details` on these templates | template wording; not declared, so `attach_with_origin` no longer sends them |

### Producer index entries

| Producer ID | Codes | Proving tests |
| --- | --- | --- |
| `darkmatter.schema_error` | `schema/*` | `darkmatter::l1 user_event_schema_producers::schema_definition_failures_send_a_token_and_their_operands`; CLI `host_registration` (`triggers[]`) |
| `darkmatter.list_error` | `list/*` | `document_schema_events` (`list_case!`), `a_list_read_through_load_data_keeps_its_list_position`, `an_unmet_list_requirement_quotes_only_the_validator`, `list_error_catalog` |
| `darkmatter.document_events` | `frontmatter/malformed`, `schema/not-approved*` | `user_event_schema_producers::{frontmatter_failures_quote_only_the_yaml_parser, a_refused_schema_slot_read_names_its_gate_token, an_indented_frontmatter_root_names_its_indent_and_the_clean_command}` |
| `darkmatter.validation_detail.schema` | `schema/malformed` (default preparation) | `a_schema_default_that_cannot_be_prepared_leads_its_validation_summaries` |
| `darkmatter.registration_schema` | `schema/*` from registration | CLI `host_registration::assert_registration_schema_claimed` |
| `darkmatter_cli.baseline_schema` | `schema/malformed`, `schema/not-readable` | `error_renderer_corpus::assert_compose_baseline_failure` |
| `claudine.document_facts` | `frontmatter/malformed` (`source_yaml_syntax`), `schema/*` | Claudine `document_facts_proofs` (4 tests) |

## `parameters` family (Phase 2)

### Removed prose fields

| Removed field | Replacement facts |
| --- | --- |
| aggregate `reason` (joined `property: message` list) and `validation_problems[].{reason,hint,message}` | per-problem kind token (`missing_required`, `type_mismatch`, `constraint_violation`, `kind_check`, `unknown_key`, `near_miss_key`, `removed_key`, `invalid_file_reference`, `default_preparation_failed`), property, `ValidationEvidence` operands, `description`, and `validator_message` (the `jsonschema` wording where no typed operand exists); rendered by `::map err.detail.validation_problems` |
| setter failure `Display` | `setter_number`, `ancestor_not_container`, `parent_not_container`, `number_under_missing_parent`, `index_out_of_range` (+`length`), `path_missing`, `removal_conflict`; plus `file` |
| `DocumentArgumentError` hint prose | `document_argument` token with `reference`, `failure`, `via`, `setter` |
| missing-document glob prose | `literal_glob: true` |
| Claudine model-source and provider-line notes | `via`/`variable`/`file`, `forwarded`, `line_shown` |
| stored-hash reader reason | `malformed_stored_hash` + `validator_message` |
| `reference_details` on `missing-file`/`malformed-path` | the top-level `reference` and `failure` |

### Producer index entries

| Producer ID | Proving tests |
| --- | --- |
| `darkmatter.validation_detail` (incl. `data_location.*`) | `darkmatter::l1 user_event_parameters_producers::*` (incl. `a_loaded_value_the_schema_refuses_names_its_data_location`) |
| `darkmatter.document_events.parameters` | setter and style-suggestion tests in the same file |
| `darkmatter.missing_document` | glob case in the same file |
| `darkmatter.execution` (stored hash) | stored-hash test in the same file |
| `darkmatter.document_argument` | `darkmatter/cli/src/io/tests.rs` (two tests) |
| `claudine.diagnostics` | `claudine/cli/src/output/error_report/tests.rs` (`view` runs `check_occurrence`) |

## `config`, `integration` families (Phase 2)

### Removed prose fields

| Removed field | Replacement facts |
| --- | --- |
| config `reason` (native message) and `file` | token + `revision` (`user`/`repository_head`/`repository_worktree`), `property` (pointer), `target`, per-reason `name`/`value`/`expanded`/`reference`/`next`, quoted `validator_message`/`parser_message`; the file lives only in `location` |
| registration "host registration … is not loaded …" composed text | `RegistrationReason` token + typed operands (`value`, `other`, `companion`, `expected_digest`/`actual_digest`, `kinds`, `rows_property`, `namespace`, `member_name`, `root`, `host`/`recorded`, `functions`, `manifests`, `function`, `declared_name`, `hosts`, `importer`, `field`/`absent`, `version`, `bundle`), entry identity `reference`/`name`/`property`, quoted `os_error`/`parser_message`/`validator_message`; `RegistrationDiagnostic.message` keeps the prose for compatibility |
| Claudine `error.to_string()` / `from_config_problem` "`ptr`: message" | tokens with typed operands; untyped `ConfigValidation(String)` and protect/policy refusals quote the string as `description` (see decisions) |
| dry-run config `hint` prose | `real_run` (`refuses_permission`/`refuses_file`) |

### Producer index entries

| Producer ID | Proving tests |
| --- | --- |
| `darkmatter.config_problem` | `darkmatter::l1 user_event_config_producers::{config_problems_send_their_reason_token_and_typed_operands, a_target_refusal_names_the_reference_as_written_and_the_resolved_file}` |
| `darkmatter.registration` | same file: missing manifest/member, changed digest, always-true, shared label, two manifests per host, two hosts per document |
| `darkmatter.init_failure` | `darkmatter/cli/src/commands/init.rs::tests::an_unavailable_location_is_a_typed_config_verdict` |
| `darkmatter.link_normalization` | `link_normalization.rs::tests::{the_captured_environment_declares_and_supplies_variables, an_invalid_portable_configuration_preserves_the_link_with_a_typed_reason}` |
| `claudine.claudine_error`, `claudine.config_problem` | `claudine/lib/src/diagnostics/user_events/tests.rs::{configuration_errors_send_typed_tokens_and_quote_only_parsers, configuration_problem_kinds_send_their_token_never_the_message}` |
| `claudine.composition_error_config` | `claudine/lib/src/composition/error/user_events/tests.rs::an_invalid_iteration_cap_names_the_variable_and_its_value` |
| `claudine.document_check_config` | `claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs::network_cell` |

`integration/not-approved` has no active producer; its template is strict and reads every declared leaf.

## Remaining families

Each later phase adds its own section here in the same shape when it
migrates a family.
