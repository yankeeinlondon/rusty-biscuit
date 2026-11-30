---
spec: /home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/features/2026-11-22-current-pid/spec.md
plan: claudine/features/2026-11-22-current-pid/plan.md
implemented-by: claude/opus
started-phase: 1
source_files_during_phase_1:
    - simplified-schema/schemas/namespace-schema.yaml
    - simplified-schema/lib/src/simplified/standalone.rs
    - simplified-schema/lib/src/envelope.rs
    - simplified-schema/lib/src/member_envelope.rs
    - simplified-schema/lib/src/yaml_documents/load.rs
    - simplified-schema/lib/generated/shipped.json
    - simplified-schema/lib/tests/l1/kind_envelopes.rs
    - simplified-schema/lib/tests/l1/object_composition.rs
    - simplified-schema/lib/tests/l1/quote_the_slot.rs
    - darkmatter/lib/src/markdown/schemas/catalog.rs
    - darkmatter/lib/src/config/registration/namespaces.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/tests/l1/host_namespaces.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - darkmatter/lib/tests/l1/base_schema_end_to_end.rs
    - darkmatter/cli/tests/l1/claudine_schema_bundle.rs
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - claudine/registration/current.yaml
    - claudine/lib/src/composition/schema/shipped.rs
    - claudine/lib/generated/shipped.json
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/tests/l1/host_catalog.rs
    - claudine/lib/tests/l1/shipped_artifacts.rs
    - claudine/lib/tests/l1/registration_inventory.rs
    - claudine/lib/tests/l1/claudine_schemas.rs
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/claudine/SKILL.md
source_files_during_phase_2:
    - darkmatter/lib/src/markdown/compose/context/current.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/call_precheck.rs
    - darkmatter/lib/src/markdown/compose/expression/scope/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/scope/projection.rs
    - darkmatter/lib/src/markdown/compose/expression/call_check.rs
    - darkmatter/lib/src/markdown/compose/tests/lazy_roots.rs
    - darkmatter/lib/src/markdown/schemas/catalog.rs
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/lifecycle/executor/tests.rs
    - darkmatter/lib/src/lifecycle/registry.rs
    - darkmatter/lib/src/lifecycle/registry/tests.rs
    - darkmatter/lib/tests/l1/expression_type_scope.rs
    - darkmatter/lib/tests/l1/current_root_migration_guard.rs
    - darkmatter/cli/tests/l1/host_registration.rs
    - darkmatter/dmls/src/diagnostics/call_check.rs
    - darkmatter/dmls/src/overlay/expressions.rs
    - darkmatter/dmls/src/providers/dsl.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/current_members.rs
    - claudine/lib/src/composition/lifecycle/tests/call_check.rs
docs_updated_during_phase_2: []
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/claudine/SKILL.md
source_files_during_phase_3:
    - claudine/lib/src/invocation_context.rs
    - claudine/lib/src/invocation_context/tests.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/prepare/bootstrap.rs
    - claudine/lib/src/composition/prepare/service/tests.rs
    - claudine/lib/src/composition/types.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/select/tests.rs
    - claudine/lib/src/composition/coordinator/tests.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/looping/expression.rs
    - claudine/lib/src/composition/looping/expression/tests.rs
    - claudine/lib/src/composition/looping/types.rs
    - claudine/lib/src/composition/looping/engine.rs
    - claudine/lib/src/composition/looping/container.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/wrap/composition/runner.rs
    - claudine/cli/src/commands/wrap/exec/mod.rs
    - claudine/cli/src/commands/wrap/exec/spawn/mod.rs
    - claudine/cli/src/commands/wrap/exec/spawn/observation.rs
    - claudine/cli/src/commands/wrap/exec/spawn/captured.rs
    - claudine/cli/src/commands/wrap/exec/spawn/inherited.rs
    - claudine/cli/src/commands/wrap/exec/spawn/retained.rs
    - claudine/cli/src/commands/wrap/exec/spawn/semantic.rs
    - claudine/cli/src/commands/wrap/exec/spawn/tests/mod.rs
    - claudine/cli/src/commands/wrap/exec/spawn/tests/observation.rs
    - claudine/cli/src/commands/wrap/exec/spawn/tests/captured.rs
    - claudine/cli/src/commands/wrap/exec/spawn/tests/inherited.rs
    - claudine/cli/src/commands/wrap/exec/spawn/tests/semantic.rs
    - claudine/cli/src/commands/wrap/exec/wiring/session.rs
    - claudine/cli/src/commands/wrap/exec/wiring/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/attempt.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/lifecycle_events.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/mod.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/active_state_wiring.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/requeue.rs
    - claudine/cli/src/commands/wrap/harness_orch/prompt.rs
    - claudine/cli/src/commands/wrap/harness_orch/prompt/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/types.rs
    - claudine/cli/src/commands/wrap/overlay.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/wrap/wrapper_exec.rs
    - claudine/cli/src/commands/wrap/wrapper_stages.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/current_pid.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/claudine/SKILL.md
