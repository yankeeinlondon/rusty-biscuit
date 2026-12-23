---
kind: plan
total-phases: 5
created: 2026-12-06
status: planned
phase: 6
agent: codex/gpt-6.2-sol
yolo: 'true'
source_files_during_phase_1:
    - darkmatter/lib/src/markdown/compose/directive_targets.rs
    - darkmatter/lib/src/markdown/compose/body_origin.rs
    - darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
    - darkmatter/lib/src/markdown/compose/inline/interpolation.rs
    - darkmatter/lib/src/markdown/compose/transclusion/parser.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/preflight/collect.rs
    - darkmatter/lib/src/markdown/reference/graph.rs
    - darkmatter/lib/src/markdown/compose/tests/lookup_parity.rs
    - darkmatter/lib/tests/l1/directive_targets_compose.rs
    - darkmatter/lib/tests/l1/main.rs
docs_updated_during_phase_1:
    - darkmatter/docs/inline/interpolation.md
    - darkmatter/docs/topics/darkmatter-expressions.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/darkmatter/compose.md
source_files_during_phase_2:
    - darkmatter/lib/src/markdown/compose/body_origin.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/context/request.rs
    - darkmatter/lib/src/markdown/compose/directive_targets.rs
    - darkmatter/lib/src/markdown/compose/inline/collection_blocks.rs
    - darkmatter/lib/src/markdown/compose/inline/interpolation.rs
    - darkmatter/lib/src/markdown/compose/inline/page_blocks.rs
    - darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
    - darkmatter/lib/src/markdown/compose/page_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/pipeline/phases.rs
    - darkmatter/lib/src/markdown/compose/preflight/collect.rs
    - darkmatter/lib/src/markdown/compose/preflight/lifecycle.rs
    - darkmatter/lib/src/markdown/compose/preflight/mod.rs
    - darkmatter/lib/src/markdown/compose/remote.rs
    - darkmatter/lib/src/markdown/compose/remote_fetch.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/markdown/schemas/slots/grants/gate.rs
    - darkmatter/lib/tests/l1/collection_discovery.rs
    - darkmatter/lib/tests/l1/guarded_inclusion.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/network_approval.rs
    - darkmatter/lib/tests/l1/semantic_results_never_persist.rs
    - darkmatter/cli/src/commands/compose/combined.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/user_event_occurrences.rs
    - darkmatter/cli/tests/fixtures/findings/changes.md
    - darkmatter/cli/tests/fixtures/findings/notes.md
    - darkmatter/cli/tests/fixtures/findings/notes_json.json
    - darkmatter/cli/tests/fixtures/findings/notes_plain.txt
    - claudine/lib/tests/l1/network_transclusion.rs
docs_updated_during_phase_2:
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/errors/composition-problems.md
    - darkmatter/docs/inline/preflight-checks.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/darkmatter/compose.md
source_files_during_phase_3:
    - darkmatter/lib/src/markdown/compose/conditions.rs
    - darkmatter/lib/src/markdown/compose/directive_targets.rs
    - darkmatter/lib/src/markdown/compose/page_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/inline/page_blocks.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/inline/collection_blocks.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/markdown/compose/pipeline/phases.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/policy.rs
    - darkmatter/lib/src/markdown/compose/inline/interpolation.rs
    - darkmatter/lib/src/markdown/compose/body_origin.rs
    - darkmatter/lib/src/markdown/reference/graph.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/user-events/condition/always-false/event.md
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/lib/generated/shipped.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/generated/globals.lifecycle.json
    - darkmatter/lib/tests/l1/guarded_inclusion.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_migration.rs
    - darkmatter/lib/tests/l1/network_approval.rs
    - darkmatter/lib/tests/l1/reference_inclusion_targets.rs
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - claudine/cli/tests/l1/dry_run_independent_references.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/darkmatter/user-events.md
    - .claude/skills/darkmatter/compose.md
source_files_during_phase_4:
    - claudine/lib/src/composition/prepare.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/tests/l1/dry_run_group_scope.rs
    - claudine/cli/tests/l1/dry_run_independent_references.rs
    - claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
    - claudine/cli/tests/l1/dry_run_shared_observations.rs
    - claudine/cli/tests/l1/entry_point_parity.rs
    - darkmatter/cli/tests/l1/graph.rs
    - darkmatter/cli/tests/l1/user_event_occurrences.rs
    - darkmatter/cli/tests/l1/validate_refs.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/lib/tests/l1/guarded_inclusion.rs
    - darkmatter/lib/tests/l1/load_data_runtime.rs
    - prompts/_reviews/feature-review.md
docs_updated_during_phase_4:
    - darkmatter/README.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/inline/filter.md
    - darkmatter/docs/inline/map.md
    - darkmatter/docs/inline/preflight-checks.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/transclusion.md
    - darkmatter/docs/transclusion/block-transclusion.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - claudine/docs/cli/sequence.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/darkmatter/compose.md
