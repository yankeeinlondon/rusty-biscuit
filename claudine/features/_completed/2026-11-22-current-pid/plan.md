---
kind: plan
area: claudine
total-phases: 4
created: 2026-11-23
status: planned
phase: 5
agent: codex/gpt-6.2-sol
yolo: true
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

# Implementation plan for wrapper and agent PIDs in `current`

## Summary and Definition of Done

Claudine exposes the wrapper's actual process ID as `current.claudine_pid` and the current attempt's immediate child ID as `current.agent_pid`. Composition, dry run, and provider-free scopes return an observed null for the child. A successful spawn makes the ID available through terminal cleanup and the owning prompt's loop gate. New attempts and nested documents begin empty. Existing environment injection, child termination, logging, and report projections retain their contracts.

One Claudine registration declares both fields. The verified bundle, compiled catalog, lifecycle artifact, Darkmatter evaluator and checker, and DMLS use that declaration. Default Darkmatter, other hosts, `ctx`, and `claudine context` exclude the fields. Completion, hover, definition locations, bare-root enumeration, and shell approval regressions have coverage. Finish with regenerated artifacts, a verified publication through the installed-registration flow, updated canonical docs and published caller skills, and scoped test evidence.

Every session is non-interactive and uses the starting worktree. Numbered waves group independent tasks that may run concurrently. Finish a wave before its dependents. Review follows Phase 4.

## Phase 1 — Prepare the host extension

### Necessary Rules