packages:
    - simplified-schema
    - darkmatter
    - darkmatter-cli
    - darkmatter-lsp
    - claudine
    - claudine-cli
decisions-for-review:
    - |-
        A host with two or more extensions of `current` refuses every one of them at its `namespace` line. Each member written by more than one extension is also refused at its key, in every file that writes it. The plan said only "refuse each declaration in a duplicate extension". Alternatives: refuse only the later file in bundle-path order, which gives fewer messages but an arbitrary winner; or refuse only at the members, which says nothing when the extensions are disjoint. Changing this touches only `namespaces.rs::duplicate_extensions` and the expected locations in `host_namespaces.rs::a_second_extension_is_refused_on_every_extension_and_each_repeated_member`.
    - |-
        `GlobalCatalog::current_members()` / `current_member()` on a host catalog take the built-in members from Darkmatter's compiled catalog (`GlobalCatalog::darkmatter()`), then add the host's extension. On Darkmatter's own catalog they use its own `current`. The plan asked for a base-first accessor, but not where a host catalog finds its base. The alternative is to copy the base declaration into every host catalog record, which makes records larger and duplicates the base; a record would then need re-checking whenever Darkmatter's context type changes. Reversing this means adding the base to `GlobalCatalogRecord` and regenerating Claudine's artifact.
    - |-
        The plan's negative control was `upper(current.claudine_pid)`, but `upper` accepts a number: its text argument converts numbers, so `upper(2026)` is `"2026"`. The tests use `keys(current.claudine_pid)` and `first(current.agent_pid || 1)` instead, which do refuse a number. `upper(current.claudine_pid)` is a positive case. To refuse it, number-to-text conversion for function arguments would have to change for every function, which is out of scope here.
    - |-
        Go-to-definition of a built-in `current` member (such as `current.today`) only works when the document's repository holds `darkmatter/schemas/partials/context-variables.yaml`. Outside this repository there is no file to open, so the definition is empty and the hover names the shipped path. The alternative was to write the compiled partial to a cache file and point at that, which adds a file DMLS must keep in step with the binary.
    - |-
        `claudine_pid` is declared `required` and non-null, so the type check treats it as always present. `min(current.claudine_pid, 5)` then needs no `||` fallback. If the provider cannot observe it at run time, the value is `null` plus the partial-capture warning, not an error. The alternative is to type every `current` member as nullable whatever it declares, which would make every arithmetic use of a built-in member need a fallback.
    - |-
        Each loop pass after the first gets its own child-ID slot, made where the command line starts the pass, not inside the loop engine as the plan said. The first pass reuses the slot the document was entered with. The alternative was to make the slot inside the engine's per-pass context, which would make the engine know about provider launches. Moving it means changing the pass closure in the `compose` command's `prep` handling and adding a field to the engine's per-pass context.
    - |-
        The spawn tests check the readiness and fallback cases with a small scripted stand-in for the provider's control channel and an injectable spawn failure, not the fake Pi and fake Codex programs the plan named. The stand-in makes each outcome (ready, never ready, fallback that starts, fallback that cannot start) certain on every operating system. The alternative is to drive the fake programs, which needs a fake that can be told to never become ready. Redoing this means rewriting four tests in the new spawn observation test file.
    - |-
        Events that fire before any provider starts (the first setup event, a blocked launch, the final event when nothing started, and shell approval) read the run without an attempt, so the agent ID there is empty. The plan listed some of these as places to pass the new slot; they would read an empty slot anyway, so the result is the same. If a later change wants these events to name an attempt, each site has to be given the attempt's slot.
    - |-
        Loop conditions can now read the built-in `current` members (time, host, and so on), not only the two new IDs, and an unknown `current` member in a condition is an error instead of quietly not matching. The alternative was to admit only the two new IDs in loop conditions, which would treat `current` differently in a condition than everywhere else. Undoing it means narrowing the condition lookup back to the two IDs.
    - |-
        Resuming a provider session is not tested end to end: the fake provider used in the command-line tests has no sessions to resume. Resume makes a new attempt at the same place as a retry, which is tested. Adding the test needs a fake provider that keeps and resumes a session.
    - |-
        The plan's last group of checks for this step was not added: event-log (JSONL) omission, report null values, the real-terminal (L2) inherited-output run, and cancellation timing. This phase added no event-log or report field; the `current` values are only read by expressions, so those checks would prove an absence that no code here could break. The sentinel `AGENT_PID` environment check and the "only `CLAUDINE_PID` is injected" check were already covered by existing wrapper tests. If the reviewer wants these explicit, they are new tests only; no code changes.
