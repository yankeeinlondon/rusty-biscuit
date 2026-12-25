---
spec: /home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/fixes/2026-12-05-compose-prompts-only-for-eager-required/spec.md
plan: claudine/fixes/2026-12-05-compose-prompts-only-for-eager-required/plan.md
implemented-by: claude/opus
started-phase: "1"
decisions-for-review:
  - |-
    The shipped Darkmatter baseline schema is projected by phase like every other layer (Rule 3 says "every SimplifiedSchema layer"). So the nested, non-eager required fields inside lifecycle action shapes and `err` are no longer enforced by the schema at launch, only at completion; the lifecycle parser still validates lifecycle syntax. The alternative is to exempt the Darkmatter baseline from projection, which keeps launch checks on lifecycle shapes but leaves baseline-only requirements always due at launch, against the spec's "requirements inherited only from a baseline". Reversing means adding a `PhaseSource::Darkmatter` exemption in `darkmatter/lib/src/markdown/schemas/mod.rs` and restoring the edited expectation in `schema_phase_validation::phase_projection_preserves_merged_baseline_properties`.
  - |-
    A launch placeholder must be written by the document itself. The original implementation excluded every key also held by inherited or external state; that rule was incorrect and was replaced by the review-1 repair. The winning recorded origin now decides ownership. `merge_underlay` records an inherited/external `null` that wins beneath a document literal `null`, while a document expression that wins and resolves to `null` remains document-authored. Review #2 verified these outcomes on 2026-12-14 through the public composition and placeholder-origin regressions.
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
    Completion analysis, root unions: the original implementation pruned arms from the launch discriminant even when a later lifecycle write could change it. The review-1 repair replaced that incorrect behavior: `Analysis::prepare` pre-walks applicable writes and keeps their keys unsettled before selecting arms. Review #2 verified the shared set/frontmatter/merge cases and the live, dry-run, schema-validation, and DMLS projections on 2026-12-14.
  - |-
    A finding's layer origin still comes from `EffectiveSchema::origins`. Its diagnostic placement now uses the separate `alternative` and `declaration` fields added by the review-1 repair: the first viable document alternative declaring the property, including its referenced schema file. The earlier suggestion that diagnostic placement remained future Phase 4 work was stale. Review #4 verified the supporting-alternative and referenced-declaration tests on 2026-12-14.
  - |-
    `registered_prompt_mode` lives in Darkmatter's registration selection and names Claudine's host (`claudine`) and bundle paths (`schemas/composition.yaml`, `schemas/inline-composition.yaml`, and the four container document triggers) as constants, as Rule 13 directs. The alternative is a manifest or profile field that declares a trigger's prompt mode, which the plan rules out ("no manifest or profile format change").
  - |-
    The live check does not tell the analysis which file a frontmatter-writing action (`set_frontmatter`, `delete_frontmatter`, ...) targets, even when the target is a literal path to the prompt itself. The plan says to pass only target facts the caller already has, and the run has not resolved those targets before `start` (the resolver in the lifecycle executor is private). Effect: such a write always counts as "may write this document", so a self-targeted writer gets a harmless "may be missing" warning, and a self-targeted delete of a valid value only warns instead of refusing. Alternative: expose the executor's target resolution and pass `TargetFact::ActiveDocument`/`OtherFile` per literal operand; that would turn some warnings into refusals and needs tests in `required_property_runtime.rs` updated.
  - |-
    The refusal's recovery budget is judged generously: a retry counts as available while the document's retry budget allows this attempt, a resume while the provider supports resuming and its budget allows, and a proxy while the handoff chain is under its limit. So a `failure` stack with a remaining retry, resume, or proxy always turns a refusal into a warning, even when that retry could not change anything. Alternative: model whether the recovery path can actually supply the property (for example only a retry after a write); that would refuse more runs and needs Darkmatter's analysis to distinguish recovery kinds.
  - |-
    The original live refusal and warning reports named only the prompt file. The review-1 repair now carries declaration sites, including union arms and referenced schemas, into live reports as well as dry-run and passive reports. Review #2 verified declaration lines and marked excerpts on 2026-12-14; the file-only description no longer describes the implementation.
  - |-
    A new legacy diagnostic code, `composition.required_property` (detail `source_path`, `property`, `problem`, `certainty`), backs the new error, alongside the registered `output/required-property` occurrence. The alternative was to reuse `composition.completion_schema`, but its detail shape (`properties` list) does not fit one property with problem and certainty.
  - |-
    The sequence-wide barrier walks the sequence a second time (`check_sequence_tree` with the caller and `initialize` layers) after the root plan is prepared, gated on a schema-bearing prompt, a schema-bearing root body, a nested body, or a reachable entry handoff; it rereads the files that walk reads. Alternative: attach the findings while the live preflight graph is built, avoiding the reread; that moves the attach into the graph loader and changes `completion_barrier` in `wrap/sequence/mod.rs`.
  - |-
    The barrier is intended to refuse only a prompt whose completion failure is certain before any task runs. The review-1 repair added unknown effects for shell tasks and undeclared hook writers, nested bodies and root references, and literal entry `prep`/`proxy` targets. The review-2 repair accounts for initialization bypasses and file rewrites: an explicit prompt task now defers its schema verdict to the stabilized reread and delivers that reread's prompt, preserving caller inputs. The review-3 repair also carries a followed call's uncertain reachability into its finding's certainty, through chains and past an unprepared target schema. Review #4 verified on 2026-12-14 that a handoff after a nonliteral conditional `stop` now produces a possible dry-run warning (exit 1), while the equivalent live root succeeds when the stop runs.
  - |-
    `dry_run_body_mode::selected_nested_body_defers_ordinary_inputs` now expects the live run of a selected nested body step with a missing non-eager `topic` to be refused before launch (`output/required-property`, zero launches), because the step's hooks are masked and nothing else supplies `topic`. Before, it expected a launch followed by `output/invalid-value`. Its dry-run half still expects no error; Phase 4 grades that occurrence.
  - |-
    `md schema validate --composed` with a `key=value` assignment on a recognized prompt is refused with `parameters/invalid-value`, and the registered reason list had no fitting value, so a new reason `composed_setter` (with its own message block) was added to `darkmatter/user-events/parameters/invalid-value/event.md`. The plan names the classification but not a reason. The refusal stops the whole run with exit 2 before any file is validated. `--composed` on anything that is not a recognized prompt (ordinary Markdown, YAML, another host) changes nothing. Alternatives: reuse an existing reason (each one's message reads wrong), or fail only the affected file with exit 1. Reversing touches the event template and `darkmatter/cli/src/commands/schema/validate.rs::run_validate` plus `required_property_schema_validate::required_property_schema_validate_refuses_an_assignment_with_composed`.
  - |-
    Completion findings on the dry run, DMLS, and `md schema validate` now identify the document's authored declaration. A referenced schema points at the document's `$schema` reference and carries the file's declaration as a related location, including a supporting root-union alternative. The review-1 repair aligned these surfaces; the earlier claim that `md schema validate` omitted the reference line was stale. Review #4 verified the CLI JSON locations and related lines on 2026-12-14.
  - |-
    DMLS judges a recognized Claudine prompt's whole schema pass on the passive launch verdict, not on the generic validation with deferred absences filtered out. As a result an authored `null` placeholder for a deferred property is no longer a type error either, and an absent `eager` input is a warning even without `schema.strict` (before, a missing required key showed nothing outside strict mode). The alternative keeps the generic report and drops only root deferred-missing and placeholder problems. Reversing is local to `darkmatter/dmls/src/diagnostics/frontmatter.rs`.
  - |-
    Dry run, `initialize` writes: a non-looping prompt's `initialize` `set` does not supply a required property, because those writes end with the event (`wrap/composition/staged_boot.rs`) and neither the live admission check nor the provider completion verdict sees them. The dry run therefore grades `initialize: [{ set: { revision: ready } }]` with no other writer as a certain error (exit 2), matching the live refusal. What `initialize` rewrites in the file on disk, or assigns in a looping document, stays uncertain. The alternative grades every `initialize` writer as uncertain (a warning), which would let the dry run pass a document the real run refuses. Reversing is the filter in `document_check/inputs.rs::completion_rows`, and `required_property_dry_run::required_property_dry_run_{,task_}initialize_set_matches_the_live_refusal`.
  - |-
    Dry run, earlier writers: a possible finding for a property an earlier task or event writes is reported as `not checked: completion of `x`` (exit unchanged) instead of a warning, matching how the input check already treats values known only at launch. A late `with:` value, a value the owner waits for, and a key the root's `initialize` assigns get no completion row, since another row already reports them. Without this, every sequence where an earlier task publishes what a later prompt requires would exit 1. Nested body steps are graded too (from the preview's values, hooks masked), so `dry_run_body_mode::selected_nested_body_defers_ordinary_inputs` now expects exit 2. Only `--dry-run` reports completion rows; a real run that stops at preflight leaves them to its barrier and per-task checks. `SequenceCheckRequest::completion` became `CompletionCheck { Off, Facts, Findings }` so the dry run reuses its own launch schema (keeps the at-most-3-preparations bound). Reversing touches `completion_rows` and the nine call sites of the enum.
  - |-
    Shared analysis: a required property whose stored value is the document's own template (`"{{ctx.repo_root}}/x"`, a whole-value `$( … )`) now starts as present and valid, because it renders before launch and the launch verdict judges the result. Only a whole-value `{{ … }}`, which can render `null`, can still be missing. Before, every template-valued required property read before rendering (the dry run's sequence walk, `md schema validate`, DMLS) got a "may be missing" warning, which broke `research_sequence_artifacts::…::sandboxing_coordinator_previews_its_own_body` (`research_dir`). A value pending for another reason (an earlier writer) is unchanged. The alternative keeps the warning, which is noisy for every interpolated input. Reversing is the `authored` branch in `Analysis::run` in `darkmatter/lib/src/lifecycle/prompt_completion.rs` and `prompt_completion::prompt_completion_authored_template_with_text_is_present_at_launch`.
  - |-
    The published output contract for `md schema validate --output json` (`darkmatter/cli/schemas/output/schema-validate.yaml`) did not describe the warnings added in Phase 4: a recognized prompt's launch-input and completion warnings are full user-event records with no `source` field, but the contract only allowed the older `{source, code, path, message}` warning shape. I widened each record's `warnings` to `file-warning`, a union of the old shape and the shared user-event record, and added a conformance test. The alternative is to flatten the prompt warnings into the old shape (adding a `source`), which keeps the contract narrow but loses the typed `detail`, location, and classification the docs and DMLS rely on. Reversing means changing `prompt_warnings` serialization in `darkmatter/cli/src/commands/schema/validate.rs`, reverting the contract edit, and updating `required_property_schema_validate_data_output_conforms_to_its_contract` and `darkmatter/docs/cli/data-contracts.md`.
  - |-
    The frozen copy of `_pr/dirty.md` used by CI (`claudine/cli/tests/fixtures/frozen_prompts/pr_dirty/`) replaces `shell: "git add ."` with a built-in `append_line` that records `staged` in a log, and its fake `commit.md` records `commit` and then `skip`s. The plan asked for "a harmless staging recorder"; a recording shell was the other option. `append_line` behaves the same on every OS, needs no shell approval, and lets all three documents write one ordered log, but the fixture no longer exercises shell approval of the staging command, and because the fake commit ends in `skip` the overlaid `success` handoff to the push stage is kept in shape but never fires (the live handoff is covered by the opt-in `pr_flow_rehearsal::dirty_tree_with_commit_commits_then_pushes`). Choosing a shell recorder means editing the fixture's `start` and the three `pr_dirty_frozen` tests.
  - |-
    The Claudine caller skill (`claudine/docs/use-skills/use-claudine/`) summarizes the new timing rules in its own words and links to the canonical sections instead of transcluding them with `::file`, although the plan said to use transclusion "where it avoids duplication". `::file` can exclude sections but cannot select one, so a passage of the ~3,000-line `composition.md` cannot be pulled in by itself. The cost is a short summary that can drift from `docs/`. The alternative is to split the relevant `composition.md` sections into their own topic file and transclude it, which changes the docs layout. Reversing means that split plus replacing the summaries in `composition.md`, `sequences.md` and `cli.md` of the caller skill.
  - |-
    `prompts/finalize-spec.md` now declares `unstaged` as an optional boolean and its description lists what its branches actually do (Rule 16). While rewriting it I left its `untracked` value alone: `"{{ !contains(ctx.untracked_files, spec) }}"` is true when the spec is NOT untracked, so a reviewed, tracked spec takes the "commit it" branch. That looks inverted, but changing it alters the prompt's routing, which is outside this fix's migration list. Fixing it means dropping the `!` and checking that `reviewed && (untracked || staged)` then routes as the description says.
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
  - darkmatter-cli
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
source_files_during_phase_4:
  - claudine/cli/src/commands/document_check/inputs.rs
  - claudine/cli/src/commands/document_check/mod.rs
  - claudine/cli/src/commands/document_check/preview.rs
  - claudine/cli/src/commands/document_check/tasks.rs
  - claudine/cli/src/commands/wrap/sequence/mod.rs
  - claudine/cli/tests/l1/dry_run_body_mode.rs
  - claudine/cli/tests/l1/dry_run_missing_inputs.rs
  - claudine/cli/tests/l1/main.rs
  - claudine/cli/tests/l1/required_property_dry_run.rs
  - claudine/lib/src/composition/mod.rs
  - claudine/lib/src/composition/sequence/preflight/check.rs
  - claudine/lib/src/composition/sequence/preflight/completion.rs
  - claudine/lib/src/composition/sequence/preflight/mod.rs
  - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
  - claudine/lib/src/composition/sequence/preflight/tests/declaration_shapes.rs
  - claudine/lib/src/composition/sequence/preflight/tests/provider_dependencies.rs
  - claudine/lib/tests/l1/list_sequence_routes.rs
  - claudine/lib/tests/l1/sequence_list_parity.rs
  - darkmatter/cli/src/args/target.rs
  - darkmatter/cli/src/commands/mod.rs
  - darkmatter/cli/src/commands/schema/validate.rs
  - darkmatter/cli/tests/l1/located_diagnostic_guard.rs
  - darkmatter/cli/tests/l1/main.rs
  - darkmatter/cli/tests/l1/required_property_schema_validate.rs
  - darkmatter/dmls/src/diagnostics/frontmatter.rs
  - darkmatter/dmls/src/diagnostics/mod.rs
  - darkmatter/dmls/src/diagnostics/required_property.rs
  - darkmatter/dmls/src/overlay/hosts.rs
  - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
  - darkmatter/dmls/tests/l1/registered_error_codes.rs
  - darkmatter/lib/src/lifecycle/prompt_completion.rs
  - darkmatter/lib/src/markdown/schemas/mod.rs
  - darkmatter/lib/src/markdown/schemas/prompt_validation.rs
  - darkmatter/lib/tests/l1/prompt_completion.rs
  - darkmatter/user-events/parameters/invalid-value/event.md
