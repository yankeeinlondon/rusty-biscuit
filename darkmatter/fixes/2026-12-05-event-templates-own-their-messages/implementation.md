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
| 2 | `parameters`, `schema`, `list`, `frontmatter` | 29 | legacy |
| 2 | `config`, `integration` | 10 | legacy |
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

## Remaining families

Each later phase adds its own section here in the same shape when it
migrates a family.