message-to-agent: |-
    Phase 3 is done: `current.claudine_pid` and `current.agent_pid` have runtime answers in every Claudine path.
    - The API: `invocation_context::{AttemptPid, claudine_current_authority, claudine_current_provider}`, `InvocationContext::attempt_current_authority`, `PrepareOptions::{attempt_pid, current_authority()}`, `looping::loop_current_state`. Canonical preparation now passes Claudine's catalog, so a composed body admits both members.
    - `agent_pid` is null in sequence/group container events and before any provider starts; it is the attempt's own child (never a parent's or an earlier attempt's) everywhere else, including failure events after a post-spawn error. A fallback that cannot start leaves it null.
    - New behavior to document: loop conditions read `current` (all members), and an unknown `current` member in a condition is an error. Dry runs render `claudine_pid` and a null `agent_pid`.
    - Phase 4 owns all docs: `claudine/docs` (lifecycle, loops, the `current` reference), `darkmatter/docs/topics/host-registration.md` (still says `current` cannot be declared), and the use-claudine caller skill. Confirm approval eligibility is unchanged.
    - Not tested end to end: session resume (no fake provider supports it), JSONL/report absence, L2 inherited output. See decisions-for-review.
---

# Implementation Log for 2026-11-22-current-pid (4 phases)

## Phase 1

Phase 1 prepares the host extension of `current`: the Simplified Schema
`extend` marker, Darkmatter's admission of one extension of `current` per host
and its separate catalog slot, Claudine's `registration/current.yaml`, and the
regenerated artifacts. Nothing reads the new members at runtime yet (Phase 2).

### What changed

- **Simplified Schema**
    - `schemas/namespace-schema.yaml` declares `extend: boolean`.
    - `StandaloneSchemaEnvelope::admits_top_level_key`/`allowed_keys` admit
      `extend` for `namespace-schema` only.
    - `NamespaceSchemaDocument::extend: bool`; the parser reads the authored
      value after soft admission. Only a written YAML boolean is accepted:
      `null`, `~`, a bare `extend:`, `"true"`, numbers, `""`, and collections
      are each refused at the `extend` value.
    - `member_envelope.rs` (the structural admission Claudine's `build.rs`
      shares) admits `extend` and refuses a non-boolean.
    - `recognize_standalone` keeps the loader's position for text that is not
      YAML: a duplicate key, the parser's mark, or a second document's `---`.
      It uses the logic factored out of `yaml_documents/load.rs`
      (`load_error_start`, `duplicate_marks`). `envelope.rs` no longer drops
      that span when it maps the failure to `SchemaError::SchemaDocument`.
- **Darkmatter**
    - `GlobalCatalog` has a separate `current_extension` with
      `current_extension()`, `current_members()` (base first), and
      `current_member(name)`. Each `CurrentMember` carries its own
      declaration's definition table and a `CurrentMemberOrigin`.
    - `GlobalCatalogRecord.current_extension` must be present in the record
      and is `null` when there is no extension.
    - `from_record` refuses an extension before it looks at any base shape.
      The new `from_host_record` checks the extension through
      `check_current_extension`: the root must be `current`, the value one
      object, with no pattern keys and no built-in member.
    - `namespaces.rs::prepare_catalog`
        - accepts `extend: true` only for `current`
        - refuses at its key: a root spread or `$extends`, a pattern or
          catch-all key, and a member that collides with a built-in
        - refuses every extension when there are two, plus each member that
          more than one of them declares, at its key
        - refuses plain `current` at its name, with a hint to write
          `extend: true`
    - `NamespaceMember` records `extend` and each `$schema` member's
      key position (`members`).
    - The digest format is unchanged; the extension file and its imports are
      hashed like any namespace file.
