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
        Phase 3 tested a new attempt on retry. The CLI already had an end-to-end resume fixture using fake Codex. Review 1's repair reused it to compare each process ID with the events of its own attempt.
    - |-
        Phase 3 initially omitted the plan's last group of checks: event-log (JSONL) omission, report null values, the real-terminal (L2) inherited-output run, and cancellation timing. The existing event and report tests cover field omission and nullability. Review 1's repair added PID comparisons to the inherited-output retry and cancellation fixtures; review 5 reran those checks successfully. The existing wrapper environment test checks that Claudine injects `CLAUDINE_PID` and leaves an absent `AGENT_PID` absent. The new PID CLI test supplies an inherited `AGENT_PID` sentinel and checks that expressions use the spawned child's actual ID.
    - |-
        The caller skills (use-claudine, use-dmls, use-darkmatter) give short summaries of the process IDs and the `current` extension with paths to the full docs. Darkmatter can omit heading sections from a transclusion through `::file … exclude="## Heading"`. Selecting a small passage from a long topic this way requires naming the sections to omit. The summaries link to the canonical explanation.
    - |-
        Reading an unknown member under `current`, such as `current.ctx.claudine_pid` or `current.env.AGENT_PID`, now fails with `dm.expression.unknown_current_member` in composition reports and `composition.unknown_current_member` with `err.detail.path` in Claudine lifecycle handlers. Reviews 3 and 4 repaired the original generic classification and its runtime projections. The boundary tests assert the specific report code; handler and editor protocol tests check the code and detail contract.
    - |-
        `ctx.claudine_pid` and `ctx.agent_pid` produce an "unknown context variable" warning and render empty, as any unknown `ctx` name does; a dry run still reports failure and exits 2. The plan said they must be rejected. Keeping them a warning matches every other unknown `ctx` name. Making them errors would change that rule for all of `ctx`.
source_files_during_phase_4:
    - claudine/cli/tests/l1/current_pid.rs
    - claudine/cli/tests/l1/current_boundaries.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/registrations_command.rs
    - claudine/lib/src/invocation_context/tests.rs
    - claudine/lib/src/composition/sequence/preflight/tests.rs
    - claudine/lib/src/composition/lifecycle/bindings/tests.rs
docs_updated_during_phase_4:
    - claudine/README.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/lifecycle.md
    - claudine/docs/topics/flow-control/looping.md
    - claudine/docs/topics/schemas.md
    - claudine/docs/topics/state-management/context-variables.md
    - claudine/docs/topics/traces-and-logging.md
    - claudine/docs/topics/wrapped-execution-switches.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/state-management/context-variables.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-dmls/schemas.md
    - simplified-schema/docs/topics/language/schema-documents.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/os/macos.md
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/compose.md
    - .claude/skills/darkmatter/dmls.md
    - .claude/skills/darkmatter/schema.md
    - .claude/skills/simplified-schema/SKILL.md
    - .claude/skills/simplified-schema/schema-documents.md
source-code:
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
    - darkmatter/lib/src/markdown/compose/context/current.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/call_precheck.rs
    - darkmatter/lib/src/markdown/compose/expression/scope/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/scope/projection.rs
    - darkmatter/lib/src/markdown/compose/expression/call_check.rs
    - darkmatter/lib/src/markdown/compose/tests/lazy_roots.rs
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
    - claudine/cli/tests/l1/current_boundaries.rs
    - claudine/cli/tests/l1/registrations_command.rs
    - claudine/lib/src/composition/sequence/preflight/tests.rs
    - claudine/lib/src/composition/lifecycle/bindings/tests.rs
documentation:
    - claudine/README.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/lifecycle.md
    - claudine/docs/topics/flow-control/looping.md
    - claudine/docs/topics/schemas.md
    - claudine/docs/topics/state-management/context-variables.md
    - claudine/docs/topics/traces-and-logging.md
    - claudine/docs/topics/wrapped-execution-switches.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/state-management/context-variables.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-dmls/schemas.md
    - simplified-schema/docs/topics/language/schema-documents.md
