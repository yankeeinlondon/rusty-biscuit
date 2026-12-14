---
spec: /home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/fixes/2026-12-05-compose-prompts-only-for-eager-required/spec.md
plan: claudine/fixes/2026-12-05-compose-prompts-only-for-eager-required/plan.md
implemented-by: claude/opus
started-phase: "1"
decisions-for-review:
  - |-
    The shipped Darkmatter baseline schema is projected by phase like every other layer (Rule 3 says "every SimplifiedSchema layer"). So the nested, non-eager required fields inside lifecycle action shapes and `err` are no longer enforced by the schema at launch, only at completion; the lifecycle parser still validates lifecycle syntax. The alternative is to exempt the Darkmatter baseline from projection, which keeps launch checks on lifecycle shapes but leaves baseline-only requirements always due at launch, against the spec's "requirements inherited only from a baseline". Reversing means adding a `PhaseSource::Darkmatter` exemption in `darkmatter/lib/src/markdown/schemas/mod.rs` and restoring the edited expectation in `schema_phase_validation::phase_projection_preserves_merged_baseline_properties`.
  - |-
    A launch placeholder must be written by the document itself. Inherited state and `--state` values are never recorded as a supplier when the value is `null`, so any key held by inherited frontmatter or external state counts as caller-supplied (type-checked), even if the document also wrote `null` for it. The alternative, trusting only the recorded supplier, would let an inherited `null` silently pass as a placeholder. Reversing means changing `document_keys` in `darkmatter/lib/src/markdown/compose/schema_validation.rs` and `document_authored_keys` in Claudine's schema module.
  - |-
    Under the prompt launch policy, value conversion (coercion) also uses the launch projection, so a deferred missing property no longer stops sibling values from being converted; if the projection fails to build it falls back to unphased coercion. The alternative keeps unphased coercion, which would leave values unconverted whenever any non-eager required property is still absent. Reversing affects `EffectiveSchema::coerce_prompt_launch` and its call in `run_with_registry`.
  - |-
    A Markdown sequence container read through `prepare_sequence_document_values` is now always judged with the container (unphased) contract. Before, a Markdown container with an inline action happened to be judged at the inline launch phase. This gives the inline-list and referenced-file forms identical results, as the container ruling asks. The alternative keeps the old timing for Markdown containers and breaks that parity. Reversing touches `SchemaUse` selection in `claudine/lib/src/composition/sequence/document.rs` and `prompt_launch_container_inputs_are_required_inline_and_referenced`.
  - |-
    A root `seq.md` whose required, non-eager input is read only by its body step now launches that step and fails at completion with `output/invalid-value`. Before, the sequence refused up front. This follows the ruling that a body step uses the prompt contract. Meanwhile, until Phases 2–3 add the early refusal, a body interpolating a deferred input renders it as empty text (no `[missing input]` marker) and the provider launches once (see `dry_run_body_mode::selected_nested_body_defers_ordinary_inputs`). The alternative is to treat body interpolation as an "earlier use" that requires the value at launch, which the spec does not list.
  - |-
    `error_renderer_corpus.rs` reads fixtures shared with Darkmatter (cases 08, 11, 11-live). Instead of editing the shared fixtures and Darkmatter's golden stderr files, the Claudine test rewrites those cases locally to `eager` (`eager_topic()`), and the three Claudine `.snap` files were updated. The alternative edits `darkmatter/lib/tests/fixtures/error_renderer_corpus/*` and Darkmatter's goldens so both packages read the same input.
  - |-
    `simplified_schema::phase::merge_layer` no longer requires the layer under a projection to be a "simple object" root. That check is for a baseline under another schema; a layer's own projection carries the same root keywords (pattern keys, schema-valued `additionalProperties`). Without this change any prompt whose `$schema` uses `"<string>"` or pattern keys failed `compose` with `schema/malformed`. `PROJECTION_REVISION` stays 5 because previously accepted inputs produce identical output. The alternative is to keep the check and skip projection for such layers, which would leave their requirements always due at launch.
  - |-
    The registered `output/required-property` message wording (remedy sentences) was written by the implementer, and `RequiredPropertyDetail::finding()` (the typed-detail-to-diagnostic conversion) was built in Phase 1 rather than Wave 4. The generic boolean `certain` is kept out of this closed detail by a typed `Option<bool>` on the crate-private `attach_facts`, not by checking the code. Rewording is a template-only edit in `darkmatter/user-events/output/required-property/event.md` plus `just user-event-catalog --write`.
  - |-
    Performance: a prompt is now judged both unphased (by the dry-run key check and by `drop_invalid_optionals`) and at launch, so every process builds a second large schema (about 100 ms on a trivial `compose`, about 380 ms on a `sequence --dry-run`, debug build). About 160 Claudine CLI dry-run tests crossed 5 s on this host. Rule 4 points toward judging the key check and optional-dropping on the launch candidate for prompts (saves about 70–130 ms per process), but which root-union arm reports an unknown key could then depend on `required`, so dry-run diagnostics change. It was not done in Phase 1. The larger, pre-existing cost is the `sequence` kind default plan (about 900 ms per dry-run process, in simplified-schema `defaults.rs`).
  - |-
    Completion analysis, passive view: with no invocation, an absent required property is treated as "may still be supplied by a caller", so its finding is at most `possible`, never `certain`. The plan grades every passive finding as a warning but does not say what certainty an absent value gets. The alternative reports `certain` when the document itself supplies nothing, which reads as a stronger claim than an editor can make. Reversing is one line in `Analysis::run` in `darkmatter/lib/src/lifecycle/prompt_completion.rs` plus two test expectations.
  - |-
    Completion analysis, recovery: any reachable `retry`, `resume`, or `proxy` in `failure` or `finalize` that the caller says is still available makes every finding `possible` (so never a refusal). The analysis does not trace whether that recovery's reread or overlay would actually supply the property. Rule 9 asks for "a path to the next observable read", which this over-approximates in the safe direction: it can only miss a refusal, never refuse wrongly. Refining it means tracking `with:` overlays and disk writes in `Analysis::recovery`.
  - |-
    Completion analysis, early exits: every ending control directive other than `stop` in `initialize` (passive only) or `start` (`skip`, `proxy`, `break`, `error`, `retry`, `resume`, `defer`) counts as a way the document may leave before its completion check. That makes findings `possible`; when every path leaves, there is no finding. The plan names `skip`, `proxy`, an admitted `break`, and a terminal error. Counting `retry`/`resume`/`defer` too is the conservative reading.
  - |-
    Completion analysis, supplied values: a property whose starting value is present and already refused by the completion check gets no completion finding, because the launch verdict reports a supplied invalid value. This holds even when a later write might replace it. The alternative reports both, which duplicates the launch error.
  - |-
    Completion analysis, `set` with a dotted path (`meta.owner`): it is modeled as Claudine's runtime state applies it (the nested value is written into `meta`, creating it if absent). The `md` host stores a dotted key flat, so for `md` documents this is optimistic. Only Claudine prompts are analyzed, so this follows the consumer. Reversing means returning a widened `present` fact for nested writes in `runtime_set_write`.
  - |-
    Completion analysis, root unions: a known literal discriminant prunes arms even when a lifecycle action might later write the discriminant key (for example `start: set: {kind: b}`). Pending values and placeholders never prune. The alternative treats every key a lifecycle action may write as unsettled, which costs one extra pre-walk. Change `Analysis::prepare` if the reviewer wants it.
  - |-
    The finding's declaration origin comes from `EffectiveSchema::origins` (the highest layer that declares the property in any arm), not from the first supporting arm's declaration as Rule 6 suggests. For a single-object schema these are the same. For a union the effective origin can name a different arm's layer. A per-arm origin would need a new schema accessor; Phase 4, which places the diagnostic, can refine it.
  - |-
    `registered_prompt_mode` lives in Darkmatter's registration selection and names Claudine's host (`claudine`) and bundle paths (`schemas/composition.yaml`, `schemas/inline-composition.yaml`, and the four container document triggers) as constants, as Rule 13 directs. The alternative is a manifest or profile field that declares a trigger's prompt mode, which the plan rules out ("no manifest or profile format change").
  - |-
    The live check does not tell the analysis which file a frontmatter-writing action (`set_frontmatter`, `delete_frontmatter`, ...) targets, even when the target is a literal path to the prompt itself. The plan says to pass only target facts the caller already has, and the run has not resolved those targets before `start` (the resolver in the lifecycle executor is private). Effect: such a write always counts as "may write this document", so a self-targeted writer gets a harmless "may be missing" warning, and a self-targeted delete of a valid value only warns instead of refusing. Alternative: expose the executor's target resolution and pass `TargetFact::ActiveDocument`/`OtherFile` per literal operand; that would turn some warnings into refusals and needs tests in `required_property_runtime.rs` updated.
  - |-
    The refusal's recovery budget is judged generously: a retry counts as available while the document's retry budget allows this attempt, a resume while the provider supports resuming and its budget allows, and a proxy while the handoff chain is under its limit. So a `failure` stack with a remaining retry, resume, or proxy always turns a refusal into a warning, even when that retry could not change anything. Alternative: model whether the recovery path can actually supply the property (for example only a retry after a write); that would refuse more runs and needs Darkmatter's analysis to distinguish recovery kinds.
  - |-
    The pre-launch refusal is reported at the prompt file only, with no declaration line; warnings likewise. Locating the declaration (Rule 15) is done for the dry run in Phase 4. Alternative: carry the schema positions into the live check now; that needs the source positions retained on the launch schema.
  - |-
    A new legacy diagnostic code, `composition.required_property` (detail `source_path`, `property`, `problem`, `certainty`), backs the new error, alongside the registered `output/required-property` occurrence. The alternative was to reuse `composition.completion_schema`, but its detail shape (`properties` list) does not fit one property with problem and certainty.
  - |-
    The sequence-wide barrier walks the sequence a second time (`check_sequence_tree` with the caller and `initialize` layers) after the root plan is prepared, gated on there being a schema-bearing prompt; it rereads the files that walk reads. Alternative: attach the findings while the live preflight graph is built, avoiding the reread; that moves the attach into the graph loader and changes `completion_barrier` in `wrap/sequence/mod.rs`.
  - |-
    The barrier refuses only in narrow, certain cases: no guard on the task or any enclosing container, no looping, no averting control action in the root or enclosing stacks, no earlier task with unknown effect or a declared file write, and no task whose target is decided at its turn. Earlier shell tasks count as writing nothing (matching the existing rule that shell file writes are undeclared), the root's own missing inputs are not treated as pending, and nested body steps and root `sequence:` references get no barrier finding. Everything else is left to the per-task check at its turn. Alternatives: treat an earlier shell task as unknown (one-line change in the barrier's walk), or model nested body steps.
  - |-
    `dry_run_body_mode::selected_nested_body_defers_ordinary_inputs` now expects the live run of a selected nested body step with a missing non-eager `topic` to be refused before launch (`output/required-property`, zero launches), because the step's hooks are masked and nothing else supplies `topic`. Before, it expected a launch followed by `output/invalid-value`. Its dry-run half still expects no error; Phase 4 grades that occurrence.
