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
message-to-agent: |-
  Phase 1 landed: SchemaUse::{Prompt, Container} in claudine composition/schema (launch_phase_for_mode is gone); both compose and inline-compose validate prompts at SchemaPhase::Launch, containers stay unphased. Darkmatter phase validation projects every SimplifiedSchema layer; EffectiveSchema::{prompt_launch_instance, validate_prompt_launch, validate_prompt_launch_completed} and ComposeOptions::with_prompt_launch_validation implement launch placeholders. `output/required-property` is registered with typed detail in darkmatter::user_events::prompt_completion (RequiredPropertyDetail, RequiredPropertyProblem, RequiredPropertyCertainty, REQUIRED_PROPERTY_CODE) and RequiredPropertyDetail::finding(severity, source) -> Diagnostic already exists; build Wave 4's RequiredPropertyFinding -> Finding on it. The code is in the shipped artifacts and claudine globals.lifecycle.json, but Claudine's typed CompositionError::RequiredProperty is still Phase 3's job. Not yet done (Phases 2–3): no pre-spawn refusal or advisory for a proven-missing deferred property. Today a body that interpolates a deferred input renders empty text and the run fails at completion with output/invalid-value. When the early refusal lands, update `dry_run_body_mode::selected_nested_body_defers_ordinary_inputs` and the CLI tests that were switched to `eager` this phase (listed in the Wave 3 log entry). Performance: each prompt process now builds a second (launch) schema, adding about 100–380 ms per debug process. About 160 Claudine CLI dry-run tests are at or just over 5 s (see the "Slow tests" log entry and the last decisions-for-review item). Consider judging the dry-run key check and drop_invalid_optionals on the launch candidate (Rule 4) when you touch document_check in Phase 4. Darkmatter-lsp claudine_task_guards / registered_error_codes::container_events tests sit at 3.8–3.9 s alone and 5.0–5.3 s under load. simplified-schema has no `just test-slice` recipe; use its `just test` (about 5 s of tests).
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