- **Claudine**
    - New `registration/current.yaml` as specified.
    - `shipped.rs::accept_globals` and `prepare_payload` use
      `from_host_record`. They also require the extension to declare exactly
      `CURRENT_EXTENSION_MEMBERS` (`claudine_pid`, `agent_pid`).
    - The fallback `globals_from_sources` picks up the extension through
      `prepare_namespace_catalog` unchanged.
- **Artifacts**
    - Root `just shipped-schemas` regenerated the Simplified Schema,
      Darkmatter, and Claudine `shipped.json` and Claudine's
      `globals.lifecycle.json`. Only the `catalog_hash` changed there, because
      the new namespace file is now hashed.
    - Darkmatter's record has `"current_extension":null`.

### Requirement → test mapping

| Requirement | Tests |
| --- | --- |
| `extend` parser: control, omission and `false`, every invalid shape located | `simplified-schema/lib/tests/l1/kind_envelopes.rs::namespace_extend_mode_reads_written_booleans_only` |
| `extend` is closed on other envelopes | `kind_envelopes.rs::extend_belongs_to_the_namespace_envelope_alone` |
| Payload shapes under extension mode: empty `{}`, import, absent, null, wrong type, bad definition | `kind_envelopes.rs::an_extension_payload_is_judged_as_any_namespace_payload` |
| Document shapes at standalone recognition and member admission: flow/comment control, duplicate key, trailing content, second document | `kind_envelopes.rs::a_malformed_namespace_document_keeps_the_loaders_position` |
| Installed admission: control, selection versus other host and default catalog, import digest, key positions | `darkmatter/lib/tests/l1/host_namespaces.rs::an_admitted_extension_adds_members_to_current_and_declares_no_global` |
| Empty extension | `host_namespaces.rs::an_empty_extension_is_valid_and_adds_nothing` |
| Plain `current` refused | `host_namespaces.rs::current_declared_without_the_extension_form_is_refused_at_its_name` |
| Extension of another root refused | `host_namespaces.rs::extension_mode_on_any_other_root_is_refused_at_extend` |
| Built-in collision refused | `host_namespaces.rs::an_extension_member_colliding_with_a_built_in_is_refused_at_its_key` |
| Pattern key and `$extends` refused | `host_namespaces.rs::an_extension_must_name_every_member` |
| Second extension, disjoint or with a repeated member | `host_namespaces.rs::a_second_extension_is_refused_on_every_extension_and_each_repeated_member` |
| Installed-member YAML ingress keeps the loader's line for a duplicate key, trailing content, and a second document; a quoted boolean is refused | `host_namespaces.rs::an_installed_extension_with_malformed_yaml_keeps_the_loaders_position` |
| Record write/read/write/read round trip; built-in record writes `null` and refuses an extension; the entry is required | `host_namespaces.rs::an_extension_record_round_trips_and_a_built_in_record_refuses_one` |
| Record mismatches: another root, a built-in member, not an object | `host_namespaces.rs::an_extension_record_breaking_the_rules_is_refused_at_its_entry` |
| Claudine's compiled catalog: the two members, their types, base-first order; `ctx` and the default catalog unchanged | `claudine/lib/tests/l1/host_catalog.rs::current_is_extended_with_the_two_pid_members` (plus the updated namespace/digest lists) |
| Artifact freshness and agreement between compiled and installed | existing `shipped_artifacts.rs`, `host_catalog.rs::lifecycle_artifact::*`, `registration_inventory.rs`, `host_publication.rs` (all pass with the new member) |

### Test drift fixed

Existing tests that enumerate registration members or pinned old behavior were
updated:

- `registration_inventory.rs`, `claudine_schemas.rs`,
  `darkmatter/lib/tests/l1/base_schema_end_to_end.rs`,
  `darkmatter/dmls/tests/l1/claudine_schema_discovery.rs` (array length 20 to
  21), and `darkmatter/cli/tests/l1/claudine_schema_bundle.rs` list
  `current.yaml` beside `seq.yaml`.
- `shipped_schema_corpus.rs` classifies `current.yaml` as a global catalog
  that uses `null`.
- `simplified-schema/lib/tests/l1/object_composition.rs` and
  `quote_the_slot.rs` asserted that a second document or an unrelated decode
  failure had no span. The plan now requires a position there, so they assert
  the loader's mark instead: a second document is located at its `---`, and
  a decode failure is a zero-width mark rather than a slot.