1. **Use an explicit boolean extension marker.** Author `kind: namespace-schema`, `namespace: current`, and `extend: true`, with the added fields under `$schema`. Omission and literal `false` mean an ordinary declaration. Accept written YAML booleans only. In `simplified-schema/lib/src/simplified/standalone.rs`, expose the mode as `NamespaceSchemaDocument::extend: bool` and check the authored YAML kind and value span, as the parser already does for `namespace` after soft admission. Add the field to the closed `simplified-schema/schemas/namespace-schema.yaml` envelope and to `StandaloneSchemaEnvelope::admits_top_level_key` for this kind alone.
2. **Admit a single additive declaration for `current`.** In `darkmatter/lib/src/config/registration/namespaces.rs::prepare_catalog`, accept extension mode only for exact `current`. Refuse plain `current`, extension mode on every other root (including ordinary host roots), and each declaration in a duplicate extension. Preserve the existing sorted refusal behavior for duplicate ordinary namespaces. Check the resolved extension's fixed top-level members against `GlobalCatalog::darkmatter().global("current")`. Top-level entries must be explicitly named properties, with imports allowed in their types. Reject root spreads, root inheritance, and pattern or catch-all keys at their declarations. This keeps extension membership enumerable and puts every collision on an authored key instead of an expanded import. An empty mapping is a valid empty extension. Use the existing `NamespaceRefusal` with a one-based file position for mode, duplicate, and member failures. The existing `prepare_one` already resolves payloads under `BundleSources` and reports locations from authored YAML.
3. **Keep the extension out of ordinary globals.** Add `GlobalCatalog::current_extension() -> Option<&GlobalDeclaration>` and a dedicated optional `current_extension` record entry alongside `globals` in `markdown/schemas/catalog.rs`. Serialize the resolved extension definition and its own definition table; require the entry to be present in the generated artifact, with null for catalogs without one. Keep `globals()`, ordinary requirements, `BindingView`, and lifecycle `host_globals` for ordinary globals. Keep `GlobalCatalog::from_record` for built-in catalogs and reject an extension there before asking for any base shape. Add `GlobalCatalog::from_host_record` for Claudine's generator and acceptance path. Validate extension root identity, object shape, fixed member names, and base collision in that path. This avoids reentering Darkmatter's shipped catalog initialization. Claudine's `composition/schema/shipped.rs::accept_globals` also requires its extension with the two declared members. The catalog record currently validates global names and shapes on load, and `EventRegistry::declare_host_global` rejects reserved roots.
4. **Share the base by reference and preserve provenance.** The Darkmatter declarations for `ctx` and `current` in `darkmatter/schemas/darkmatter.yaml` both resolve `context@./partials/context-variables.yaml`. Use a base-first current-member accessor and iterator in `markdown/schemas/catalog.rs`, carrying the owning declaration's definition table with each member. Keep the two definition tables independent so imported type names in one cannot shadow names in the other. Keep built-in definition locations in `darkmatter/schemas/partials/context-variables.yaml` and record the extension's top-level key spans alongside its `NamespaceMember` in `prepare_one`, using the namespace document's `SchemaSourceMap`. DMLS resolves installed extension members from `RegisteredHostProfile::namespace` and its key spans. Preserve the compiled base's path and key positions as declaration metadata. Navigate to a base file in a checkout that contains the shipped schema and show its shipped source path in hover in other workspaces. Keep editor queries passive and avoid materializing schema files for navigation. Embedded and installed catalogs compare by semantic definitions, independent of install paths.
5. **Use real authored schema inputs and existing digest plumbing.** Add `claudine/registration/current.yaml` with `claudine_pid: "number(integer; min(1); required) -> The Claudine process running the workflow."` and `agent_pid: "number(integer; min(1)) | null -> The immediate provider child for this attempt, after a successful spawn."` Darkmatter supplies the base automatically. The new file needs no imports. The existing namespace bundle walk must still account for dependencies of other extensions. `prepare_catalog` already hashes each namespace file and each member served by the bundle resolver, and `HostLifecycleProfile::from_artifact_at` checks the resulting hash. Keep that digest format and use the existing inventory discovery, generator, and publisher.
6. **Keep host selection and runtime evidence independent.** Carry the selected host's catalog handle on Darkmatter's `CurrentAuthority`. Use `ComposeOptions::with_selected_host` for registered documents and an explicit `ComposeOptions::with_global_catalog(CatalogHandle)` for Claudine's embedded host. Expose `ComposeOptions::global_catalog() -> Option<&GlobalCatalog>` to the checker. Preserve selected-host precedence in both methods and derive runtime admission and the checker from that selection. `ComposeOptions::current_authority` must preserve the catalog through ambient refresh, discovery, cloning, and memoization. In `lifecycle/executor.rs::StackExecutor::build_state`, use the catalog already on the authority for foreign `md` execution and otherwise take the catalog from the stack's registry. Preserve this authority through inline, transclusion, and lifecycle state rebuilds. `CurrentScope::resolve_current` keeps the built-in `ContextGroup` path and request-owned behavior. Extension members use only the supplied provider. No provider or an unsupported answer yields the existing partial-runtime warning on reads. Bare `current` lists all admitted keys with null placeholders and performs no refresh. These paths converge in `ComposeOptions::current_authority` and `EffectiveState`'s lookup of the reserved root.
7. **Type extension members while keeping the reserved-root rules.** In `expression/scope/projection.rs`, project declared extension paths as `BindingId::Namespace` using the owning declaration and definitions. Use authored nullability and the existing expression fallback semantics. Keep `current` out of flow refinements by filtering its subjects in `scope/facts.rs` before adding guard facts. Keep built-in `current` member typing behavior and use the catalog for membership so an unknown path is distinct from an admitted member. Type literal-key accesses through the same member projection used for dotted paths where the expression evaluator supports reserved-root lookup. Keep whole-root values as key lists and preserve the existing behavior of computed selectors. `markdown/compose/call_precheck.rs::check_document` must pass the options catalog to `DeclaredTypes::for_site`, which today only sees the ordinary binding view. Claudine's lifecycle validation takes its catalog through `lifecycle_declared_types`; sequence preflight already attaches `claudine_globals`. DMLS's `diagnostics/call_check.rs::declared_types`, body and frontmatter providers, and lifecycle scopes must take the selected `HostView` catalog. Extend DMLS's reserved member completion and hover through `overlay/expressions.rs`, and use the same path projection for definition navigation through `providers/{dsl,frontmatter}.rs`. The reserved path takes precedence over a same-named document property. Existing DMLS completion for `ctx` uses its own descriptors.
8. **Own the live child observation per attempt.** Define `AttemptPid` in `claudine/lib/src/invocation_context.rs` as a cloneable `Arc<AtomicU32>` with zero as empty, and expose a typed read as `Option<u32>`. Install it through an explicit optional field on `PrepareOptions` and the harness materialization and feedback types, separate from `DocumentEpoch`, `RunEvidence`, and `RuntimeState`. Extend `LaunchRefresh` and the no-invocation Claudine refresh path to serve the actual wrapper PID and the supplied attempt observation or observed null, then delegate existing keys as before. The wrapper source is `std::process::id()` and never the launch environment. `prepare.rs` currently selects epoch, invocation, or `UnsuppliedRefresh`, and the outer loop engine retains one document epoch across passes. Allocate the first empty cell in the active-document preparation before building prompt or initialize options in `compose/prep.rs`. Carry it through `PreparedComposition` or `BootstrapPreparation` into the first harness entry. The document loop engine allocates an empty cell for each subsequent pass and passes it in `LoopIterationContext` to the iteration callback. Allocate another cell on harness retry/resume entry and on in-harness adoption before the target's bootstrap. Reuse the same cell during stabilized rereads within one attempt. Provider-free scopes and dry-run options without an attempt cell still return observed null. Keep outgoing cleanup bound to its own materialization.
9. **Record attempts independently of launch classification.** Replace the mutable bool argument across provider spawn functions with a launch-local `SpawnObservation` in `wrap/exec/mod.rs` holding the attempt cell and a sticky `any_child_spawned` bit. Initialize it per `execute_attempt_phase` or per wrapper-only launch in `wrapper_exec.rs`. At each successful provider `Command::spawn`, use a single `record_spawn(&Child) -> u32` before setup, and reuse that returned ID for existing result and dispatch fields. A retained ready child must carry its recorded PID through `Preflight::Ready`. Clear only the visible PID immediately before invoking the admitted fallback in `exec/spawn/semantic.rs`. The sticky bit remains true through a failed fallback and continues to drive the existing guard routing. The no-fallback branch returns before the clear. Preserve all process group, Windows Job Object, interrupt, and JSONL behavior.
10. **Hand the final attempt to the prompt loop only.** Carry the cell in `LoopPassPreparation` alongside its existing prepared context, epoch, and frontmatter. `publish_pass_preparation` runs before `start`, and `runner.rs` returns the final published preparation to `compose/prep.rs`. Recovery preflight and adopted bootstrap failures must build their event view with the new empty cell even when borrowing a previous epoch for context. Pass the final cell via `LoopIterationOutput::attempt_pid` to the document gate and condition in `looping/engine.rs`. Construct one `EffectiveState` for the gate condition with the pass's prepared context and attempt authority, then borrow it in `LoopExpressionLookup` to route reserved `current` reads through Darkmatter's evaluator. Propagate lookup errors from `resolve`. For cancellation observed by the outer loop after a pass returns, bind cleanup to the returned pass authority and context instead of `init_ctx`. A terminal event already handled by the attempt retains its existing event ordering. Default that runtime lookup to Claudine's provider-free authority for container and provider-free conditions. Explicitly wire `wrap/sequence/mod.rs::root_loop_frame`, `looping/container.rs`, `composition/sequence/task/mod.rs`, and the pre-launch max lookup in `compose/prep.rs`. Sequence source interpolation keeps its existing non-event lookup. Container events use the empty invocation provider, and nested `prep` creates a new target preparation. Parent actions continue reading their own retained event authority.
11. **Keep shell preflight independent of values and types.** Preserve refusal of late `current` reads for exact pre-launch command bytes, preserve typed-template validation and the existing rules on eligible surfaces, and refuse both PID reads as a new source of approved sequence shell bytes. Audit `darkmatter/lib/src/lifecycle/preflight/shell_walk.rs`, `lifecycle/shell_template.rs`, `claudine/lib/src/composition/sequence/preflight/mod.rs`, and `claudine/cli/src/commands/wrap/sequence/jit.rs::sequence_shell_roots` with positive control and refusal fixtures. Authority and catalog installation must leave discovery and approval eligibility unchanged.
12. **Use portable process fixtures and omit the spike.** The spec explicitly rules out separate performance measurement. `child.id()` and `std::process::id()` supply all evidence, and enumeration reads declarations only. Cover spawn modes with Rust fixtures, captured pipes, event or readiness synchronization, and deterministic injected setup failures in test code. Keep real-terminal assertions in the existing focus-safe harness. Use the local Linux host, with macOS, native Windows, and WSL2 covered by portable L1 fixtures and the existing CI environments. The planning environment declares `BUILD_MACOS`, `BUILD_WIN`, and `BUILD_WSL` for scoped rig verification. Use the canonical CI/archive flow for exact-tree receipts that already exist. For uncommitted local work, send a source-only tar snapshot to a temporary rig directory over batch-mode SSH or SCP and use the root test recipe there. This avoids the throwaway commit created by `just cross-check`. Keep worktree files and existing host-registration-v2 edits in place.