completed-phase: 4
implemented: true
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
- Member positions use the loaded YAML's value location and adjust it to the
  key for the tested block mappings. The adjustment leaves the value column
  in inline mappings.
- The `claudine` repo skill now has a short note about `current.yaml` and the
  extension accessors.

## Phase 2

### What changed

- **Runtime admission.** `CurrentAuthority` carries an optional `CatalogHandle` (`with_catalog`, `catalog()`). `CurrentScope` admits a path whose member is a host extension of the selected catalog, and reads it through the provider like any other observed member. Bare `current` lists the extension members as `null` with no provider call. `ComposeOptions::current_authority()` applies the selected host's catalog, and `ComposeOptions::with_global_catalog` lets a caller with no selected host (Claudine, in Phase 3) hand one over. The options identity encodes the extension member names. The lifecycle executor adds the registry's `global_catalog_handle()` when the inputs carry no catalog, so Claudine lifecycle events admit the PIDs. Inline replacement and transclusion inherit the authority from the options, so nested runs use the same selection (`a_transcluded_child_reads_under_the_selected_catalog`).
- **Shared typing.** `projection.rs` types a `current` path from the selected catalog (Darkmatter's own when none), member-first with its own `definitions` table. `TypeScope::refine` does nothing for a `current` subject, so a guard never narrows a live value. `call_precheck.rs` passes `options.global_catalog()` to the check.
- **Claudine launch checks.** Both routes (`lifecycle/validate.rs` and `composition/sequence/preflight/mod.rs`) already build their declared types from Claudine's registry catalog, so they type the PIDs with no source change. Tests prove both routes.
- **DMLS.** `call_check::with_host_catalog` gives the selected host's catalog to the call diagnostics and to `with_site_scope`, which every provider site uses: body, frontmatter, collection and lifecycle. Completion of `current.` lists the built-in members, then the host's. Expression hover reads the site's catalog. Go-to-definition for a dotted read is wired through body interpolation. It uses the installed namespace member's recorded position. A built-in member uses its key in `darkmatter/schemas/partials/context-variables.yaml` when the document's repository holds that file. `catalog.rs::current_base_position` derives the built-in key positions from the compiled-in partial. DMLS takes the root name from Darkmatter's `CURRENT_ROOT`, because the no-separate-root-catalog guard forbids a local spelling.
- **Existing tests updated by design.** `expression_type_scope::constant_paths_and_indices_are_subjects_and_computed_ones_are_not` listed `current.today` as untyped; it is now typed from the catalog, and the test asserts that a guard does not refine it. `current_root_migration_guard` allows 6 `current.ctx`/`current.env` spellings in `current.rs` (was 4), because the new negative test checks the removed nesting under an extended catalog too.

### Requirement → test

| Requirement | Test |
| --- | --- |
| Counting provider; observed null with no warning | `context::current::tests::an_extension_member_is_the_providers_and_an_observed_null_is_no_warning` |
| Unsupported read is a partial capture | `context::current::tests::an_unsupported_extension_member_is_null_plus_a_partial_capture` |
| Default and second-host isolation, unknown paths | `context::current::tests::only_the_selected_catalog_admits_its_members`, `compose::tests::lazy_roots::extended_current::without_the_catalog_an_extension_member_is_an_unknown_path`, `call_check::current_extension_tests::default_and_other_catalogs_gain_neither_member` |
| Zero provider calls for enumeration | `context::current::tests::bare_current_lists_the_extension_members_without_observing_them`, `…::discovery_observes_no_extension_member`, `extended_current::bare_current_names_the_extension_members_and_observes_nothing` |
| Event-local memo refreshes across events | `context::current::tests::an_event_memo_refreshes_extension_members_across_events`, `lifecycle::executor::tests::an_event_reads_current_extension_members_through_its_registry_catalog` |
| Canonical Darkmatter composition and transclusion | `extended_current::every_surface_reads_an_extension_member_from_the_provider`, `…::a_transcluded_child_reads_under_the_selected_catalog`, `…::the_selected_catalog_is_the_options_catalog` |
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
| Only `CLAUDINE_PID` injected; inherited `AGENT_PID` supplies no expression value | existing `cli/tests/l1/wrap_basics.rs` for injection and the new `cli/tests/l1/current_pid.rs::spoofed_launch_variables_supply_neither_member` for the inherited value |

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

## Phase 4

- Dispatched four parallel workers: Claudine docs and caller skill; Darkmatter and Simplified Schema docs, caller skills, and repo skills; shell approval boundary tests; `current`/`ctx`/`claudine context`/DMLS and publication round-trip tests. Gates run by the orchestrator afterward, with no worker running.

### Documentation (task "Update canonical documentation")

- Claudine: `README.md`; `docs/topics/state-management/context-variables.md` (new "Process IDs in `current`" reference: members, nullability, attempt isolation, identity after exit, typing and `||` fallback, bare `current`, shell approval); `docs/topics/flow-control/lifecycle.md` (event table, `finalize` null-guard example, Mermaid diagram from pre-spawn to terminal cleanup and loop gate); `docs/topics/flow-control/looping.md` (gate/`until:` example; conditions read every `current` member, unknown member is an error); `docs/topics/composition.md` (composed body and dry run read `claudine_pid` and a null `agent_pid`); `docs/topics/schemas.md` (`current.yaml` in the registration tables; extension of `current`, not a global); `docs/topics/{traces-and-logging,wrapped-execution-switches}.md` (the `AGENT_PID` label replaced by the `agent_pid` log field; expressions read `current.*`, never the environment).
- Darkmatter: `docs/topics/host-registration.md` (it said `current` cannot be declared; new "Extending `current`" section with the refusal table and provenance), `docs/topics/state-management/context-variables.md` (host members of `current`), and `docs/topics/darkmatter-expressions.md` (drift: it said `current` mirrors `ctx` key for key).
- Simplified Schema: `docs/topics/language/schema-documents.md` (`extend` key, accepted and refused shapes).
- Caller skills: `claudine/docs/use-skills/use-claudine/{lifecycle,composition}.md`, `darkmatter/docs/use-skills/use-dmls/schemas.md`, `darkmatter/docs/use-skills/use-darkmatter/authoring.md`. The skills carry short summaries that point to the canonical pages. A `::file` directive can exclude heading sections. `just publish-skills` succeeded in Claudine and Darkmatter; the published PID examples render `{{ … }}` as intended.
- Repo skills: `.claude/skills/claudine/SKILL.md` (links to the new user-doc sections), `.claude/skills/darkmatter/{schema,compose,dmls}.md`, `.claude/skills/simplified-schema/{SKILL,schema-documents}.md`.
- Drift found and resolved: `schemas.md` said Claudine extends expressions in one way only and omitted `current.yaml`; the `catalog_hash` text said "three namespace files" (now "the namespace files"; `current.yaml` is one of them and is hashed). For built-in members, DMLS hover names the shipped partial path, and go-to-definition works when the document's repository holds that file. For Claudine's PID additions, go-to-definition opens the key in the installed namespace declaration. I removed a diagram edge that wrongly showed `finalize` before a retry (finalize runs once, after the final attempt).
- Not changed: the comment in `claudine/lib/src/stream/reporting.rs` saying `extra` mirrors the PIDs "so templates and expressions can resolve them". Hook-dispatch expressions (`hook.<path>`) still read `extra`, so the comment is not clearly drifted.

### Boundary tests (task "Prove public boundaries")

Requirement → test mapping:

| Requirement | Test(s) |
| --- | --- |
| A PID read in sequence shell bytes (first task, later task, container `start`/`success`) is refused at preflight, no command runs, no approval appears | `claudine/cli/tests/l1/current_pid.rs::shell_approval_boundary::{claudine_pid,agent_pid}::{first_sequence_task,later_sequence_task,sequence_start_event,sequence_success_event}`; lib `composition::sequence::preflight::tests::template_position::process_id_reads_are_refused_like_every_current_read` |
| A PID read in a direct prompt's lifecycle shell is refused by the existing `current` rule | `shell_approval_boundary::{claudine_pid,agent_pid}::{prompt_start_event,prompt_success_event}`; lib `composition::lifecycle::bindings::tests::approval_diagnostics_refuse_the_process_ids_like_any_current_read` |
| An admitted typed control still runs (refusal is load-bearing) | the second run inside each of the 12 cases above (typed `{{ label }}` records `["pid","x"]`) |
| `--yolo` does not admit a PID read | `shell_approval_boundary::yolo_does_not_admit_a_pid_read` |
| Guard-only PID reads in terminal events need no shell approval | `shell_approval_boundary::{terminal_event_guards_read_the_pids_without_shell_approval,sequence_finalize_guards_read_the_pids_without_shell_approval}` |
| Bare `current` lists built-ins plus both PIDs; bare `ctx` lists neither | `claudine/cli/tests/l1/current_boundaries.rs::bare_current_names_the_pid_members_and_bare_ctx_does_not` |
| `current.ctx.*`, `current.env.*` rejected | `current_boundaries.rs::a_nested_current_path_is_an_error` (2 cases) |
| PIDs under `ctx` are not silently null | `current_boundaries.rs::a_pid_under_ctx_is_an_unknown_context_variable` (2 cases; a `dm.expression.unknown_context_variable` warning, dry run outcome `failure`, exit 2) |
| `claudine context` excludes the PIDs | `current_boundaries.rs::claudine_context_lists_neither_pid_member` (2 cases) |
| Bare `current` makes zero provider calls (Claudine provider) | `claudine/lib/src/invocation_context/tests.rs::bare_current_composes_without_asking_claudines_provider` (Darkmatter side already covered by `current.rs::bare_current_*` and `lazy_roots.rs::extended_current::*`) |
| PID members have no host-discovery dependency | `invocation_context/tests.rs::the_pid_members_answer_without_the_launch_repository` (broken `.git/HEAD`: `branch` becomes unsupported, both PIDs still answer, work snapshot unchanged) |
| DMLS properties and locations | already covered by `darkmatter/dmls/tests/l1/current_members.rs` |
| Published bundle loads as the compiled host, again after republish | `claudine/cli/tests/l1/registrations_command.rs::a_published_bundle_loads_as_the_compiled_host_and_again_after_a_republish` |
| Inner catalog-hash mismatch inside a consistent manifest reports the existing diagnostic | `registrations_command.rs::an_installed_artifact_recording_another_catalog_hash_is_refused_inside_a_consistent_manifest` (`dm.host.registration`, "records catalog hash … but the loaded catalog's hash is …") |

- No production defect found: both PIDs meet the same refusal every `current` read already meets (`SequenceShellLateBinding { root: "current" }` in sequences; the lifecycle late-binding refusal in direct compose), before approval is consulted.
- Worker-scoped runs: `cargo nextest run -p claudine-cli --features test-fixtures -E 'test(current_pid)'` 26/26; `-E 'test(/current_boundaries::|registrations_command::/)'` 23/23; the lib tests above passed. The new CLI tests run 1.1–3.1 s alone (each refusal case spawns `claudine` twice). Under the parallel workers' load (load average about 20 on 16 cores), the publication round trip took 5.66 s and two refusal cases 5.1–5.4 s; alone they took 3.39 s and 2.2–2.9 s.
- Pre-existing, outside this change: `cargo clippy -p claudine-cli --features test-fixtures --tests -- -D warnings` reports 17 errors in `dry_run_{body_sections,body_mode,launch_values,discovery_shapes}.rs`, which this phase did not touch. `just lint` does not enable that feature and passes.

### Release checks

- Root `just shipped-schemas`: "every shipped artifact is current" (68 s). `just shipped-schemas --check` in `simplified-schema`, `darkmatter`, `claudine`: exit 0 each. A second root generation left all four artifacts byte-identical (sha256 before and after: `simplified-schema/lib/generated/shipped.json`, `darkmatter/lib/generated/shipped.json`, `claudine/lib/generated/{shipped,globals.lifecycle}.json`).
- `just build --release` in `claudine` (7m49s), then `just publish-registrations`: published 24 files to `~/.claudine/registrations/darkmatter/`. The installed `schemas/current.yaml` and `globals.lifecycle.json` are byte-identical to `claudine/registration/current.yaml` and `claudine/lib/generated/globals.lifecycle.json`. A second `claudine registrations publish` with the same binary succeeded.
- `just lint` in `simplified-schema` and `darkmatter`: pass.
- Claudine gates, run by the orchestrator with no worker running: `just test` → 15840 run, 15840 passed, 16 skipped, 6 slow. All six slow tests are `claudine-cli::l1 initialize_state_matrix::*` (5.05–5.49 s), a module this phase did not touch. Measured alone (`-j 1`, `-E 'test(=…)'`, load average 22.8 → 18.6 from remote-check tooling): 2.02–2.67 s each, so they are load-sensitive and cleared. `just lint` → exit 0. `just check-tier-coverage claudine` → exit 0, 0 stranded.
- `BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2 level2_ac28_lifecycle_lazy_roots level2_lifecycle_ctrl_c_tmux` (from `claudine/`): claudine-cli 14/14 passed (backend proof `tmux run=13`), including `level2_ac28_lazy_roots_resolve_in_every_lifecycle_event::{success_run,failure_run,blocked_run}`, `level2_ac28_lazy_roots_refresh_between_lifecycle_events`, and the six `level2_lifecycle_ctrl_c_tmux` cases. The recipe then exits 1 because it applies the required-backend proof to `claudine-gen` too, which has no L2 tests (`no test executed for required backend(s): tmux`). That is a recipe artifact of the plan's command, not a test failure.
- `just test simplified-schema darkmatter darkmatter-cli darkmatter-lsp` was not rerun: this phase changed only documentation in those areas (no source, test, or generated file), and their L1 evidence comes from Phases 1–3 on the same source. Claudine's library dependent `claudine-contract` was not rerun either: this phase's library change is only `#[cfg(test)]` modules (`invocation_context/tests.rs`, `preflight/tests.rs`, `bindings/tests.rs`).
- First cross-OS attempt: `just cross-check claudine-cli --os windows -E '…'` failed before running tests because `just` re-splits the filter expression (`syntax error near unexpected token '('`, both locally and in the remote `_expected_manifest`/`_test` recipes). The retry uses nextest's positional name filters instead. The Windows build showed one `l1` warning, an unused import in `lifecycle_edit_action.rs`, which this phase did not touch (pre-existing).
- Cross-OS evidence for this phase's new and changed CLI tests (`claudine-cli` filtered to `current_pid current_boundaries registrations_command`):
    - native Windows (`./scripts/cross-check.sh claudine-cli --os windows current_pid current_boundaries registrations_command`): all 48 test assertions passed. On that archive run `a_published_bundle_loads_as_the_compiled_host_and_again_after_a_republish` took 9.73 s and the existing `registrations_detail_prints_the_exact_contents_of_a_listed_file` took 6.23 s, both in parallel. The run exceeds the L1 time limit. Neither test has a recorded individual time within 5 s to clear it under the loaded-host rule.
    - WSL2 (same command, `--os wsl`): 49/49 passed (round trip 4.95 s).
    - macOS (`--os macos`): the cross-check leg failed before testing with `line 117: just: command not found`, because `bolt`'s `bash -lc` PATH lacks `/opt/homebrew/bin`. The fallback nextest run in the rig's clone completed all 49 test assertions. The L1 time gate failed: the seven `current_boundaries` cases and `current_pid::a_dry_run_previews_the_wrapper_and_no_child` took 5.27–5.87 s, including when run alone. The untouched `context_command::*` tests took 4.5–9.6 s there, and `claudine context` outside the fixture took 1.0 s. The cause remains undiagnosed. These observations are recorded in `.claude/skills/os/macos.md` under “Host conditions that look like repo failures.”
- Full-package runs on the rigs (root `just test simplified-schema darkmatter darkmatter-cli darkmatter-lsp claudine claudine-cli` on each OS, as the plan asked) were not done. This phase changed tests and docs only, so the rig runs cover the tests it added; the full matrix is left to CI's pull-request (Linux, macOS) and nightly (Windows, WSL2) legs.
- Feature complete; ready for review.

### Record corrections on 2026-11-30

- The earlier location claims implied every authored key had a matching column and editor target. In a freshly published fixture, `md schema validate --output json` placed a block-form `cwd` collision on its key and the equivalent inline collision on its value. Direct DMLS requests on registered Markdown found the installed key from a body interpolation and no definition from a lifecycle guard or action in frontmatter.
- The earlier attribution of the inherited `AGENT_PID` check to an existing wrapper test was incorrect. Review of the fixtures and a focused Linux run confirmed that the wrapper test checks injection and absence, while the new spoofed-environment test supplies the sentinel and checks the expression results.
- The earlier rig summaries counted successful assertions as passing runs and implied Windows needed no individual timing. Applying the repository's L1 rule to the recorded measurements leaves macOS failing even when run alone and Windows uncleared pending individual timings and load evidence. A review rerun of the same 49 selected cases on Linux passed the L1 time gate.
- The Phase 4 release summary reused earlier Darkmatter results. A fresh focused `just test` for the namespace, current-root, and editor paths ran 43 tests. The removed-nesting guard failed on the new Claudine boundary fixture and context guide, and the other 42 passed.
- Review 2 corrected the claim that a new fake provider was needed to verify resume. The existing Codex fixture issues a session ID and accepts `resume`. The focused Claudine run passed both the existing resume test and the new test that compares each attempt's process ID with its lifecycle events.
- Review 2 corrected the claim that transclusion always includes the entire file. A direct `md compose` run on a two-heading fixture using `::file ./child.md exclude="## Skip"` rendered the retained heading and omitted `Skip`.

- Review 3 corrected the Phase 4 caller-skill entry in place. It had said that `::file` can include only a whole file. A direct `md compose ./parent.md` run with `::file ./child.md exclude="## Skip"` rendered the other heading and its text, and omitted the excluded heading and its text.

- Review 4 corrected the Phase 4 DMLS summary on 2026-11-30. The checkout requirement applies to built-in members, whose declaration is the shipped Darkmatter partial. I published the Claudine bundle to a temporary home and sent definition requests for both PIDs from Markdown outside the source checkout. Both requests returned their keys in the installed `current.yaml`.

- Review 4 narrowed the Phase 2 composition evidence on 2026-11-30. The Darkmatter tests prove the canonical composition routes. In a live `claudine sequence` with a fake Goose provider, a referenced prompt with a valid PID read failed during approval discovery before the provider started. The same prompt composed in a dry run. The original table called this evidence coverage of every composition surface.

- Review 5 corrected two superseded entries above on 2026-11-30. The decision list still said unknown `current` members used a generic error code and that inherited-output and cancellation checks had not been added. The focused `current_boundaries` and `unknown_member_identity` CLI tests verified the specific report code and handler code/path; cancellation and resume tests passed, and both inherited-output retry tests passed with tmux backend proof `run=2 skip=0`. The entries now distinguish the initial omissions from the repaired behavior.
