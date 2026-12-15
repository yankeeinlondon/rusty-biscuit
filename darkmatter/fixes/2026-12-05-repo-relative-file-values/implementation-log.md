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
message-to-agent: |-
    Phase 3 state, for Phase 4 and later:
    - Darkmatter L1 green (21,480 passed); biscuit-file green; claudine L1 has the same 22 failures Phase 2 handed over (same names; see the Phase 3 log), none new. They are all Phase 4 handoff work (proxy/sequence/with:/harness/JIT and the authored sequence values) plus the 3 shipped-router tests that need the `dirname(spec) + '/implementation-log.md'` prompt migration recorded in decisions-for-review (recommended: `dirname(absolute(spec))`, with the frozen prompt copies updated).
    - Lifecycle executor (darkmatter) is binding-aware: evaluation reads `working.bindings()`, `set`/`with:` copies carry bindings, structured writes store `biscuit_file::reference_for_stored_file` text, and `functions::call_function_with_operand` dispatches a bound first operand. NOT carried yet: `StackControl::{Proxy, Retry}`, `PrepRequest`, and the proxy target drop bindings, because Claudine constructs those with field literals. Phase 4 (Control Calls / Runtime State) adds the fields and seeds Claudine's working state with the report's `file_values` (the executor overrides context bindings with the working state's).
    - `md_host::stamp_bound_lifecycle_shells` exists for pre-flight with bindings; Claudine's pre-flight seams should use the same so `{{ absolute(spec) }}` pre-flights and executes identically.
    - Directive targets bound to a file are rewritten to the absolute entry path (see decisions); `ComposeOptions::inherited_file_values` carries bindings into transcluded children, minus the parent's isolated keys.
    - Known gaps left open: a selected file whose spelling contains a literal `{{…}}` is re-interpolated in composition and loses text and binding; `prologue:`/`epilogue:` file values, collection filter/sort callbacks and mapper results, and `as_markdown` during frontmatter interpolation carry no bindings; `created_files.rs` resolves targets from text; Rule 4's typed `non_utf8_selected_path` needs a new simplified-schema `FileReferenceDiagnostic` variant; the DMLS completion/validation test for `system/file/unrepresentable-reference` is Phase 5 Catalog Artifacts work.
    - Schema Binding (Phase 2 task) is still unchecked for the gaps Phase 2 listed; Phase 3 did not change them.
    - Cross-check filters: pass nextest substring filters, not `-E 'test(/…/)'`; the remote recipe breaks on parentheses.
---
---

# Implementation Log for 2026-12-05-repo-relative-file-values (5 phases)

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
- Bound before pass 1: caller values (top level and nested), a document's own eager literal values, and schema defaults for absent eager files (resolved from the declaring schema file when the default comes from one, else the document; recorded as `SchemaDefault` value sources). A document's lazy value keeps its text and no binding.
- Frontmatter interpolation: a whole-value expression copies its operand's bindings (`WholeValueTrace.files`), mixed text clears them, and rewritten keys are re-bound into `options.file_values` after each pass (`bind_rewritten_files`).
- Validation and coercion judge an operand view holding native paths (`CallerProjection::operand_view`); coerced values are re-spelled on write-back (`respell`).
- The presentation map is gone from `EffectiveState`, `EffectiveStateBuilder`, `interpolation/evaluator.rs`, `inline/interpolation.rs`, and `pipeline/mod.rs`.
- Claudine: mechanical rename of the report/accessor (`file_values`, `with_file_values`) in `types.rs`, `prepare.rs` (three `PreparedComposition` paths), and `sequence/{document,expr,formal,source}.rs`; `SourceExpressionLookup::file_bindings` keeps item locals shadowing the document.

Not done in this phase:

- Rule 6's `simplified_schema::validate::with_selected_file_values` address-keyed index; validation uses the operand view instead, and `CallerOrigins::with_supplied_values` and `CallerProjection::authored_copies` remain.
- Binding transfer through `util.rs::prepare_frontmatter_for_compose`, `effective_state::deep_merge`, and `setters.rs::apply_setter_plan` (`file_values::deep_merge` still carries its dead-code allowance). Setter and caller values are bound by the projection, which runs after those merges, so the effective result is the same for the cases tested.
- Rule 4's typed `parameters/malformed-path` event for a non-UTF-8 selected path: the failure is reported as a schema problem with `ResolutionFailed { InvalidReference }`.
- Templated document values bound before their dependents in the same pass (they are bound after the pass that rewrote them).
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
