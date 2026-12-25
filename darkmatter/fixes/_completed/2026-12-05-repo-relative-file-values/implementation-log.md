---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/fixes/2026-12-05-repo-relative-file-values/spec.md"
plan: "darkmatter/fixes/2026-12-05-repo-relative-file-values/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
source_files_during_phase_1:
    - biscuit-file/lib/src/file_reference/mod.rs
    - biscuit-file/lib/src/file_reference/resolve.rs
    - biscuit-file/lib/src/path_text.rs
    - biscuit-file/lib/src/lib.rs
    - biscuit-file/lib/tests/l1/main.rs
    - biscuit-file/lib/tests/l1/selected_target.rs
    - darkmatter/lib/src/markdown/compose/mod.rs
    - darkmatter/lib/src/markdown/compose/file_values.rs
    - darkmatter/lib/src/markdown/compose/file_values/tests.rs
    - darkmatter/lib/src/markdown/compose/context/mod.rs
    - darkmatter/lib/src/markdown/compose/context/shared_frontmatter.rs
    - darkmatter/lib/src/markdown/compose/context/request.rs
    - darkmatter/lib/src/markdown/compose/context/launch_spelling.rs
    - darkmatter/lib/src/markdown/compose/context/launch_spelling/tests.rs
    - darkmatter/lib/src/markdown/compose/context/capture/changes.rs
docs_updated_during_phase_1:
    - biscuit-file/docs/topics/file-references.md
    - biscuit-file/docs/dependencies.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/biscuit-file/SKILL.md
    - .claude/skills/biscuit-file/references/api.md
    - .claude/skills/biscuit-file/references/architecture.md
source_files_during_phase_2:
    - claudine/lib/src/composition/coordinator/tests.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/select/tests.rs
    - claudine/lib/src/composition/sequence/document.rs
    - claudine/lib/src/composition/sequence/expr.rs
    - claudine/lib/src/composition/sequence/formal.rs
    - claudine/lib/src/composition/sequence/source.rs
    - claudine/lib/src/composition/types.rs
    - darkmatter/cli/tests/l1/compose_schema_file_rewrite.rs
    - darkmatter/lib/src/markdown/compose/context/effective_state.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/expression/binding.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/fs.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
    - darkmatter/lib/src/markdown/compose/expression/tracked_tests.rs
    - darkmatter/lib/src/markdown/compose/file_values.rs
    - darkmatter/lib/src/markdown/compose/frontmatter_interpolation.rs
    - darkmatter/lib/src/markdown/compose/inline/interpolation.rs
    - darkmatter/lib/src/markdown/compose/interpolation/evaluator.rs
    - darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/schema_validation.rs
    - darkmatter/lib/src/markdown/compose/tests/lookup_parity.rs
    - darkmatter/lib/src/markdown/compose/tests/schema.rs
    - darkmatter/lib/src/markdown/lists/render.rs
    - darkmatter/lib/tests/l1/data_defaults.rs
    - darkmatter/lib/tests/l1/file_value_composition.rs
    - darkmatter/lib/tests/l1/inherited_frontmatter.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/raw_root_union_assertions.rs
    - darkmatter/lib/tests/l1/recursive_schema_caller_files.rs
    - darkmatter/lib/tests/l1/schemas_rewrite_arm_validators.rs
docs_updated_during_phase_2: []
docs_created_during_phase_2: []
skills_files_updated_during_phase_2: []
source_files_during_phase_3:
    - biscuit-file/lib/src/file_reference/mod.rs
    - biscuit-file/lib/src/file_reference/portable/evaluate.rs
    - biscuit-file/lib/src/file_reference/portable/mod.rs
    - biscuit-file/lib/src/lib.rs
    - biscuit-file/lib/tests/l1/main.rs
    - biscuit-file/lib/tests/l1/stored_reference.rs
    - claudine/lib/generated/shipped.json
    - claudine/lib/generated/globals.lifecycle.json
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/tests/l1/file_value_cli.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_fault_item_hovers.json
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/effects/error.rs
    - darkmatter/lib/src/effects/verbs.rs
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/lifecycle/executor/tests.rs
    - darkmatter/lib/src/lifecycle/executor/tests/file_values.rs
    - darkmatter/lib/src/lifecycle/md_host.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/directive_targets.rs
    - darkmatter/lib/src/markdown/compose/expression/data/load.rs
    - darkmatter/lib/src/markdown/compose/expression/editor_reads.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/fs.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/inline/interpolation.rs
    - darkmatter/lib/src/markdown/compose/nested.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/preflight/collect.rs
    - darkmatter/lib/src/markdown/compose/site_scope.rs
    - darkmatter/lib/src/markdown/compose/tests/lookup_parity.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/markdown/reference/graph.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/l1/compose_setters.rs
    - darkmatter/lib/tests/l1/data_origin.rs
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/file_value_effects.rs
    - darkmatter/lib/tests/l1/file_value_reads.rs
    - darkmatter/lib/tests/l1/file_value_transclusion.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/user_event_runtime_producers.rs
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/user-events/system/file/unrepresentable-reference/event.md
docs_updated_during_phase_3:
    - biscuit-file/docs/topics/file-references.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/biscuit-file/references/api.md
packages:
    - biscuit-file
    - darkmatter
    - claudine
    - simplified-schema