packages:
    - darkmatter
    - darkmatter-cli
    - darkmatter-lsp
    - claudine
    - claudine-cli
source_files_during_phase_5:
    - darkmatter/lib/tests/l1/guarded_inclusion.rs
    - darkmatter/lib/tests/l1/directive_targets_compose.rs
    - darkmatter/lib/tests/l1/reference_inclusion_targets.rs
    - darkmatter/cli/tests/l1/user_event_occurrences.rs
    - claudine/cli/tests/l1/entry_point_parity.rs
docs_updated_during_phase_5: []
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/os/windows-paths.md
source-code:
    - darkmatter/lib/src/markdown/compose/directive_targets.rs
    - darkmatter/lib/src/markdown/compose/body_origin.rs
    - darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
    - darkmatter/lib/src/markdown/compose/inline/interpolation.rs
    - darkmatter/lib/src/markdown/compose/transclusion/parser.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/preflight/collect.rs
    - darkmatter/lib/src/markdown/reference/graph.rs
    - darkmatter/lib/src/markdown/compose/tests/lookup_parity.rs
    - darkmatter/lib/tests/l1/directive_targets_compose.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/context/request.rs
    - darkmatter/lib/src/markdown/compose/inline/collection_blocks.rs
    - darkmatter/lib/src/markdown/compose/inline/page_blocks.rs
    - darkmatter/lib/src/markdown/compose/page_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/pipeline/phases.rs
    - darkmatter/lib/src/markdown/compose/preflight/lifecycle.rs
    - darkmatter/lib/src/markdown/compose/preflight/mod.rs
    - darkmatter/lib/src/markdown/compose/remote.rs
    - darkmatter/lib/src/markdown/compose/remote_fetch.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/markdown/schemas/slots/grants/gate.rs
    - darkmatter/lib/tests/l1/collection_discovery.rs
    - darkmatter/lib/tests/l1/guarded_inclusion.rs
    - darkmatter/lib/tests/l1/network_approval.rs
    - darkmatter/lib/tests/l1/semantic_results_never_persist.rs
    - darkmatter/cli/src/commands/compose/combined.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/user_event_occurrences.rs
    - darkmatter/cli/tests/fixtures/findings/changes.md
    - darkmatter/cli/tests/fixtures/findings/notes.md
    - darkmatter/cli/tests/fixtures/findings/notes_json.json
    - darkmatter/cli/tests/fixtures/findings/notes_plain.txt
    - claudine/lib/tests/l1/network_transclusion.rs
    - darkmatter/lib/src/markdown/compose/conditions.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/policy.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/user-events/condition/always-false/event.md
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/lib/generated/shipped.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/generated/globals.lifecycle.json
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_migration.rs
    - darkmatter/lib/tests/l1/reference_inclusion_targets.rs
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - claudine/cli/tests/l1/dry_run_independent_references.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/tests/l1/dry_run_group_scope.rs
    - claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
    - claudine/cli/tests/l1/dry_run_shared_observations.rs
    - claudine/cli/tests/l1/entry_point_parity.rs
    - darkmatter/cli/tests/l1/graph.rs
    - darkmatter/cli/tests/l1/validate_refs.rs
    - darkmatter/lib/tests/l1/load_data_runtime.rs
    - prompts/_reviews/feature-review.md
documentation:
    - darkmatter/docs/inline/interpolation.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - .claude/skills/darkmatter/compose.md
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/errors/composition-problems.md
    - darkmatter/docs/inline/preflight-checks.md
    - .claude/skills/darkmatter/user-events.md
    - darkmatter/README.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/inline/filter.md
    - darkmatter/docs/inline/map.md
    - darkmatter/docs/topics/transclusion.md
    - darkmatter/docs/transclusion/block-transclusion.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - claudine/docs/cli/sequence.md
    - .claude/skills/os/windows-paths.md
completed-phase: 5
implemented: true
---

# Plan for guarded inclusion targets

## Summary and Definition of Done

Implement [Guarded inclusion targets](./spec.md) in the shared Darkmatter pipeline. Composition, the dry-run preview, and resolved reference analysis reach an inclusion through its enclosing regions and its own `when=` before reading its target. Approval discovery independently examines every candidate child it can inspect under the request's permissions. Both readers preserve the distinction between a missing path, a null or empty expression result, and malformed authored syntax.

- The specification's eleven rows pass through the library, with representative `md compose`, `claudine compose`, and Claudine dry-run coverage. `md validate refs`, the reference check before `md compose`, and `md graph --follow --validate` omit inactive targets and retain active references. A reached miss uses the existing recovery and the authored inclusion site.
- Approval discovery still collects commands from available children in inactive branches, including allowed remote Markdown. Unavailable guarded local targets cannot hide available siblings. A late ordinary child still faces command authorization, and a late repeated target still faces the frozen graph's match.
- Composition and preview emit `condition/always-false` once per reached authored guard per document inclusion, at the condition expression, with the typed owner. The exact `md compose --deny` selector blocks, the lifecycle handler receives the same warning, and DMLS completes and validates its code and detail.
- Canonical docs, skills, and the live optional review brief reflect the behavior. The event inventory, examples, lifecycle metadata, focused tests, and final package gates pass. The two live review prompt previews produce the expected sections.