### Gates

- Simplified Schema: `just test` passed (2680 L1 + 2255 minimal, none ≥ 5 s);
  `just lint` is clean.
- Darkmatter area: `just test` passed (18794 tests, none ≥ 5 s); `just lint`
  is clean after factoring a test's fn-pointer type alias.
- Darkmatter CLI and DMLS: the targeted tests that read Claudine's
  registration passed (167).
- Claudine area:
    - `just test` passed: 15786 tests, 16 skipped.
    - One test was marked slow: `claudine-cli::l1 doctor::a_changed_bundle_darkmatter_refuses_is_an_error_in_both_formats_and_is_left_without_fix`
      at 5.092 s in the package run. The host load average was 17.9–19.6 on
      16 cores. Alone it measured 4.389 s (load 7.8), so it is cleared under
      the loaded-host rule.
    - This slowness is pre-existing: the slow-test record lists it on earlier
      commits, including HEAD `060055e49` before this phase. This phase does
      not touch the doctor's code path. Its cost is two doctor spawns that
      each judge the whole published bundle.
    - `just lint` is clean, and `just check-tier-coverage claudine` reports
      0 stranded.
- Dependents:
    - `cargo check --workspace --all-targets` is clean.
    - No package outside Simplified Schema, Darkmatter, and Claudine calls the
      changed functions or types (checked with `rg`). The Darkmatter area's
      `just test` already ran the CLI (2725) and DMLS (1213) suites.
- The gates were not skipped: `affected_scope.py` is not needed to decide
  that, because the phase changed compiled source in three packages.

### Notes

- The plan put the installed-admission tests in
  `host_registration{,_snapshot}.rs`. They live in `host_namespaces.rs`
  instead, beside the existing namespace admission matrix, in the same `l1`
  binary.
- The plan's `member_kind` concern (the location of a YAML load error) was
  already handled: `member_kind` maps `load_yaml_document`'s span through
  `locate::schema_error`.
  `an_installed_extension_with_malformed_yaml_keeps_the_loaders_position`
  pins the line for a duplicate key, trailing content, and a second document.