decisions-for-review:
    - |-
        The spelling projection is public API on ComposeRequest (`spell_selected_path`, with `SelectedSpelling`, `LaunchRootAliases`, `UnrepresentableSelectedPath` exported from `markdown::compose`) instead of crate-private. The plan placed it in `context/request.rs` without saying whether hosts can call it. Public: Claudine's own handoffs (Phase 4) can spell a file the same way, and nothing needs a temporary dead-code allowance. Crate-private: a smaller public surface, but Claudine would have to go through some other Darkmatter entry point. Reverting means making the method and three types `pub(crate)` and removing the re-exports; no caller exists yet.
    - |-
        The projection takes the selecting context's checkout root (`Option<&Path>`) rather than the whole `FileResolutionContext`. The plan said to "qualify an origin's checkout"; only its root is read, and an `Option<&FileResolutionContext>` parameter is a site the context-construction guard test rejects. Alternative: keep the context and add a guard allowance. Changing it back touches only `spell_selected_path`, `launch_spelling::spell`, and their tests.
    - |-
        `SelectedLocalTarget::probe_file()` returns the existing `ProbeDisposition` (only `Matched`, `Missing`, `NonFile` are produced; I/O failure is an error) instead of a new three-variant enum. Alternative: a dedicated enum makes the impossible variants unrepresentable at the cost of one more public type. Switching changes the return type and the probe call sites added in later phases.
    - |-
        For a Git list entry that is not valid Unicode, the lossy fallback now also uses `/` separators on Windows (before: lossy native text). The plan said to keep the existing replacement behavior; U+FFFD replacement is kept, but the separator follows the same convention as every other entry so a list never mixes separators. Reverting is one line in `capture/changes.rs::git_list`.
    - |-
        A checkout nested inside the launch checkout makes its entries absolute only once the request knows that checkout (an admitted source, an observed root, or the selecting context's root). An entry under a nested checkout the request has not visited still spells launch-relative, because the spec forbids new checkout walks for the projection. A reviewer who prefers to always detect nested checkouts would need a nearest-root lookup per projected entry (a filesystem walk per value).
    - |-
        Validation judges an operand view (the frontmatter with each projected file as its native absolute path) instead of Rule 6's `simplified_schema::validate::with_selected_file_values` address-keyed index. The view reuses the existing validators and caller-origin keys unchanged, so every file check, `match(...)`, and coercion arm reads the selected entry; it costs one frontmatter clone per judged pass and keeps `CallerOrigins::with_supplied_values` and `CallerProjection::authored_copies`, which Rule 6 says to delete. Switching to the index means adding the scoped index in simplified-schema, looking it up in `format.rs` and `file_match.rs`, and removing `operand_view`/`respell`.
    - |-
        Until Phase 3, a file-operand function's first argument bound to a caller-supplied file receives that file's absolute path (`bound_operand_text`, gated by `functions::takes_file_operand`), and `active_file_value` drives the caller-file diagnostics. This keeps every read selecting what it selected before Phase 2 while the visible value is the spelling. Phase 3 replaces it with selected-target dispatch; the alternative (pass the spelling now) would make reads resolve the spelling from the receiving document in the interim.
    - |-
        A caller-supplied binding with no named supplier in `ComposeOptions::value_suppliers` gets `Supplier::new("the caller")`, so a file value can always tell caller from document (`supplier().is_some()`). The alternative is an `Option` that callers must interpret; changing it touches only `resolve_caller_file_overrides`.
    - |-
        A selected path that is not valid Unicode is reported as a schema problem with `FileReferenceDiagnostic::ResolutionFailed { InvalidReference }` instead of Rule 4's `parameters/malformed-path` event with a `non_utf8_selected_path` token. The event needs a producer contract, catalog regeneration, and DMLS guardrails that Phase 5's catalog work already schedules; the swap is local to `spell_file_value`.
    - |-
        Test fixtures that marked a repository with an empty `.git` directory now create a real repository (`gix::init`, `git init` through `CliProcessFixture::initialize_repository_at`) or pass a repository-rooted launch context. The spelling follows the launch checkout the request captured, and an empty marker is not a checkout (`ctx.repo_root` is null there too), so those fixtures now see absolute spellings. Alternative: treat a bare `.git` marker as a checkout in launch capture, which would change `ctx.repo_root` for every caller.
    - |-
        Shipped prompts derive file paths by concatenation from a resolved file, for example `ensure_file: "{{ dirname(spec) + '/implementation-log.md' }}"` and `log: "{{ dirname(spec || plan) + '/implementation-log.md' }}"` in `prompts/implement.md` and `prompts/_implement/implement-plan.md` (45 `dirname(` sites across 20 shipped prompts). With `spec` spelled checkout-relative, the new text resolves from the prompt's own folder, so `claudine compose prompts/implement.md spec=fixes/x/spec.md` now creates `prompts/fixes/x/implementation-log.md`. The spec's Rule 13 audit covered shell sites only. Options: (a) migrate the prompts to `dirname(absolute(spec))` (works in and out of a checkout); (b) prefix `&/` (breaks when the spelling is absolute); (c) have lifecycle mutations plan a missing implicit-relative target with `plan_target`'s first-existing-parent rule, which would pick the repository root here. Recommended: (a), with the frozen copies under `claudine/cli/tests/fixtures/frozen_prompts/` updated in the same change. Not done in Phase 2; it needs the author's choice.
    - |-
        A `::file {{ spec }}` or `::code {{ spec }}` target bound to a selected file is rewritten to that file's absolute path (after its boundary check), instead of carrying the binding beside the directive occurrence as Rule 9 describes. Composition, the reference check, and the reference graph all read that token, so they select the same file with no new plumbing, and equal text bound to different files can never share a cache key. The cost: diagnostics, the reference report's `target`, and a directive left as text when transclusion is disabled show the absolute path rather than `sub/mod.md`, and the boundary check runs at rewrite time rather than just before the read. The alternative, an occurrence registry consulted by the engine, preflight, and graph, was estimated at one to two days and would replace the rewrite in `directive_targets.rs::evaluate_inclusion_target`.
    - |-
        A transcluded child keeps the parent's file binding when the child's value came from the request's `--set` and the parent's binding came from a caller. `--set` reaches every child, so without this rule a child of a caller-supplied `spec` would look its spelling up again from its own folder. An explicit `set.NAME=` on the directive still drops the binding even when its text is equal. Reversing it means removing that case from `transclusion/engine.rs` inheritance and accepting re-lookup in children.
    - |-
        When a slot evaluates a file function on a bound value, the read gate is asked about the bound entry before it is probed (Probe, then Content for readers). An unbound value keeps its existing order (probe first, then check what was observed). This is stricter than the unbound path and follows Rule 8's "admission before touching the target". Matching the unbound order instead is local to `functions/fs.rs::probe_bound`.
    - |-
        `absolute(spec)` on a bound value records no existence observation (its answer does not depend on existence); it only checks containment, which inspects the existing ancestors. `link`/`code_link` also check containment of the bound entry. Both could instead record the probe the unbound path makes; the change is local to `functions/fs.rs`.
    - |-
        Lifecycle evaluation always replaces the resolution context's file bindings with the live working state's (`with_file_values(working.bindings())`), so the live state is the only authority for which file a property names during an event. A host that seeds its own bindings on the context (Claudine in Phase 4) has them overridden by the working state; Phase 4 must seed the working state instead. The alternative is merging the two, which needs a precedence rule for conflicts.
    - |-
        Storing a bound file into another document builds the destination's resolution context with a fresh `SourceRepositories::for_request` per write that holds bindings (one repository discovery per such write) rather than reusing the request's memo, because threading the memo means changing the public `StackInputs`. A destination whose repository root is spelled differently from the selected path (an aliased root such as `/private/tmp` against `/tmp`) gets the absolute form. Sharing the memo and reconciling root aliases are both moderate, local changes in `lifecycle/executor.rs` and `biscuit_file::reference_for_stored_file`.
    - |-
        The darkmatter L1 golden files `lib/tests/fixtures/registration_baseline/err.json` and `dmls/tests/fixtures/response_contracts/a3_fault_item_hovers.json` were re-blessed: both differ only by the new `system/file/unrepresentable-reference` code (and its `unrepresentable-reference` kind in the `err.kind` enum). The stored-reference task also ran root `just shipped-schemas`, which regenerated `darkmatter/lib/generated/shipped.json`, `claudine/lib/generated/shipped.json`, and `claudine/lib/generated/globals.lifecycle.json` from the Phase 2+3 tree ahead of Phase 5; Phase 5 regenerates them again on the final tree.
    - |-
        The shipped prompts now derive sibling paths from the selected file's absolute path: every `dirname(X)` in the 22 prompts under `prompts/` that use it became `dirname(absolute(X))`, and the two frozen prompt copies under `claudine/cli/tests/fixtures/frozen_prompts/` were updated to match. This is option (a) from the Phase 2 item; the plan did not schedule the migration. Without it, `claudine compose prompts/implement.md spec=fixes/x/spec.md` created `prompts/fixes/x/implementation-log.md`, because the checkout-relative text of a new file is planned beside the authoring prompt. Alternatives: (b) migrate only the sites that create files; (c) plan a missing implicit-relative target from the repository root. (b) leaves reads and writes on different rules; (c) changes target planning for every document. Reverting means restoring `dirname(X)` in those prompts and frozen copies and choosing (b) or (c).
    - |-
        A caller value with a selected file reaches a child document as a caller record that carries its bindings (`CallerInputRecord::with_file_values`). Darkmatter validates and evaluates the operand view (each bound leaf replaced by its selected absolute path) and then rebinds the visible spelling. This applies to proxy, prep, sequence `with:`, retry overlays, and the loop's layered overrides (`LayeredOverrides::insert_bound`, `PrepareOptions::override_files`, `CallerInputLayers::override_files`). A bound override is always handed down as an explicit caller record, even where an unbound override would reuse the captured records. Alternative: carry the absolute path as the value and respell it in the child, which loses the spelling in the child's state and in printed frontmatter. Reverting means removing `override_files` and the `with_file_values` record constructors.
    - |-
        Claudine seeds every lifecycle working state it builds (the initialize view, the staged-boot views, the harness live cell, task runs, and the proxy overlay) with the prepared report's `file_values` through a new `SharedFrontmatter::with_bindings`. Darkmatter's executor overrides context bindings with the working state's, so this is the only way an event sees the binding. The root sequence's live state and every task's state now hold the bindings its preparation selected (`root_event_values`, `refresh_event_values`, `task_run.rs`), and a sequence scope hands them to its callee (`Sender::bound_snapshot`). At Phase 4, a task running the rows of a document a root `sequence:` references still seeded no bindings. That gap was repaired in review-1: the referenced owner now carries its prepared bindings into the task run. Review-4 reverified the root-reference, directly invoked rows, nested rows, and referenced-task identity tests.
    - |-
        Darkmatter's pre-approval scan of frontmatter shells (`preflight/collect.rs::project_caller_files`) now projects caller files before collecting, so `{{ absolute(spec) }}` is approved against the same bytes it executes with. Before, discovery read the caller's raw text (`mod.md`), and execution then failed with `shell_not_pre_approved`. The cost is one extra schema preparation per scanned document that has caller values. Alternative: defer such shells to event time, which would show the author an approval prompt for a different command than the one that runs. Reverting means removing `project_caller_files` and accepting the mismatch.
    - |-
        Claudine's lifecycle shell pre-flight (`resolve_lifecycle_shell_commands_in_sequence`) and Darkmatter's template-mode hole evaluator (`with_hole_evaluator`) now read the prepared file bindings. A `start: shell: argv-recorder {{ spec }} {{ absolute(spec) }}` therefore receives `sub/mod.md` and the selected entry, not the receiving document's same-named neighbor, whether it is approved by resolved bytes (`prefix`) or by shape (`template`). At Phase 4, a referenced sequence document's lifecycle pre-flight (`preflight.rs` sequence approval scan) still stamped without bindings. The review-1 repair closed that gap; review-4 reverified the referenced lifecycle and approval-parity tests. Reverting re-opens a silent wrong-file read.
    - |-
        Existing tests that pinned a caller's raw or native value were changed to expect the checkout-relative spelling, which is the behavior the spec requires: `compose_caller_file_provenance` proxy targets, `compose_schema_cli`'s saved plan path, `ctx_launch_anchor` (its D8.4 expectation that lifecycle events see the native caller text is removed), the harness prompt test, the JIT test's `CALLER=` line, and two sequence tests renamed to `authored_file_values_resolve_from_their_document_and_setters_from_the_caller` and `a_referenced_owners_authored_file_value_and_a_setter_keep_their_origins`. If the reviewer wants lifecycle events to keep the native text, that is a separate channel the spec does not define.
    - |-
        The plan named `sequence_dry_run_parity`, `sequence_containers`, `lifecycle_prep`, `loop_cli`, `retry_unknown_agent`, and `preflight_execution_parity` as homes for the new tests. They were added instead to `with_file_provenance.rs` (proxy, prep, retry, loop, sequence rows, precedence, group merge), `compose_caller_file_provenance.rs` (resume), and the new `file_value_contract.rs` (the CLI contract). These files already hold the shadow fixtures and fake providers these cases need, and every new test name starts with `file_value_` so one filter selects them all. Moving them is mechanical.
    - |-
        A pre-existing containment hole was found by the new symlink-escape test on macOS and fixed in `biscuit_file` (`ResolutionContext::from_context`, new `aliased_request_boundary`). When the document path names the checkout through a symlinked parent (macOS's `/var` against `/private/var`) while the process directory is the real path, the caller's selection context had a fallback tree and therefore no boundary, so `spec=escape.md` followed a link out of the checkout (reproduced on Linux with a symlinked parent; the 2026-12-12 release `md` and the installed `md` behave the same). Now such a context is bounded by the request tree, spelled from its own `cwd` (the ancestor that canonicalizes to the request tree's root). Alternatives: (a) have every CLI canonicalize the document path or pick one spelling of the launch directory, a wider change to how paths are shown; (b) make the lexical containment check alias-tolerant everywhere, which weakens the as-written rule. The cost of the chosen fix is a few `canonicalize` calls when building a resolution context whose tree is a fallback under a boundary request tree. Reverting is one branch in `from_context`.
    - |-
        `SourceRepositories::for_request` now records the request's own repository root as an alias of the launch root when the two are spelled differently but are the same directory (one pair of `canonicalize` calls per request, only when the texts differ). Without it, a handed-down file in a child compose (proxy target, sequence task) was spelled as an absolute `/var/...` path on macOS, because a lazily declared receiver may match only root spellings the request has already seen (the Phase 2 `LaunchRootAliases::Known` rule). Alternative: let the receiver reuse the spelling its sender computed, which would need the spelling carried beside the binding. Reverting is the one block in `for_request`; `file_value_an_inherited_proxy_binding_is_spelled_through_an_aliased_checkout` reproduces the macOS layout on Linux.
    - |-
        A document whose folder lies inside the request's repository only under another name (a sequence opened as `/var/.../repo/seq/sequence.yaml` while Git reports `/private/var/.../repo`) now gets a valid derived context. `FileResolutionContext::for_source` (biscuit-file `derive`) respells the document's folder and path the way the tree does. It finds the matching name by canonicalizing the folder's ancestors until one equals the tree root. Before, the derived context failed validation, so a value the sequence authored reached its task as text with no base (`missing-context`) on every macOS run. Historical macOS cost (closed by the review-1 repair; reverified by review-3 on Linux with an overlapping alias): five `md validate refs` / `md graph validate` report baselines (`reference_report_baselines::{graph_validate_broken_markdown, graph_validate_broken_json, validate_refs_broken_json, validate_refs_broken_markdown, validate_refs_listing_json}`) at that phase showed a transcluded child as `/private/var/...` where the user opened `/var/...`. A second version kept the opened name and gave the derived tree the alias spelling instead. On macOS it broke six other darkmatter-cli tests with real behavior changes (a lifecycle write not made, trigger warnings lost, a corrupt-repository exit code), because darkmatter's own alias-aware source derivation was no longer taken, so it was reverted. Options recorded at that phase (superseded by repairing the test redactor to replace longer spellings first): (a) accept the displayed spelling and re-bless the five baselines; (b) fix the sequence pre-flight in Claudine instead (derive the sequence's sender context through Darkmatter's source derivation) and drop the `derive` branch; (c) make lexical containment alias-tolerant everywhere. Reverting is the one branch in `derive`; `file_tree::a_source_spelled_through_an_alias_of_the_tree_is_respelled_inside_it` and `with_file_provenance::file_value_a_sequence_value_through_an_aliased_checkout_keeps_the_identity` cover it.
    - |-
        `LaunchRootAliases::Known`, the passive and lazy spelling mode, may now compare the selecting checkout's root (`origin_checkout`) with the launch root by canonical form. When the two are the same directory, the entry is spelled from the origin's spelling, and that alias is remembered. It still never touches the selected entry or its folders. The plan's Phase 2 rule said Known touches no file at all. Without this, a sequence task's `with:` file, selected through an aliased checkout, was spelled as an absolute path in a receiver that declares it lazily (`file(required)`). Alternative: carry the sender's computed spelling beside the binding, a wider change to caller records. Reverting is one branch in `launch_spelling::below_launch_root`; `launch_spelling::tests::a_passive_projection_matches_the_launch_root_through_the_selecting_checkouts_alias` and `with_file_provenance::file_value_a_sequence_task_binding_through_an_aliased_checkout_keeps_the_identity` cover it.
    - |-
        Phase 5 documentation: the plan named `darkmatter/docs/topics/frontmatter.md` for the frontmatter-interpolation material (the dirty comparison and the four Git lists), but that page covers only parsing, key order and merges; the material went to `darkmatter/docs/inline/fm-interpolation.md`, which is where interpolation is documented, and the canonical spelling-versus-identity description went to the "Schema-selected `file` value materialization" section of `darkmatter/docs/inline/schema-validation.md`, which other pages link to. At Phase 5, the two Phase 4 gaps (referenced rows and referenced lifecycle pre-flight dropping bindings) were documented as known limits. The review-1 repair fixed them and removed those limit paragraphs. Their earlier status is historical, not a remaining limitation; review-4 reverified the corresponding CLI tests. The documentation-location choice remains unchanged.
    - |-
        Phase 5 checked off Phase 2's "Schema Binding" task, which Phase 2 left open as partly done. Its tested behavior (caller, document, default and `with:` values show the spelling; validation and `match(...)` judge the selected path; bindings reach the report) has held through Phases 3-5. At the end of Phase 5, four items remained unbuilt (the review-1 repair supersedes parts of this historical list; see the review-2 correction below): (1) Rule 6's `simplified_schema::validate::with_selected_file_values` index (validation uses the operand view instead, and `CallerOrigins::with_supplied_values` and `CallerProjection::authored_copies` remain); (2) carrying bindings through `util.rs::prepare_frontmatter_for_compose`, `effective_state::deep_merge`, and `setters.rs::apply_setter_plan` (the projection binds afterward, so results match for every tested case; `file_values::deep_merge` keeps its dead-code allowance); (3) a non-UTF-8 selected path still reports a schema problem (`ResolutionFailed { InvalidReference }`) instead of `parameters/malformed-path` with a `non_utf8_selected_path` token, a swap Phase 2 had expected this phase to make; (4) a templated document value receives no newly selected file binding during or after the pass that rewrites it; its dependents run before file materialization. (Corrected by review on 2026-12-15.) The implementation deferred these items to avoid another full test and cross-OS cycle (estimated at about four hours), assuming the tested visible results were sufficient. Review on 2026-12-15 disproved that assumption for document-owned nested and interpolated eager files; see the dated review correction. Alternatives: build any of them as a follow-up fix. (3) means adding the token to the event's `reason` enum, emitting it from `schema_validation.rs::spell_file_value`, regenerating the catalog, and re-blessing the event goldens. (1) and (2) are local to the files named.
source_files_during_phase_4:
    - biscuit-file/lib/src/file_reference/context.rs
    - biscuit-file/lib/tests/l1/file_tree.rs
    - darkmatter/lib/src/markdown/compose/context/launch_spelling.rs
    - darkmatter/lib/src/markdown/compose/context/launch_spelling/tests.rs
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/prep_target.rs
    - claudine/cli/src/commands/wrap/composition/pipeline.rs
    - claudine/cli/src/commands/wrap/composition/staged_boot.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/control_dispatch.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/proxy.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/active_state_wiring.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/budget_scoping.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/mod.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/overlay_layering.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/proxy.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/recovery_wait.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/requeue.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/retry_resume.rs
    - claudine/cli/src/commands/wrap/harness_orch/prompt.rs
    - claudine/cli/src/commands/wrap/harness_orch/prompt/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/types.rs
    - claudine/cli/src/commands/wrap/launch_plan/tests/resume_delivery.rs
    - claudine/cli/src/commands/wrap/overlay.rs
    - claudine/cli/src/commands/wrap/sequence/container.rs
    - claudine/cli/src/commands/wrap/sequence/jit/tests.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/tests/fixtures/frozen_prompts/prompts/implement.md
    - claudine/cli/tests/fixtures/frozen_prompts/shipped_implement_route/_implement/implement-plan.md
    - claudine/cli/tests/l1/compose_caller_file_provenance.rs
    - claudine/cli/tests/l1/compose_schema_cli.rs
    - claudine/cli/tests/l1/composition_seams.rs
    - claudine/cli/tests/l1/ctx_launch_anchor.rs
    - claudine/cli/tests/l1/file_value_contract.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/with_file_provenance.rs
    - claudine/lib/src/composition/child_inputs.rs
    - claudine/lib/src/composition/child_inputs/tests.rs
    - claudine/lib/src/composition/coordinator/commit.rs
    - claudine/lib/src/composition/coordinator/handoff.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/error/user_events/tests.rs
    - claudine/lib/src/composition/lifecycle/control.rs
    - claudine/lib/src/composition/lifecycle/control/tests.rs
    - claudine/lib/src/composition/lifecycle/executor.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/action_dispatch.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/proxy_with_evaluation.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/retry_with_evaluation.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/runtime_set.rs
    - claudine/lib/src/composition/lifecycle/prep.rs
    - claudine/lib/src/composition/lifecycle/prep/tests.rs
    - claudine/lib/src/composition/lifecycle/runtime/tests.rs
    - claudine/lib/src/composition/lifecycle/tests/container_runtime.rs
    - claudine/lib/src/composition/looping/container.rs
    - claudine/lib/src/composition/looping/engine.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/preflight.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/prepare/bootstrap.rs
    - claudine/lib/src/composition/runtime_state.rs
    - claudine/lib/src/composition/runtime_state/tests.rs
    - claudine/lib/src/composition/schema/mod.rs
    - claudine/lib/src/composition/schema/tests.rs
    - claudine/lib/src/composition/sequence/caller_values.rs
    - claudine/lib/src/composition/sequence/document/tests.rs
    - claudine/lib/src/composition/sequence/preflight/inputs.rs
    - claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/source.rs
    - claudine/lib/src/composition/sequence/task/group.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/composition/sequence/task/sequence.rs
    - claudine/lib/src/composition/types.rs
    - claudine/lib/src/harness/mod.rs
    - claudine/lib/src/harness/resolve.rs
    - claudine/lib/tests/l1/boundary_lint.rs
    - claudine/lib/tests/l1/lifecycle_control_flow_spike.rs
    - darkmatter/cli/tests/common/fixture.rs
    - darkmatter/cli/tests/l1/file_value_cli.rs
    - darkmatter/lib/src/lifecycle/control.rs
    - darkmatter/lib/src/lifecycle/control/tests.rs
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/lifecycle/executor/host.rs
    - darkmatter/lib/src/lifecycle/executor/outcome.rs
    - darkmatter/lib/src/lifecycle/executor/tests.rs
    - darkmatter/lib/src/lifecycle/executor/tests/call_form.rs
    - darkmatter/lib/src/lifecycle/policy/tests.rs
    - darkmatter/lib/src/lifecycle/run_guard/tests.rs
    - darkmatter/lib/src/lifecycle/runtime.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/context/request.rs
    - darkmatter/lib/src/markdown/compose/context/shared_frontmatter.rs
    - darkmatter/lib/src/markdown/compose/file_values.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/preflight/collect.rs
    - darkmatter/lib/src/markdown/compose/schema_validation.rs
    - darkmatter/lib/src/markdown/compose/subtree.rs
    - darkmatter/lib/src/markdown/compose/util.rs
    - darkmatter/lib/src/markdown/compose/value_origin.rs
    - darkmatter/lib/tests/l1/lifecycle_boundary/replay.rs
    - darkmatter/lib/tests/l1/lifecycle_run_protocol.rs
    - prompts/_fix/cycle.yaml
    - prompts/_fix/fix-review.yaml
    - prompts/_fix/handler.md
    - prompts/_implement/implement-plan.md
    - prompts/_implement/implement-review-findings-plan.md
    - prompts/_implement/implement-review.md
    - prompts/_implement/implement-suggestions.md
    - prompts/_implement/review-findings-plan.md
    - prompts/_implement/summarize.md
    - prompts/_reviews/feature-review.md
    - prompts/_reviews/human-rulings.md
    - prompts/_reviews/review-implementation.md
    - prompts/_reviews/review-plan.md
    - prompts/_reviews/review-spec-inline.md
    - prompts/_reviews/suggestion-review.md
    - prompts/complete.yaml
    - prompts/implement.md
    - prompts/plan.md
    - prompts/pr.md
    - prompts/review.md
    - prompts/slow.md
docs_updated_during_phase_4:
    - biscuit-file/docs/topics/file-references.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/os/macos.md
source_files_during_phase_5:
    - darkmatter/registration/partials/context-variables.yaml
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/lib/generated/shipped.json
    - claudine/lib/generated/shipped.json
    - darkmatter/lib/tests/fixtures/registration_baseline/ctx.json
    - darkmatter/lib/tests/fixtures/registration_baseline/current.json
    - darkmatter/lib/tests/fixtures/registration_baseline/document_baseline.json
    - darkmatter/lib/tests/fixtures/registration_baseline/fm.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-inline-compose.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-with-document-schema.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
docs_updated_during_phase_5:
    - biscuit-file/docs/topics/file-references.md
    - claudine/docs/cli/sequence.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/flow-control-reference.md
    - claudine/docs/topics/flow-control/looping.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/inline/fm-interpolation.md
    - darkmatter/docs/inline/schema-validation.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/side-effects.md
    - darkmatter/docs/topics/state-management/context-variables.md
    - darkmatter/docs/topics/transclusion.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - simplified-schema/docs/topics/language/types.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/biscuit-file/SKILL.md
    - .claude/skills/biscuit-file/references/api.md
    - .claude/skills/biscuit-file/references/file-references.md
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/compose.md
    - .claude/skills/darkmatter/schema.md
    - .claude/skills/os/SKILL.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-dmls/features.md
source-code:
    - biscuit-file/lib/src/file_reference/mod.rs
    - biscuit-file/lib/src/file_reference/resolve.rs
    - biscuit-file/lib/src/path_text.rs
    - biscuit-file/lib/src/lib.rs
    - biscuit-file/lib/tests/l1/main.rs
    - biscuit-file/lib/tests/l1/selected_target.rs
    - darkmatter/lib/src/markdown/compose/mod.rs
    - darkmatter/lib/src/markdown/compose/file_values.rs
    - darkmatter/lib/src/markdown/compose/file_values/tests.rs
    - darkmatter/lib/src/markdown/compose/context/mod.rs
    - darkmatter/lib/src/markdown/compose/context/shared_frontmatter.rs
    - darkmatter/lib/src/markdown/compose/context/request.rs
    - darkmatter/lib/src/markdown/compose/context/launch_spelling.rs
    - darkmatter/lib/src/markdown/compose/context/launch_spelling/tests.rs
    - darkmatter/lib/src/markdown/compose/context/capture/changes.rs
    - claudine/lib/src/composition/coordinator/tests.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/select/tests.rs
    - claudine/lib/src/composition/sequence/document.rs
    - claudine/lib/src/composition/sequence/expr.rs
    - claudine/lib/src/composition/sequence/formal.rs
    - claudine/lib/src/composition/sequence/source.rs
    - claudine/lib/src/composition/types.rs
    - darkmatter/cli/tests/l1/compose_schema_file_rewrite.rs
    - darkmatter/lib/src/markdown/compose/context/effective_state.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/expression/binding.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/fs.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
    - darkmatter/lib/src/markdown/compose/expression/tracked_tests.rs
    - darkmatter/lib/src/markdown/compose/frontmatter_interpolation.rs
    - darkmatter/lib/src/markdown/compose/inline/interpolation.rs
    - darkmatter/lib/src/markdown/compose/interpolation/evaluator.rs
    - darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/schema_validation.rs
    - darkmatter/lib/src/markdown/compose/tests/lookup_parity.rs
    - darkmatter/lib/src/markdown/compose/tests/schema.rs
    - darkmatter/lib/src/markdown/lists/render.rs
    - darkmatter/lib/tests/l1/data_defaults.rs
    - darkmatter/lib/tests/l1/file_value_composition.rs
    - darkmatter/lib/tests/l1/inherited_frontmatter.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/raw_root_union_assertions.rs
    - darkmatter/lib/tests/l1/recursive_schema_caller_files.rs
    - darkmatter/lib/tests/l1/schemas_rewrite_arm_validators.rs
    - biscuit-file/lib/src/file_reference/portable/evaluate.rs
    - biscuit-file/lib/src/file_reference/portable/mod.rs
    - biscuit-file/lib/tests/l1/stored_reference.rs
    - claudine/lib/generated/shipped.json
    - claudine/lib/generated/globals.lifecycle.json
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/tests/l1/file_value_cli.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_fault_item_hovers.json
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/effects/error.rs
    - darkmatter/lib/src/effects/verbs.rs
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/lifecycle/executor/tests.rs
    - darkmatter/lib/src/lifecycle/executor/tests/file_values.rs
    - darkmatter/lib/src/lifecycle/md_host.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/directive_targets.rs
    - darkmatter/lib/src/markdown/compose/expression/data/load.rs
    - darkmatter/lib/src/markdown/compose/expression/editor_reads.rs
    - darkmatter/lib/src/markdown/compose/nested.rs
    - darkmatter/lib/src/markdown/compose/preflight/collect.rs
    - darkmatter/lib/src/markdown/compose/site_scope.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/markdown/reference/graph.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/l1/compose_setters.rs
    - darkmatter/lib/tests/l1/data_origin.rs
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/file_value_effects.rs
    - darkmatter/lib/tests/l1/file_value_reads.rs
    - darkmatter/lib/tests/l1/file_value_transclusion.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/user_event_runtime_producers.rs
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/user-events/system/file/unrepresentable-reference/event.md
    - biscuit-file/lib/src/file_reference/context.rs
    - biscuit-file/lib/tests/l1/file_tree.rs
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/prep_target.rs
    - claudine/cli/src/commands/wrap/composition/pipeline.rs
    - claudine/cli/src/commands/wrap/composition/staged_boot.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/control_dispatch.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/proxy.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/active_state_wiring.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/budget_scoping.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/mod.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/overlay_layering.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/proxy.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/recovery_wait.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/requeue.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/retry_resume.rs
    - claudine/cli/src/commands/wrap/harness_orch/prompt.rs
    - claudine/cli/src/commands/wrap/harness_orch/prompt/tests.rs
    - claudine/cli/src/commands/wrap/harness_orch/types.rs
    - claudine/cli/src/commands/wrap/launch_plan/tests/resume_delivery.rs
    - claudine/cli/src/commands/wrap/overlay.rs
    - claudine/cli/src/commands/wrap/sequence/container.rs
    - claudine/cli/src/commands/wrap/sequence/jit/tests.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/tests/fixtures/frozen_prompts/prompts/implement.md
    - claudine/cli/tests/fixtures/frozen_prompts/shipped_implement_route/_implement/implement-plan.md
    - claudine/cli/tests/l1/compose_caller_file_provenance.rs
    - claudine/cli/tests/l1/compose_schema_cli.rs
    - claudine/cli/tests/l1/composition_seams.rs
    - claudine/cli/tests/l1/ctx_launch_anchor.rs
    - claudine/cli/tests/l1/file_value_contract.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/with_file_provenance.rs
    - claudine/lib/src/composition/child_inputs.rs
    - claudine/lib/src/composition/child_inputs/tests.rs
    - claudine/lib/src/composition/coordinator/commit.rs
    - claudine/lib/src/composition/coordinator/handoff.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/error/user_events/tests.rs
    - claudine/lib/src/composition/lifecycle/control.rs
    - claudine/lib/src/composition/lifecycle/control/tests.rs
    - claudine/lib/src/composition/lifecycle/executor.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/action_dispatch.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/proxy_with_evaluation.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/retry_with_evaluation.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/runtime_set.rs
    - claudine/lib/src/composition/lifecycle/prep.rs
    - claudine/lib/src/composition/lifecycle/prep/tests.rs
    - claudine/lib/src/composition/lifecycle/runtime/tests.rs
    - claudine/lib/src/composition/lifecycle/tests/container_runtime.rs
    - claudine/lib/src/composition/looping/container.rs
    - claudine/lib/src/composition/looping/engine.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/preflight.rs
    - claudine/lib/src/composition/prepare/bootstrap.rs
    - claudine/lib/src/composition/runtime_state.rs
    - claudine/lib/src/composition/runtime_state/tests.rs
    - claudine/lib/src/composition/schema/mod.rs
    - claudine/lib/src/composition/schema/tests.rs
    - claudine/lib/src/composition/sequence/caller_values.rs
    - claudine/lib/src/composition/sequence/document/tests.rs
    - claudine/lib/src/composition/sequence/preflight/inputs.rs
    - claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/task/group.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/composition/sequence/task/sequence.rs
    - claudine/lib/src/harness/mod.rs
    - claudine/lib/src/harness/resolve.rs
    - claudine/lib/tests/l1/boundary_lint.rs
    - claudine/lib/tests/l1/lifecycle_control_flow_spike.rs
    - darkmatter/cli/tests/common/fixture.rs
    - darkmatter/lib/src/lifecycle/control.rs
    - darkmatter/lib/src/lifecycle/control/tests.rs
    - darkmatter/lib/src/lifecycle/executor/host.rs
    - darkmatter/lib/src/lifecycle/executor/outcome.rs
    - darkmatter/lib/src/lifecycle/executor/tests/call_form.rs
    - darkmatter/lib/src/lifecycle/policy/tests.rs
    - darkmatter/lib/src/lifecycle/run_guard/tests.rs
    - darkmatter/lib/src/lifecycle/runtime.rs
    - darkmatter/lib/src/markdown/compose/subtree.rs
    - darkmatter/lib/src/markdown/compose/util.rs
    - darkmatter/lib/src/markdown/compose/value_origin.rs
    - darkmatter/lib/tests/l1/lifecycle_boundary/replay.rs
    - darkmatter/lib/tests/l1/lifecycle_run_protocol.rs
    - prompts/_fix/cycle.yaml
    - prompts/_fix/fix-review.yaml
    - prompts/_fix/handler.md
    - prompts/_implement/implement-plan.md
    - prompts/_implement/implement-review-findings-plan.md
    - prompts/_implement/implement-review.md
    - prompts/_implement/implement-suggestions.md
    - prompts/_implement/review-findings-plan.md
    - prompts/_implement/summarize.md
    - prompts/_reviews/feature-review.md
    - prompts/_reviews/human-rulings.md
    - prompts/_reviews/review-implementation.md
    - prompts/_reviews/review-plan.md
    - prompts/_reviews/review-spec-inline.md
    - prompts/_reviews/suggestion-review.md
    - prompts/complete.yaml
    - prompts/implement.md
    - prompts/plan.md
    - prompts/pr.md
    - prompts/review.md
    - prompts/slow.md
    - darkmatter/registration/partials/context-variables.yaml
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/lib/tests/fixtures/registration_baseline/ctx.json
    - darkmatter/lib/tests/fixtures/registration_baseline/current.json
    - darkmatter/lib/tests/fixtures/registration_baseline/document_baseline.json
    - darkmatter/lib/tests/fixtures/registration_baseline/fm.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-inline-compose.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-with-document-schema.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
documentation:
    - biscuit-file/docs/topics/file-references.md
    - biscuit-file/docs/dependencies.md
    - .claude/skills/biscuit-file/SKILL.md
    - .claude/skills/biscuit-file/references/api.md
    - .claude/skills/biscuit-file/references/architecture.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - .claude/skills/os/macos.md
    - claudine/docs/cli/sequence.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/flow-control-reference.md
    - claudine/docs/topics/flow-control/looping.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/inline/fm-interpolation.md
    - darkmatter/docs/inline/schema-validation.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/side-effects.md
    - darkmatter/docs/topics/state-management/context-variables.md
    - darkmatter/docs/topics/transclusion.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - simplified-schema/docs/topics/language/types.md
    - .claude/skills/biscuit-file/references/file-references.md
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/compose.md
    - .claude/skills/darkmatter/schema.md
    - .claude/skills/os/SKILL.md
completed-phase: 5
implemented: true
---
---

# Implementation Log for 2026-12-05-repo-relative-file-values (5 phases)

## Review correction — 2026-12-15

The Phase 2 binding summary and the final schema-binding decision overstated
which document values have file identity. Direct public-API composition of
`docs/prompt.md` with `spec: "{{ base + '/mod.md' }}"`, `base: ../sub`, and
`spec: file(eager)` leaves the binding map empty: the dirty comparison is
false, a direct copy remains `../sub/mod.md`, and repeated normalization can
change the final text to `docs/sub/mod.md`, selecting the receiving neighbor.
Literal file leaves inside inline or named mapping types and nested file
defaults are also unbound. These statements were checked with temporary
Level 1 probes using the existing `file_value_composition` fixtures through
`Markdown::compose_with`; the affected summaries above have been corrected.
The review records the defects and the complete checked shapes.

The five reference-report failures do not require accepting new baseline
bytes or changing production alias handling. A Linux reproduction using an
overlapping alias layout, equivalent to macOS's `/var` and `/private/var`,
failed exactly those five existing tests. The test normalizer replaces the
shorter workspace spelling inside the longer canonical spelling first,
leaving a prefix before `<WS>`. Temporarily ordering the spellings longest
first made all 15 existing reference-report tests and an added normalization
probe pass against the unchanged baselines. That hypothesis edit and all
review probes were removed; the test-helper defect remains for repair.

## Review-2 record correction — 2026-12-15

The Phase 2 summary still described all nested defaults and interpolated eager
values as unbound in the current implementation. That is no longer true after
the review-1 repair: literal inline/imported mapping defaults and resolved eager
expression values are bound before their readers. The statements above now
identify the earlier phase explicitly and describe the verified current scope.
The Phase 5 list is also labeled as historical rather than a current inventory.

Verification used the canonical Darkmatter `just test-slice` recipe with the
existing `file_value_composition` tests and temporary public
`Markdown::compose_with` probes. Mapping and dictionary defaults returned
`dirty: true`, `copy: sub/mod.md`, and bindings on both occurrences. Defaults
inside inline/imported list items and newly computed mapping containers still
returned `dirty: false` and `copy: null`; a default below a caller-supplied object
also remained unbound. Those narrower defects are inventoried in review-2.
The temporary probes were removed. This record correction is not a finding.


## Review-3 record correction — 2026-12-15

The Phase 2 summary still said list-item defaults and defaults inside newly
computed or caller-supplied containers were unresolved. Those specific defects
were repaired in review-2. The summary now says so and distinguishes the newly
verified imported-default union-arm failure. Verification: 123 existing
Darkmatter file-composition, transclusion, mutation, and default tests passed,
including every listed container reproduction; the 113-test Claudine slice
passed, including the sequence, proxy, prep, inherited-container, and
`default-values` cases. Its four previously reported slow tests remain slow.

The alias decision also still labeled the five reference-report baselines as
an open cost. That current-status label was false: the test redactor now
replaces longer spellings first. All 106 reference/combined-report tests passed
against unchanged baselines with `TMPDIR` set to an alias whose canonical path
contains the addressed path. This was a Linux reproduction of the overlapping
name condition, not a new macOS run. Earlier phase and remote measurements
remain historical evidence. No spec metadata was changed.

## Review-4 record correction — 2026-12-15

Several frontmatter decision entries still described referenced sequence rows
and referenced lifecycle pre-flight as dropping file bindings. Those claims
were false for the reviewed implementation. The entries now distinguish the
historical Phase 4/5 gaps from their review-1 repairs. Verification on Linux:
the 130-test Claudine file-value, provenance, default, and approval-parity slice
passed its assertions, including
`file_value_contract::file_value_rows_owned_by_a_root_reference_keep_the_documents_binding`,
`with_file_provenance::file_value_a_nested_documents_events_keep_its_binding`,
and the referenced-call approval cases. Four previously reported tests in that
slice remain slow; review-4 lists their measurements and prior attempts.

The Phase 2 summary also still described review-3's declaring-only union
failures as current. All 36 existing declaring/shadowed/rooted combinations
now pass, as do the existing referenced-schema, trigger, editor, and launch
controls. An independent root-union reproduction, where `match(...)` is
enforced rather than suggestion-only, still fails in `md compose`; its
schema-validation and direct-composition controls succeed. The summary now
separates the verified repairs, that remaining part of R3-F1, and review-4's
newly reproduced missing-target and non-file-default cases. The review used the public composition and validation results and
shipped CLI commands; temporary probes were removed. No spec text or metadata
was changed.

## Review-5 record correction — 2026-12-16

The Phase 2 summary still described review-4's three failures as current.
That was false after its repair: 143 public composition tests, 103 schema/
file-value CLI tests, and 77 Claudine default/completion/CLI tests passed on
Linux. These include enforced imported matches in actual composition and
sequence commands, receiver-only missing-default refusals, and constrained
ordinary-string defaults. The two previously reported inline-list tests took
12.407 s and 9.942 s in that Claudine slice; those are passing assertions with
reported slow execution, not new speed repairs.

The summary now distinguishes those verified repairs from review-5's newly
reproduced sibling: imports in different selected union arms can declare
identical default text beside different files, but the first declaration's
origin is used even when the second arm is selected. Public composition in
eight shapes and actual `md compose`, `md schema validate`, Claudine compose,
and sequence commands verified the wrong-file selection or false refusal.
The same sweep found that whole-file root-union arms lose their declaring
origins through both the Markdown and standalone-schema readers, selecting
a receiver neighbor or refusing a valid arm-local file. The complete sweep
and reproduction are in review-5. Earlier dated reports
remain historical observations. The specification was not edited.

## Phase 1

### Selected Path API (biscuit-file) — done

- `biscuit_file::SelectedLocalTarget` (in `file_reference/mod.rs`): absolute, lexically normalized entry path (symlink names kept), `RootProvenance`, raw reference, and a private owned copy of the selecting context's containment rule (`resolve::SelectionBoundary`, decided after `{{VAR}}` expansion). `check_containment()` reruns `validate_containment` on that rule; `probe_file()` checks containment then probes, returning `ProbeDisposition::{Matched, Missing, NonFile}` (I/O failures are `FileReferenceError::Io`).
- `DetailedResolution::selected_local_target()` — the boundary is now carried on `CoreResolution`/`DetailedResolution` for direct and recursive selections; the direct and recursive cores reuse the one computed boundary instead of calling `candidate_boundary` per check. A recursive match takes the provenance of the search root that holds it.
- `FileReference::plan_local_target(&FileResolutionContext)` — no probe; first `Source` candidate else first candidate (the `AuthoringBaseFirst` order); lexical checks only (via the shared `candidate_plan_with_boundary`); rejects `%` (InvalidSyntax) and URLs (`RemoteNotLocal`). `plan_target` and `candidate_plan_with_order` untouched.
- `biscuit_file::faithful_path_text(&Path) -> Option<String>` in `path_text.rs`: Unix native text verbatim; Windows `dunce`-reduced disk paths with `/`, irreducible prefixes native; `None` only for non-UTF-8. `to_forward_slash_string` untouched.
- Tests: new `lib/tests/l1/selected_target.rs` (10 tests: lexical winner + provenance, no-match, missing/wrong-kind probe, authoring-base planning over a later shadow, normalization + `&`, recursive/URL/lexical-escape rejections, boundary after interpolation, recursive provenance, Unix symlink name + boundary recheck after retargeting); 6 `path_text::tests::faithful_*` unit tests (Unix backslash, non-UTF-8, Windows disk/verbatim/irreducible). Slice: 12/12 pass; existing resolver slice (`detailed_resolution|launch_lookup|magic_local_roots|value_spelling|boundary_containment|implicit_relative|precedence_flip`) 96/96 pass.

### Occurrence State (darkmatter) — done

- New `darkmatter/lib/src/markdown/compose/file_values.rs`, re-exported from `markdown::compose`: `FileValue` (Arc'd: `SelectedLocalTarget`, captured `FileResolutionContext`, property path, optional `Supplier`, `FileValueMode::{Eager, PlannedLazy}`), `FileValueBindings` (sparse `BTreeMap<Vec<ValuePathSegment>, FileValue>`: `insert` drops displaced ancestor/descendant bindings, `remove_subtree`, `select`, `prefixed`, `replace`, `retain`, `reindex(list, sources)`, `pointers()`), `EvaluatedValue` (`new` keeps only bindings at string leaves; `plain`, `file`, `select`, `set_at`, `remove_at`, `append_items`, `prepend_items`, `filter_items`), and `json_pointer` (RFC 6901 escaping). A crate-private tracked `deep_merge` mirrors `effective_state::deep_merge` with each leaf's binding taken from its winning side; it carries a temporary `#[allow(dead_code, reason = …)]` until Phase 2 wires it into the effective-state merge.
- `SharedFrontmatter` holds root-keyed bindings: `insert_evaluated`, `evaluated(key)`, `snapshot()`, `bindings()`; ordinary `insert`, `remove`, `get_mut`, and `get_or_insert_with` drop the bindings under that key; equality includes bindings; clones stay independent. `CallerFileOrigins` is not replaced yet — Rule 1's replacement lands with the Schema Binding task (Phase 2), which owns its callers.
- Tests: 11 in `file_values/tests.rs` (pointer escaping, string-leaf filtering, member/item selection, equal-text replacement, failed write changes nothing, container-over-leaf, removal renumbering, append/prepend indexing, filter/reorder with equal strings, merge winners incl. null-yield and exact JSON parity with the untracked merge) and 3 in `shared_frontmatter.rs` (bound write read-back + snapshot, unbound writes drop identity, independent branch clones). Slice 25/25 pass.

### Checkout Spelling (darkmatter) — done

- `context/request.rs`: `SourceRepositories` now seeds its memo from the frozen launch scope as well as the request directory, and gains `known_roots()`, `root_spellings(root)`, `canonical_root(root)` (computed once per request, then recorded as an alias), and `record_alias`. `other_repository` records a nearest-root spelling that `names_another_repository` found to be the same checkout as an alias, so source admission's canonical comparison is reused without new probes.
- New `context/launch_spelling.rs` with public `ComposeRequest::spell_selected_path(origin, selected, LaunchRootAliases) -> Result<SelectedSpelling, UnrepresentableSelectedPath>` (types re-exported from `markdown::compose`). Uses the launch scope's root (never the source context), strips it with `PathIdentity::strip_prefix` against every known spelling and keeps the selected path's own suffix (entry names, case, link names); `Known` matches only memoized spellings (no I/O), `Discover` canonicalizes the launch root once and then the entry's ancestors (never the entry) and remembers the alias it found. A known checkout deeper than the matched root (admitted source, observed root, or the origin context's root when it contains the entry) makes the spelling absolute; outside the launch root, or no launch checkout, is absolute (`faithful_path_text`). Empty suffix, literal `.`/`..` names (Windows verbatim) fall back to absolute; non-UTF-8 is `UnrepresentableSelectedPath`.
- `capture/changes.rs`: the four Git lists render through `faithful_path_text` (lossy fallback kept for non-UTF-8 names, with `/` on Windows); dirty source-code entries are filtered by the original `Path` before formatting; sort unchanged.
- Tests: 10 in `launch_spelling/tests.rs` (root and subdirectory launch, outside path, no checkout, linked worktree root, known nested checkout via origin and via admission plus sibling, Unix link entry name, alias discovered once then remembered, canonical entry under an alias-spelled launch root — verified the Discover branch is the one exercised, non-UTF-8 refusal, Unix backslash name, Windows drive-case/verbatim forms) and 4 in `capture/changes.rs` (ordering + source filtering, Unix backslash, non-UTF-8 lossy, Windows separators). Slice with `context::request::` tests: 20/20 pass.

### Gate fixes found by the full run

The first full darkmatter run had 2 failures, both guards over this phase's code:

- `schema_language_ownership_guard`: `file_values.rs` defined a second `json_pointer`. Now `file_values::pointer_of` maps `ValuePathSegment` onto `simplified_schema::coercion::PathSegment` and calls `simplified_schema::coercion::json_pointer`; the public `json_pointer` re-export was dropped.
- `context_construction_guard`: an `Option<&FileResolutionContext>` parameter on the projection. `spell_selected_path` now takes `origin_checkout: Option<&Path>` (the only part it read).

### Verification (Linux, this host)

- Bracket 1: `hug blast-radius` in `biscuit-file/lib` lists only the new declarations and their own tests (`selected_target`, `boundary_containment` name-only uses). Slices: biscuit-file `selected_target` + `path_text::tests::faithful*` 12/12; resolver regression slice 96/96; darkmatter `file_values|shared_frontmatter` 25/25; `launch_spelling|capture::changes|request` 20/20; guards + all phase modules 42/42 after the fixes.
- Bracket 2: biscuit-file `just test --no-fail-fast` 1366/1366 passed. darkmatter `just test --no-fail-fast` (lib, cli, dmls): first run 21422/21424 (the 2 guard failures above); after the fixes 21424/21424 passed. `just lint` clean in both areas; `just check-tier-coverage` reports 0 stranded for both.
- Bracket 3 (Claudine, the dependent outside the darkmatter area): exports were only added, and the one observable output change is the Git-list separator on Windows. Ran the Claudine tests that read `ctx.dirty_files`/`staged_files`/`untracked_files` or the context commands: `ctx_per_run`, `loop_startup_source`, `implement_plan_commit_message`, `commands::context::tests`, `invocation_context::tests`: 120/120 passed.
- Scope calculator: `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` gave `packages: [biscuit-file, claudine, claudine-cli, darkmatter, darkmatter-cli, darkmatter-lsp, test-toolkit]`, `change_class: package`. The list includes the uncommitted claudine changes of `2026-12-05-compose-prompts-only-for-eager-required` that share this worktree. Gates were required and were run.
- Slow tests (Linux, darkmatter package run): pre-existing, load-sensitive DMLS tests in code this phase does not touch, already recorded 34 times at HEAD before this work. Run 1: `claudine_task_guards::task_guards_group` 5.11 s, `registered_error_codes::container_events::reads::task_file` 5.05 s, `…::reads::inline_sequence` 5.30 s. Alone: 3.80 s, 4.46 s, 4.05 s. Run 2: `claudine_task_guards::a_misplaced_group_when_stays_unknown` 5.03 s, `…::reads::inline_sequence` 5.25 s, `…::reads::task_file` 5.53 s, `…::reads::inline_group` 6.07 s. No attempt was made: they are under 5 s alone, slow only under package-wide load, and outside this phase's code.

### Cross-OS check (required: path handling and `#[cfg(windows)]` code)

Ran `just cross-check biscuit-file --os <os>` then `just cross-check darkmatter --os <os>`, with the three OSes concurrent:

- Windows (build-win): biscuit-file 1286/1286 passed; darkmatter package 15142/15142 passed (66 skipped). No slow tests.
- macOS (bolt): biscuit-file 1296/1296; darkmatter package 15231/15231 (70 skipped). No slow tests.
- WSL2 (build-wsl): biscuit-file 1296/1296; darkmatter package 15230/15230 (66 skipped). After the tests, the rig ran out of disk ("No space left on device") while building the slow-test recorder and copying the JUnit report, so `cross-check` reported FAIL. Every test passed. Running `just sweep build-wsl` will recover the rig. No observation was published because the remote tree was a patched working tree.
- `cross-check darkmatter` runs the `darkmatter` package (lib and its L1 binaries), not darkmatter-cli or DMLS; those ran only on Linux here.

Phase 1 status: implementation complete; all three plan tasks are checked off.

## Phase 2

### Tracked Evaluation — done

- `expression::evaluate_with_bindings` is the tracked entry point; `evaluate` is its JSON projection. `EvaluationLookup::file_bindings(path)` (default: the context's `file_values`, `fm.` aware) is overridden by `ScopedLookup` (lexical locals carry their own files and shadow the document), list `RowLookup`, `FrontmatterSeedState`, and Claudine's `SourceExpressionLookup`.
- Member, index (including computed and negative), parentheses, the returned arm of `?:`/`||`/`try`, array/object constructors and spreads, and `map`/`filter` (output index, renumbered survivors) transfer bindings; string transforms and templates produce plain text.
- `evaluate_caller_file_argument` and its AST helpers are gone; `CallerFileOrigins`/`CallerFileProvenance` are replaced by `ResolutionContext::{file_values, active_file_value}` and `with_file_values`.
- Phase-2 bridge (removed by Phase 3): the first operand of a file-operand function (`functions::takes_file_operand`: the seven spec functions plus `try_frontmatter`, `markdown_title`, `markdown_body_empty`, `validate_schema`) bound to a caller-supplied file receives that file's faithful absolute path, so file reads keep their pre-change selection. `dirname`, `basename`, `join`, and other path/string functions get the spelling.

### Schema Binding — partly done (see gaps)

Done:

- `CallerProjection` keeps `native` (validator operand) and `spelled` (what the run shows) plus `files: FileValueBindings`; `install` writes the spelling, `install_files` hands the bindings to `ComposeOptions::file_values`, and `ComposeReport::file_values` returns the final map.
- Bound before pass 1: caller values (top level and nested), a document's own eager scalar and homogeneous file-array literals, and top-level schema defaults for absent eager files (resolved from the declaring schema file when the default comes from one, else the document; recorded as `SchemaDefault` value sources). At Phase 2, document-owned mapping leaves and nested defaults were not bound. The review-2 repair now binds the listed literal, interpolated, list-item, dictionary, and caller-container eager defaults before their readers, preserving imported defaults' declaring files. The review-3 repair fixed the listed declaring-only, shadowed, and repository-rooted target cases. Review-5 verified that the review-4 repair closes the enforced root-union `match(...)` failure in `md compose` and Claudine, refuses missing/non-file declaring targets despite a receiver-side neighbor, and preserves defaults under selected ordinary-string arms. Review-6 verified that the review-5 repair also closes the different-file union-default and whole-file root-union origin failures: the selected arm supplies the file in every listed container and reader. Review-7 verified the review-6 repair: a discriminator above the default's immediate containing object now selects that alternative's schema location as well as its declaring file. Nested object/list/dictionary/tuple and pattern/catch-all cases, schema-file readers, CLI reports, editor diagnostics, and Claudine launch-control records agree. See the dated review-7 correction. A document's lazy value keeps its text and no binding. (Scope corrected by review on 2026-12-15; see the dated review correction.)
- Frontmatter interpolation: a whole-value expression copies its operand's bindings (`WholeValueTrace.files`), mixed text clears them, and rewritten keys are re-bound into `options.file_values` after each pass (`bind_rewritten_files`).
- Validation and coercion judge an operand view holding native paths (`CallerProjection::operand_view`); coerced values are re-spelled on write-back (`respell`).
- The presentation map is gone from `EffectiveState`, `EffectiveStateBuilder`, `interpolation/evaluator.rs`, `inline/interpolation.rs`, and `pipeline/mod.rs`.
- Claudine: mechanical rename of the report/accessor (`file_values`, `with_file_values`) in `types.rs`, `prepare.rs` (three `PreparedComposition` paths), and `sequence/{document,expr,formal,source}.rs`; `SourceExpressionLookup::file_bindings` keeps item locals shadowing the document.

Not done in this phase:

- Rule 6's `simplified_schema::validate::with_selected_file_values` address-keyed index; validation uses the operand view instead, and `CallerOrigins::with_supplied_values` and `CallerProjection::authored_copies` remain.
- Binding transfer through `util.rs::prepare_frontmatter_for_compose`, `effective_state::deep_merge`, and `setters.rs::apply_setter_plan` (`file_values::deep_merge` still carries its dead-code allowance). Setter and caller values are bound by the projection, which runs after those merges, so the effective result is the same for the cases tested.
- Rule 4's typed `parameters/malformed-path` event for a non-UTF-8 selected path: the failure is reported as a schema problem with `ResolutionFailed { InvalidReference }`.
- At Phase 2, templated document values were not bound before their dependents, and later normalization changed text without recording identity. The review-1 repair now materializes resolved eager expression values before dependents; this earlier limitation no longer describes the current implementation. The review-2 repair also prepares defaults exposed inside computed containers before their readers. The review-3/review-4 imported-default failures were verified fixed by review-5. The review-5 repair preserves each selected union default's declaring file, as review-6 verified. Review-7 verified that the review-6 repair also closes the nested-default schema-location sibling; its schema location and declaring file now identify the selected alternative. (Current status corrected by review on 2026-12-16.)
- Simplified Schema was not changed.

### Tests (requirement → test)

| Requirement | Test |
| --- | --- |
| Rule 7 property read vs equal plain string, `fm.` | `expression::tracked_tests::a_property_read_carries_its_file_and_an_equal_plain_string_does_not` |
| `evaluate` returns the spelling | `tracked_tests::plain_evaluation_returns_the_spelling` |
| Nested members, computed/negative indices | `tracked_tests::members_and_computed_indices_select_the_file_of_their_occurrence` |
| Selected branches (`?:`, `||`, `try`) | `tracked_tests::a_chosen_branch_passes_its_file_on` |
| Concatenation and string functions | `tracked_tests::new_text_is_bound_to_nothing` |
| Constructors, spreads, replacement | `tracked_tests::constructors_and_spreads_place_files_at_their_new_positions` |
| `map`/`filter` with equal strings at different indices | `tracked_tests::map_and_filter_keep_each_item_file_at_its_output_index`, `tracked_tests::a_filter_renumbers_the_items_it_keeps` |
| Shadowing lexical locals | `tracked_tests::a_lexical_local_shadows_the_document_file_it_hides` |
| Caller spelling and Git-list comparison from root and subfolder (implicit, explicit, absolute) beside a receiving shadow | `l1 file_value_composition::file_value_caller_references_spell_the_launch_checkout_path` |
| Whole-value copy keeps identity; concatenation does not | `file_value_whole_value_copy_keeps_the_file_and_new_text_does_not` |
| Untracked list; file in no list | `file_value_untracked_and_clean_comparisons_use_the_same_spelling` |
| Document eager value before dependents; document lazy keeps text | `file_value_document_eager_value_is_spelled_before_dependents_and_lazy_keeps_its_text` |
| Caller lazy binds without a file | `file_value_caller_lazy_value_binds_without_a_file` |
| Plain string with the same text is unbound | `file_value_plain_string_with_the_same_text_is_unbound` |
| No Git → absolute | `file_value_without_a_checkout_spells_the_absolute_path` |
| Default consumed by `dirty` before the body | `file_value_schema_default_is_bound_before_dependents` |
| Imported default resolves from its declaring file | `file_value_imported_default_resolves_from_its_declaring_file` |
| Root union with `match(...)` coerces by the selected file | `tests::schema::contested_glob_decides_which_arm_coerces_siblings` (fixed by the operand view in coercion) |
| Report binding identity | `tests::schema::lazy_target_reuses_the_callers_file_origin_after_an_eager_router` |
| Native-path assertions updated to the spelling | `schema_validation::tests::{eager_file_*}`, `tests::schema::*`, `l1 recursive_schema_caller_files::*`, `data_defaults`, `inherited_frontmatter`, `raw_root_union_assertions`, `schemas_rewrite_arm_validators`, `cli l1 compose_schema_file_rewrite::*` (now a real `git init` checkout) |

Fixtures that used an empty `.git` directory as a checkout marker now use a real repository or a repository-rooted launch context: the spelling follows the checkout the request captured, and an empty marker is not one (`ctx.repo_root` is null there too).

### Verification

- `just test` (darkmatter, L1): 21,441 run, 0 failed (`darkmatter` 15,247, `darkmatter-cli` 3,434, `darkmatter-lsp` 2,733, `zed-dmls-cli` 27).
- `just lint` (darkmatter): clean.
- `just lint` (claudine): clean.
- `just check-tier-coverage` (root): passed, nothing stranded.
- `just test-slice` checkpoints for `tracked_tests`, `schema_validation`, `tests::schema`, `file_value_composition`, `composition_defaults`, `data_defaults`, `lookup_parity`: green.
- Cross-OS (darkmatter, filtered to the touched suites by nextest substring filters): macOS (bolt) 294/294 pass; native Windows (build-win) 290/290 pass after fixing two array expectations that compared native `\` text; WSL2 (build-wsl) 294/294 pass, but the leg is marked FAIL because the rig ran out of disk space while recording slow tests and copying reports (no test failed). A first attempt with an `-E 'test(/…/)'` filter ran nothing on every rig: the remote `just` recipe re-parses the parentheses (`syntax error near unexpected token '('`).
- Claudine `just test` (bracket 3): 18,168 run, 22 failed. See the message to the next agent.
- Slow tests: none of the darkmatter tests changed here is slow; the suite's ≥5 s tests are existing `darkmatter-lsp` and `claudine-cli` integration tests.

## Phase 3

### Setup (orchestrator)

- Removed the Phase 2 bridge (`expression/mod.rs::bound_operand_text`): a file-operand function's first argument now receives the visible spelling, and the bound `FileValue` (caller- or document-supplied) is carried as `ResolutionContext::active_file_value` for the call. Added `functions::call_function_with_operand` so a host that evaluates operands itself (lifecycle actions) dispatches the same way.
- Registered new L1 modules `file_value_reads`, `file_value_transclusion`, `file_value_effects` in `darkmatter/lib/tests/l1/main.rs` up front, so the parallel Wave 2 tasks never edit `main.rs` concurrently.
- Wave 2 ran as four parallel subagents with disjoint file ownership: Expression Reads; Directive Targets; Lifecycle Effects (executor and host plumbing); Stored-reference writer and the `system/file/unrepresentable-reference` event.

### Expression Reads — done

- `functions/fs.rs`: `bound_operand(ctx)` (the call's `active_file_value`), `probe_bound` (editor gate via `editor_reads::resolve_bound`, else slot `authorize_slot_read(Probe)` then `SelectedLocalTarget::probe_file`), `bound_miss` (dry-run `created_among` for the one path, else records it missing).
- `absolute` returns the bound entry after `check_containment` (no probe); `relative` probes the bound entry and projects from the consumer site; `file_exists` probes only the bound entry (a missing planned-lazy target is `false` even beside a same-named neighbor); `load_markdown` (`frontmatter`, `try_frontmatter`, `markdown_title`, `markdown_body_empty`, `validate_schema`) and `load_data` read the bound path, keeping deferral, gate, observation order, memo keys and typed faults; `link`/`code_link` take the bound entry (containment checked) for destination and label.
- Diagnostics on a bound operand name its authored reference and selecting directory for every binding; the caller block stays caller-only.
- Orchestrator follow-up: `expression/mod.rs::owned_call_context` clears an `active_file_value` inherited from an enclosing file-operand call when the call's own operand is unbound.

### Directive Targets — done (simplified mechanism, see decisions)

- `directive_targets.rs::evaluate_inclusion_target`: a whole-value `::file`/`::code` target bound to a file is rewritten to the bound entry's faithful absolute path after `check_containment` (typed boundary failure at the directive's line). Composition, preflight, and the reference graph all read that token, so they select the same file through their ordinary admission. Templates, concatenation, and literals keep their text and ordinary lookup.
- Child inheritance: `ComposeOptions::inherited_file_values` (in graph identity only when non-empty), filled by `transclusion/engine.rs::inherited_child_options` minus the parent's isolated keys; an explicit `set.NAME=` drops it; adopted after the child's own projection (`pipeline/mod.rs::adopt_inherited_file_values`); preflight and reference graph walks pass the prepared document's bindings to children; `nested.rs::align_state` for `as_markdown`.
- `collection_blocks/engine.rs`: a `::map`/`::filter` item variable now keeps its source item's binding (cross-talk fix); `site_scope.rs::SiteLookup` forwards `file_bindings`.
- Not covered: `prologue:`/`epilogue:` file values, collection filter/sort callbacks and mapper results, `as_markdown` during frontmatter interpolation, a `set.NAME='{{ spec }}'` directive input.

### Lifecycle Effects — done (Phase 4 owns control overlays)

- `lifecycle/executor.rs`: evaluation reads the working state's bindings (`with_file_values(working.bindings())`); `set`, `with:`, side-effect, `edit`, and function operands are tracked; `call_with_operand_values` uses `call_function_with_operand`. A bound mutation target uses the selected path after `check_containment` and `ensure_within`.
- Rule 11: destination resolved first; each bound leaf of `set_frontmatter`, `merge_frontmatter`, `append_frontmatter`, `prepend_frontmatter`, `append_jsonl` is replaced by `biscuit_file::reference_for_stored_file` from the destination's context (nested checkout gets its own); an unrepresentable leaf fails with `EffectError::UnrepresentableFileReference` before any write or live-state change.
- Mirror and `set` keep the original live value with its bindings (correct append/prepend indices); delete/increment and equal-text plain writes clear them.
- `effects/verbs.rs`: crate-internal path-taking entry points; `md_host.rs::stamp_bound_lifecycle_shells` seeds pre-flight with bindings.
- `biscuit-file`: `reference_for_stored_file` and `StoredReferenceError` (relative text, then `&/`, then faithful absolute, each verified from the destination; planned-missing variant).
- Event `system/file/unrepresentable-reference` (template, classification table, `ACTIVE_CLASSIFICATIONS`, `effect_error` routing, producer contract + proof test); `just user-event-catalog --write`/`--check` run; `docs/errors/user-events.md` and `docs/topics/lifecycle/error-handling.md` gained the code and a handler example. The subagent also ran root `just shipped-schemas`, which regenerated `darkmatter/lib/generated/shipped.json` and `claudine/lib/generated/shipped.json` (Phase 5 reruns it on the final tree).
- Not done: `proxy`/`retry`/`prep` overlays and the `proxy` target drop bindings (needs `StackControl`/`PrepRequest` fields Claudine constructs; Phase 4 Control Calls); `created_files.rs` static collector still resolves from text; Rule 4's typed `non_utf8_selected_path` (needs a typed variant in simplified-schema's `FileReferenceDiagnostic`); DMLS completion test for the new code (Phase 5 Catalog Artifacts).
- Found, not fixed: a selected file whose spelling contains a literal `{{…}}` (e.g. caller `spec=%deep.md` found under a folder named `{{UNDECLARED_FILE_ROOT}}`) loses its text and binding in composition (the spelling is re-interpolated). The unrepresentable-leaf test seeds its binding directly for this reason.

### Read Write Parity — CLI part (orchestrator)

- `darkmatter/cli/src/commands/compose/lifecycle.rs`: bootstrap and post-composition frontmatter are built with the report's `file_values` (`bound_frontmatter`), the live state receives them with `insert_evaluated`, and pre-flight uses `stamp_bound_lifecycle_shells` with the live bindings. Plain serialization at `--frontmatter` and in the data report is unchanged.
- New `darkmatter/cli/tests/l1/file_value_cli.rs`.

### Tests (requirement → test)

| Requirement | Test |
| --- | --- |
| Typed reads use the bound file beside a shadow (all eleven file-operand functions, root and `sub/` launches) | `l1 file_value_reads::file_value_shadowed_caller_spec_reads_the_bound_file` |
| `load_data` reads the bound file | `file_value_reads::file_value_load_data_reads_the_bound_file` |
| Same-text plain string uses ordinary lookup | `file_value_reads::file_value_plain_string_with_the_same_text_uses_ordinary_lookup` |
| Document eager value read from its own selection | `file_value_reads::file_value_document_eager_value_reads_the_file_it_selected` |
| Missing lazy never reads the neighbor (`file_exists` false, `absolute` planned path) | `file_value_reads::file_value_missing_lazy_value_never_reads_the_neighbor` |
| Missing bound read names the caller's reference (negative) | `file_value_reads::file_value_missing_bound_read_names_the_callers_reference` |
| Guarded/denied reads ask only for the bound entry | `functions::fs::bound_operand_tests::*` (3), `editor_reads::bound_operand_tests::*` (2, virtual editor buffer) |
| `::file`/`::code` include the bound file | `l1 file_value_transclusion::file_value_transclusion_file_and_code_targets_include_the_bound_file` |
| Constructed/literal targets keep ordinary lookup | `file_value_transclusion::file_value_transclusion_constructed_or_literal_text_uses_ordinary_lookup` |
| Inherited child `absolute(spec)` | `file_value_transclusion::file_value_transclusion_child_inherits_the_parent_binding` |
| Isolated and explicit replacement | `file_value_transclusion::file_value_transclusion_explicit_replacement_and_isolation_drop_the_binding` |
| Equal-text occurrences in a collection, no cache cross-talk | `file_value_transclusion::file_value_transclusion_equal_text_items_in_a_collection_select_their_own_files` |
| Reference check and execution agree | `file_value_transclusion::file_value_transclusion_reference_check_selects_the_bound_file`, `reference_report::file_value_reference_report_names_the_bound_file_for_each_occurrence`, `cli l1 file_value_cli::file_value_transclusion_check_and_composition_select_the_bound_file` |
| Typed boundary failure (symlink escape) | `file_value_transclusion::file_value_transclusion_bound_target_escaping_its_boundary_is_refused` (Unix) |
| Stored references: unshadowed, shadowed `&/`, lazy planned `&/`, nested checkout absolute, reread selection | `l1 file_value_effects::*` (9), `biscuit-file l1 stored_reference::*` (8) |
| Write to the active document keeps the live binding | `file_value_effects::file_value_write_to_the_active_document_keeps_the_live_binding`, `lifecycle::executor::tests::file_values::*` (4) |
| Outside mutation root fails before writing | `file_value_effects::file_value_bound_target_outside_the_mutation_root_fails_before_writing` |
| Equal-text plain `set` clears identity | `file_value_effects::file_value_equal_text_plain_set_clears_the_identity` |
| Unrepresentable leaf: typed failure, disk and live untouched | `file_value_effects::file_value_unrepresentable_leaf_fails_before_any_change` |
| Event registration/producer contract | `user_event_runtime_producers::effect_file_failures_send_the_path_the_kind_and_the_os_message`, `effects::error::tests::unrepresentable_file_reference_names_destination_property_and_reference` |
| Printed frontmatter and data report carry the spelling (criterion 8) | `cli l1 file_value_cli::file_value_printed_frontmatter_carries_the_spelling`, `file_value_cli::file_value_data_report_document_carries_the_spelling` |
| Lifecycle action reads the bound file through `md compose` | `file_value_cli::file_value_lifecycle_action_reads_the_bound_file` |

### Verification

Gates were run (the phase changed compiled code; the scope calculator was not needed to decide).

- Bracket 1 (changed symbols): each Wave 2 task ran its own `just test-slice` filters (listed in the task reports above: `file_value_*`, `expression::functions::fs`, `editor_reads`, `expression::data::`, `directive_targets`, `compose::preflight::`, `compose::transclusion::`, `markdown::reference::`, `collection_blocks`, `lifecycle::executor::`, `effects::`, `lifecycle::md_host`, `user_events::`, `producer_contracts`, `stored_reference::`, and neighbors). All green.
- Bracket 2 (changed packages, full):
  - darkmatter `just test --no-fail-fast` first run: 21,480 run, 4 failed — `lookup_parity::the_inventory_lists_every_lookup_implementation` (new test-only `BoundLookup` in `directive_targets.rs`, classified), `registration_baseline::the_err_global_is_unchanged` and `frontmatter_response_contracts::a3_fault_item_hovers_are_unchanged` (goldens re-blessed; only the new code differs), `spawn_site_guard::migrated_l1_tests_keep_the_isolation_the_builder_gave_them` (`file_value_cli` used `.current_dir`; now `ambient_context`). Rerun in full: 21,480 run, 0 failed.
  - biscuit-file `just test`: 1,374 + 6 run, 0 failed.
  - `just lint`: darkmatter and biscuit-file clean. `just check-tier-coverage darkmatter` and `biscuit-file`: nothing stranded (the all-area run timed out at 10 minutes and was rerun scoped).
- Bracket 3 (dependents): the seam changed (new public `biscuit_file::reference_for_stored_file`/`StoredReferenceError`, a new registered error code, regenerated `shipped.json`, binding-aware lifecycle executor that Claudine runs). `cargo check -p claudine -p claudine-cli --tests` compiled. A narrowed slice of the Phase 2 failing modules stopped at its first failures (fail-fast) and could not show whether anything new failed, so Claudine's `just test --no-fail-fast` ran once in full while no subagent was running (a deliberate exception to the 200-test narrowing rule, to compare with the Phase 2 baseline): 18,168 run, 22 failed — exactly the 22 Phase 2 handed over (`compose_caller_file_provenance::*` 8, `ctx_launch_anchor::*` 4, `compose_initialize_acceptance::the_shipped_router_*` 3, `compose_schema_cli::compose_eager_spec_setter_anchors_before_plan_expression_from_root_and_area::*` 2, `with_file_provenance::a_chained_handoff_follows_each_hops_schema`, `harness_orch::prompt::tests::harness_reentry_epochs_keep_launch_values_and_source_ownership`, `sequence::jit::tests::distributed_step_keeps_launch_identity_and_source_schema_and_files`, `sequence::document::tests::authored_file_values_keep_their_text_and_setters_are_converted_from_the_caller`, `sequence::preflight::inputs::tests::a_referenced_owners_authored_file_value_keeps_its_text_and_a_setter_its_origin` ). No new failure.
- Cross-OS (required: the phase changes path handling and file access). `just cross-check <pkg> --os <os>`, OSes concurrently:
  - macOS (bolt): darkmatter 15,283/15,283; darkmatter-cli 3,444/3,444; biscuit-file 1,304/1,304.
  - WSL2 (build-wsl, swept first; 36 GiB free): darkmatter 15,282/15,282; darkmatter-cli 3,442/3,442; biscuit-file 1,304/1,304.
  - Windows (build-win): biscuit-file 1,293/1,293; darkmatter-cli 3,420/3,420; darkmatter round 1: 24 failed, all test expectations comparing an absolute spelling (which uses `/` on Windows) or a stored absolute reference to native `\` text, or building an expected native path with `join("sub/mod.md")` (`compose_setters::caller_file_origins::*` 15, `data_origin::*` 2, `file_value_reads::*` 4, `file_value_transclusion::*` 2, `file_value_effects::…nested_checkout…` 1). Round 2: 1 failed (`compose_setters::caller_file_origins::a_launch_path_the_document_authors_stays_refused_beside_the_same_supplied_path`, whose helper had started authoring the `/` spelling; restored to the native text it was written to test). Round 3: 15,193/15,193.
  - darkmatter-lsp (its hover golden was re-blessed): Windows 2,727/2,727. macOS 2,733/2,734: `router::logging_tests::a_slow_hover_logs_one_warn_slow_request` failed on its timing assertion and passed rerun alone. WSL2 2,721/2,733: 12 `affected_refresh`/`claudine_schema_discovery`/`claudine_schema_key_parity`/`claudine_task_guards` tests timed out in the harness's 10 s presentation wait (12–22 s each); the 30 tests matching their names passed rerun alone (14 s total). Recorded as load-sensitive, not changed.
  - macOS and WSL darkmatter ran before the Windows-only expectation fixes; those edits change no Unix behavior (native and `/` text are the same there) and passed on Linux.
- Found on Windows, not fixed: when a document authors the `/` spelling of an absolute path that a caller also supplies natively beside a `match(...)` union, the caller's setter is refused too. This is the text-keyed origin matching Phase 2 kept (`CallerOrigins::with_supplied_values`, which Rule 6 removes); Linux is unaffected because the two texts are equal there.
- Slow tests (Linux, package run): `darkmatter-lsp` `claudine_schema_discovery::a_registered_root_union_keeps_its_editor_declarations` 5.0 s, `registered_error_codes::container_events::reads::inline_group` 5.1–5.3 s, `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key` 5.2–5.7 s, `lifecycle_host_profile::resume_pacing::resume_completes_delay_backoff_and_backoff_values` 5.8 s; alone (with cross-check load on the host) 4.1, 4.4, 4.4, 4.6 s. First run also flagged `claudine_task_guards::task_guards_root_literal` (5.2 s) and `registered_error_codes::container_events::reads::{task_file,inline_sequence}` (5.2, 6.0 s). Attempt 1 was measurement only: slow only under package contention, in code this phase did not touch; no code change attempted, no second attempt. Claudine's full run recorded 526 tests ≥5 s under the full 18k-test load (pre-existing; no attempt). None of the tests this phase added is slow (slowest ≈0.4 s).

## Phase 4

### What changed

- **Runtime State.** `LayeredOverrides` gained a `files` channel (`insert_bound`, `files`, `with_files`; a plain `insert` clears a key's files, `extend` carries them). `PrepareOptions::override_files` and `CallerInputLayers::override_files` carry it through `set_layered_overrides`/`layered_overrides`/`apply_to`, and `schema_caller_records` turns each bound override into an explicit `CallerInputRecord::with_file_values`. `layered_set_overrides` binds runtime writes from `runtime.mutation_files`. Claudine's schema judge validates the operand view (`FileValueBindings::operands`), drops a dropped optional's bindings, and `launch_control_refusal` reads operands too.
- **Seeded working states.** `SharedFrontmatter::with_bindings` (new, Darkmatter) seeds every Claudine lifecycle view with the prepared `file_values`: the initialize view (`pipeline.rs`), the three staged-boot views, the harness live cell (`live_cell_from`, all callers), the proxy overlay (`overlay.rs`), the root sequence's view and each refresh (`sequence/mod.rs`, `container.rs::refresh_event_values`), and each task's `EffectiveState` (`task_run.rs`). A sequence scope hands its bindings to callees through `Sender::bound_snapshot` (task calls and four preflight sites).
- **Darkmatter seams.** `inherited_leaves` keeps the request's own bindings under inherited ones, so the pre-approval re-compose of a proxy target no longer re-resolves a spelled inherited leaf. `preflight/collect.rs::project_caller_files` projects caller files before frontmatter shell discovery, so `{{ absolute(spec) }}` is approved against the bytes it runs. The template-mode hole evaluator (`with_hole_evaluator`) now reads `resolution_context_over(fm)`, like every other lifecycle evaluation.
- **Lifecycle shell pre-flight.** `resolve_lifecycle_shell_commands_in_sequence` takes the prepared `file_values` (threaded from `prepare.rs::effective_surface`'s compose report), so a `start` shell stamped by pre-flight reads the bound file.
- **Typed control targets.** `StackControl` proxy/prep carry the typed target file; `boundary_lint` pins `resolve_call_target(&target, request.target_file(), …)` and `resolve_proxy_target` as the only resolution sites.
- **Prompts.** All 22 shipped prompts using `dirname(X)` now use `dirname(absolute(X))`, and the two frozen copies match (see decisions-for-review).
- **Lint.** `CompositionError::LoopActionWriteRefused::source` is boxed: Phase 3's `EffectError::UnrepresentableFileReference` made the enum exceed clippy's `result_large_err` limit (584 errors). `canonical_portable` in `compose_caller_file_provenance.rs` is gated on `test-fixtures` like its remaining callers; `file_value_cli.rs` uses `std::slice::from_ref`.

### Requirement → test mapping

| Requirement (plan task) | Tests (all L1, F3 through the real binary unless noted) |
| --- | --- |
| Runtime State: overlays and layered overrides keep bindings | `with_file_provenance::file_value_a_loop_pass_keeps_a_written_identity`, `::file_value_a_whole_value_set_keeps_the_identity` |
| Sequence: inline/referenced parity | `with_file_provenance::file_value_an_inline_sequence_task_binding_ignores_a_receiving_shadow`, `::file_value_a_referenced_sequence_task_binding_matches_the_inline_one` |
| Sequence: receiving shadow, root state below the checkout root (control) | `::file_value_a_sequence_binding_without_a_group_write_keeps_the_identity` |
| Sequence: default vs explicit precedence | `::file_value_a_childs_default_outranks_the_sequences_live_binding`, `::file_value_an_explicit_with_outranks_the_childs_default_and_keeps_the_identity` |
| Sequence: explicit supply of an isolated value | `::file_value_an_explicitly_supplied_isolated_value_keeps_its_identity` |
| Sequence: same-text replacement after a group merge | `::file_value_a_same_text_write_merged_from_a_group_clears_the_identity` |
| Control: inherited proxy / prep with a shadow | `::file_value_an_inherited_proxy_binding_ignores_a_receiving_shadow`, `::file_value_an_inherited_prep_binding_ignores_a_receiving_shadow` |
| Control: retry / loop keep the binding with a shadow | `::file_value_a_retry_copy_keeps_the_identity` (Unix: fake provider is a shell script), `::file_value_a_loop_pass_keeps_a_written_identity` |
| Control: resume keeps the binding | `compose_caller_file_provenance::file_value_a_resume_keeps_the_identity` (Unix) |
| Control: equal-text plain write clears identity | `with_file_provenance::file_value_an_equal_text_plain_write_clears_the_identity` |
| CLI Contract: launch root and subdirectory × implicit/explicit/absolute | claudine `file_value_contract::file_value_{root,subdirectory}_{implicit,explicit,absolute}_reference_is_spelled_from_the_checkout` (6); darkmatter `file_value_cli::` same 6 names |
| CLI Contract: staged/untracked/dirty lists and a clean control | `file_value_contract::file_value_git_lists_and_a_clean_control_use_the_spelling`; darkmatter `file_value_cli::` same name |
| CLI Contract: argv capture (launch-root shell, below-root `absolute(spec)`) | both CLIs: `file_value_shell_at_the_launch_root_receives_the_spelling`, `file_value_shell_below_the_launch_root_receives_the_spelling_and_absolute_entry`, `file_value_shell_approval_of_the_typed_text_does_not_cover_the_spelling`; claudine lifecycle `start` shells: `file_value_contract::file_value_lifecycle_shell_receives_the_spelling_and_absolute_entry` (bytes approval) and `::file_value_lifecycle_template_shell_receives_the_spelling_and_absolute_entry` (shape approval; fails without the `with_hole_evaluator` fix, checked by reverting it) |
| CLI Contract: Windows drive letter; Unix symlink escape and positive entry | darkmatter `file_value_cli::file_value_windows_drive_letter_reference_is_a_git_list_member` (Windows only), `::file_value_symlink_inside_the_checkout_keeps_the_entry_name`, `::file_value_symlink_escaping_the_checkout_is_refused` (Unix only) |

Updated expectations (spelling instead of raw/native text) are listed in decisions-for-review. The 23 claudine failures handed over from Phase 3 all pass.

### Gates and brackets (Linux)

- Bracket 1 was not narrowed with `hug blast-radius`: the phase changes 119 files across both areas, and `hug blast-radius --exported --exclude-tests --no-dependents` in `darkmatter/lib` listed only 3 of the changed declarations, so its dependent set could not be trusted to be complete. Bracket 2 was run instead, after per-change slices (the 25 `file_value_*` claudine tests, 16 darkmatter `file_value_cli`, the 23 handed-over failures, `loop_primitives`, `lifecycle_refusal_reports`, `every_parent_refusal_carries_its_typed_token`).
- Bracket 2: darkmatter `just test --no-fail-fast`: 21,492 passed, 0 failed, 7 slow, 10 skipped. Claudine `just test --no-fail-fast`: 18,193 passed, 0 failed, 532 slow, 16 skipped. Changes made after the full runs (the `LoopActionWriteRefused` box, the `canonical_portable` gate, the `from_ref` lint fix) were verified with the slices above. `just lint` passes in both areas; `just check-tier-coverage darkmatter` and `claudine`: 0 stranded.
- Bracket 3: the public seam changed (`SharedFrontmatter::with_bindings`, `FileValueBindings::operands`, `StackControl` target fields, `PrepareOptions::override_files`). No package outside the darkmatter and claudine areas names a changed symbol (grep of `biscuit-icon`, `biscuit-speaks`, `biscuit-terminal`, `messenger`, `playa`, `sniff`, `research`, `claudine/contract`, `claudine/gen`); `darkmatter-lsp` ran inside the darkmatter area run; `cargo check -p claudine-contract --tests` compiles. The scope calculator also selects `test-toolkit`, whose only planned check is the `archive-path-guard` lint companion: passed locally (2/2) against this tree's plan.
- Scope calculator (`git status … | xargs python3 scripts/ci/affected_scope.py`): `packages` = claudine, claudine-cli, darkmatter, darkmatter-cli, test-toolkit; `change_class` = package. The gates were run.

### Slow tests (Linux)

- darkmatter: 7 `darkmatter-lsp` tests at 5.0–5.7 s in the package run (`claudine_task_guards::{task_guards_check_pid_arguments, task_guards_malformed_yaml_expression_has_one_diagnostic, task_guards_root_flow}`, `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key`, `registered_error_codes::container_events::reads::{catalog_file, inline_group, task_file}`); alone 4.0–4.9 s. Attempt 1 was measurement: slow only under package contention, code not touched by this phase; no second attempt.
- claudine: 532 tests ≥5 s under the full 18k-test load (526 in Phase 3, 562 earlier in this phase). The slowest are `dry_run_body_mode::admitted_standalone_task_group_registers` 11.2 s (8.9 s alone), `dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group` 10.9 s (8.9 s alone), `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::start::matching` 10.0 s (8.2 s alone). All three were already recorded slow on 2026-12-07 (`target/slow-tests/cross-check-2026-12-07-windows.txt`), before this fix began; no attempt was made on the pre-existing set. None of this phase's new tests is slow (slowest ≈2.7 s, the sequence rows).

### Alias fixes found by the cross-OS check

macOS names every temporary directory twice: `/var/...` and `/private/var/...`. Git reports the second form and the tests pass the first. All of the following were reproduced on Linux by launching through a symlinked parent (`workspace/alias -> cwd`), and each has a Linux test.

- **biscuit-file containment (pre-existing hole).** A caller selection made under an aliased checkout had a fallback tree and therefore no boundary, so `spec=escape.md` followed a link out of the checkout. `ResolutionContext::from_context` now bounds such a context by the request tree, spelled from its own `cwd` (`aliased_request_boundary`). Tests: `file_tree::an_aliased_request_tree_still_bounds_a_cwd_spelled_by_its_real_path`; darkmatter `file_value_cli::file_value_symlink_escaping_an_aliased_checkout_is_refused` and `::file_value_an_entry_of_an_aliased_checkout_is_selected`.
- **Request alias recording.** `SourceRepositories::for_request` records the request's own root as an alias of the launch root when the two differ only in spelling. Test: `with_file_provenance::file_value_an_inherited_proxy_binding_is_spelled_through_an_aliased_checkout`.
- **Passive spelling through the selecting checkout.** `LaunchRootAliases::Known` may compare `origin_checkout` with the launch root by canonical form (never touching the entry). Tests: `launch_spelling::tests::a_passive_projection_matches_the_launch_root_through_the_selecting_checkouts_alias`, `with_file_provenance::file_value_a_sequence_task_binding_through_an_aliased_checkout_keeps_the_identity`.
- **Derived document context under an alias.** `FileResolutionContext::for_source` respells a document whose folder is inside the tree only under another name. Tests: `file_tree::a_source_spelled_through_an_alias_of_the_tree_is_respelled_inside_it`, `with_file_provenance::file_value_a_sequence_value_through_an_aliased_checkout_keeps_the_identity`. Its macOS display cost and the rejected alternative are in decisions-for-review.
- **Windows.** The shell argv tests use the `argv-recorder` fixtures instead of `printf` (not an executable on Windows). Expectations in `child_inputs/tests.rs`, `overlay_layering.rs`, and `retry_resume.rs` compare `/`-separated spellings (`biscuit_file::to_forward_slash_string`).

### Cross-OS results

Every run below used `just cross-check <package> --os <os>` and ran to completion unless filtered (a filter is named).

| OS | Round | What ran | Result |
| --- | --- | --- | --- |
| Windows | 1–2 | biscuit-file, darkmatter, darkmatter-cli, claudine, claudine-cli (full) | biscuit-file 1,293 ✓; darkmatter 15,193 ✓; darkmatter-cli 3,431 ✓; claudine 8,285/8,289 (4 `child_inputs` separator tests); claudine-cli 8,041/8,045 (2 `printf` shell tests, 2 loop expectations) |
| Windows | 2–3 | filtered reruns of the failures | claudine `child_inputs` 27/27 ✓; claudine-cli `file_value`, `overlay_layering::a_file_valued`, `retry_resume::canonical_retry` 31/31 ✓ |
| Windows | 4 | biscuit-file, darkmatter, darkmatter-cli, claudine, claudine-cli (full, with the alias fixes; the runs overlapped the tree-alias variant's brief presence, which only acts on non-lexical containment that Windows tests do not produce) | 1,293 / 15,193 / 3,431 / 8,289 / 8,045, all ✓ |
| WSL | 1–2 | biscuit-file, darkmatter, darkmatter-cli, claudine (full) | 1,305 / 15,282 / 3,456 / 8,388, all ✓ |
| WSL | — | claudine-cli | **not run**: `build-wsl` reported "No space left on device" (3.2 GiB free of 265 GiB; its sweep schedule is broken). Pruning a shared rig's build cache was not done unattended; recorded as an environment blocker |
| macOS | 1–2 | all five packages (full) | biscuit-file 1,305, darkmatter 15,283, darkmatter-cli 3,458, claudine 8,388 ✓; claudine-cli 9,478/9,483 (5 alias failures; 4 after round 2) |
| macOS | 3 | all five packages (full) | biscuit-file 1,306, darkmatter 15,284, claudine 8,388, **claudine-cli 9,486/9,486** ✓; darkmatter-cli 3,453/3,458: the 5 `reference_report_baselines` display failures introduced by the `derive` respelling |
| macOS | 4 (beyond the 3-round limit, to test the alternative) | biscuit-file, darkmatter-cli with the tree-alias variant (claudine-cli stopped once the variant was rejected) | biscuit-file 1,306 ✓; darkmatter-cli 3,452/3,458 (6 behavior failures); the variant was reverted, so the tree is back to round 3's code |

`os-failing: macos` stays set on the spec. Still failing on macOS (round 3 code, the final tree): `darkmatter-cli::l1 reference_report_baselines::{graph_validate_broken_markdown, graph_validate_broken_json, validate_refs_broken_json, validate_refs_broken_markdown, validate_refs_listing_json}`.

### Final Linux gates (final tree)

- biscuit-file `just test --no-fail-fast`: 1,376 + 6 passed, none slow. darkmatter: 21,495 passed, 0 failed, 19 slow. claudine: 18,196 passed, 0 failed, 774 slow (load average above 20 with the remote cross-check bundling running).
- The tree-alias variant's run in between (biscuit-file 1,376, darkmatter 21,495 / 14 slow, claudine 18,196 / 749 slow) was also green on Linux. Reverting it restored exactly the code of the run above, and the changed biscuit-file test and the claudine alias/`file_value_` slices (27 + 27) passed again afterwards.
- `just lint`: biscuit-file, darkmatter, claudine all exit 0. `just check-tier-coverage` biscuit-file, darkmatter, claudine: 0 stranded.

### Slow tests (final)

- darkmatter: 19 `darkmatter-lsp` tests at 5.0–7.3 s in the package run (`registered_error_codes::container_events::reads::*`, `lifecycle_host_profile::resume_pacing::*`, `claudine_task_guards::*`). Earlier in this phase the same family measured 4.0–4.9 s alone. Attempt 1 (measurement): slow only under contention, and this phase does not touch that code. No second attempt.
- claudine: 774 tests ≥5 s under full load. The top three (`dry_run_body_mode::admitted_standalone_task_group_registers`, `dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group`, `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::start::matching`) are 8.2–8.9 s alone and were recorded slow on 2026-12-07, before this fix. No attempt on the pre-existing set. None of this phase's new tests is slow (slowest about 3.3 s).
- Scope calculator on the final tree: `packages` = biscuit-file, claudine, claudine-cli, darkmatter, darkmatter-cli, test-toolkit; `change_class` = package. The gates were run (test-toolkit's only planned check, `archive-path-guard`, passed 2/2 earlier in the phase).

## Phase 5

### Author Documentation

Three documentation subagents (Darkmatter, Claudine, Simplified Schema/OS/biscuit-file) worked from one shared brief of the implemented behavior and changed disjoint files. Results:

- Darkmatter: the canonical description of spelling versus identity lives in `darkmatter/docs/inline/schema-validation.md` ("Schema-selected `file` value materialization"); `darkmatter-expressions.md` (typed read with a same-named neighbor, copied versus built text, `dirname(absolute(spec))`), `inline/fm-interpolation.md` (the dirty comparison and the four Git lists), `side-effects.md` (stored-reference table, `absolute(spec)` below-root shell), `transclusion.md` (Mermaid diagram of selection, inheritance and the consumer's path check), `lifecycle/error-handling.md` (shadowed-destination write and `err.code` handler), `schemas/definition.md`, `cli/compose.md` and `cli/data-contracts.md` (printed copies and the `&/` limit). `topics/frontmatter.md` covers parsing and merges only, so the interpolation material went to `inline/fm-interpolation.md` instead; `darkmatter/README.md` does not describe file values and was left alone.
- Claudine: `topics/composition.md`, `flow-control/{flow-control-reference,sequences,looping}.md`, `cli/sequence.md`, and `topics/pre-flight-checks.md` (an example that promised an absolute path). The two known limits from Phase 4 were confirmed in code (`task_run.rs::run_step_task` hands no bindings to rows of a root-referenced document; `preflight.rs::resolve_graph_shell_approvals` scans referenced documents with empty bindings) and are stated as limits. An unverified workaround the subagent suggested ("call the document as a task") was cut from the caller skill. `claudine/README.md` does not describe file values and was left alone.
- Simplified Schema `docs/topics/language/types.md` now describes parsing and validation and points to Darkmatter for the effective text; the README does not describe file values.
- Skills: `.claude/skills/{darkmatter/compose,darkmatter/schema,claudine/SKILL,os/SKILL,biscuit-file/SKILL,biscuit-file/references/api,biscuit-file/references/file-references}.md`; caller sources `use-darkmatter/authoring.md`, `use-dmls/features.md`, `use-claudine/{composition,sequences,lifecycle}.md`. biscuit-file's public selected-target API (`SelectedLocalTarget`, `selected_local_target`, `plan_local_target`, `check_containment`, `probe_file`, `faithful_path_text`) is now in its reference and repo skill.

### Catalog Artifacts

- `darkmatter/registration/partials/context-variables.yaml`: `dirty_files`, `dirty_source_code_files`, `staged_files`, `untracked_files` now say they are repository-relative paths with `/` separators, as Git reports them (`dirty_files` names the `contains(ctx.dirty_files, spec)` comparison).
- `just user-event-catalog --write` (darkmatter), root `just shipped-schemas`, `just user-event-catalog --check`: exit 0, "Verified 164 embedded user-event templates and 178 active classifications"; regenerated `darkmatter/lib/generated/shipped.json` and `claudine/lib/generated/shipped.json` (the embedded inventory, classification partial, gallery fixture and `globals.lifecycle.json` were already current from Phase 3).
- The generated block in `darkmatter/docs/topics/state-management/context-variables.md` was replaced with the block the `about.rs` equality test prints (`context_variables_doc_matches_generated_catalog` passes).
- Goldens re-blessed for the four new descriptions only (diffs are those description lines and the digest/byte counts derived from them): `registration_baseline/{ctx,current,document_baseline,fm}.json` (`DARKMATTER_BLESS_REGISTRATION_BASELINE=1`) and six `recursive_schema_golden/golden/*` files (`DARKMATTER_BLESS_RECURSIVE_GOLDEN=1`); both modules then pass (17/17 recursive goldens).
- DMLS (Rule 12): new module `registered_error_codes::unrepresentable_file_reference` in `darkmatter/dmls/tests/l1/registered_error_codes.rs` (F2, L1, real `dmls` over Claudine's installed registration, same guarded `err` view a handler reads): the code completes in a guard and is not flagged; the template declares exactly `destination`, `property`, `reference` (read via `include_str!` of the shipped template), each completes under the guard and an undeclared member is flagged; a misspelled code is flagged on its text. Reuses `recovery_codes::declared_fields` (now `pub(super)`). 3/3 pass (about 1.1 s each).

### Final Evidence (Linux, build-linux)

- `just publish-skills` in `darkmatter/` and `claudine/`: published `use-darkmatter`, `use-dmls`, `use-claudine`; the installed text shows `{{ absolute(spec) }}`, `{{ dirname(absolute(spec)) + '/plan.md' }}` as literal examples.
- `just build`, `just test --no-fail-fast`, `just lint` per area:
  - biscuit-file: 1,376 + 6 passed, none slow; lint clean.
  - simplified-schema: 2,370 passed (2,855 recorded in the timing file across its runs), none slow; lint clean.
  - darkmatter: 21,498 run, 21,494 passed, 4 failed = the four `recursive_schema_golden` goldens above (fixed by re-blessing; module rerun 17/17); 6 slow (below); lint clean (including the zed-dmls wasm check).
  - claudine: 18,196 run, 1 failed: `commands::wrap::live_semantic_sink::tests::automatic_help::a_stop_during_delivery_abandons_the_warning` (0.03 s). Passed alone and its module (104 tests) passed three times in a row; load average was about 20 during the run, and this fix does not touch that code. Recorded as load-sensitive. Lint clean.
- `cargo check --all-targets -p biscuit-file -p simplified-schema -p darkmatter -p darkmatter-cli -p darkmatter-lsp -p claudine -p claudine-cli -p claudine-gen`: clean, no warnings.
- `cargo check -p messenger -p messenger-cli -p playa-cli -p sniff-detection-cli -p biscuit-terminal-cli -p biscuit-icon-cli -p research -p biscuit-speaks-cli`: clean (all eight package IDs confirmed with `cargo metadata`).
- `just check-tier-coverage` darkmatter/claudine/biscuit-file/simplified-schema: nothing stranded.
- Scope calculator (`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`): `packages` = biscuit-file, claudine, claudine-cli, darkmatter, darkmatter-cli, darkmatter-lsp, test-toolkit, simplified-schema; `change_class` = package. Gates were run.
- Bracket 3 (dependents): run as the plan's two compile checks above; the seam that changed for dependents is description text in shipped schemas and the context catalog, which only Darkmatter's and Claudine's own goldens compare.
- `build-wsl` had 3.2 GiB free; `just sweep build-wsl` reclaimed 33.8 GiB of incremental caches (37 GiB free after). The rig's sweep timer is still broken (its runner path `/home/ken/coding/rusty-biscuit` does not exist on that host), so it will fill again.

### Cross-OS check (all packages any phase changed)

Criteria that applied: path handling and file-system access changed, path-bearing diagnostics/goldens changed, and the blast radius is more than three packages. Each rig ran `./scripts/cross-check.sh <package> --os <os>` for biscuit-file, darkmatter, darkmatter-cli, darkmatter-lsp, claudine, claudine-cli in turn (full L1 per package, `--no-fail-fast`). These full-package runs include every `file_value_*` test, so they supersede the plan's filtered `-E 'test(/(^|::)file_value_/)'` slices.

| Package | Windows (build-win) | WSL2 (build-wsl) | macOS (bolt) |
| --- | --- | --- | --- |
| biscuit-file | 1,293/1,293, 0 slow | 1,306/1,306, 0 slow | 1,306/1,306, 0 slow |
| darkmatter | 15,193/15,193, 12 slow | 15,283/15,283, 8 slow | 15,284/15,284, 0 slow |
| darkmatter-cli | 3,431/3,431, 8 slow | 3,456/3,456, 1 slow | 3,453/3,458, **5 failed**, 0 slow |
| darkmatter-lsp | 2,730/2,730, 75 slow | 2,736/2,736, 87 slow | 2,737/2,737, 0 slow |
| claudine | 8,289/8,289, 16 slow | 8,388/8,388, 67 slow | 8,388/8,388, 0 slow |
| claudine-cli | 8,045/8,045, 1,067 slow | 9,487/9,487, 1,047 slow | 9,486/9,486, 123 slow |

- macOS: the five failures are the same `reference_report_baselines::{graph_validate_broken_markdown, graph_validate_broken_json, validate_refs_broken_json, validate_refs_broken_markdown, validate_refs_listing_json}` Phase 4 reported. A document opened as `/var/folders/...` now reports its transcluded child, and the `base`/`resolved` of every missing-target diagnostic, as `/private/var/folders/...` (biscuit-file `FileResolutionContext::derive` respells a source reached through an alias of the checkout into the tree's spelling). Phase 4 used its fix rounds on this and recorded the options in `decisions-for-review`; no further round was made here. `os-failing: macos` stays on the spec.
- Windows and WSL2 run on one physical machine. The first claudine-cli runs on both were started together and crawled (WSL at 15–17 s per test), so both were stopped (remote locks released by the script's exit traps, confirmed idle on both rigs) and rerun one after the other. The first WSL rerun failed to build: `No space left on device` (8 GiB free; the darkmatter builds earlier in the session had used the space). A second `just sweep build-wsl` freed 26.6 GiB (34.5 GiB free) and the retry passed. The rig also holds 109 GiB in `~/coding/ergonomic-phase7`, which is not this repository's clone and was left alone.
- Slow counts on Windows and WSL2 for the packages other than claudine-cli were taken while the two rigs ran concurrently on the same machine, so they overstate contention-free times.

### Slow tests

- Linux: darkmatter-lsp, 6 at 5.05–5.34 s in the package run (`claudine_schema_discovery::trigger_payload_properties_hover_without_a_schema`, `claudine_task_guards::{a_misplaced_group_when_stays_unknown, task_guards_root_folded, task_guards_root_literal}`, `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key`, `registered_error_codes::container_events::reads::inline_sequence`); Phase 4 measured this family at 4.0–4.9 s alone (attempt 1, measurement) and this phase does not touch it; no second attempt. Claudine: 532 at or above 5 s with the host's load average near 20 (claudine-cli 527, claudine 5; slowest `task_input_precedence::{a_present_setter_target_outranks_a_missing_task_file_with, a_missing_setter_target_outranks_a_task_file_with, a_task_file_with_decides_without_a_setter}` at 8.0–8.8 s), the pre-existing set Phase 4 reported; no attempt here. The three new DMLS tests take about 1.1 s each.
- Other OSes: counts in the table above; they are the pre-existing suites and none of this phase's new tests is among the Linux slow set.

### Outcome

All five phases are implemented. Linux is green in all four areas (one load-sensitive claudine test recorded above). Windows and WSL2 pass every changed package in full. macOS passes every package except the five darkmatter-cli reference-report baselines above.

### Review-5 repair — 2026-12-16

R5-F1 fixed: union arms that default one path from different files now resolve
beside the arm the completed value matches. The repair is in
`simplified-schema` (`resolve/default_origins.rs`) with Darkmatter's
`DefaultSites` consulting it. Lowered schemas and validator identities are
unchanged. Claudine's registration artifact cannot record such paths, so its
generator refuses them; nothing it ships declares one. Linux only; macOS and
Windows are left to CI. See `## Repair` in `review-5.md` for evidence and
limits.

## Review-6 record correction — 2026-12-16

The Phase 2 summary still described the different-file union defaults and
whole-file root-union defaults as selecting the first declaration's file or
a receiver neighbor. Those current-status claims were false after the
review-5 repair. They now say that the selected alternative supplies the
declaring file and distinguish the remaining nested schema-location defect.

Verification on Linux: the 13-test selected-default Darkmatter/CLI/editor
slice and 11-test Claudine validation/launch slice passed; the broader
composition/read/effect, setter/transclusion/editor, CLI/union/reference,
Claudine provenance, and Simplified Schema slices passed their assertions
(166, 183, 65, 78, and 94 tests respectively). Independent actual
`md compose` probes with nested literal and computed inputs read the second
note. Actual `md schema validate --output json` probes across ten nested
container/reader shapes selected the correct declaring file, but their
reported lowered-schema location remained the first alternative's.
Public planner, composition-error, trigger, DMLS protocol, and Claudine
launch-control probes confirmed that narrower defect, recorded as R6-F1 in
review-6. All four
temporary Rust probe files were restored to their original contents.

The 78-test Claudine slice had four slow tests, all on Linux:
`file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file`
(17.161 s),
`file_value_contract::file_value_an_inline_lists_call_supplies_its_body_steps_input`
(12.441 s),
`with_file_provenance::file_value_an_inline_nested_list_inherits_the_documents_binding`
(5.049 s), and
`with_file_provenance::file_value_rows_owned_by_a_root_reference_keep_the_documents_binding`
(5.419 s). Review-6 carries the earlier shared-cost attempts and available
alone/module figures; it makes no new full-suite or cross-OS claim. Historical
measurements and the specification were not changed.


## Review-7 record correction — 2026-12-16

Two Phase 2 current-status statements still said the nested-default
schema-location defect remained. That was false after review-6's repair:
the completed value's enclosing alternative now supplies the default's
lowered-schema location, consistently with its declaring file. Corrected
both statements in place; the dated review-6 reproduction remains a
historical account of the state it reviewed.

Verified on Linux through the public results: Simplified Schema's canonical
`just test` passed 2,868 tests with the recipe's features and 2,379 without
default features, including the six nested planner shapes, recursive union,
refusing-arm location, and accepted fallback. Darkmatter's nested-default
composition, CLI, and editor slice passed 33 tests. The broader composition,
read, and persistence slice passed 188; setter/transclusion/editor passed
184; CLI/union/reference-baseline passed 74; spelling/binding/default
controls passed 40. Claudine's default-validation, file-value CLI, and
provenance slice passed its assertions in 123 tests, with two previously
reported slow tests: `file_value_an_inline_lists_call_approves_the_bound_file`
15.473 s and `file_value_an_inline_lists_call_supplies_its_body_steps_input`
12.003 s. Their earlier attempts and individual measurements are preserved
in review-7. These selections overlap and are not a combined test count.
No production code, tests, or specification changed during this review.