### Refreshed on 2026-12-08 against the finished event-templates fix

`2026-12-05-event-templates-own-their-messages` finished after this plan was
written, and `2026-11-30-log-entries` closed. A check of the files, symbols,
tests, recipes, and "today" statements this plan cites found nothing else
stale.

| Change in the tree | Effect on this plan |
| --- | --- |
| The `transclude/missing` producer in `directive_targets.rs` now sends typed facts: `reason: absent_target`, `name`, `directive`, and `failure` with the tokens `null_target` and `empty_target`. The hyphenated `null-target` and `empty-target` tokens are gone, and the template owns the message. | Rule 3 names the current facts and tokens. |
| A source guard, `located_diagnostic_guard` (engine in `darkmatter/cli/tests/common/located_diagnostic_guard.rs`, one table per package), fails when production code gives a diagnostic an authored line without retaining its captured site or being listed as a named exception. | Rule 12 points the `condition/always-false` emitter at the guard. |
| `2026-11-30-log-entries` moved out of the active features directory. | The second live prompt command in Phase 5 looks the spec up by its directory name. |

## Phase 1 — Share inclusion syntax and target evaluation

### Necessary Rules

1. **Preserve the stage order.** Keep region gates in `page_blocks/engine.rs` and `collection_blocks/engine.rs` under `inline/{page_blocks,collection_blocks}.rs`. Keep a body inclusion's own gate in `transclusion/engine.rs::prepare_block_transclusions`, after the body command stages in `pipeline/phases.rs::run_inline_pre_operation`. The reference reader evaluates that same gate in `markdown/reference/graph.rs::build_node` at its existing reference-check boundary. Approval discovery evaluates neither kind of gate. An active target subject to any applicable guard is read at the inclusion boundary, even when its enclosing guard already selected the region earlier. An unrestricted target keeps the interpolation and pending-read schedule in `inline/interpolation.rs::{run_stage,resolve_pending}`. This preserves the specification's current-state guarantee and the item scope established by `SiteLookup`.

2. **Use authored spans to identify guarded targets.** Put a crate-private `InclusionSites` index in `markdown/compose/directive_targets.rs`. Index the three inclusion kinds by keyword offset, store target token spans, and associate each site with enabled enclosing region body spans and its own `when=`. Record explicit selection for a `::filter` positional predicate and `filter=`, `while=`, or `until=` on both collection kinds. A positional `::map` transform, `sort=`, and repetition alone do not confer guarded status. The evidence is `directives_api::scan_darkmatter_directives_in`, `PageBlockRegion::body_span`, and `CollectionRegion::{body_span,header}` in `collection_blocks/types.rs`. Derive facts from the corresponding existing region parsers, including the collection parser's quoted and list forms. Use `AuthoredBody::project` on the copied keyword to recover enclosing facts after pruning, interpolation, or expansion, and scan the current token positions for the live target and own option. This keeps different copies of one line distinct through `BodySites::site_at` and excludes fenced examples and inserted data.

3. **Give the target slot one evaluator.** In `directive_targets.rs`, extract `evaluate_inclusion_target` from `rewrite_directive_targets`. It accepts the scanned target with decoded value and token span, the existing `Evaluator`, failure policy, and warning hook. It returns `EvaluatedDirectiveTarget`, replacement count, and evaluation warnings, with interpolation failures carrying the token span. Add `Deferred(DeferralReason)` to the target result. Supply a private per-evaluation deferral callback to both whole and text interpolation at their existing unavailable branches, so a reached target that needs execution stays authored with the original reason. A mixed template with an unavailable hole defers as one target. Run `whole_value_span` on the quote-decoded token and use `interpolate_value_guarded` for the whole value. Use `interpolate_text_selected` in plain mode for an authored mixed template and preserve data holes as inert text. Keep `AbsentTargetReason::{Null,EmptyString}` and the existing `transclude/missing` facts: `reason: absent_target`, `name`, `directive`, and `failure` with the tokens `null_target` and `empty_target`. The target warning points to the full authored target token, including quotes, and reports once per reached inclusion. A literal empty target still reaches `transclusion/parser.rs::parse_directive_line` and produces `directive/malformed`. A mixed template that becomes empty follows the existing empty-target parse failure. The nullable rule applies to a single whole expression. `directives_api::read_target` already yields decoded text and the original range for both quoting forms.

4. **Keep target results as data.** For early interpolation and discovery, write concrete values as one double-quoted token using `Cursor::read_quoted_value_mapped`'s escape rules for quotes, backslashes, and line breaks. Keep ordinary literal tokens byte-identical. Mark the replacement as `TextEdit::data`, and make the strict parser use the cursor's actual target-end offset when it checks whether option bytes came from data. For a late target, pass the concrete string directly in `BlockDirective::raw_target` with the original line, span, and options. The prior raw splice in `rewrite_directive_targets` and the decoded substring search in `transclusion/parser.rs::parse_directives_deferring` cannot prove the option boundary. Preserve operation switches, `interpolate=false` directive input handling, escaped literal interpolation, and the non-body resolution routes.