docs_updated_during_phase_4:
  - darkmatter/docs/topics/schemas/dmls-schema-support.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
  - .claude/skills/darkmatter/dmls.md
  - darkmatter/docs/use-skills/use-dmls/features.md
source_files_during_phase_5:
  - prompts/_add/add-context-variables.md
  - prompts/_add/add-expressions.md
  - prompts/_implement/implement-suggestions.md
  - prompts/_pr/diagnose.md
  - prompts/_pr/dirty.md
  - prompts/_pr/fix.md
  - prompts/_pr/open.md
  - prompts/_pr/push.md
  - prompts/_pr/triage.md
  - prompts/_reviews/human-rulings.md
  - prompts/clarify.md
  - prompts/finalize-spec.md
  - claudine/cli/tests/fixtures/frozen_prompts/pr_dirty/_pr/dirty.md
  - claudine/cli/tests/fixtures/frozen_prompts/pr_dirty/_pr/push.md
  - claudine/cli/tests/fixtures/frozen_prompts/pr_dirty/commit.md
  - claudine/cli/tests/l1/pr_dirty_frozen.rs
  - claudine/cli/tests/l1/main.rs
  - claudine/cli/tests/prompts/pr_flow_rehearsal.rs
  - claudine/lib/tests/l1/claudine_schema_shipped_corpus.rs
  - darkmatter/cli/schemas/output/schema-validate.yaml
  - darkmatter/cli/tests/l1/required_property_schema_validate.rs