### Input Robustness Matrix

Every invalid authored shape returns a located error through the public parser or installed registration loader. It runs no document or provider and publishes no bundle. Treat the existing envelope and manifest fields as regression controls. This change adds a mode validator and the per-extension member admission rules.

| Public boundary | Controls and exceptions | Invalid mutations of the control |
| --- | --- | --- |
| `parse_namespace_schema_document` | Copy an existing namespace fixture, use explicit `extend: true`, and assert that omission and `false` both parse as ordinary. | Test explicit null in both YAML spellings, quoted boolean, number, empty string, empty collection, and collection with a value. Assert the `extend` span. |
| `parse_namespace_schema_document` payload | Explicit `$schema: {}` yields an empty mapping. Existing named property and bundled import fixtures stay valid. | Cover absent, explicit null, wrong whole type, and one invalid authored property definition. Reuse the existing ordinary namespace cases for shared checks. |
| `load_registrations` | Install an admitted `current` extension and a separate host with an ordinary namespace, then verify selection and catalog contents. | Edit one field or member per case to show plain `current`, another root in extension mode, a colliding built-in, a disjoint second extension, and a second extension with a repeated member. Cover root composition and pattern/catch-all refusal at the authored declaration. |
| Standalone YAML recognition and installed-member YAML loading | Accept a commented, flow-style YAML control. | Exercise duplicate mode key, invalid trailing content, and a second YAML document once at each distinct ingress. Preserve the loader's error mark in the public result, including the second document boundary. |