5. **Carry authored reachability through inline preparation.** Reserve guarded target ranges from both interpolation passes in `inline/interpolation.rs` and from the ordinary prose scanner after edits. `resolve_pending` owns only the existing early-read queue. Private `BodyInclusionMode` on the request distinguishes terminal/preview composition, reference preparation, and approval discovery. It carries the original inclusion and region operation set when a reader narrows the inline operations. Discovery uses the early evaluator even for guarded targets, with the collector's existing lenient or pending-value policy. Reference preparation preserves guarded tokens for its own walker and suppresses inclusion-condition delivery during shared region traversal. Keep `call_precheck::check_body`'s authored syntax and type rejections. Retain guarded target call advisories by authored span and deliver them through the target evaluator when it is reached, using the existing body member-candidate pattern. A false or deferred guard has no target-derived advisory to deny. The precheck is passive and is therefore independent of the order of runtime target reads.

6. **Keep deferred guards ahead of target work.** An own `when=` with an unavailable result in preview keeps its authored directive and the current `DeferredConstruct::Transclusion` reason. Use the existing deferred region spans in the page and collection walkers to carry the covered inclusion ranges through `BodyProvenance` and `BodySites`. Skip those targets in interpolation, transclusion preparation, and the reference walker by their ranges. Keep the current `BlockCondition` and `Collection` records and preserve the page walker's preview expansion of collection copies in an unchecked block. A nested guard under such an unchecked region produces no inclusion-condition warning. This works for repeated identical text, unlike using `PassiveSession::deferred_span_in` alone. Evaluate a reference guard before testing the target's pending dependencies. An unavailable or failed guard follows `parsed_inclusions` and `defer_expression_failures` on the reference reader. The advisory check before `md compose` leaves execution-time verdicts to composition.

7. **Treat discovery's local miss narrowly.** In `preflight/collect.rs::collect_document`, use one typed exception for `TransclusionError::resolution_failure() == Some(biscuit_file::ResolutionFailure::NoMatch)` on a guarded body site. Apply it to both the code target arm and the Markdown child arm. A typed absent value contributes no target in any discovery branch, preserving existing nullable behavior for unguarded wholes too. Keep authored parse errors, `detect_authored_dynamic_target`, `detect_unevaluated_dependency_shape`, `detect_dynamic_collection_source`, existing recovery flags, and existing-child processing failures on their present paths. Remove the scoped `raw_target.trim().is_empty()` shortcut, whose string test loses the distinction between authored syntax and evaluated absence. `transclusion/resolver.rs::resolve_file_reference` distinguishes a lookup miss from an I/O error after resolution.

8. **Keep the frozen graph authoritative for each repeated copy.** In `transclusion/engine.rs::{prepare_block_transclusions,scoped_resolution}`, match every reached concrete scoped site with an attached `PreflightGraphNode`, including a node with zero entries, targets, and edges. Run the match after guard and target evaluation. A still-missing copy uses normal resolution and recovery. A resolvable copy with no discovered match, or changed target or explicit inputs, retains `ShellExpansionError::NotPreApproved`. Preserve site, original iteration path, and `parameters_identity` at the matching site. A scoped site never falls back to the raw-string cache after matching. A guarded ordinary target also resolves live, and its child commands still face the normal shell authorization. These are the two boundaries already present in `scoped_resolution` and body shell dispatch. Retain existing child options and schema-isolation derivation across the readers.

9. **Use two remote paths.** Let body Markdown discovery call `RemoteFetchRuntime::check_allowed` before registration and ignore inability to obtain bytes there, including a denied host, a host still needing approval, or a failed fetch. Record a resolved but unread repeated Markdown URL and its `parameters_identity` in `PreflightGraphNode::targets` via `PreflightTargetKind::UnreadRemoteMarkdown` and `PreflightTargetEdge::parameters: Option<u64>` (`Some` for unread Markdown, `None` for code and TOC targets). `scoped_resolution` uses that record to match the URL and options, then leaves the actual bytes or network diagnostic to the reached consumer. A fetched child's processing errors still propagate. Keep the frontmatter path through `fetch_remote_child_body` on its existing policy. Remote `::code` discovery resolves metadata only. At both eager sites (`pipeline/mod.rs::run_root_pipeline_collecting` and the remote-child branch of `transclusion/engine.rs::resolve_prepared_transclusion`), use a shared `remote.rs` registration helper that excludes guarded inclusion URLs and expressions inside their target tokens, and excludes remote code directive URLs. Preserve eager registration for other eligible URLs. Active directives register at `prepare_block_transclusions`. Expressions read using the request's runtime. These call sites currently prefetch without region or item reachability.