docs_updated_during_phase_5:
  - claudine/README.md
  - claudine/docs/topics/composition.md
  - claudine/docs/topics/flow-control/sequences.md
  - claudine/docs/cli/sequence.md
  - darkmatter/docs/cli/data-contracts.md
  - darkmatter/docs/cli/schema.md
  - darkmatter/docs/errors/user-events.md
  - darkmatter/docs/topics/schemas/definition.md
  - darkmatter/docs/topics/schemas/dmls-schema-support.md
  - darkmatter/docs/topics/schemas/schema-validation.md
  - darkmatter/dmls/docs/diagnostics.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
  - .claude/skills/claudine/SKILL.md
  - .claude/skills/darkmatter/cli.md
  - .claude/skills/darkmatter/dmls.md
  - .claude/skills/darkmatter/schema.md
  - claudine/docs/use-skills/use-claudine/cli.md
  - claudine/docs/use-skills/use-claudine/composition.md
  - claudine/docs/use-skills/use-claudine/sequences.md
  - darkmatter/docs/use-skills/use-darkmatter/cli.md
  - darkmatter/docs/use-skills/use-dmls/features.md
  - darkmatter/docs/use-skills/use-dmls/schemas.md
source_files_during_phase_6:
  - darkmatter/user-events/output/required-property/event.md
  - claudine/cli/tests/l1/required_property_dry_run.rs
docs_updated_during_phase_6:
  - claudine/docs/topics/composition.md
docs_created_during_phase_6: []
skills_files_updated_during_phase_6: []
source-code:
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
  - darkmatter/lib/src/lifecycle/prompt_completion.rs
  - darkmatter/lib/src/lifecycle/mod.rs
  - darkmatter/lib/src/markdown/schemas/prompt_arms.rs
  - darkmatter/lib/src/config/registration/selection.rs
  - darkmatter/lib/src/config/registration.rs
  - darkmatter/lib/tests/l1/prompt_completion.rs
  - claudine/lib/src/composition/admission.rs
  - claudine/lib/src/composition/admission/tests.rs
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
  - claudine/cli/tests/l1/main.rs
  - claudine/cli/tests/l1/required_property_runtime.rs
  - claudine/cli/tests/l1/required_property_sequence.rs
  - claudine/cli/tests/l1/error_guards.rs
  - darkmatter/lib/src/user_events/migration.rs
  - claudine/cli/src/commands/document_check/mod.rs
  - claudine/cli/tests/l1/required_property_dry_run.rs
  - darkmatter/cli/src/args/target.rs
  - darkmatter/cli/src/commands/mod.rs
  - darkmatter/cli/src/commands/schema/validate.rs
  - darkmatter/cli/tests/l1/located_diagnostic_guard.rs
  - darkmatter/cli/tests/l1/main.rs
  - darkmatter/cli/tests/l1/required_property_schema_validate.rs
  - darkmatter/dmls/src/diagnostics/frontmatter.rs
  - darkmatter/dmls/src/diagnostics/mod.rs
  - darkmatter/dmls/src/diagnostics/required_property.rs
  - darkmatter/dmls/src/overlay/hosts.rs
  - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
  - darkmatter/dmls/tests/l1/registered_error_codes.rs
  - darkmatter/lib/src/markdown/schemas/prompt_validation.rs
  - darkmatter/user-events/parameters/invalid-value/event.md
  - prompts/_add/add-context-variables.md
  - prompts/_add/add-expressions.md
  - prompts/_implement/implement-suggestions.md
  - prompts/_pr/diagnose.md
  - prompts/_pr/dirty.md
  - prompts/_pr/fix.md
  - prompts/_pr/open.md
  - prompts/_pr/push.md
  - prompts/_pr/triage.md
  - prompts/_reviews/human-rulings.md
  - prompts/clarify.md
  - prompts/finalize-spec.md
  - claudine/cli/tests/fixtures/frozen_prompts/pr_dirty/_pr/dirty.md
  - claudine/cli/tests/fixtures/frozen_prompts/pr_dirty/_pr/push.md
  - claudine/cli/tests/fixtures/frozen_prompts/pr_dirty/commit.md
  - claudine/cli/tests/l1/pr_dirty_frozen.rs
  - claudine/cli/tests/prompts/pr_flow_rehearsal.rs
  - claudine/lib/tests/l1/claudine_schema_shipped_corpus.rs
  - darkmatter/cli/schemas/output/schema-validate.yaml
documentation:
  - claudine/docs/topics/composition.md
  - claudine/docs/topics/error-architecture.md
  - darkmatter/docs/inline/schema-validation.md
  - darkmatter/docs/topics/schemas/definition.md
  - simplified-schema/docs/topics/language/types.md
  - .claude/skills/claudine/SKILL.md
  - .claude/skills/darkmatter/schema.md
  - claudine/docs/use-skills/use-claudine/composition.md
  - darkmatter/docs/topics/host-registration.md
  - .claude/skills/darkmatter/lifecycle.md
  - darkmatter/docs/topics/schemas/dmls-schema-support.md
  - .claude/skills/darkmatter/dmls.md
  - darkmatter/docs/use-skills/use-dmls/features.md
  - claudine/README.md
  - claudine/docs/topics/flow-control/sequences.md
  - claudine/docs/cli/sequence.md
  - darkmatter/docs/cli/data-contracts.md
  - darkmatter/docs/cli/schema.md
  - darkmatter/docs/errors/user-events.md
  - darkmatter/docs/topics/schemas/schema-validation.md
  - darkmatter/dmls/docs/diagnostics.md
  - .claude/skills/darkmatter/cli.md
  - claudine/docs/use-skills/use-claudine/cli.md
  - claudine/docs/use-skills/use-claudine/sequences.md
  - darkmatter/docs/use-skills/use-darkmatter/cli.md
  - darkmatter/docs/use-skills/use-dmls/schemas.md
completed-phase: 6
implemented: true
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

## Phase 4

### Starting state

- Tree clean at `86e26c22a` (Phase 3 committed). Wave 7's three tasks own disjoint files and ran as three parallel subagents: dry run (`claudine/cli`), `md schema validate` (`darkmatter/cli` plus any `darkmatter/lib/src/markdown/schemas` entry point), and DMLS (`darkmatter/dmls`). Each verified only its own slice; the area gates ran afterwards.