source_files_during_phase_1:
  - simplified-schema/lib/src/phase.rs
  - simplified-schema/lib/src/simplified/convert.rs
  - simplified-schema/lib/src/simplified/types.rs
  - simplified-schema/lib/tests/l1/phase_projection.rs
  - simplified-schema/lib/tests/l1/schema_identities.rs
  - darkmatter/lib/src/markdown/schemas/mod.rs
  - darkmatter/lib/src/markdown/compose/schema_validation.rs
  - darkmatter/lib/src/markdown/compose/context/options.rs
  - darkmatter/lib/src/markdown/compose/nested.rs
  - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
  - darkmatter/lib/src/user_events/catalog.rs
  - darkmatter/lib/src/user_events/classification.rs
  - darkmatter/lib/src/user_events/classification_table.rs
  - darkmatter/lib/src/user_events/document.rs
  - darkmatter/lib/src/user_events/embedded_templates.rs
  - darkmatter/lib/src/user_events/mod.rs
  - darkmatter/lib/src/user_events/producer_contracts.rs
  - darkmatter/lib/src/user_events/prompt_completion.rs
  - darkmatter/user-events/output/required-property/event.md
  - darkmatter/registration/partials/classification.yaml
  - darkmatter/lib/generated/shipped.json
  - darkmatter/lib/tests/l1/main.rs
  - darkmatter/lib/tests/l1/prompt_launch_layers.rs
  - darkmatter/lib/tests/l1/prompt_launch_placeholders.rs
  - darkmatter/lib/tests/l1/schema_phase_validation.rs
  - darkmatter/lib/tests/l1/section_site_guard.rs
  - darkmatter/lib/tests/l1/user_event_required_property.rs
  - darkmatter/lib/tests/fixtures/registration_baseline/err.json
  - darkmatter/lib/tests/fixtures/user_event_gallery.md
  - darkmatter/dmls/tests/l1/claudine_task_guards.rs
  - claudine/registration/inline-composition.yaml
  - claudine/lib/generated/shipped.json
  - claudine/lib/generated/globals.lifecycle.json
  - claudine/lib/src/composition/mod.rs
  - claudine/lib/src/composition/types.rs
  - claudine/lib/src/composition/prepare.rs
  - claudine/lib/src/composition/inline_prompt.rs
  - claudine/lib/src/composition/schema/mod.rs
  - claudine/lib/src/composition/schema/classify.rs
  - claudine/lib/src/composition/schema/translate.rs
  - claudine/lib/src/composition/schema/tests.rs
  - claudine/lib/src/composition/schema/defaults_tests.rs
  - claudine/lib/src/composition/sequence/document.rs
  - claudine/lib/src/composition/sequence/preflight/inputs.rs
  - claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
  - claudine/lib/src/composition/completion/tests.rs
  - claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_schema.rs
  - claudine/lib/src/composition/looping/engine/tests/seed_state.rs
  - claudine/lib/src/composition/prepare/bootstrap/tests.rs
  - claudine/lib/src/composition/prepare/service/tests.rs
  - claudine/lib/tests/l1/main.rs
  - claudine/lib/tests/l1/prompt_launch_contract.rs
  - claudine/lib/tests/l1/embedded_inventory_preflight.rs
  - claudine/lib/tests/l1/invalid_trigger_findings.rs
  - claudine/cli/src/commands/compose/prep.rs
  - claudine/cli/src/commands/document_check/inputs.rs
  - claudine/cli/src/commands/document_check/launch.rs
  - claudine/cli/src/commands/document_check/preview.rs
  - claudine/cli/src/commands/document_check/selection.rs
  - claudine/cli/src/commands/document_check/tasks.rs
  - claudine/cli/src/commands/schema_interactive/mod.rs
  - claudine/cli/src/commands/schema_interactive/status.rs
  - claudine/cli/src/commands/schema_interactive/tests.rs
  - claudine/cli/src/commands/wrap/composition/staged_boot.rs
  - claudine/cli/src/commands/wrap/harness_orch/prompt.rs
  - claudine/cli/src/commands/wrap/sequence/jit.rs
  - claudine/cli/src/commands/wrap/sequence/phase1c.rs
  - claudine/cli/src/commands/wrap/sequence/task_run.rs
  - claudine/cli/tests/fixtures/check/codes/missing_properties/control/doc.md
  - claudine/cli/tests/fixtures/check/codes/missing_properties/finding/doc.md
  - claudine/cli/tests/l1/authored_site_context.rs
  - claudine/cli/tests/l1/compose_presence_parity.rs
  - claudine/cli/tests/l1/compose_schema_cli.rs
  - claudine/cli/tests/l1/dry_run_body_mode.rs
  - claudine/cli/tests/l1/dry_run_check.rs
  - claudine/cli/tests/l1/dry_run_dropped_optionals.rs
  - claudine/cli/tests/l1/dry_run_independent_references.rs
  - claudine/cli/tests/l1/dry_run_launch_values.rs
  - claudine/cli/tests/l1/dry_run_missing_inputs.rs
  - claudine/cli/tests/l1/error_renderer_corpus.rs
  - claudine/cli/tests/l1/guarded_shell_values.rs
  - claudine/cli/tests/l1/initialize_state_matrix.rs
  - claudine/cli/tests/l1/inline_completion_lifecycle.rs
  - claudine/cli/tests/l1/launch_trigger_schemas.rs
  - claudine/cli/tests/l1/level1_schema_prompt_pty.rs
  - claudine/cli/tests/l1/sequence_child_inputs_agreement.rs
  - claudine/cli/tests/l1/sequence_cli.rs
  - claudine/cli/tests/l1/sequence_overlay_pty.rs
  - claudine/cli/tests/l1/sequence_preflight_baselines.rs
  - claudine/cli/tests/l1/sequence_schema.rs
  - claudine/cli/tests/l1/sequence_task_causes.rs
  - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap
  - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__08-required-input-missing.snap
  - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo-live.snap
  - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo.snap