10. **Share fetches within the captured request.** Attach a fetch runtime for remote-enabled requests in `ComposeRequest::assemble_with` after aligning captured network policy, preserving an explicitly supplied runtime and the dry-run session's no-store runtime. Keep the same compatible handle through `map_options` and library preflight/composition, and pass it into `collect_document`'s restricted inline preparations as well as its child fetches. Refresh the handle when the caller changes the fetch policy or transport cache settings. `md` already attaches a shared runtime in `commands/compose.rs`. Claudine uses `composition/prepare.rs::prepared_request` and `compose_selecting` and needs no independent transport. `ReferenceGraph` continues to retain only weak evidence of runtime identity. Test one request through preflight and compose and a separately prepared request with a different policy.

11. **Recognize constant false from the authored AST and the ordinary verdict.** Extend the shared `conditions.rs::evaluate_at` path so reached inclusion gates can observe the parsed `Expr` and its ordinary truthiness verdict during the single evaluation. Walk all syntactic branches and reject `Variable`, `FunctionCall`, and `CallbackCall` for constant classification, including in a short-circuited branch. The spelling `null` currently parses as a variable, and `EffectiveState::resolve` consults the lookup for it, so it remains ineligible. Literal members or indexes, collections, comparisons, arithmetic, and ternaries qualify when the whole expression is constant and evaluates false. Use the winning authored `when` token's value range without delimiters, projected with the cursor's quoted-value offset map or `QuotedExpression::authored_range`. Require authored syntax, with no interpolation or data in that `when` value. Do not look up the expression string in the document. For a wrapper, use the authored inclusion index to require a descendant inclusion. A selection predicate alone never produces this event. The emitter belongs in `conditions.rs`. The reached callers are the two page block branches, `collection_blocks/engine.rs::{page,expand_collection}`, and `prepare_block_transclusions`.

12. **Deduplicate within one document invocation and replay across inclusions.** Use a private authored condition span set on each `ComposeReport` for this warning. Project the loaded byte range before recording it, and keep the set local rather than merging it into the parent's. Use the existing report warning placement and policy paths at the guard boundary, including the stop before composing child content. A cache hit in `transclusion/engine.rs::render_markdown_transclusion` reissues cached `condition/always-false` occurrences with distinct delivery identity and fresh observation time while retaining their authored facts, source and placement. Add a crate-private event replay method in `user_events/catalog.rs` for this use. `EventAttachment::shares_capture_with` and the occurrence's terminal delivery claim otherwise treat cloned cached warnings as one event. The warning keeps severity `warn` when denied. Retain the authored line with the warning's position, as `ConditionSite::locate_warning` does through `ComposeWarning::at_authored`; a new `DiagnosticSource`, `WarningLocation`, or `EventLocation` construction with a line must be listed in the package's `located_diagnostic_guard.rs` table, or that test fails.

13. **Activate the single existing classification.** Use `Classification::Condition(Condition::AlwaysFalse)`, already registered in `user_events/classification_table.rs`, with one required `directive` enum and a template-owned message. Add the exact code to `user_events/catalog.rs::ACTIVE_CLASSIFICATIONS` and `markdown/compose/policy.rs::COMPOSE_DIAGNOSTIC_CODES`. The latter feeds the `md compose` selectors and completions through `cli/src/args/policy.rs::PolicyCommand::deny_codes`. `lifecycle/host_profile.rs::builtin_error_codes` and DMLS `overlay/error_codes.rs::KnownCodes::builtin_with_states` already derive the typed `err.detail` from active templates for both built-in hosts. Regenerate the committed Claudine lifecycle metadata with the root `just shipped-schemas` recipe. Retain both the shared DMLS inference path and passive directive analysis in `providers/dsl.rs::transclusion_diagnostics`. Test those existing editor surfaces with passive fixtures.

14. **Limit prompt changes to the confirmed workaround.** Update `prompts/_reviews/feature-review.md` to the exact guard and quoted target in the spec. The search of `prompts/`, `darkmatter/prompts/`, `claudine/prompts/`, and package `docs/use-skills/` found no other confirmed workaround. `prompts/slow.md` gates the entire summary section and its metadata reads with `has-summary`. `prompts/_reviews/suggestion-review.md` requires an eager `review` path. `prompts/commit.md` defaults to tracked `.claudine/memory/commits.md`. The two `_add/` prompts interpolate the repository root into required paths. The optional target in `use-darkmatter/authoring.md` is a documentation example to refresh. Claudine's caller-skill composition example is a concrete conditional include and already matches the contract.

15. **Use regression tests rather than a spike.** The specification already has a baseline behavior table from two builds. The scanner, target, guard, resolver, graph, and event paths are traceable in the repository, and the specification sets no throughput threshold. Run no benchmark spike or wider performance study. The input robustness matrix is outside this plan because the only parser work affects the Markdown grammar and uses the existing event-template loader.