### Report dry runs (Wave 7)

- `document_check/inputs.rs::Check::completion_rows` adds one `output/required-property` row per finding of each prompt occurrence, for `compose`, `inline-compose` and `sequence` `--dry-run`. It runs inside the preview after a successful preparation (first attempt and retry), against the launch schema the preview already prepared. Direct runs and nested body steps (hooks masked, no recovery) are analyzed from the preview's values with `InvocationKnowledge::Run`. Sequence prompt occurrences reuse the facts of the checked walk.
- `SequenceCheckRequest::completion` is now `CompletionCheck { Off, Facts, Findings }`. The dry run asks for `Facts`, and `CheckedCompletion::analyze(&EffectiveSchema)` grades them against the dry run's own launch schema. Asking for `Findings` would prepare each prompt's schema a fourth time and break `dry_run_shared_observations::one_preparation_per_schema` (bound ≤ 3). The live barrier keeps `Findings`.
- Grades: a proven missing value under `compose` is an error (exit 2), every other finding a warning (exit 1), and a clean document exits 0. Checking continues past a finding. A property that an earlier task or event writes, a late `with:` value, a value the owner waits for, and a key the root's `initialize` assigns are reported the way the input check already reports them (`not checked`, or not at all), never as a duplicate warning.
- Checked a claim against the source before accepting it: a non-looping prompt's `initialize` `set` does not supply a required property. `staged_boot.rs` keeps those writes only for the event ("It ends with the event"), and the completion verdict reads `live_frontmatter`, which is seeded from the prepared frontmatter. So the live run refuses that document before launch, and the dry run's certain error matches it.
- Positions go through the existing `locate_path` / `locate_held_path`: the document's `$schema` entry, or for a schema file the document's `$schema` with the file's declaration as a related location. `located_diagnostic_guard.rs` needed no new entry.
- Tests: new `claudine/cli/tests/l1/required_property_dry_run.rs` (11 tests); `dry_run_body_mode::selected_nested_body_defers_ordinary_inputs` (dry-run half now exit 2, one error at `child.md` 4:11) and `dry_run_missing_inputs::inline_compose_reports_an_eager_input_and_lets_a_completion_only_one_stay_absent` (now a warning, exit 1) updated.

### Validate stored prompts (Wave 7)

- New `darkmatter/lib/src/markdown/schemas/prompt_validation.rs`: `DarkmatterSchemas::validate_prompt_summarized(&Markdown, PromptView)` prepares the schema once, as `validate_summarized` does. `PromptView::Run` wraps `validate_passive_prompt`: missing eager inputs become `parameters/missing` warnings, and completion findings are located on their key in the document's own `$schema`. `PromptView::Composed` is `validate_stored(…, Some(SchemaPhase::Completion))`.
- `md schema validate`: recognition reuses `registered_selection_for` plus `registered_prompt_mode`, decided before assignments are applied. Assigned keys leave the authored-key set, so they count as supplied values. The lifecycle is parsed with the host's `parse_options` (on a parse error, analyzed as empty). Warnings go to `FileOutcome::Validated.prompt_warnings`: yellow bullets in the terminal, full registered events in the JSON record's `warnings`. They never change a successful exit.
- `--composed` (`args/target.rs`) on a recognized prompt checks stored values at completion. With an assignment the run is refused with exit 2 and `parameters/invalid-value` (new reason `composed_setter`). On anything else the flag changes nothing.
- Tests: new `darkmatter/cli/tests/l1/required_property_schema_validate.rs` (7 tests: run-view warning and exit 0, assignment counts as supplied, `--composed` missing/invalid/valid, assignment refusal, ordinary Markdown and YAML controls, another host, help via the clap model). `located_diagnostic_guard.rs` gained one `captures` entry (`located_warning`).

### Project editor diagnostics (Wave 7)

- `overlay/hosts.rs::HostView::select` keeps the prompt mode from `registered_prompt_mode` before it drops the matched triggers. `diagnostics/frontmatter.rs` branches on it (`ProblemGrading::Prompt`). For a recognized prompt, the new `diagnostics/required_property.rs` builds the passive verdict with the existing schema bundle and `LifecycleHost::parse_lifecycle`, and publishes findings through `document_events::project`. There is no generic missing-required diagnostic for a deferred property, and a missing eager input is a `parameters/missing` warning. Findings are skipped when the frontmatter tree is stale.
- Library: `RequiredPropertyFinding::classify(&self, &mut Diagnostic)` was added to `prompt_completion.rs`, because the public `attach` adds the generic boolean `certain` that the closed detail refuses.
- Completion and detail validation of `output/required-property` in `failure`/`blocked` already worked from the registered catalog, and the new tests prove it.
- Tests: `claudine_schema_discovery::required_property::*` (6) and `registered_error_codes::required_property::*` (2).
- The subagent also edited `darkmatter/docs/topics/schemas/dmls-schema-support.md`, `darkmatter/docs/use-skills/use-dmls/features.md` and `.claude/skills/darkmatter/dmls.md`. `just publish-skills` was not run, because Phase 5/6 publish.

### Integration fix after the first full run

- The first `claudine/` `just test --no-fail-fast` (18,060 tests) failed 4, all cases of `research_sequence_artifacts::shipped_fleet_graphs_resolve_per_row_prompt_lifecycles::sandboxing_coordinator_previews_its_own_body`. The dry run warned that `research_dir` "may be missing", but it is authored as `"{{ctx.repo_root}}/…"`.
- Cause: the shared analysis treated every pending key as possibly missing, valid, or invalid. That is right for an earlier writer, but wrong for the document's own template, which renders before launch where the launch verdict judges it. The same false warning would have reached `md schema validate` and DMLS.
- Fix in `darkmatter/lib/src/lifecycle/prompt_completion.rs::Analysis::run`: a key whose stored value holds pending syntax starts as `{valid}`, or `{missing, valid}` for a whole-value `{{ … }}` (which can render `null`). `schemas/mod.rs::pending_reason` became `pub(crate)`.
- Regression: `prompt_completion::prompt_completion_authored_template_with_text_is_present_at_launch` covers a template with text and a whole-value shell (both knowledge levels), a whole-value expression (still possible), a later delete (still refused), and a literal pending for another reason (unchanged).

### Gates (Linux, this host)

- Bracket 1: skipped as a separate step. Three subagents edited in parallel, so each ran its own anchored slices (listed in their sections above) as the inner loop: `required_property_dry_run`, `dry_run_*`, `dry_run_shared_observations`, `required_property_{runtime,sequence}`, preflight test groups, `sequence_dry_run{,_parity}`, `located_diagnostic_guard`, `error_guards` in Claudine; `required_property_schema_validate`, `schema_validate*`, `help`, `user_event_*`, `prompt_completion`, `claudine_schema_*`, `registered_error_codes`, `diagnostics::frontmatter`, `overlay::hosts` in Darkmatter. All passed.
- Bracket 2: `darkmatter/` `just test --no-fail-fast` → 21,386 passed. After the analysis fix it was rerun → 21,387 run, 21,387 passed, 3 slow. `claudine/` first run → 18,060 run, 4 failed (above). After the fix: the four cases, `required_property_dry_run`, `dry_run_body_mode`, `required_property_{runtime,sequence}` and the library `required_property` tests (195) passed in slices, then the full rerun gave 18,060 run, 18,060 passed, 467 slow. `just lint` passed in both areas. `just check-tier-coverage` passed in both: 0 stranded. `just shipped-schemas` (root): "every shipped artifact is current".
- Bracket 3: skipped. No package outside the `darkmatter/` and `claudine/` areas names any changed symbol, the new `composed_setter` reason, or `md schema validate` output (searched every `*.rs` outside those areas). The seam changes are additive exports (`PromptView`, `PromptValidation`, `LocatedRequiredProperty`, `RequiredPropertyFinding::classify`), an enum value used only by the new refusal, and `SequenceCheckRequest::completion` (used only within Claudine). Both areas ran in full.
- The gate-skip calculator was not consulted: `source_files_during_phase_4` is non-empty, so the gates run regardless.