docs_updated_during_phase_1:
  - claudine/docs/topics/composition.md
  - claudine/docs/topics/error-architecture.md
  - darkmatter/docs/inline/schema-validation.md
  - darkmatter/docs/topics/schemas/definition.md
  - simplified-schema/docs/topics/language/types.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
  - .claude/skills/claudine/SKILL.md
  - .claude/skills/darkmatter/schema.md
  - claudine/docs/use-skills/use-claudine/composition.md
packages:
  - simplified-schema
  - darkmatter
  - darkmatter-lsp
  - claudine
  - claudine-cli
source_files_during_phase_2:
  - darkmatter/lib/src/lifecycle/prompt_completion.rs
  - darkmatter/lib/src/lifecycle/mod.rs
  - darkmatter/lib/src/markdown/schemas/prompt_arms.rs
  - darkmatter/lib/src/markdown/schemas/mod.rs
  - darkmatter/lib/src/config/registration/selection.rs
  - darkmatter/lib/src/config/registration.rs
  - darkmatter/lib/tests/l1/prompt_completion.rs
  - darkmatter/lib/tests/l1/main.rs
docs_updated_during_phase_2:
  - darkmatter/docs/topics/host-registration.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
  - .claude/skills/darkmatter/lifecycle.md
message-to-agent: |-
  Phase 3 landed the live checks. Per attempt: `claudine::composition::admission::PromptAdmission` (library) called from `harness_orch/loop_control.rs::admit_prompt_phase`; a certain refusal is `CompositionError::RequiredProperty` (classification `output/required-property`, legacy code `composition.required_property`) routed through `blocked`; warnings print via `emit_document_entries` with a file-only location (no declaration line yet: Rule 15's positions are yours for the dry run). `LaunchSchema` now carries `placeholders`. Sequence-wide: `CheckedTask::completion: Option<CheckedCompletion { document, findings, decisive }>` is attached by `sequence/preflight/completion.rs::attach_completion`, but ONLY when `SequenceCheckRequest { completion: true, .. }`; today only the live barrier (`wrap/sequence/mod.rs::completion_barrier`) and the `check_tree_tests::check` helper ask. For the dry run (Wave 7) set it in `document_check/tasks.rs`, and keep `dry_run_shared_observations::one_preparation_per_schema::one_or_two_tasks_of_one_prompt_prepare_its_schema_alike` within its bound (<= 3 preparations): the attach calls `load_effective_schema` with the call's records and no fallback dir, which is a different memo key than the dry run's own prompt pass, so reuse the `launch_schema` that `prompt_inputs` already prepares instead of adding a preparation. `dry_run_body_mode::selected_nested_body_defers_ordinary_inputs` still expects no dry-run error for a selected nested body step whose `topic` is now refused live (hooks masked); Phase 4 should grade that occurrence and update the dry-run half. The barrier only attaches findings to explicit prompts, `task:` prompts and root body steps (not nested body steps). Mutation targets are never passed as facts (see decisions-for-review). Docs (composition topic, flow-control, sequences, skills) are untouched; Phase 5 owns them.
source_files_during_phase_3:
  - claudine/lib/src/composition/admission.rs
  - claudine/lib/src/composition/admission/tests.rs
  - claudine/lib/src/composition/mod.rs
  - claudine/lib/src/composition/types.rs
  - claudine/lib/src/composition/prepare.rs
  - claudine/lib/src/composition/inline_prompt.rs
  - claudine/lib/src/composition/completion/tests.rs
  - claudine/lib/src/composition/schema/mod.rs
  - claudine/lib/src/composition/error/mod.rs
  - claudine/lib/src/composition/error/user_events.rs
  - claudine/lib/src/composition/error/render/mod.rs
  - claudine/lib/src/composition/error/render/schema.rs
  - claudine/lib/src/diagnostics/registry.rs
  - claudine/lib/src/diagnostics/registry/codes.rs
  - claudine/lib/src/composition/sequence/preflight/check.rs
  - claudine/lib/src/composition/sequence/preflight/completion.rs
  - claudine/lib/src/composition/sequence/preflight/mod.rs
  - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
  - claudine/lib/src/composition/sequence/preflight/tests/declaration_shapes.rs
  - claudine/lib/src/composition/sequence/preflight/tests/provider_dependencies.rs
  - claudine/lib/src/composition/sequence/preflight/tests/required_property.rs
  - claudine/lib/tests/l1/list_sequence_routes.rs
  - claudine/lib/tests/l1/sequence_list_parity.rs
  - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
  - claudine/cli/src/commands/wrap/sequence/mod.rs
  - claudine/cli/src/commands/document_check/keys.rs
  - claudine/cli/src/commands/document_check/tasks.rs
  - claudine/cli/tests/l1/main.rs
  - claudine/cli/tests/l1/required_property_runtime.rs
  - claudine/cli/tests/l1/required_property_sequence.rs
  - claudine/cli/tests/l1/level1_schema_prompt_pty.rs
  - claudine/cli/tests/l1/dry_run_body_mode.rs
  - claudine/cli/tests/l1/error_guards.rs
  - darkmatter/lib/src/lifecycle/prompt_completion.rs
  - darkmatter/lib/src/markdown/schemas/prompt_arms.rs
  - darkmatter/lib/src/user_events/migration.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
---

# Implementation Log for 2026-12-05-compose-prompts-only-for-eager-required (6 phases)

## Phase 1

- Baseline: the worktree already carried uncommitted, unrelated edits from
  `2026-12-05-lifecycle-call-form` (29 modified files plus `call_refusal.rs`
  and that fix's review files). They were snapshotted before work began and
  are not part of this phase; this phase's file lists exclude them.

### Wave 1 — Project schema layers (Rule 3)

- Phase presence now applies to every SimplifiedSchema layer, not only the
  authored document. `EffectiveSchema` retains `PhaseLayers` (baseline,
  each pruned trigger layer, the document) with a `PhaseSource`
  (`Raw`, `Darkmatter`, `Root`, `Shape`, `Arms`). Each layer is lowered with
  `phase::lower`, overlaid on its own resolved JSON with
  `phase::merge_with_effective` (`project_layer`, memoized in
  `LAYER_PROJECTIONS`), then reassembled through the existing
  `merged_trigger_schema` / `merge_around_union` path (`assemble_layers`,
  shared with `prepare_site_schema`). The passive step is unchanged
  (`make_passive` always applied, memoized in `DERIVATIONS`).
- `BaselineDeclarations::Custom` records the SimplifiedSchema root (`None`
  for a raw baseline); raw layers keep their authored `required`.
- `Lowering::lists_required` exempts `generated` at Launch even with
  `eager`; `PropertyDef::is_generated` added. `PROJECTION_REVISION` 4 → 5,
  with the pinned identity in `simplified-schema` `schema_identities`
  updated.
- `schema_phase_validation::phase_projection_preserves_merged_baseline_properties`
  now declares its baseline `required; eager`: a non-eager baseline
  requirement no longer blocks launch (intended by Rule 3).
- Docs: `darkmatter/docs/inline/schema-validation.md`,
  `darkmatter/docs/topics/schemas/definition.md`,
  `simplified-schema/docs/topics/language/types.md`; skill
  `.claude/skills/darkmatter/schema.md`.
- Tests: `darkmatter/lib/tests/l1/prompt_launch_layers.rs` (11
  `prompt_launch_*` cases: baseline-only and trigger-only requirements in
  both phases, supplied baseline value still type-checked, higher-layer
  override, eager trigger file, defaults, generated+eager, nested
  definition in a trigger, registered root union × document union, raw
  baseline control, identities including projected layers) and
  `simplified::convert::prompt_launch_presence::prompt_launch_generated_eager_required_is_exempt_at_launch_and_required_at_completion`.
- Verification: darkmatter slices `prompt_launch|schema_phase_validation`
  (30/30), schema unit tests (143/143), trigger merge / isolated / cache
  validity (101/101), validation summary / union / constraint / presence
  modules (74/74), `layered_validator_identities` (13/13, rerun alone after
  a concurrent-build miscount of compiles), and the nested template /
  conjunctive / recursive / lifecycle parity modules (181/181).
  simplified-schema has no `test-slice` recipe; the subagent ran its suite
  via `just _test simplified-schema` (2268 passed before a pinned identity
  failure it then fixed; rerun 107/107).

### Wave 1 — Register completion finding (Rule 15, Darkmatter part)

- New event `darkmatter/user-events/output/required-property/event.md`
  (title `Required Prompt Property`, closed detail `property`,
  `problem: enum(missing, invalid)`, `certainty: enum(certain, possible)`).
- `darkmatter/lib/src/user_events/prompt_completion.rs`:
  `REQUIRED_PROPERTY_CODE`, `RequiredPropertyProblem`,
  `RequiredPropertyCertainty`, `RequiredPropertyDetail` (deny unknown
  fields) and `RequiredPropertyDetail::finding(severity, source) -> Diagnostic`,
  which uses the one template for both grades.
- `user_events/document.rs` gained `attach_facts(.., certain: Option<bool>, ..)`;
  `None` keeps the generic boolean `certain` out of this closed detail.
- Inventory: `classification_table.rs`, `catalog.rs`,
  `producer_contracts.rs`, two registry guards in `classification.rs`
  (227 → 228). Generated: `embedded_templates.rs`,
  `registration/partials/classification.yaml`,
  `tests/fixtures/user_event_gallery.md` (`just user-event-catalog --write`,
  `--check` clean), and root `just shipped-schemas` (darkmatter and
  claudine `shipped.json`, claudine `globals.lifecycle.json`; diffs contain
  only the new code).
- Tests: `user_event_required_property::required_property_*` (9).
- Verification: darkmatter `required_property` 18/18; catalog / templates /
  gallery / shipped artifacts 186/186; user-event modules 189/189;
  registered codes / presentation 94/94; claudine shipped artifacts /
  registration / host catalog / errors 125/125; `just lint` clean.

### Wave 2 — Normalize launch placeholders (Rule 5, Darkmatter part)

- New public API in `darkmatter::markdown::schemas`:
  `EffectiveSchema::prompt_launch_instance(instance, authored) -> PromptLaunchInstance`,
  `validate_prompt_launch(stored, authored, positions) -> PromptLaunchReport`,
  `validate_prompt_launch_completed(completed, authored_flags, authored) -> PromptLaunchReport`
  (both report types carry the `ValidationReport` or candidate plus the
  placeholder keys). `ComposeOptions::with_prompt_launch_validation(bool)`
  (default off; active only with `schema_phase == Some(Launch)`), part of
  both identity encoders only when on, reset for `::file`/remote children
  (`directive_child_request`) and `nested.rs::prepare_child`.
- A placeholder is a document-authored top-level `null` that survives
  defaults, whose winning declaration is SimplifiedSchema, and that every
  applicable root arm both requires and rejects as `null` (judged per arm
  with structured problems; only a literal discriminant prunes arms, and
  `null`s never prune). It is removed from the validation candidate only;
  the frontmatter and recorded suppliers are untouched.
- In `run_with_registry`, document-authored keys are those with no
  `value_supplier`, present in the raw authored values, and not held by
  `inherited_frontmatter`/`external_state`. Under the policy both coercion
  and verdict use the canonical (non-passive) launch projection, so a
  missing eager file still fails; the passive projection keeps its own
  derived identity.
- Tests: `darkmatter/lib/tests/l1/prompt_launch_placeholders.rs` (19
  `prompt_launch_*` cases: literal and expression null, eager placeholder
  reported missing, caller/setter/`with`/state/inherited null keeps its type
  check with supplier preserved, pending template, nullable types, union
  arms with unknown/known/placeholder discriminators, defaults first,
  nested null, raw JSON Schema control, missing eager file, policy off,
  transcluded child reset) and
  `options::…::prompt_launch_validation_participates_in_graph_and_cache_identity`.
- Verification: darkmatter `prompt_launch` 31/31; phase/identity/schema
  units 175; compose schema validation 83; options/defaults/setters/
  transclusion 191; `eager_file` 54; claudine `composition::schema::` 45 +
  164 (compile check). `just lint` clean.
- Docs: `darkmatter/docs/inline/schema-validation.md` ("Agent prompt launch
  placeholders"), `darkmatter/docs/topics/schemas/definition.md`; skill
  `.claude/skills/darkmatter/schema.md`.

### Wave 3 — Unify Claudine preparation (Rules 1, 2, 4 and the Rule 5 adapter)

- `SchemaUse::{Prompt, Container}` (exported from `composition/schema`)
  replaces `launch_phase_for_mode`; `Prompt` → `Some(Launch)`,
  `Container` → `None`. Threaded through `pre_validate_*`,
  `build_schema_status_report_for_mode`, `PrepareMode::Values`,
  `prepare_values_with_schema`, and `LaunchSchema` (`phase` became
  `schema_use` with a `phase()` helper).
- Prompt sites: direct compose (previously unphased), inline compose,
  `pre_validate_schema`, shell approval and selection hints, bootstrap,
  `jit.rs`, and `phase1c` for a step subject; the CLI dry-run
  `prompt_inputs` and root-body probe use the new
  `sequence::document::prepare_prompt_values_with_schema`. Container sites:
  `prepare_sequence_document_values`, `preflight/inputs.rs::check_stored_owner`,
  `phase1c` for a document subject; `promote_null_required_to_missing` now
  runs only for `Container`.
- Rule 5 adapter: `document_authored_keys` = frontmatter keys minus caller
  keys (set overrides, retry overlay) minus inherited keys;
  `post_shell_validate` further keeps only keys whose winning value is the
  document's. Prompt judgments call `validate_prompt_launch` /
  `validate_prompt_launch_completed`; `canonical_compose_options` turns on
  `with_prompt_launch_validation` only for `Prompt`.
- `claudine/registration/inline-composition.yaml`: `prompt` and `sections`
  are `required; eager`; `claudine/lib/generated/shipped.json` regenerated
  with root `just shipped-schemas` (one digest plus the two constraints).
- New tests: `claudine/lib/tests/l1/prompt_launch_contract.rs` (9
  `prompt_launch_*`: eager collected / non-eager deferred in both modes,
  trigger requirement timing, invalid supplied value rejected, defaults,
  raw JSON Schema, nested launch phase, document null placeholder,
  transcluded fragment contract),
  `sequence/preflight/inputs/tests.rs::prompt_launch_container_inputs_are_required_inline_and_referenced`
  (inline YAML list, inline Markdown list, referenced file), and
  `cli/tests/l1/dry_run_missing_inputs.rs::prompt_launch_compose_lets_a_value_start_writes_stay_absent_at_launch`
  (the spec's reproduction: dry run clean, live run succeeds).
- Existing tests whose subject is launch collection or missing-input
  reporting now declare `eager` (lib `schema/tests.rs` ~20,
  `defaults_tests.rs`, `prepare/service/tests.rs`, `prepare/bootstrap/tests.rs`,
  `looping/engine/tests/seed_state.rs`, `tests/l1/invalid_trigger_findings.rs`;
  CLI `schema_interactive/tests.rs`; CLI L1 `compose_presence_parity`,
  `compose_schema_cli`, `dry_run_dropped_optionals`, `dry_run_launch_values`,
  `launch_trigger_schemas`, `level1_schema_prompt_pty`,
  `sequence_overlay_pty`, `sequence_schema`, `sequence_cli`,
  `sequence_child_inputs_agreement`, `sequence_preflight_baselines`,
  `sequence_task_causes`, `initialize_state_matrix`,
  `authored_site_context`). Tests whose subject is timing now assert the
  deferred verdict (four in `schema/tests.rs`, three in
  `defaults_tests.rs`, `inline_completion_lifecycle.rs` renamed to
  `a_conditional_required_property_resolved_to_null_is_deferred_to_completion`,
  and `guarded_shell_values.rs` with an added `required; eager` row).
  `error_renderer_corpus.rs` rewrites three shared Darkmatter fixture
  cases locally to `eager` (`eager_topic()`), with their three `.snap`
  files updated.
- Docs: `claudine/docs/topics/composition.md` (statements made false by the
  change: launch table now one column for both modes, null bullet,
  validation timing), `claudine/docs/topics/error-architecture.md`
  example; caller skill `claudine/docs/use-skills/use-claudine/composition.md`
  (publication is Phase 6's `just publish-skills`); repo skill
  `.claude/skills/claudine/SKILL.md` (pre-existing edits preserved).
  Comments corrected in `schema_interactive/status.rs` and
  `compose/prep.rs`.
- Subagent verification: claudine `prompt_launch` 16/16,
  `composition::schema::tests` 164/164, other `composition::schema` 45/45,
  `composition::prepare` 154/154, plus every touched sequence/error/CLI L1
  module in ≤200-test slices; darkmatter `prompt_launch` 31/31; claudine
  `just lint` clean.
- Departure noted for later phases: compose does not yet refuse a proven
  missing deferred property before spawn and emits no advisory (Phases 2–3).
  (Corrected after the phase gate: a body that reads a deferred input
  (`{{ topic }}`) does **not** report `parameters/missing`; the body renders
  it empty and the run fails at completion with `output/invalid-value`. See
  "Phase gate" below.)

### Phase gate

- **Bracket 1** (changed symbols): covered by each wave's anchored
  `just test-slice` runs listed above (`prompt_launch`, `required_property`,
  schema phase / identity / unit modules, composition schema / prepare
  modules, touched CLI L1 modules).
- **Bracket 2** (changed packages in full, `just test --no-fail-fast`):
  - simplified-schema: 2854 + 2369 passed, 0 failed.
  - darkmatter, first run: 21339 passed, 2 failed. Both were guards tripped
    by this phase:
    `registration_baseline::the_err_global_is_unchanged` (golden blessed
    with `DARKMATTER_BLESS_REGISTRATION_BASELINE=1`; the diff adds only
    `output/required-property`), and
    `section_site_guard::section_value_origins_are_read_only_through_the_accessor`
    (allowlisted the one `.value_supplier(` in `schema_validation.rs` with
    its reason: a launch placeholder must be document-written).
  - claudine, first run (killed at the 10-minute background limit, then
    rerun to completion): 17994 passed, 11 failed. Ten dry-run tests whose
    subject is missing-input reporting declared a non-eager input; they now
    declare `eager` (`dry_run_missing_inputs` ×5,
    `dry_run_independent_references` ×2, `dry_run_check` ×2 with the
    `missing_properties` fixtures and human snapshot), and
    `dry_run_body_mode::selected_nested_body_requires_ordinary_inputs` became
    `selected_nested_body_defers_ordinary_inputs` (dry run clean, live run
    launches once and fails with `output/invalid-value`). One was a real
    regression:
    `dry_run_schema_key_occurrences::a_dry_run_root_advice_shows_its_key_between_its_neighbors`
    failed with `schema/malformed` because `phase::merge_layer` refused a
    document root with `"<string>"`/pattern keys; fixed in
    `simplified-schema/lib/src/phase.rs` with six new `prompt_launch_*`
    tests in `prompt_launch_layers.rs` and
    `phase_projection::a_pattern_key_root_projects_onto_its_own_schema`.
  - Final full runs: darkmatter 21349/21349 passed; claudine 18005/18005
    passed; simplified-schema `just test` green (2855 + 2370) after the
    `phase.rs` fix.
- **Bracket 3** (dependents): the seam changed (new public API, new
  registered code, launch-time behavior). Of the reverse dependents
  (`messenger`, `research`, `claudine-gen`, `claudine-contract`, and five
  CLIs that use Darkmatter only for rendering), `claudine-gen` and
  `claudine-contract` run inside the claudine area gate, and only `messenger`
  (research loading through `effective_for`) and `research` (frontmatter
  validation) read schemas. Ran `messenger`
  `binary(research_validation) | binary(research_corpus)` 65/65 and
  `research` `test(/skill_validation/) | test(/^validation::/)` 63/63.
- **Lint**: `just lint` clean in simplified-schema, darkmatter, claudine.
  `just check-tier-coverage` passes for all three.
- **Scope calculator**: `git status --porcelain --untracked-files=all | awk
  '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` →
  `packages: [claudine, claudine-cli, darkmatter, darkmatter-cli,
  darkmatter-lsp, simplified-schema, test-toolkit]`, `change_class:
  package` (includes the pre-existing lifecycle-call-form edits); gates
  were required and ran.
- **Cross-OS**: not needed for this phase. It adds no `#[cfg]` code and does
  not change path handling, file-system access or process spawning (eager
  file existence checks keep their existing route). Left to the final phase.

### Slow tests

- `darkmatter-lsp` `claudine_task_guards::task_guards_check_pid_arguments_and_group_when_stays_unknown`
  (Linux): already slow before this phase (5.1–6.0 s in earlier runs;
  5.5 s in this phase's package run, 4.6 s alone). Attempt 1 split it
  into `task_guards_check_pid_arguments`,
  `markdown_lifecycle_guards_check_pid_arguments`, and
  `a_misplaced_group_when_stays_unknown`. Each assertion is unchanged.
  After: 3.6–3.8 s alone. In module runs it measured 4.8 s and later
  5.2 s under load. Cause: each test starts an LSP session over Claudine's
  full registration.
- `darkmatter-lsp` `claudine_task_guards::{task_guards_malformed_yaml_expression_has_one_diagnostic,
  task_guards_root_literal, task_guards_root_block, task_guards_root_flow}`
  and `registered_error_codes::container_events::reads::{inline_sequence,
  inline_group, catalog_document}` (Linux): 5.0–5.3 s in the final
  darkmatter package run while host load was about 15. They take
  3.8–3.9 s alone and stay under 5 s when their modules run alone. They are
  load-sensitive, with the same session-startup cause as above, and Phase 1
  does not change DMLS validation. No attempt was made beyond the split
  above.
- Claudine (Linux): 443 slow in the final package run, against 228–248
  slow per full run at HEAD on this host. Tests that were slow before kept
  their times (median ratio 1.04). About 160 are newly slow, mostly
  `claudine-cli` dry-run and sequence modules (`dry_run_task_turn_writes`,
  `dry_run_body_mode`, `dry_run_initialized_files`, `dry_run_later_state`,
  `task_input_precedence`, …). Examples:
  `dry_run_body_mode::empty_leg_name_cannot_register` took 4.87 s alone
  and 6.1 s in the package run. After attempt 1 it took 4.67 s alone and
  5.28 s in its module.
  `shared_type_validation_baseline::shipped_routes::standalone_task` took
  7.5 s in the package run.
  Attempt 1 measured one cold `claudine sequence --dry-run` process (about
  2.1 s, debug build). New in this phase: the launch projection of the
  registered root-union layer (200–255 ms) and the launch default plan
  (130–140 ms). Already there before: the `sequence` kind default plan
  (860–920 ms). The fix: `passive_derivation` skips the copy-and-compare
  when no eager file format is present (`names_eager_file`). That saves
  1–3% per process (trivial compose 401 → 395 ms; sequence dry run
  2146 → 2132 ms). Three other candidates were rejected with reasons:
  - deriving projected-layer identity from inputs is unsafe, because
    `eager` is absent from the lowered JSON;
  - deriving arm identities breaks hash-keyed arm sharing;
  - shipping precomputed projections cannot ship the compile or the
    default plan.

  No second attempt: the remaining option changes dry-run diagnostics,
  saves about 6% per process, and is recorded under decisions-for-review
  for Phase 4. These tests are still slow.

### Requirement-to-test mapping (Phase 1)

| Requirement | Tests |
| --- | --- |
| Launch lists only required + eager + non-generated, in every SimplifiedSchema layer | `prompt_launch_layers::prompt_launch_*` (baseline-only, trigger-only, override, generated, nested definition, unions, raw control, identities, pattern-key roots); `simplified::convert::prompt_launch_presence::*` |
| Completion still requires every required property | same files, Completion halves |
| Registered `output/required-property` with closed typed detail | `user_event_required_property::required_property_*` |
| Document-authored null is a launch placeholder; caller/inherited/`with` null is type-checked | `prompt_launch_placeholders::prompt_launch_*` (19), `prompt_launch_contract::prompt_launch_a_document_null_placeholder_waits_unless_eager` |
| Both prompt modes collect eager, defer non-eager, reject invalid supplied values, apply defaults | `prompt_launch_contract::prompt_launch_both_modes_*`, `…supplied_invalid…`, `…default…`, `…trigger_requirement…`, `…nested_requirement…` |
| Raw JSON Schema unchanged | `prompt_launch_raw_baseline_keeps_its_requirement`, `prompt_launch_a_raw_json_schema_requirement_is_enforced_at_launch`, `prompt_launch_raw_json_schema_declaration_has_no_placeholder` |
| Containers keep their up-front contract; inline equals referenced | `sequence::preflight::inputs::tests::prompt_launch_container_inputs_are_required_inline_and_referenced` |
| Fragments keep their read-time contract | `prompt_launch_contract::prompt_launch_a_transcluded_fragment_keeps_its_read_time_contract`, `prompt_launch_placeholders::prompt_launch_transcluded_child_does_not_inherit_the_policy` |
| Spec reproduction (`start` sets a required value) | `dry_run_missing_inputs::prompt_launch_compose_lets_a_value_start_writes_stay_absent_at_launch` |

## Phase 2

### Wave 4: what was built

- **Shared analysis** `darkmatter::lifecycle::prompt_completion` (`darkmatter/lib/src/lifecycle/prompt_completion.rs`):
  `analyze_completion(CompletionInputs) -> Vec<RequiredPropertyFinding>`, `PromptMode::{Compose, Inline}`,
  `InvocationKnowledge::{PassiveDocument, Run}`, `TargetFact`, `RecoveryAvailability`, `mentions_property`, and
  `RequiredPropertyFinding::diagnostic(source)`, which builds on Phase 1's `RequiredPropertyDetail::finding`. The input is
  a builder (`CompletionInputs::new(...).with_pending/with_placeholders/with_producers/with_target/with_start/with_recovery/with_prompt_text`),
  so an adapter passes only the facts it already holds.
- **Passive launch validator** for the two report consumers in Phase 4: `validate_passive_prompt(schema, stored,
  authored, positions, lifecycle, mode) -> PassivePromptReport { launch, caller_inputs, findings }`. It is
  `EffectiveSchema::validate_prompt_launch_passive` (the launch verdict with the default pending policy) plus
  `PassiveDocument` findings.
- **Schema side** in a new child module `darkmatter/lib/src/markdown/schemas/prompt_arms.rs`, which can reach the
  private phase projections: `EffectiveSchema::completion_arms` gives the viable root arms (pruned only by a settled
  literal discriminant) with both passive projections. `CompletionArms::{defers, judge, generated}` answer per arm:
  whether completion demands the property while launch does not, and what completion would say of a value, after
  defaults. Nothing matches on message text; judgments use `ValidationProblemCode::MissingRequired` and instance paths.
- **Walk**: each stack is walked once in order: `initialize` only for a passive reader, `start` unless masked. Each
  property keeps an exact value while all paths agree, or the per-arm outcomes {missing, valid, invalid}. A
  non-literal guard runs both bodies and joins them. `stop` joins the event's end. `prep` returns with no live effect.
  Every other ending control is a bypass. A retry, resume, or proxy in `failure` or `finalize` that is still
  available is a repair. Writes come from `set` (static paths, including nested overlap) and the seven
  `*_frontmatter` verbs that `executor.rs::mirror_frontmatter_mutation` mirrors. An unproved target or templated key
  is a possible write (a join with the old fact). `no_error` joins the old and new facts.
- **Host selection** `registered_prompt_mode(&Selected)` in `config/registration/selection.rs`, re-exported from
  `config::registration` and `lifecycle::prompt_completion`. The inline trigger gives `Inline` and the composition
  trigger gives `Compose`. A matched sequence, task, group, or group-catalog document trigger declines. Another
  host, an ambiguous selection, and `md` documents give `None`. No manifest or profile change.
- No new `DiagnosticSource`/`EventLocation`/`WarningLocation` constructions, so `located_diagnostic_guard` is
  unaffected. The analysis evaluates no expression, resolves no target, and reads no file. This is proved by
  `prompt_completion_analysis_is_inert`.

Departures and choices are recorded in `decisions-for-review` (passive certainty, coarse recovery, early-exit set,
supplied invalid values, dotted `set` paths, discriminant writes, origin attribution, Claudine constants in selection).

### Requirement-to-test mapping (Phase 2)

All in `darkmatter/lib/tests/l1/prompt_completion.rs` (L1, F2: the public crate API over real schema assembly and
the real lifecycle parser with Claudine's event names, in a per-test temp dir).

| Requirement (plan Wave 4) | Test |
| --- | --- |
| guaranteed initial value, literal writer, both arms valid, conditional writer, literal guard folding, late invalid replacement, expression writer, `stop` (static and guarded), supplied invalid value left to launch, default | `prompt_completion_value_flow_table` |
| nested overwrite overlap (valid, invalid, unrelated path) | `prompt_completion_nested_set_overlaps_its_top_level_property` |
| each mirrored frontmatter operation (set, merge, delete, increment, decrement, append, prepend, append over a wrong type) | `prompt_completion_mirrored_frontmatter_operations` |
| unrelated file, unresolved target, unresolved key, unproved delete | `prompt_completion_unproved_targets_and_keys_are_possible_writes` |
| pre-completion handoff, `skip` after initialize, recovery with a later reread, spent recovery, finalize proxy, statically skipped retry, private `prep` state, `success` write too late | `prompt_completion_handoffs_and_recovery_keep_a_refusal_possible` |
| every path leaves before the check | `prompt_completion_every_path_leaving_before_the_check_reports_nothing` |
| route read order (initialize only passively), masked `start`, tolerated failure | `prompt_completion_initialize_is_folded_only_for_a_passive_reader`, `prompt_completion_masked_start_supplies_nothing`, `prompt_completion_tolerated_failure_keeps_the_old_value` |
| pending expression, placeholder, passive caller uncertainty | `prompt_completion_pending_placeholder_and_passive_inputs` |
| generated and stamped properties (with and without producer) | `prompt_completion_generated_and_produced_properties_are_exempt` |
| eager and optional properties not analyzed | `prompt_completion_eager_and_optional_properties_are_not_analyzed` |
| exact authored mention, missing prompt text, inline never an error | `prompt_completion_inline_mention_suppresses_only_its_own_warning`, `prompt_completion_mention_is_an_exact_token` (`release-id`, `provide`, `group_id` vs `id`; case) |
| union agreement (selected arm, pending discriminant, both arms demand, arm accepts the write) | `prompt_completion_union_findings_need_every_viable_arm` |
| nested branch visit counts (4 × 5-deep nests, 6^4 paths, 44 visits) | `prompt_completion_nested_branches_visit_each_node_once` |
| inert analysis (values, disk, directory unchanged) | `prompt_completion_analysis_is_inert` |
| registered code, typed detail, severity, origin | `prompt_completion_finding_converts_to_the_registered_diagnostic` |
| passive validator: eager missing as caller input, no deferred launch problem, pending set aside, warning finding | `prompt_completion_passive_validator_reports_launch_and_completion_apart` |
| host selection: compose, inline, inline over compose, sequence container, ordinary Markdown, other host, ambiguous | `prompt_completion_selection_reads_the_matched_prompt_trigger`, `prompt_completion_selection_ignores_other_and_ambiguous_hosts` |
| stack slots under Claudine's names (fixture control) | `prompt_completion_stacks_parse_into_their_slots` |

The input robustness matrix does not apply: no file or configuration reader changed (plan Rule 17).

### Verification

- Bracket 1 (changed symbols): only new code. Every changed existing file gained a module declaration, a
  re-export, or an appended function. The bracket is the 22 new tests: `just test-slice 'test(/prompt_completion/)'`
  in `darkmatter/` gave 22 passed. The first runs failed only on test fixtures: `when` takes an expression, not a
  template; conditionals nest at most 5 deep; `stop` must end its list; the nested object needed `(required)`.
- Bracket 2: `just test --no-fail-fast` in `darkmatter/` gave 21,371 passed and 10 skipped (darkmatter 15,197,
  darkmatter-cli 3,424, darkmatter-lsp 2,723, zed-dmls-cli 27). `just lint` in `darkmatter/` is clean after fixing
  two clippy findings (single-match, type complexity). `just check-tier-coverage darkmatter` reports nothing stranded.
- Bracket 3: the seam gained exports (a new module, `registered_prompt_mode`,
  `EffectiveSchema::validate_prompt_launch_passive`) and changed none. No dependent package references them, and
  none glob-imports `darkmatter::lifecycle`, `config::registration`, or `markdown::schemas`, so the narrowed test
  set is empty. `cargo check -p claudine -p claudine-cli -p test-toolkit --tests` is clean. `hug blast-radius
  --exported` reported no changes because it does not see the untracked new files.
- Gate scope: `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3
  scripts/ci/affected_scope.py` reported `packages: [darkmatter, test-toolkit, claudine]` and `change_class: package`,
  so the gates were run, not skipped.
- Cross-OS: not needed this phase. There is no `#[cfg]` code, no path handling, no filesystem access beyond test
  temp dirs, and no process spawning. Left to the final phase.

### Slow tests

Four darkmatter-lsp tests went over 5 s in the package run. All of them are under 5 s alone, and none of them
exercise this phase's code. Phase 1 already recorded these tests as load-sensitive. No attempt was made, because
the code they test is unchanged:

| Test (Linux) | Package run | Alone |
| --- | --- | --- |
| `claudine_task_guards::task_guards_group` | 5.40 s | 3.72 s |
| `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key` | 5.15 s | 4.05 s |
| `registered_error_codes::container_events::reads::inline_sequence` | 5.01 s | 4.06 s |
| `registered_error_codes::container_events::reads::task_file` | 5.42 s | 4.50 s |

The new `prompt_completion` tests take 0.02–0.21 s each.

## Phase 3

### Starting state

- Phase 2's changes were still uncommitted in the working tree when Phase 3 began (the darkmatter `prompt_completion` files and their edits). Phase 3 builds on them and leaves them in place; the "uncommitted tree is this phase" assumption of the gate-skip rule does not hold, which does not matter here because the gates run anyway.

### Route prompt admission (Wave 5)

- Library: new `claudine::composition::admission` (`PromptAdmission` → `AdmissionVerdict { warnings, refusal }`). It runs Darkmatter's `analyze_completion` once per attempt with `InvocationKnowledge::Run`, the attempt's stabilized values, the retained `LaunchSchema` (only when `schema_use == Prompt`), its lifecycle, `pending_keys(values)`, the retained launch placeholders, the inline closure stamps (`CLOSURE_OWNED_PROPERTIES` minus `prompt`) as producers, the authored inline `prompt` read from the inline guard's captured document (never a caller replacement), `with_start`, and the attempt's remaining recoveries. The first `Severity::Error` finding becomes `CompositionError::RequiredProperty`.
- `LaunchSchema` gained `placeholders` (filled in `schema/mod.rs::post_shell_validate`'s `finish` from `EffectiveSchema::prompt_launch_instance` for a prompt; empty for a container). Darkmatter's `prompt_arms::pending_keys` became `pub` and is re-exported from `lifecycle::prompt_completion`.
- `CompositionError::RequiredProperty { source_path, finding }`: classification `output/required-property`; its occurrence is the finding's own registered projection (`RequiredPropertyFinding::diagnostic`), so the generic `attach` never adds the boolean `certain` the closed detail refuses. Legacy code `composition.required_property` (detail `source_path`, `property`, `problem`, `certainty`) registered in `diagnostics/registry/codes.rs` (catalog count 80 → 81), rendered in the schema status-block family. The lifecycle artifact already lists `output/required-property` (Phase 1); `just shipped-schemas` regeneration is recorded below.
- CLI: `harness_orch/loop_control.rs::admit_prompt_phase` runs after `install_recovery_preparation` and `publish_pass_preparation`, before the harness plan, `start`, and the provider. Warnings go out through `emit_document_entries` (skipped under `--silent`). A refusal is captured and routed through `drive_terminal_recovery` with `LifecycleSignal::Blocked`, the typed `err`, the live materialization and no session: `NextAttempt` → `LoopStep::NextAttempt`, `Proxy` → `surface_or_adopt_terminal_proxy`, `Cancelled` → `settle_cancelled_recovery`, `Completed` → the original error. Recovery availability: retry = retry budget permits the attempt; resume = provider supports resume and the resume budget permits; proxy = `!proxy_budget_exhausted(chain length)`.
- Because the sequence prompt runner (`WrapperPromptRunner::run`, and the looping path) launches through `execute_composition_request_inner` → the same harness loop, and a body step's `mask_body_events` empties its stacks before parsing, this one site covers direct, inline, post-initialize, adopted (`proxy`/`prep` targets enter the same loop), repeated loop, retry and resume attempts, and guard-selected sequence tasks. `WrapperPromptRunner::validate` is the passive pre-unit shell barrier and is deliberately not given the check (Rule 11).
- Library L1 tests: `composition::admission::tests::required_property_*` (11 with the registry count) — all pass.

### Exercise provider sessions (Wave 6) — runtime half

- `claudine/cli/tests/l1/required_property_runtime.rs` (13 tests, `required_property_*`, compiled fake Goose, slowest 2.4 s) and two PTY tests in `level1_schema_prompt_pty.rs` (`level1_pty_{compose,inline_compose}_schema_prompt_collects_only_eager_required`). They cover the spec reproduction (`start` writer, body fallback `(pending)`), the certain direct refusal (zero launches, `blocked` reads `output/required-property` with typed detail, then `finalize`; no `success`/`failure`), a false-guard writer (warning, launch, `failure` with `output/invalid-value`), delete/overwrite in `start`, template target, `initialize` skip, `start` proxy, a `prep` target refused through its own `blocked` and the caller's `failure`, `failure` persisting a value before a retry (two launches, second passes), direct vs inline observation of an agent disk edit and inline closure stamps, exact-token inline warnings, and eager collection/absence in both modes.
- No defect found in the admission check by these tests.
- The new variant needed an entry in `error_guards.rs::corpus::all()` (the scan-backed guard requires every reachable legacy code to have a corpus entry). Darkmatter's `RequiredPropertyFinding` is `#[non_exhaustive]`, so it gained a `RequiredPropertyFinding::new(detail, severity, origin)` constructor for that corpus.

### Prove sequence readiness (Wave 5)

- New `claudine/lib/src/composition/sequence/preflight/completion.rs`: `attach_completion` runs at the end of `check_sequence_tree` (inside its passive session) and sets the new public `CheckedTask::completion: Option<CheckedCompletion { document, findings, decisive }>` on every prompt occurrence. Facts: the document as read, folded with its call inputs (`PromptCallInputs::folded_values`, including evaluated `with:`); its own lifecycle; pending keys = `with_late`, `pending_keys`, missing inputs of non-root owners, and every key an earlier writer may write (root and enclosing `initialize`/`start`, every earlier sibling's stacks/setup/teardown/children, the task's own `setup:`). Parallel legs start from the common pre-group state; one leg's writes count only after the group. Root body steps use root values plus caller layers with masked stacks (`with_start(false)`, no recovery). An earlier task whose target is decided at its turn downgrades later findings to possible warnings.
- `SequenceCheck::completion_refusal()` returns the first error finding in run order on a `decisive` occurrence (see decisions-for-review for the exact conditions). `wrap/sequence/mod.rs::completion_barrier` re-runs the checked walk with `prepared.layers` after `phase1c::prepare_root_plan` and before shell approval and provider selection; its `CompositionError::RequiredProperty` goes through the existing not-started setup failure path to the root's `blocked`. Warnings are not reported by the barrier (the per-task live check reports them once per attempt). Phase 4's dry run should consume `CheckedTask::completion`.
- `claudine/cli/src/commands/document_check/keys.rs` test construction of `CheckedTask` gained `completion: None`.
- Tests: 10 library (`composition::sequence::preflight::required_property_tests::required_property_*`) and 9 CLI (`required_property_sequence::required_property_sequence_*`): later prompt reading an earlier publication, guard-skipped prompt, first-task and later-task refusal before any launch, runtime-selected refusal after a launch following task failure routing, root body step with masked hooks, enclosing `failure` handoff preventing the refusal, parallel sibling independence, earlier writer leaving the reader to its turn. All under ~3.1 s (the parallel case was split after measuring 5.6 s as one test).
- Neighbor slices run by the subagent: `check_tree_tests` + new tests (103), other preflight groups (183), `sequence_preflight_baselines`, `sequence_cli`, `wrap::sequence`, `document_check::keys`, ~1,500 CLI L1 tests in sequence/schema modules, `dry_run_check` + `sequence_dry_run` (160): all passed except `dry_run_body_mode::selected_nested_body_defers_ordinary_inputs`, whose live half was updated (see decisions-for-review) and now passes.

### Integration fixes after the first full run

The first `just test --no-fail-fast` in `claudine/` (18,049 tests) had 3 failures, grouped by cause:

- `user_event_migration::published_claudine_codes_have_exact_replacements_or_routine_contracts`: the new legacy code `composition.required_property` had no crosswalk entry. Added `composition.required_property → output/required-property` to `darkmatter/lib/src/user_events/migration.rs` (in sorted position; Darkmatter's `crosswalk_is_unique_sorted_and_every_replacement_is_registered` checks the order).
- `dry_run_shared_observations::one_preparation_per_schema::one_or_two_tasks_of_one_prompt_prepare_its_schema_alike`: the barrier's completion attach prepared each prompt's schema once more under the call inputs (4 distinct preparations instead of at most 3), on every checked walk including the dry run, which does not read the findings yet. Fix: `SequenceCheckRequest` gained `completion: bool`; only the live barrier (`wrap/sequence/mod.rs::completion_barrier`) and the shared `check_tree_tests::check` helper set it. Phase 4 must set it for the dry run (and should reuse the dry run's own prompt preparation there to keep that test's bound).
- `lifecycle_root_preparation::a_root_that_is_not_valid_utf8_runs_no_stack`: passed alone and in the rerun; load-sensitive under the full parallel run.

### Gates (Linux, this host)

- Bracket 1: skipped as a separate step. `hug blast-radius` was available, but the report was dominated by test-only dependents while two subagents edited in parallel. The targeted slices above (admission, required_property runtime/sequence, preflight groups, error_guards, dry_run_body_mode, inline_completion_lifecycle, level1_schema_prompt_pty, darkmatter migration/prompt_completion) served as the inner loop.
- Bracket 2: `claudine/` `just test --no-fail-fast` rerun → 18,049 run, 18,049 passed, 16 skipped, 394 slow. `darkmatter/` `just test --no-fail-fast` → 21,371 run, 21,371 passed, 10 skipped, 3 slow (the `darkmatter-lsp` `registered_error_codes::container_events::reads::*` tests already listed in Phase 2). `just lint` passed in `claudine/` and `darkmatter/`.
- Bracket 3: the Darkmatter seam grew (`pending_keys` and `RequiredPropertyFinding::new` exported, a crosswalk entry added) and Claudine's `LaunchSchema`/`CheckedTask`/`SequenceCheckRequest` gained public fields. No package outside the `darkmatter/` and `claudine/` areas names any of them, and both areas ran in full, so no further tests were selected.
- `just shipped-schemas` (root): "every shipped artifact is current"; no generated file changed.
- Cross-OS: not needed for this phase. No `#[cfg]`/OS-specific code, path handling, filesystem access, or process spawning changed (the new CLI tests use the compiled fake provider, so they also run on Windows). Left to the final phase.

### Slow tests

- `dry_run_body_mode::selected_nested_body_defers_ordinary_inputs` (edited this phase): Linux, 5.67 s in the package run, 5.06 s alone. It was already recorded as slow before this phase. Its untouched sibling `selected_nested_body_requires_eager_inputs` takes 6.03 s in the package run and 4.74 s alone. Attempt 1: measured both alone; the time is in the shared nested-body dry run (the slow dry-run group noted in Phase 1), and this phase's edit made the live half cheaper (refused before launch). No second attempt: the cause is the dry-run path Phase 4 reworks.
- All 394 Claudine slow tests (≥5 s in the package run) predate this phase except as noted above. Every new Phase 3 test runs under 3.2 s (`required_property_sequence` parallel case split after measuring 5.6 s as one test).