- [x] **Index authored sites**
  - Implement Rules 2 and 4's span contract with `directives_api`, `BodyProvenance`, and the strict transclusion parser. Provide the same index to body interpolation, discovery, reference analysis, and prefetch. Scan once per prepared body version and use a range lookup for each copy. Keep the index ignorant of guard values and resolver state.
  - Add narrow tests for the token and guard span contracts, including an escaped condition, a target equal to text in another token, mixed nesting, Markdown code fences, and a disabled collection stage. Verify `sort=` and map transforms leave targets unrestricted. Include CRLF and multibyte columns in the location assertions.

- [x] **Unify target values**
  - Implement Rules 3–4 in `directive_targets.rs`, `inline/interpolation.rs`, and `interpolation/rewrite.rs`. Introduce Rule 5's request/provenance handoff, with existing target timing through this checkpoint. Activate guarded target reservation in Phase 2. Keep early target warnings, counters, original root handling, and budget charges in the shared evaluator. Preserve `BodyOrigin` and data ranges through quoted rewrites. Prevent an evaluated token from being interpreted a second time as a template, an option, or a directive.
  - Run `just test-slice 'test(directive_targets) | test(directive_target_analysis) | test(whole_value)'` from `darkmatter/`. Cover both quote delimiters, null and empty string, an authored empty literal, mixed paths and braces, a quoted concrete path with spaces, and an expression value containing quotes, line breaks, and option-like text. Assert the parsed directive's real `when=` and other options survive the evaluated target.

## Phase 2 — Enforce reachability and approval in composition

- [x] **Sequence guarded reads**
  - Complete Rules 1 and 5–8 in `pipeline/phases.rs::run_transclusion_phase`, `TransclusionEngine::prepare_block_transclusions`, `inline/page_blocks.rs`, `page_blocks/engine.rs`, and `collection_blocks/engine.rs`. Use the existing scope lookup and effective state, with the same command invalidation and dry-run lookup as body interpolation. Reuse the existing fixed replacement for a false or absent target and the existing recovery for a reached resolution failure. Leave deferred text and its typed reason in the preview. Check the guard even when the target would defer. Record a reached deferred target through the existing `Transclusion` deferral. An inactive or unchecked target adds no separate target record. Add an authored target evaluation failure through the same interpolation error and iteration placement path used by `inline/interpolation.rs`.
  - Implement the discovery portions of Rules 7 and 8 in `preflight/collect.rs::collect_document`. Preserve every candidate copy from collection expansion with discovery enabled, and map its keyword back to the authored region even after the expansion removes the wrapper. Keep parsing the authored directives discovery scans, including an empty literal with its own false guard. Remove only the empty-graph bypass in the repeated-site authorization check.
  - Extend `markdown/compose/tests/transclusion.rs`, `preflight/collect.rs` tests, and `lib/tests/l1/collection_discovery.rs`. In the zero-edge test, build and attach an actual empty discovery graph, make the repeated path available between discovery and execution, and assert refusal at that site and item. Pair it with an ordinary newly created child without commands that composes, and an ordinary late child with an unauthorized command whose sentinel is never written. Prove a true guard on a still-missing repeated target uses normal failure or recovery. Use the fixture shell policy and `git config --file marker.toml a.b 1` for the sentinel, following `lib/tests/l1/load_data_runtime.rs`. Verify the sentinel is written in an approved control. Add the guarded absent target beside an existing child under a false guard, assert the child's command is offered, and exercise the rejecting approval handler in `preflight/lifecycle.rs` with a root command sentinel to prove nothing ran.

- [x] **Separate remote reads**
  - After the target boundary is in place, apply Rules 9 and 10 to the root, fetched-child, and approval paths. Give the body collector its own nonfatal byte acquisition boundary, then parse the fetched Markdown with `Markdown::try_from_named_content` as composition does so a child's failure keeps its source. Keep an unread repeated URL as target metadata through matching. No slot lookup precedes the network permission check. Build all passes from the original prepared request and retain its remote runtime.
  - Extend `darkmatter/lib/tests/l1/network_approval.rs` with the existing loopback fixture pattern. An allowed false `::url` and an equivalent remote `::file` each request the child once over discovery plus composition, expose its command for approval, and omit it from the output. An HTTP 500 under a false guard yields no target diagnostic and leaves the surrounding body intact. Assert the existing network diagnostic for the true-guard HTTP 500, including for a repeated URL, and the existing passive reason for a reached approval-pending URL. A denied or approval-pending host receives zero requests. Add an inactive remote `::code` and an inactive Markdown target expression reading a second URL, with a positive active control. Run the latter using composition without an approval walk and reference analysis separately, so request counters prove the consuming pass made no fetch.
  - Run Darkmatter slices with `test(guarded_inclusion) | test(late_repeated_target)` and `test(network_approval) | test(network_permission)` as separate filters. Use the first filter's names for new Phase 2 regression tests. Use the existing library network test for the strict frontmatter helper, and preserve its refusal behavior.

## Phase 3 — Deliver the warning and align reference analysis

### Wave 1