- [x] Extend namespace envelope
  - Implement the parser rule and the public parser tests in `simplified-schema/lib/tests/l1/kind_envelopes.rs`. Keep the shared admission and YAML loader. Preserve the underlying YAML error position in `recognize_standalone` for malformed documents that currently lose it. Reuse `yaml_documents/load.rs`'s second-document position logic and preserve `SchemaError::SchemaDocument::span` through `config/registration.rs::member_kind`, whose current string error drops location.
  - Check the new field against soft coercion, explicit-null collapse, accidental defaults, and dropped parse errors. Keep existing non-namespace modes closed to `extend`.

- [x] Prepare host catalog
  - Implement catalog admission, artifact record acceptance, digest reuse, and installed member provenance. Extend `darkmatter/lib/tests/l1/{host_registration,host_registration_snapshot}.rs` with the installed admission matrix, imported member type and digest coverage, resolved base parity, and mismatch handling.
  - Add Claudine's registration file and wire its existing shipped loader and fallback generator. Run root `just shipped-schemas` in dependency order after the source changes. Check the regenerated catalog and lifecycle artifacts, then run targeted envelope and registration L1 suites.

## Phase 2 — Align evaluation and tooling

### Wave 1

- [x] Resolve selected members
  - Add the catalog to the runtime authority and use it in `CurrentScope`, with the base-first member access from Phase 1. Carry it through `ComposeOptions` pipeline discovery and evaluation, `EffectiveStateBuilder`, and the shared lifecycle executor. Check the inline replacement and transclusion builder paths so nested runtime evaluation carries the same selection.
  - Prove runtime membership with a counting provider, an observed null, unsupported reads, default and second-host isolation, unknown paths, and zero provider calls for enumeration. Verify an event-local memo refreshes across events and request-owned built-ins keep their existing lookup.
  - Exercise `md compose` with an isolated installed registration through `darkmatter/cli/tests/l1/host_registration.rs`. Verify static acceptance alongside the runtime warning for a declared PID with absent evidence. Run the same fixture with `upper(current.claudine_pid)` and assert a string-argument diagnostic before effects. Cover an unselected document in the same fixture.