- Member key positions are located through the loaded YAML
  (`locating_problem(["$schema", key])`, adjusted to the key's start), rather
  than through the payload's `SchemaSourceMap`. The result is the same
  position, and the code is the one the file already uses for `namespace`.
- The `claudine` repo skill now has a short note about `current.yaml` and the
  extension accessors.

## Phase 2

### What changed

- **Runtime admission.** `CurrentAuthority` carries an optional `CatalogHandle` (`with_catalog`, `catalog()`). `CurrentScope` admits a path whose member is a host extension of the selected catalog, and reads it through the provider like any other observed member. Bare `current` lists the extension members as `null` with no provider call. `ComposeOptions::current_authority()` applies the selected host's catalog, and `ComposeOptions::with_global_catalog` lets a caller with no selected host (Claudine, in Phase 3) hand one over. The options identity encodes the extension member names. The lifecycle executor adds the registry's `global_catalog_handle()` when the inputs carry no catalog, so Claudine lifecycle events admit the PIDs. Inline replacement and transclusion inherit the authority from the options, so nested runs use the same selection (`a_transcluded_child_reads_under_the_selected_catalog`).
- **Shared typing.** `projection.rs` types a `current` path from the selected catalog (Darkmatter's own when none), member-first with its own `definitions` table. `TypeScope::refine` does nothing for a `current` subject, so a guard never narrows a live value. `call_precheck.rs` passes `options.global_catalog()` to the check.
- **Claudine launch checks.** Both routes (`lifecycle/validate.rs` and `composition/sequence/preflight/mod.rs`) already build their declared types from Claudine's registry catalog, so they type the PIDs with no source change. Tests prove both routes.
- **DMLS.** `call_check::with_host_catalog` gives the selected host's catalog to the call diagnostics and to `with_site_scope`, which every provider site uses: body, frontmatter, collection and lifecycle. Completion of `current.` lists the built-in members, then the host's. Hover reads the site's catalog. Definition goes to an extension member's key in the installed namespace file. For a built-in member it goes to its key in `darkmatter/schemas/partials/context-variables.yaml`, if the document's repository holds that file. `catalog.rs::current_base_position` derives the built-in key positions from the compiled-in partial. DMLS takes the root name from Darkmatter's `CURRENT_ROOT`, because the no-separate-root-catalog guard forbids a local spelling.
- **Existing tests updated by design.** `expression_type_scope::constant_paths_and_indices_are_subjects_and_computed_ones_are_not` listed `current.today` as untyped; it is now typed from the catalog, and the test asserts that a guard does not refine it. `current_root_migration_guard` allows 6 `current.ctx`/`current.env` spellings in `current.rs` (was 4), because the new negative test checks the removed nesting under an extended catalog too.

### Requirement → test

| Requirement | Test |
| --- | --- |
| Counting provider; observed null with no warning | `context::current::tests::an_extension_member_is_the_providers_and_an_observed_null_is_no_warning` |
| Unsupported read is a partial capture | `context::current::tests::an_unsupported_extension_member_is_null_plus_a_partial_capture` |
| Default and second-host isolation, unknown paths | `context::current::tests::only_the_selected_catalog_admits_its_members`, `compose::tests::lazy_roots::extended_current::without_the_catalog_an_extension_member_is_an_unknown_path`, `call_check::current_extension_tests::default_and_other_catalogs_gain_neither_member` |
| Zero provider calls for enumeration | `context::current::tests::bare_current_lists_the_extension_members_without_observing_them`, `…::discovery_observes_no_extension_member`, `extended_current::bare_current_names_the_extension_members_and_observes_nothing` |
| Event-local memo refreshes across events | `context::current::tests::an_event_memo_refreshes_extension_members_across_events`, `lifecycle::executor::tests::an_event_reads_current_extension_members_through_its_registry_catalog` |
| Every compose surface, transclusion | `extended_current::every_surface_reads_an_extension_member_from_the_provider`, `…::a_transcluded_child_reads_under_the_selected_catalog`, `…::the_selected_catalog_is_the_options_catalog` |
| `md compose` with an installed registration: static acceptance, runtime warning, misuse, unselected document | `darkmatter-cli::l1 host_registration::compose_admits_a_registered_current_member_only_for_an_identified_document` |
| Shared typing with positive and negative controls; no guard refinement | `call_check::current_extension_tests::{extension_members_are_typed_by_the_selected_catalog, a_guard_on_a_current_member_refines_nothing}`, `extended_current::the_call_check_rejects_a_misused_member_before_any_read`, `expression_type_scope::constant_paths_and_indices_are_subjects_and_computed_ones_are_not` |
| Claudine launch-check routes | `composition::lifecycle::tests::call_check::the_current_process_members_are_typed_on_lifecycle_sites`, `…::a_sequence_site_types_the_current_process_members` |
| DMLS completion, hover, call diagnostic; identical Markdown under default and other host | `darkmatter-lsp::l1 current_members::an_identified_document_sees_the_hosts_current_members`, `…::another_host_without_the_extension_adds_no_member` |
| DMLS frontmatter and lifecycle sites | `current_members::frontmatter_and_lifecycle_sites_check_the_selected_members` |
| DMLS definitions, extension and built-in | `current_members::an_extension_member_defines_at_its_installed_namespace_key`, `…::a_base_member_defines_in_the_context_partial_of_the_checkout`, `catalog::current_base_position_tests::every_built_in_member_is_located_at_its_key` |
| No refresh or launch from a passive query | DMLS gives no `CurrentAuthority` a provider; enumeration and discovery tests above show no provider call |

The collection provider uses the same `with_site_scope` as the frontmatter and lifecycle sites, and no separate L1 case was added for it.

### Gates

- `just test` (claudine): 15788 passed, 16 skipped, no test over 5 s.
- `just lint` (claudine): it failed once on `clippy::manual_map` in `options.rs::selected_catalog`, which was fixed, and then passed. `cargo clippy --all-targets -D warnings` over `darkmatter`, `darkmatter-lsp`, `darkmatter-cli` and `claudine` is clean.
- `just check-tier-coverage claudine` (root): nothing stranded.
- Full suites of the changed upstream packages: `darkmatter` 13160 passed; `darkmatter-lsp` 2198 passed; `darkmatter-cli` 2971 passed; `simplified-schema` 2647 passed.
- The first full `darkmatter-lsp` run failed `undeclared_property::dmls_has_no_separate_root_catalog_or_evaluation_session`, because DMLS spelled `"current"` itself. DMLS now uses Darkmatter's `CURRENT_ROOT`, and the run is green.
- No cross-OS check: the change adds no path comparison, process or `cfg` code. The one file-system read (does the context partial exist, for a definition) joins a fixed relative path onto the repository root.

## Phase 3

Phase 3 makes Claudine answer `current.claudine_pid` and `current.agent_pid`
and scopes the child ID to one provider attempt.

### Progress

- Library: `AttemptPid` (`invocation_context.rs`), Claudine's refresh provider
  (`claudine_current_authority`/`claudine_current_provider`), the catalog and
  provider installed in `canonical_compose_options`, `PrepareOptions::attempt_pid`
  and `current_authority()`, `PreparedComposition`/`BootstrapPreparation::attempt_pid`,
  `LoopIterationOutput::attempt_pid`, and `current` reads in loop conditions
  (`loop_current_state`, `LoopExpressionLookup::with_current`).
- CLI: `SpawnObservation` + `spawn_observed` replace the `child_spawned` bool at
  every spawn site; the harness carries the attempt cell on
  `HarnessPromptState`, `MaterializedHarnessPrompt`, and `LoopPassPreparation`.
- Every harness re-entry (retry, resume, proxy adoption) and every loop pass
  after the first allocates a fresh cell; a materialized prompt keeps the cell
  it was made with, so terminal and proxy cleanup read their own child.
- Loop gates and conditions read the pass's final attempt; container
  (sequence/group) events read no attempt (`agent_pid` is null).

### Requirements → tests

| Requirement | Test |
| --- | --- |
| Captured / inherited spawn publishes the returned child | `cli/.../spawn/tests/observation.rs::{a_captured_spawn_publishes_the_child_it_returns, an_inherited_spawn_publishes_the_child_it_returns}` |
| Refused spawn publishes nothing | `observation.rs::a_refused_spawn_publishes_nothing` |
| Post-spawn setup error keeps the child visible | `observation.rs::a_setup_failure_after_the_spawn_keeps_the_child_visible` |
| Retained ready child / no fallback / successful fallback / failing fallback (sticky bit vs visible PID) | `observation.rs::{a_ready_retained_child_is_the_visible_child, a_retained_child_without_a_fallback_stays_visible, a_successful_fallback_is_the_visible_child, a_fallback_that_fails_to_spawn_leaves_no_visible_child_but_stays_launched}` |
| Kimi wire session publishes its child | `cli/.../exec/wiring/tests.rs` (attempt cell equals `result.agent_pid`) |
| Wrapper PID despite spoofed environment; null without a cell; unrelated refreshes unchanged | `lib/src/invocation_context/tests.rs` (three tests) |
| Canonical preparation admits and answers both members | `lib/.../prepare/service/tests.rs::a_composition_reads_the_wrapper_and_its_attempts_child` |
| Loop condition reads `current`; unknown member is an error | `lib/.../looping/expression/tests.rs::a_condition_reads_the_attempts_current_members` |
| Terminal events, failure with retained child, spoofed env, composed body, retry, loop gate + condition, proxy, sequence steps + container events, overlapping group legs, `prep`, dry run | `cli/tests/l1/current_pid.rs` (eleven tests) |
| Only `CLAUDINE_PID` injected; inherited `AGENT_PID` ignored | existing `cli/tests/l1/wrap_basics.rs` |

### Departures

- Loop-pass cells are allocated in the CLI pass closure (`compose/prep.rs`),
  not in the engine's per-pass context.
- Readiness/fallback cases use a test-local scripted control channel and the
  `#[cfg(test)]` spawn-fault queue rather than `fake_pi`/`fake_codex`.
- Pre-launch event sites (pipeline initialize, runner blocked/finalize, staged
  boot, preflight blocked) keep the no-attempt authority; the value is null
  either way.
- Not added: session resume end to end, JSONL/report absence, L2 inherited
  output, and cancellation timing. See decisions-for-review.

### Gates

- `just test` (claudine area, includes `claudine-contract`): 15812 passed,
  0 failed, 16 skipped; no test at or above 5 s.
- `just lint`: clean.
- `just check-tier-coverage claudine`: clean (0 stranded).
- Dependents: `affected_scope.py` lists reverse dependencies, but no package
  outside the claudine area constructs the changed public structs or depends
  on the changed CLI internals; `claudine-contract` is covered by `just test`.
  Darkmatter was not changed in this phase.
- Windows: `just cross-check claudine-cli --os windows observation:: current_pid::`
  passed 19/19 (a patched tree, so no CI observation was published).