- [x] **Publish condition event**
  - Implement Rules 11–13 in the condition and event owners. Use the message template ``The `{{ err.detail.directive }}` condition is always false, so composition skips the inclusion or region it guards.`` with a closed detail schema and an example at a condition column. Send only the typed `directive` field from the producer and use the existing classified event fallback. Remove `condition/always-false` from the inactive test in `lib/tests/l1/user_event_catalog.rs` and assert that exactly this condition classification is newly active. Run `just user-event-catalog --write` in `darkmatter/` and `just shipped-schemas` from the repository root. Inspect the generated event inventory, gallery, and lifecycle metadata for the new entry.
  - Emit at the existing page, collection, and directive guard sites. For report replay reissue this warning only, before merging the cached child report. Cover `false`, `1 > 2`, non-boolean false truthiness, a variable read, a global read, a short-circuited function call, an interpolated condition, a reached condition error, an ordinary false wrapper with no inclusion, and an inclusion authored exclusively in a fenced sample. Extend the Phase 2 false-guard HTTP 500 test to assert exactly one `condition/always-false` and no other warning. Verify a repeated own condition warns once, a nested guard under a false outer guard never warns, and the same cached child included twice yields two distinct observations at its authored span. Own the condition/region producer code, generated event files, and focused library warning tests.

- [x] **Align reference walker**
  - Consume Phase 2's target boundary in `markdown/reference/graph.rs::{prepare_content,build_node}`. Carry `BodySites` and the reference-preparation mode through the inline request. Evaluate the own `when` before target checks, materialize a reached target using the shared evaluator and the copy's `SiteLookup`, and skip absent or deferred targets before recording a reference or opening a child. Keep the original `ReferenceOrigin` and the existing validation/build behavior for a reached invalid inclusion. `markdown/reference/mod.rs::extract_document_references` remains an authored extraction API. `Markdown::transclusions_with_options` keeps its documented shallow lookup of authored references. Resolved `Markdown::{reference_graph,composed_references,transclusion_graph,validate_references}` share the graph walker. Leave `cli/src/commands/{compose,validate,graph}.rs` on their shared library paths.
  - Own `graph.rs` and `lib/tests/l1/reference_inclusion_targets.rs`. Prove that graph and validation retain the active sibling, omit inactive URL and local targets in copied bodies, preserve located guard failures on explicit validation, and leave an execution-dependent target out of the advisory reference check before compose. Use counted URL expressions and the existing loopback pattern to distinguish target evaluation from a later fetch. At the phase checkpoint run Darkmatter slices for `test(reference_inclusion_targets)` and `test(reference::graph)`. Run the event slice with `test(guarded_inclusion) | test(user_event_catalog)`.

The two tasks have separate file ownership after Phase 2. Subagents work in the starting worktree and report to the phase owner. The phase owner handles builds, generation, and `just test-slice` sequentially because the slice recipe holds a host-wide lock.

## Phase 4 — Prove public behavior and update guidance

### Wave 2

- [x] **Cover composition matrix**
  - Extend the Darkmatter library composition tests with all eleven spec rows, including true missing-path controls with and without `missing-transclusions` recovery, matched quoted and unquoted null/empty cases for `::file`, `::code`, and `::url`, and retained text outside the tested directive. Assert authored path, line, and target or condition column as appropriate. Cover top-level, transcluded, map, and filter bodies. Include a selected item and an excluded item with observable target reads and correct authored item evidence. Exercise positional `::filter` and option selection on a map, and contrast an unrestricted map missing the same file.
  - Extend `lib/tests/l1/load_data_runtime.rs::a_transclusion_target_after_a_command_sees_its_write` with a guarded whole and mixed target. Its approved `git config --file d.toml a.b 2` changes which child the `load_data` target points to, with a positive control for the initial value. Add a separate `::code ./created.toml when="file_exists('./created.toml')"` immediately after the approved command that creates that file. The inclusion adds its newly available content, and discovery retains its earlier view. Add a dry-run fixture whose guard reads a typed late value and whose target would make an observable request. The preview keeps exactly the existing unchecked reason, the request count stays zero, and its output still contains the authored region or directive. Count effects at the evaluator boundary or on the loopback server. A read set alone cannot prove a lookup or fetch was avoided.

- [x] **Verify command surfaces**
  - Add representative fixtures to `claudine/cli/tests/l1/entry_point_parity.rs` using the existing `check` helper for quoted null, guarded missing targets, active missing targets, and preview deferral. Exercise live Claudine composition on the same inputs with `claudine-fake-goose` installed as `goose` via `CliProcessFixture`, following `claudine/cli/tests/l1/guarded_shell_values.rs::Run`. Invoke `compose --goose` with `FAKE_DIR` set to the fixture's records directory and use its `launch-1.txt` as the live body. Assert body and classified output, including one warning for a repeated reached condition. Preserve the parity matrix's scheduled-row invariant. Keep internal prompts outside CI by using self-contained fixtures.
  - Extend `darkmatter/cli/tests/l1/validate_refs.rs`, `graph.rs`, and `user_event_occurrences.rs` using `CliProcessFixture`. Verify omitted inactive and retained active references, JSON `code`, `severity`, `detail.directive`, and authored file/line/column, then deny only `condition/always-false`. On the blocked run, compare the warning and lifecycle `failed` handler record, including `at`. Verify ordinary success without denial and successful `--deny all` for reachable documents whose nonconstant false guard produces no target warning. Keep positive and negative CLI process rows representative. The full matrix lives at the library API.