- [x] Project expression types
  - Implement the shared typing and member checks with the Phase 1 accessor. Use `min(current.claudine_pid, 5)`, `min(current.agent_pid || 1, 5)`, and `upper(current.claudine_pid)` as positive and negative controls. The string function registers as `upper(text)` in `expression/functions/strings.rs`. Preserve lack of guard refinements for `current`.
  - Connect both Claudine launch-check routes via `lifecycle/validate.rs` and `composition/sequence/preflight/mod.rs`. In DMLS, give call and member diagnostics and expression completion/hover the selected catalog for body, frontmatter, collection, and lifecycle providers. Resolve installed extension and base member definition locations. Exercise the editor providers against installed-profile fixtures with identical Markdown under default and other-host selection.
  - Run focused expression projection and DMLS L1 suites. Confirm no refresh or provider launch from any passive query.

## Phase 3 — Observe each provider attempt

### Wave 2

- [x] Publish spawn observations
  - Implement the shared spawn observation and thread it through `wrapper_exec.rs::run_structured_stream_session`, `harness_orch/attempt.rs::execute_harness_attempt`, `exec/spawn/{semantic,captured,inherited,retained}.rs`, and `exec/wiring/session.rs::run_kimi_wire_session`. Codex app-server and Pi RPC use the retained structured path. Retain the sticky launch signal and reuse the published PID in existing results, live dispatch, and log projections.
  - Add the portable PID observation cases at the existing spawn fixtures. Cover successful and refused spawn, a deterministic post-spawn setup error, retained failure with no fallback, a successful fallback, and an admitted fallback with a spawn error. Use a test-local spawn hook at the shared spawn boundary to return a deterministic I/O error for the fallback call, while the retained child is real. Use the same seam to inject the post-spawn setup failure immediately after the publication point. Check the sticky bit and visible PID independently. Use `fake_pi` and `fake_codex` for readiness and fallback, and `fake_goose`/`fake_echo` for subprocess PID and environment observations.

- [x] Build Claudine refresh
  - Implement the Phase 1 `AttemptPid` API in `invocation_context.rs`. Install the compiled catalog and refresh provider in canonical preparation, including the provider-free dry-run path. Cover provider-declared null, wrapper identity despite spoofed environment, and the old behavior of unrelated context refreshes in the invocation and preparation tests.
  - This task owns the library refresh API and tests. The spawn task uses `AttemptPid::default()`, `get() -> Option<u32>`, and `set(Option<u32>)` as the agreed interface.

### After Wave 2

- [x] Route document attempts
  - propagate the entry cell and replace it on re-entry through `harness_orch/loop_control.rs::{run_harness_loop_inner,prepare_attempt_phase,bootstrap_adopted_document_phase,execute_attempt_phase,recovery_failure_view,publish_pass_preparation}`, `harness_orch/prompt.rs`, and `loop_control/lifecycle_events.rs::build_lifecycle_stack_context_for_materialized`. Use the original materialization for terminal and proxy cleanup and the new cell for re-entry. Include the initial staged lifecycle, pipeline initialization and catch, runner blocked/finalize fallback, and nested target setup in `compose/prep.rs`.
  - Extend `LoopPassPreparation`, its handoff in `wrap/composition/runner.rs`, `compose/prep.rs`, and `LoopIterationOutput`. Use the final attempt's authority for both the document gate stack and its condition in `looping/engine.rs`. Use the empty runtime lookup in sequence and group contexts. Wire prepared task setup/teardown, root/leg guards, and nested `prep` without propagating a parent's child into the target.
  - Add lifecycle integration assertions using `CliProcessFixture`, the existing lifecycle trace cases, and role-tagged outputs. Compare each PID to the fixture's own `std::process::id()` and the wrapper child's PID as returned to the test runner. Use event or fixture barriers for overlapping legs, cancellation, and post-spawn errors. Assert fresh null across ordinary retries, resumes, second loop passes, proxy, and `prep`, and a retained PID at each eligible terminal event and gate. Test sibling prompts, provider-free tasks, and container events before and after the children. Check that nested work returns to the parent's original authority.
  - Extend `wrap_structured_stream.rs`, `wrap_basics.rs`, report/ingest tests, and the focus-safe lifecycle L2 fixtures with non-duplicative coverage of JSONL omission, report nullability, real-terminal inherited output, and cancellation. Verify dry-run rendering reads the wrapper PID, returns null for the child, and leaves both launch and event markers absent. Set inherited `AGENT_PID` to a sentinel in a separate run and prove it cannot provide the expression value. Confirm an otherwise clean run injects only `CLAUDINE_PID` as a PID variable.