### Slow tests

- No new test is slow: the new tests take 0.4–4.5 s (slowest `required_property_dry_run_task_initialize_set_matches_the_live_refusal`, about 4.5 s: a dry run plus a live sequence).
- Claudine: 467 slow in the full run (394–487 across earlier runs of nearly the same tree). Tests slow in both Phase 3's and this phase's first run have a median time ratio of 1.01. Measured alone: `dry_run_root_probe::kind_task_file::nonzero_completes` 8.1 s and 7.8 s, against 8.1–9.1 s recorded before this phase. `dry_run_body_mode::admitted_standalone_task_group_registers` 8.2 s, against 8.9–10.0 s before. The newly listed slow tests are borderline `dry_run_*` tests that crossed 5 s under load. These are pre-existing and were not attempted (the dry-run cost is the sequence-kind default plan noted in Phase 1).
- Darkmatter (`darkmatter-lsp`, Linux): `claudine_task_guards::task_guards_root_flow` 5.0 s in package run / 3.75 s alone; `…::task_guards_root_literal` 5.7 s / 3.79 s; `…::task_guards_malformed_yaml_expression_has_one_diagnostic` 6.0 s / 3.94 s; `lifecycle_host_profile::resume_pacing::resume_completes_delay_backoff_and_backoff_values` 5.8 s / 4.24 s; `registered_error_codes::container_events::reads::{task_file, catalog_document}` 5.3–5.7 s, already listed in Phases 2–3. All recorded at 5.0–9.4 s in earlier runs: load-sensitive and pre-existing. No attempt made.

### Cross-OS check

- Needed for this phase. The dry run and DMLS now read a referenced schema file to locate a declaration, which is a change in filesystem access. No `#[cfg]` code changed.
- Ran `just cross-check <package> --os <os>` for `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine`, `claudine-cli` in turn, one concurrent process per OS, on the final Linux-green tree. Every package's full L1 suite ran on every OS, with zero failures:

| OS | darkmatter | darkmatter-cli | darkmatter-lsp | claudine | claudine-cli |
| --- | --- | --- | --- | --- | --- |
| Windows (build-win) | 15,115 passed, 6 slow | 3,413 passed, 5 slow | 2,725 passed, 64 slow | 8,229 passed, 6 slow | 7,974 passed, 2,226 slow |
| WSL2 (build-wsl) | 15,198 passed, 14 slow | 3,435 passed, 2 slow | 2,731 passed, 63 slow | 8,328 passed, 16 slow | 9,411 passed, 2,000 slow |
| macOS (bolt) | 15,199 passed, 0 slow | 3,437 passed, 0 slow | 2,732 passed, 0 slow | 8,328 passed, 0 slow | 9,410 passed, 92 slow |

- The large slow counts for `claudine-cli` on Windows and WSL2 come from per-process spawn cost on those rigs, on tests this phase did not add (the new tests are under 5 s on Linux). Their slow lists were not inspected test by test. `os-failing` is not set.

## Phase 5

### Migrate shipped prompts

- Applied Rule 16 to `prompts/`:
  - `eager` added to `requirements` in both `_add` documents
  - `uncommitted`, `base` and `report` in `_pr/dirty.md`
  - `base`, `branch` and `report` in `_pr/open.md`
  - `base` and `report` in `_pr/{push,diagnose,fix,triage}.md`
  - both inputs of `_reviews/human-rulings.md`
  - `spec` in `_implement/implement-suggestions.md`
  - only the `design` arm of `clarify.md`
  - Types are unchanged.
- **Rule 16 addition (recorded as the plan asks):** `finalize-spec.md`'s dead `unstaged: boolean(required)` is now `unstaged: boolean`. Its introductory description was rewritten to list the four branches the prompt actually takes.
- Kept as they were: `_pr/_facts.md`, `_docs.md`, `commit.md`, `plan.md`, `feature.md`, and the `_implement` phase/iteration declarations.
- **Report existence:** `pr.md`'s `initialize` runs `ensure_file` on `report` before any proxy, so every file-typed eager `report` exists when its stage launches. `_facts.md` sees the stage's `base` in the rehearsal's push and open prompts.
- **`claudine compose --dry-run prompts/_pr/dirty.md`** (worktree binary) now reports three `parameters/missing` rows at the eager declarations.
- **`md schema validate` on the live prompts** reported generic missing-required failures, because this host's `md` config does not register the `claudine` host bundle. Recognition is covered by `required_property_schema_validate` with an installed host fixture.
- **Opt-in PR rehearsal** (`just test-prompts pr_flow_rehearsal::`): 11 of 13 failed before and after the migration (same set with the migration reverted). The cause was drift in the rehearsal, not the migration:
  - its stub still wrote the old snake_case report keys (`pr_url`, `fix_requested`, `fix_attempts`) and passed `on_failure=`, while the prompts use `pr-url`, `fix-requested`, `fix-attempts` and `on-failure`
  - three assertions matched phrases that the event box now wraps across gutter lines

  I fixed the stub keys and setters and added a `flattened` helper for the wrapped phrases. Result: 13/13 pass, none slow.
- **Frozen regression:** `claudine/cli/tests/fixtures/frozen_prompts/pr_dirty/` holds three files:
  - `_pr/dirty.md`, with the live `$schema` and guard order; staging is an `append_line` recorder
  - a `commit.md` stub that records and then `skip`s
  - a `_pr/push.md` stub

  New L1 tests in `claudine/cli/tests/l1/pr_dirty_frozen.rs` (behind `test-fixtures`, using the compiled fake goose):
  - `pr_dirty_frozen_commit_stages_then_hands_off_to_commit_once`: the recorder holds exactly `staged`, `commit`; 0 launches
  - `pr_dirty_frozen_abort_follows_the_abort_branch_and_takes_no_action`: `lifecycle/failed`, the report has `status: error`, the recorder is empty, 0 launches
  - `pr_dirty_frozen_unattended_without_uncommitted_refuses_before_any_action`: `parameters/missing` naming `uncommitted`, no recorder file, the report is unchanged, 0 launches
- **Corpus guard:** `claudine_schema_shipped_corpus::every_shipped_document_has_one_test` failed in the full run because the three new fixture files were not declared. I added `frozen_cli_pr_dirty_{dirty,push,commit}`:
  - the stubs are not selected by any trigger (`NONE`)
  - `dirty.md` is `Invalid(PR_DIRTY_PROBLEMS)`: its three eager inputs are unset in the stored file

### Document input timing

- **Claudine** (docs subagent):
  - `claudine/README.md`
  - `claudine/docs/topics/composition.md`: timing diagram; `start` fallback and launch placeholder; pre-launch refusal; a `blocked` handler on `output/required-property` reading `err.detail.property`; a `failure` handler on `output/invalid-value`; the inline exact-token rule; dry-run grades
  - `claudine/docs/topics/flow-control/sequences.md` and `claudine/docs/cli/sequence.md`: the container versus prompt contract, dry-run grading, and the "not checked" earlier-writer row
  - `.claude/skills/claudine/SKILL.md`
  - the caller skill's `composition.md`, `sequences.md` and `cli.md`

  Drift corrected along the way:
  - Completion Verdict said launch collection guarantees the property for `compose`
  - `cli/sequence.md` limited deferral to `inline-compose`, and its example used a non-eager input with `parameters/missing`
  - the caller skill had an un-escaped `{{ … }}` example that would fail publication

  No timing-drifted code comments remained; Phase 1 had fixed them.