- [x] **Verify editor contract**
  - Extend `darkmatter/dmls/tests/l1/registered_error_codes.rs` with both built-in `md` and Claudine lifecycle handler contexts. Assert completion of `condition/always-false`, typed completion of `err.detail.directive`, acceptance of a valid owner, rejection of misspelled code and unknown detail, and the declared enum's required shape via the template/host projection. Preserve passive target analysis and use a no-runtime fixture. Active event metadata supplies the result through `providers/frontmatter.rs` and `diagnostics/frontmatter.rs`.

- [x] **Update author guidance**
  - Update `darkmatter/docs/topics/transclusion.md`, `docs/transclusion/block-transclusion.md`, `docs/topics/darkmatter-expressions.md`, `docs/inline/{preflight-checks,map,filter}.md`, and the overview in `darkmatter/README.md`. Show the optional-file idiom and a typed collection selecting existing paths. Use a Mermaid flow in the approval guide to show candidate discovery, the command approval boundary, and reached target evaluation. Explain permitted remote Markdown under a false guard, unfetched remote code, and deferred preview behavior. Preserve each doc's existing examples of command authorization and reference recovery.
  - Add the exact denial and `err.code == 'condition/always-false'` handler example to `darkmatter/docs/errors/user-events.md`, using `failed` for `md compose` and explaining the matching `failure` handler in Claudine's lifecycle vocabulary. Update `.claude/skills/darkmatter/{compose,testing,user-events,dmls}.md` where their current descriptions cover this path, and `darkmatter/docs/use-skills/use-darkmatter/authoring.md`. Link the canonical guide and keep composed example braces literal. Apply Rule 14 to the live prompt and report the audited candidates in the implementation log.

Assign the wave by library tests, CLI tests, editor tests, and documentation. Each task owns its listed files. Name new regression cases with `guarded_inclusion` or `constant_false_guard`. The phase owner runs `just test-slice 'test(guarded_inclusion) | test(constant_false_guard) | test(collection_blocks::docs_corpus) | test(a_transclusion_target_after_a_command_sees_its_write)'` sequentially in Darkmatter and Claudine. Use nextest L1, hermetic fixtures, loopback servers, and platform-neutral output assertions. No new terminal or browser test tier is needed.

## Phase 5 — Verify the integrated change

- [x] **Run package gates**
  - Run `just user-event-catalog --check` in `darkmatter/` and `just shipped-schemas --check` through the Darkmatter and Claudine package recipes. Run `just test --no-fail-fast` and `just lint` from `darkmatter/`, then `just test --no-fail-fast` and `just lint` from `claudine/`. Run the full L1 suites from one coordinator. Keep the repository's nextest tier and package scope and use the canonical recipes for any focused reruns. Check `git diff --check` and preserve unrelated worktree edits. Record command results and the environment that produced them.

- [x] **Verify live prompts**
  - Build the current `claudine` with `cargo build --color=never -p claudine-cli --bin claudine`. Set `claudine_bin` to the absolute debug binary under the target directory reported by `cargo metadata --format-version 1 --no-deps` (with `.exe` on native Windows). Run the commands from the repository root. The second spec, `2026-11-30-log-entries`, is found by its directory name because it has left the active features directory.

    ```sh
    "$claudine_bin" compose prompts/_reviews/feature-review.md spec=darkmatter/fixes/2026-12-04-guarded-inclusion-targets/spec.md --dry-run
    log_entries_spec="$(git ls-files 'darkmatter/features/*2026-11-30-log-entries/spec.md')"
    "$claudine_bin" compose prompts/_reviews/feature-review.md spec="$log_entries_spec" --dry-run
    ```

  - The first command exits successfully, without a `Review focus for this spec` heading or a target warning. The second exits successfully with the heading and the included brief, including `Run the suites once, first`. Keep both prompt commands out of L1 fixtures.
  - Run `just publish-skills` in `darkmatter/`. Inspect the published `use-darkmatter/authoring.md` for literal interpolation syntax and the working guarded example. Publication uses the current repository build and `--deny all`, as defined by `just/skills.just::_publish_use_skills`.

- [x] **Record implementation evidence**
  - Record completed tasks, the two prompt results, event generation, and verification in the fix's implementation log. Record any implementation departure from the spec there and explain the behavior in the relevant canonical docs. Check off every completed task and set `implemented: true` in the plan and spec at completion, as required by `prompts/_implement/implement-plan.md`. Leave the fix active and ready for the review cycle. All five phases run unattended in the original worktree. Use the Darkmatter, biscuit-file, rust-testing, and just skills for the shared implementation and package checks.