## Phase 4 — Publish and verify

### Wave 3

- [x] Update canonical documentation
  - Update Claudine's README and `docs/topics/{state-management/context-variables,flow-control/lifecycle,composition,schemas,wrapped-execution-switches,traces-and-logging}.md`. Replace misleading `AGENT_PID` labels with `agent_pid` metadata and document both expression members, null observations, attempt isolation, and process identity after exit. Show an event-time null guard and a document loop example. Include a Mermaid diagram for the lifecycle from pre-spawn to terminal cleanup and loop gate.
  - Update Darkmatter's `docs/topics/{host-registration,state-management/context-variables}.md`, Simplified Schema's `docs/topics/language/schema-documents.md`, and the `claudine`, `darkmatter`, and `simplified-schema` repo skills. Keep the envelope syntax, allowed members, provenance, and refusal rules in the canonical docs. Update Claudine's `docs/use-skills/use-claudine/{lifecycle,composition}.md` and Darkmatter's `docs/use-skills/use-dmls/schemas.md` and `use-darkmatter/authoring.md`. Transclude the canonical excerpts with interpolation disabled where examples must survive publication.

- [x] Prove public boundaries
  - Cover exact and typed shell approval using real preflight entry points and a harmless recorder. Include both PIDs in direct prompt and sequence command refusal cases, prove no command runs or approval appears for resolved bytes, and show an admitted typed control continues to run through its existing route. Use guard-only PID reads in a terminal event to prove that the new members work without approving shell bytes.
  - Verify bare `current` and `ctx`, `claudine context`, the DMLS properties and locations, and rejection of `current.ctx.*`, `current.env.*`, and PIDs under `ctx`. Assert the bare `current` resolver makes zero refresh calls and that the PID match arms have no host-discovery dependency.
  - Through `claudine registrations publish` in the CLI fixture's isolated home, load the real written bundle through Darkmatter and compare it with the compiled catalog and lifecycle artifact. Republish into the same home and reload. Use a fixture that independently modifies the lifecycle catalog hash and refreshes the outer manifest digest to prove the existing inner mismatch diagnostic.

### After Wave 3

- [x] Run release checks
  - run root `just shipped-schemas`, verify the generation checks in Simplified Schema, Darkmatter, and Claudine with `just shipped-schemas --check` from each area, and confirm a second generation produces identical outputs. Build the current Claudine release and publish it through `claudine/justfile::publish-registrations`. Run `just publish-skills` in Claudine and Darkmatter and inspect the composed PID examples.
  - Run root `just test simplified-schema darkmatter darkmatter-cli darkmatter-lsp claudine claudine-cli`, `just lint` from each of Simplified Schema, Darkmatter, and Claudine, and `BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2 level2_ac28_lifecycle_lazy_roots level2_lifecycle_ctrl_c_tmux` from Claudine with the existing focus-safe tmux fixtures. Use the named CI environments for equivalent portable L1 evidence and preserve the actual executed test names. For macOS, native Windows, and WSL2, use the declared hosts and Phase 1 snapshot method to run root `just test simplified-schema darkmatter darkmatter-cli darkmatter-lsp claudine claudine-cli`. Transfer tracked and new non-ignored source files without Git metadata or build outputs. Use a login Bash for WSL2 and a PowerShell command using System32 tar on native Windows, per the OS skill. Reuse qualifying exact-tree evidence. Record venue failures as missing evidence with the exact command and error, and complete all independent validation. Never commit or push as part of this plan.
  - Record executed tests and environments, artifact and publication checks, discovered documentation drift and its resolution, and any concrete spec departures in the implementation log. Leave the feature ready for review after this phase.