- **Darkmatter** (docs subagent):
  - `docs/topics/schemas/schema-validation.md`: new "Validating a Claudine prompt" section
  - `docs/cli/data-contracts.md`, `docs/cli/schema.md`, `docs/topics/schemas/definition.md`: the `--composed` flag, warnings, and exit codes
  - `docs/errors/user-events.md`: `output/required-property` with its detail table and a `blocked` example; the file is hand-written, and its handler example is checked by `error_contract_handlers`
  - `dmls/docs/diagnostics.md`, which had drifted
  - `docs/topics/schemas/dmls-schema-support.md` and `docs/use-skills/use-dmls/features.md`: reviewed, with small fixes
  - the caller skills `use-darkmatter/cli.md` and `use-dmls/schemas.md`
  - the repo skills `.claude/skills/darkmatter/{cli,schema,dmls}.md`

  `darkmatter/docs/topics/dmls.md` covers file references only, so it was left alone. SimplifiedSchema docs and skill already document `eager`.
- **Contract defect found while documenting:** `darkmatter/cli/schemas/output/schema-validate.yaml` did not admit the Phase 4 prompt warnings, which are user-event records without `source`.
  - Added `required_property_schema_validate::required_property_schema_validate_data_output_conforms_to_its_contract`. It failed first, and passes after `warnings` became `file-warning[]` (old warning shape or user-event record). See decisions-for-review.
- `just publish-skills` was not run in either area; Phase 6 Wave 10 owns it.

### Requirement-to-test mapping

| Behavior | Test (tier) |
| --- | --- |
| `dirty.md` `commit` stages then hands off once | `pr_dirty_frozen::pr_dirty_frozen_commit_stages_then_hands_off_to_commit_once` (L1, F3 process) |
| `dirty.md` `abort` takes the abort branch with no staging or launch | `pr_dirty_frozen::pr_dirty_frozen_abort_follows_the_abort_branch_and_takes_no_action` (L1) |
| unattended run without `uncommitted` refuses before any action | `pr_dirty_frozen::pr_dirty_frozen_unattended_without_uncommitted_refuses_before_any_action` (L1) |
| live PR prompts route with the migrated declarations | `pr_flow_rehearsal::*` (opt-in `prompts` binary, 13 tests) |
| new fixtures carry declared schema verdicts | `claudine_schema_shipped_corpus::frozen_cli_pr_dirty_*` (L1) |
| `md schema validate` data output matches its published contract | `required_property_schema_validate::required_property_schema_validate_data_output_conforms_to_its_contract` (L1) |

### Gates (Linux, build-linux)

- **Scope check:** `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` gave packages `claudine, claudine-cli, darkmatter, darkmatter-cli, darkmatter-lsp, test-toolkit` and change_class `package`, so the gates ran.
- **`darkmatter/` `just test --no-fail-fast`:** 21,388 passed, 0 failed, 2 slow:
  - `darkmatter-lsp::l1 lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key` (5.6 s)
  - `darkmatter-lsp::l1 registered_error_codes::container_events::reads::inline_sequence` (5.8 s)

  Both were measured in the package run only.
- **`claudine/` `just test --no-fail-fast`:** 18,062 passed, 1 failed (the corpus guard above, now fixed), 499 slow.
  - After the fix: `just test-slice 'test(/^claudine_schema_shipped_corpus::/)'` gave 72/72 passed.
  - The full area run was not repeated for a fix confined to that one test module.
- `just lint`: exit 0 in `claudine/` and in `darkmatter/`.
- **Bracket 3 (dependents):** skipped. No exported Rust signature changed. The changed seam is the `schema-validate` output contract, and its consumers are the `darkmatter-cli` conformance tests, which ran in the full darkmatter gate.

### Slow tests

- The claudine-cli slow set is pre-existing. This host's timing ledger records 440–490 slow claudine-cli tests per Linux run since commit `b51a39df0`, before this phase: 439–440 there, 390–482 at `d1bbb5065`, 464–492 at `86e26c22a`.
- They are concentrated in the `dry_run_*` modules: `dry_run_task_turn_writes` 116, `dry_run_body_mode` 74, `dry_run_later_state` 48, `dry_run_initialized_files` 47, and others.
- Measured alone on Linux:
  - `dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group`: 8.3 s alone, 10.2 s in the package run
  - `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::success`: 7.2 s alone, 9.7 s in the package run
  - `dry_run_body_mode::` as a module: 73 of 131 tests slow
- No speed attempt was made in this phase. The group is shared by hundreds of tests this phase did not touch, and its cause is in the dry-run pipeline that Phase 4 changed. It is handed to Phase 6 (see message-to-agent).
- No test added in this phase is slow: 0.3–1.3 s.

### OS check

Neither criterion applies. This phase adds no OS-specific code, and it changes no path handling, file-system access or process spawning in production code; it only adds tests and fixtures. The cross-OS check is left to the final phase.

## Phase 6

### Wave 9 — Integrated checks (Linux, build-linux)

Run one area at a time, nothing else running, on the tree left by Phase 5 plus this phase's edits.

| Area | `just test --no-fail-fast` | Slow (≥ 5 s) | `just lint` |
| --- | --- | --- | --- |
| `simplified-schema/` | 2,370 passed, 0 failed | 0 | exit 0 |
| `darkmatter/` (first run, before this phase's template edit) | 21,388 passed, 0 failed | 3 | — |
| `darkmatter/` (rerun after the template edit) | 21,388 passed, 0 failed | 7 (all `darkmatter-lsp`) | exit 0 |
| `claudine/` | 18,066 passed, 0 failed | 486 (481 `claudine-cli`, 5 `claudine`) | exit 0 |

- The full claudine run is the first full confirmation of Phase 5's corpus-guard fix (`claudine_schema_shipped_corpus::every_shipped_document_has_one_test`): it passes.
- Shipment freshness: the shipped-schema, lifecycle-global, and user-event inventory tests ran inside these gates and pass. `just user-event-catalog --write` in `darkmatter/` verified 163 templates and 177 classifications and changed no generated file (the gallery entry for `output/required-property` has no line, so the new excerpt renders nothing there).
- No unrelated generated changes existed to remove: the worktree was clean at the start of the phase, and nothing outside this phase's three edits changed during regeneration.
- No existing test needed a new `eager` or a deferred-verdict expectation in this phase; earlier phases made those edits and every area gate is green.
- Fixtures stay local and L1: the required-property suites (`required_property_runtime`, `required_property_sequence`, `required_property_dry_run`, `pr_dirty_frozen`) use the compiled fake Goose provider, no real provider, no terminal focus.

### Open questions from Phase 5, resolved

- **(a) `admit_prompt_phase` → `drive_terminal_recovery(Blocked)` `NextAttempt`/`Proxy` arms.** Not reachable for a refusal, so no code change. Three things close every path: a `retry`/`proxy` in `blocked` itself is refused at setup (`LifecycleSetupPhaseRecoveryUnsupported`); an `error()` downgrade from `blocked` runs `failure`/`finalize` as catch-only cleanup, which does not dispatch recovery (`lifecycle.md`, "An explicit `error` downgrades…"); and the admission analysis refuses only when no `retry`/`resume`/`proxy` in `failure` or `finalize` is still within budget (`RecoveryAvailability`), otherwise the finding is a warning and the run launches. The arms stay because `drive_terminal_recovery` is shared with the other terminal events.
- **(b) Markdown sequence root mixing body steps and `prompt:` tasks.** Not a gap: a Markdown sequence row may only supply state, so a `prompt:` row is refused before anything runs with `sequence/not-allowed` ("Markdown sequence rows supply state fields only"). I wrote two tests expecting the mixed form to run, saw that refusal, and removed them. The refusal is already covered by `sequence_list_parity` and the `dry_run_check::code_markdown_row_action_*` snapshots. The body-step case alone stays covered by `required_property_sequence_root_body_step_is_refused_with_its_hooks_masked`.
- **(c) Live-run refusal locations.** These were file-only at the Phase 6 gate. The review-1 repair subsequently added declaration lines and captured excerpts; review #2 verified the object, union, reference, and reference-list cases on 2026-12-14.
- **(d) `output/required-property` rendered no source excerpt.** Fixed. The template lacked the `::code {{ err.location }}` line that `output/invalid-value` and other templates end with, so a located occurrence (dry run, DMLS-shaped data) showed the message without the declaration excerpt. Added it to `darkmatter/user-events/output/required-property/event.md`; an occurrence without a line still renders no excerpt. Live refusals gained declaration lines and excerpts in the subsequent review-1 repair. Regression: `required_property_dry_run::required_property_dry_run_certain_refusal_is_an_error_at_the_declaration` now asserts the excerpt's marked line `▶ … revision: string(required)`; it fails on the old template and passes on the new one (both runs recorded with `just test-slice`). `claudine/docs/topics/composition.md` (Dry Run) shows the real rendered excerpt in place of the old `…`.

### Requirement-to-test mapping (this phase)

| Behavior | Boundary / fidelity | Test |
| --- | --- | --- |
| A located `output/required-property` shows its declaration excerpt in the terminal | CLI stderr, F3/L1 (spawned `claudine compose --dry-run`, compiled fake provider) | `required_property_dry_run::required_property_dry_run_certain_refusal_is_an_error_at_the_declaration` |
| Template inventory and examples still validate | embedded template catalog, L1 | `just user-event-catalog --check` and darkmatter's `user_event_*` tests in the full gate |

### Test scope brackets

- **Bracket 1:** the changed symbol is an embedded template, not a Rust declaration, so `hug blast-radius` has nothing to report. Its readers are tests that render `output/required-property`. The first selector (`test(/required_property/) | test(/user_event/)`, 504 tests in darkmatter) exceeded the slice limit, so I went to bracket 2 for darkmatter. In claudine, `just test-slice 'test(/^required_property/)'` selected 35 tests; 34 ran, 32 passed, and the 2 I had just added failed and were removed (see (b)). The edited excerpt test then passed on its own.
- **Bracket 2:** full `just test --no-fail-fast` of `darkmatter/` (rerun after the edit) and `claudine/`, both green (table above).
- **Bracket 3:** the edited template's output is read by `darkmatter-cli`, `darkmatter-lsp` (inside the darkmatter area run) and by `claudine`/`claudine-cli` (inside the claudine area run), all of which ran in full. No other package depends on that text, so no further bracket.

### Slow tests (Linux)

Two attempts were made on the claudine-cli dry-run group (one cause). No code changed, because neither candidate change could help:

- **Attempt 1 — find the time.** With no `perf` on this host and `ptrace_scope=1`, I sampled a trivial two-task `claudine sequence seq.yaml --dry-run` (the test-profile `target/debug/claudine`, 1.9 s per process against 0.5 s for `compose --dry-run`) under `gdb` at 18 offsets. About 9 of 16 useful samples were in simplified-schema's `DefaultPlan::compile` (`defaults.rs` `Compiler::run` → `scope`/`expand`/`choose`), reached from `document_check::Check::judge_keys` → `validate_loaded_yaml_document` → `EffectiveSchema::default_plan` for the `sequence` kind's schema; the rest were in shipped-schema restore, YAML loading, and validator compilation. The plan is already cached once per process per identity. Candidate change: skip the compile when a schema declares no `default`. Rejected after measuring: the shipped Claudine bundle declares 350 defaults.
- **Attempt 2 — remove duplicate work.** One sample showed a second plan compile (`default_plan` through the digest identity). If that compiled the same schema twice, keying the cache by content would remove it. Its caller is `validate_prompt_launch_completed` for the child prompt's launch projection (added by this fix), a different schema, about 1 sample in 18 (≈0.1 s). Not a duplicate, so no cache change applies.
- Conclusion: each dry-run process pays about 0.8 s to compile the `sequence` kind's default plan in simplified-schema, and these tests spawn 3–8 processes each. That cost predates this fix: this host's ledger records 439–440 slow claudine-cli tests at `b51a39df0`, before Phase 1, against 481 now. Bringing it down needs precompiled default plans in the shipped schema bundle, or a faster plan compiler. Both are simplified-schema/shipping work outside this fix, so I made no change.

Still slow on Linux after both attempts (times alone, then in the package run):

- `claudine-cli::l1 dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group`: 8.5 s alone (8.3 s in Phase 5), 10.2 s in the Phase 5 package run.
- `claudine-cli::l1 dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::success`: 7.2 s alone, 9.7 s in the Phase 5 package run.
- The other 479 slow claudine-cli tests are in the same `dry_run_*` group (110 `dry_run_task_turn_writes`, 71 `dry_run_body_mode`, 56 `dry_run_initialized_files`, 46 `dry_run_later_state`, 21 `dry_run_body_sections`, 19 `dry_run_group_scope`, 18 `dry_run_root_probe`, 17 `dry_run_launch_values`, 15 `dry_run_collection_deferrals`, 14 `dry_run_schema_key_occurrences`, 11 each `dry_run_root_independent`/`dry_run_interactive_session`, 10 `task_input_precedence`, 8 `sequence_task_providers`, 6 `dry_run_dropped_optionals`, the rest scattered), plus 5 in `claudine`. Full list: `target/slow-tests/current.md`.
- `darkmatter-lsp::l1` (pre-existing: slow in the ledger at `6eb4045` and `b51a39df0`, before this fix): `claudine_task_guards::task_guards_leave_data_when_untyped` 4.1 s alone / 5.1–5.7 s in the package run; `registered_error_codes::container_events::reads::task_file` 4.5 s alone / 5.7–5.8 s; `claudine_task_guards::{task_guards_check_pid_arguments, task_guards_inline_sequence, task_guards_nested_lifecycle, task_guards_root_flow}` and `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key` 4.0–4.3 s alone / 5.1–5.5 s in the package run. Under 5 s alone, so they cross 5 s only under package-run contention. No change made.
- The test this phase edited runs in 1.0 s.

### Wave 10 — Publish and review

- `just publish-skills` in `claudine/`: exit 0, published `use-claudine` to `~/.claude/skills/use-claudine`. Two warnings concern unrelated research summaries (`docs/research/summary/plugins.md` interpolates `err` in a `failure` message; `steering.md` has no body yet), not this fix.
- `just publish-skills` in `darkmatter/`: exit 0, published `use-darkmatter` and `use-dmls`.
- Inspected the published text: `use-claudine/composition.md` keeps the literal `{{ revision || '(pending)' }}`, `"{{ spec ? spec : null }}"`, and the `blocked`/`failure` handler examples (`err.code == 'output/required-property'`, `{{ err.detail.property }}`); `use-dmls/schemas.md` and `use-darkmatter/cli.md` carry the eager/deferred rules and `--composed`; no `{{{` escape leaked into the output.
- `git diff --check` on the working tree: clean. Across this fix's commit range it reports only lines from other work (`68288dc48`, `e2a5f1aa5` in `prompts/finalize-spec.md`, and files of other fixes), none from this fix.
- Phase 6's checklist initially marked every Definition of Done bullet implemented and covered. Review #1 subsequently verified gaps in union analysis, sequence admission, placeholder provenance, and declaration locations; the blanket completion claim was incorrect. See the dated record correction below. The passing test counts above remain the results of those runs.
- Departures recorded in `decisions-for-review` by earlier phases: `prompts/finalize-spec.md`'s dead `unstaged` input made optional with its description reconciled (Rule 16 addition), and the inverted-looking `untracked` value left alone. This phase adds no new departure: the excerpt line is a defect fix within the registered template's contract.

### Cross-OS check

Required: across all phases the plan changed diagnostics that tests compare (file:line locations in reports and snapshots), and its blast radius is six packages (`simplified-schema`, `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine`, `claudine-cli`). One `just cross-check <package> --os <os>` per package, the three OSes concurrently, after Linux was green. All shipped the local tree as it stood after this phase's source edits. Every leg exited 0 on the first round, so no fix rounds were needed and `os-failing` is not set.

| Package | Windows (build-win) | WSL2 (build-wsl) | macOS (bolt) |
| --- | --- | --- | --- |
| simplified-schema | 2,854 passed, 0 slow | 2,855 passed, 0 slow | 2,855 passed, 0 slow |
| darkmatter | 15,115 passed (66 skipped), 3 slow | 15,198 passed (66 skipped), 18 slow | 15,199 passed (70 skipped), 0 slow |
| darkmatter-cli | 3,414 passed (86 skipped), 6 slow | 3,436 passed (86 skipped), 4 slow | 3,438 passed (86 skipped), 0 slow |
| darkmatter-lsp | 2,725 passed (9 skipped), 58 slow | 2,731 passed (9 skipped), 50 slow | 2,732 passed (9 skipped), 0 slow |
| claudine | 8,232 passed (6 skipped), 8 slow | 8,331 passed (6 skipped), 15 slow | 8,331 passed (6 skipped), 0 slow |
| claudine-cli | 7,977 passed (13 skipped), 2,342 slow | 9,414 passed, 2,150 slow | 9,413 passed (316 skipped), 120 slow |

- No test failed on any OS. Counts differ by OS where tests are compiled per OS (`#[cfg]`) or skipped by capability.
- The large claudine-cli slow counts on Windows and WSL are the same `dry_run_*` group as on Linux (on WSL, `dry_run_task_turn_writes::a_task_file_*_events_reach_the_following_sibling::*` took 36–48 s each while the rig ran the whole package). They come from the per-process default-plan compile described under "Slow tests" and are amplified by the rigs' slower process spawning. No per-OS attempt was made beyond the two above.
- cross-check published no CI observation (the tested tree carried uncommitted edits), as expected for an uncommitted phase.

### Review #1 record correction — 2026-12-14

The Phase 6 statement that every requirement was implemented and covered was too broad. Direct review reproductions through the public analysis API, the compiled CLI with its fake Goose provider, and DMLS established these exceptions:

- A `start` write changing a root-union discriminant can select a valid completion alternative, but the early check still refuses using the original alternative. Adding an available recovery path allows the same document to launch and complete successfully, confirming the false refusal.
- A shell task or container `start` hook that fills a later prompt's required value is ignored by the sequence-wide proof. The run refuses before that writer executes; adding a true guard to defer admission allows the shell writer and prompt to succeed.
- A document-authored expression resolving to `null` is rejected when inherited or external state merely holds the same key, even though the diagnostic itself attributes the winning value to the document.
- Live required-property reports omit declaration lines. Referenced and root-union schema declarations also have missing or overly broad locations on some passive report surfaces.
- Nested selected body steps and root referenced sequences launch an earlier plain fake-provider prompt before refusing a missing completion value; the otherwise equivalent inline sequence refuses before any launch. An initial append-recorder probe also executed its recording action, but the plain-provider control isolates the unconditional occurrence exclusions from the separate conservative treatment of declared disk writers.

These were verified with temporary probes built on the existing hermetic fixtures and selected with `just test-slice`; all temporary test edits were removed after recording their results in `review-1.md`. This corrects the implementation record; the source defects and their repair inventory are in that review. No spec text was changed.


### Review #2 record correction — 2026-12-14

The behavioral descriptions above that still said inherited-key presence decides placeholder ownership, mutable discriminants prune completion alternatives, live refusals have no declaration line, and shell writers/nested bodies/root references are omitted were stale after the review-1 repair. They have been corrected in place. The original repair regressions pass on the reviewed tree; the historical run counts have not been changed.

The barrier's assertion that it refuses only a completion check the run must reach remains too strong. Temporary public-API and fake-provider CLI probes show that it refuses a `prep` after a conditional `stop`, a prompt whose `initialize` skips or hands off, and a prompt whose `initialize` writes its missing value before a fresh read. A guarded `prep` or `proxy` reaches the real initializer and succeeds in the rewrite case. An explicit guarded sequence prompt does write `summary: ready` to disk, but its own admission still sees the old absence and refuses with `output/required-property`; direct `compose` sees the rewrite and launches once. The associated dry runs also report a certain error. Review #2 records these source defects and the complete bounded instance inventory.

### Review #3 record correction — 2026-12-14

The current description in `decisions-for-review` still said an explicit prompt task could judge its own initialization rewrite from stale state. That was true at review #2 and is false after its repair: the guarded, unguarded, and eager self-rewrite regressions now pass, delivering `Summary: ready` after one initialization and one launch, with caller inputs preserved. Corrected that description in place, and corrected the barrier gate description against `completion_barrier`, which also considers root/nested body occurrences and entry handoffs. Historical run counts and the dated review-2 observations above remain records of their original trees.

Verification: review #3's Linux slices passed 138 Claudine required-property/launch tests, 153 Darkmatter shared/CLI/DMLS tests, and 60 Claudine initialization/JIT/input/PR/PTY controls. One and six retained tests respectively crossed five seconds in the already reported shared-cause group; their names and measurements are recorded under review-3.md's "Reported slow tests." A separate 22-case observation sweep confirmed a newly found reporting defect: after a nonliteral conditional stop, a later prep/proxy is nondecisive for the live barrier but still reported as a certain dry-run error. The equivalent live root succeeds with one plain-prompt launch. That defect is R3-F1; it does not restore the old stale-read behavior. All temporary probe code was removed.

### Review #4 record correction — 2026-12-14

Three current entries in `decisions-for-review` still described behavior from before the repairs. Corrected them in place: the conditional-stop reporting exception is repaired; diagnostic placement already carries the supporting schema alternative; and `md schema validate` already locates a referenced declaration at the document's reference with the schema declaration related to it. The dated observations from earlier reviews and their test counts remain historical records of their original trees.

Verification: review #4 inspected the reachability folds and declaration projections and ran 61 sequence-analysis tests, 87 launch/runtime/sequence/dry-run tests, 153 Darkmatter shared/CLI/DMLS tests, and 32 retained PR/initialization/caller-input/placeholder/PTY controls. Two temporary fake-provider probes additionally verified that a nonliteral conditional stop bypasses either a `prep` or a `proxy`, with exactly one plain-prompt launch and root success. All 335 selected test executions passed; seven caller-input controls took 5.024–5.550 seconds in their slice and belong to the already investigated dry-run group. Their names, historical measurement limits, and the two prior investigations are recorded in review-4.md under "Reported slow tests." The temporary probes were removed. These corrections are not findings or human-review items.

Verification used `just test-slice` with temporary probes in declared L1 modules, local temporary documents, and the compiled fake Goose provider. The temporary edits were removed after recording their evidence. No spec text or spec frontmatter was changed.
