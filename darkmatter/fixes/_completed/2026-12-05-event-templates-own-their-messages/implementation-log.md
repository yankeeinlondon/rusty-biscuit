---
spec: /home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/fixes/2026-12-05-event-templates-own-their-messages/spec.md
plan: darkmatter/fixes/2026-12-05-event-templates-own-their-messages/plan.md
implemented-by: claude/opus
started-phase: "1"
decisions-for-review:
    - |-
        The `lifecycle/not-allowed` family's detail contract is exactly the plan's common vocabulary (`reason`, `property`, `action`, `event`, `certain`), and the resume child adds `changed`. The refused verb of `with:`/key-value refusals now travels as `action` (it was `verb`), and the file or document a refused `edit`, `proxy`, or `loop` names (`target`, plus Claudine's `command`) is no longer sent for this family: an inherited child must declare and account for every parent field, and none of the children's producers can supply a target, so a parent `target` could only be justified by text that never renders. Alternative: keep `target` on the parent and have each child read it in a dead `::block`, which satisfies the verifier but adds wording that never appears. Reversing means re-adding `target` to the three templates, the producers in `execution.rs`/Claudine, and `producer_contracts.rs`.
    - |-
        `reason` on this family is a closed enum of all seventeen refusal tokens (parent and both children), declared identically in all three templates, because inheritance requires the child's field type to equal the parent's. Alternative: declare `reason` as plain `string`, which loses DMLS completion of the tokens and lets a typo through. Reversing changes only the three declarations.
    - |-
        `err.app` is declared optional (`enum(md, claudine, dmls; generated)`) in `darkmatter/schemas/partials/error.yaml`, while the shared `event_common` partial declares `app` required on every user-event record. The lifecycle `err` value has one fallback (`LifecycleErrorInfo::to_value` serializing a `DiagnosticSnapshot`, e.g. a `composition.cancelled` code) that carries no occurrence and so no `app`. Alternative: thread an app into `DiagnosticSnapshot` and make `err.app` required. Reversing is that one field plus the schema regeneration.
    - |-
        Templates decide which built-ins never format their argument through the function registry (`functions::reveals_only_argument_shape`, canonical-name match through `find_binding`) instead of a name list in `template/expressions.rs`, which the type-scope guard refused. Consequence: aliases (`isEmpty`, `hasKey`) now count as shape-only like their canonical names. Alternative: an explicit guard allowance for the list.
    - |-
        A `dm.check.not_checked` row's `related` message quotes the blocker's `detail.reason` only while the blocker's template is legacy (code under a `LEGACY_DETAIL_USAGE` prefix); for a migrated template, whose `reason` is a token, it quotes the first paragraph of the rendered message (`findings/sink.rs::blocking_reason`). Without this a `not checked: tasks` row explained itself as `misplaced_when`. Alternative: always the rendered message, which changes every legacy row now rather than family by family. The branch disappears with `LEGACY_DETAIL_USAGE` in Phase 6.
    - |-
        Claudine attributes `app: claudine` once where an occurrence is stored (`CapturedOccurrence::new`, `RestoredDiagnostic::{from_captured_snapshot, with_occurrence}`, `prepare.rs` warnings via `attributed_warnings`, `capture_cli_error`, the dry-run JSON envelope in `document_check/outcome.rs`), not per selection: `with_app` returns a new preparation cell, so attributing per read broke the shared-view (`Arc::ptr_eq`) guarantees.
    - |-
        An excerpt placement marks every line of the captured value with `▶`, not only the first line as the spec's sample output shows; the legacy single-line excerpt is suppressed whenever any `::code` placement renders, so one entry never shows the same site twice.
    - |-
        DMLS template-refusal diagnostics carry data `{classification, path, reason, subject}`; when a refusal has no typed `TemplateProblem`, `reason` falls back to the last segment of the classification. An unknown function in a template is refused as `host_call` (it can only resolve through a host catalog, which templates never enter).
    - |-
        `document::attach_with_origin` inserts optional evidence fields only when the selected embedded template declares them (`declares_detail`), so closed migrated templates do not receive facts they never declared; `BlockingPolicy::deny_code` stays an exact-code match, so denying `lifecycle/not-allowed` does not deny its new children.
    - |-
        The Claudine status block keeps human labels for resume changes (`SessionCompatibilityProperty::label()`), while native `Display` and the event detail carry tokens.
    - |-
        The initial migration quoted Claudine's untyped configuration and protect/policy refusals as `description`. Review correction (2026-12-07): this is no longer the implementation. The first repair replaced those generated quotations with `error::Refusal` and `ConfigRule` tokens and operands, and removed the `description` declaration. Verified by inspecting `claudine/lib/src/diagnostics/user_events.rs` and by running its configuration-projection tests and the catalog check. External parser, validator, and operating-system words remain named quotations.
    - |-
        The initial migration reduced config, registration, and trigger refusals to coarse tokens. Review correction (2026-12-07): the first repair now preserves the glob failure, unset variable, Git error, per-function cause, catalog cause, configuration rule, and trigger-match rule and operands. `TriggerMatch.field` is typed, not parsed from a message. Verified by inspecting the projections and running `user_event_config_producers`, `user_event_schema_producers`, and Claudine's configuration-projection tests. The former information loss is closed as R1-F4 in the next review's verification table.
    - |-
        Facts that had to be restored were added as new optional fields on existing error variants rather than new variants: `SchemaError::Convert { cause: Option<ConvertCause> }`, `SchemaError::SchemaDocument { parser_message }`, `MarkdownError::FrontmatterTextEdit { refusal: Option<TextEditRefusal> }`, `MarkdownError::Setter { document }` (with `SetterFailure` boxed to stay under clippy's large-error limit), and Claudine `ConfigProblem { parser_message }`. New variants would have silently changed about ten `matches!` checks across three crates. Reversing removes the fields and their ~100 mechanical construction sites.
    - |-
        Template schemas now compile through a private validator cache (`SimplifiedSchema::with_private_validator_cache`, used by `user_events/template/schema.rs`). With closed declarations on ~150 templates, preparing the catalog in DMLS evicted document validators from the shared 64-entry cache (caught by `validation_timing_log`). Alternative: raise the shared cache size, which only postpones the eviction. Reversing removes one call and the method.
    - |-
        simplified-schema now types a single unknown key's did-you-mean as `ValidationEvidence::NearMissKey` (when it is the only offending key and a rename is admissible), so templates read `suggestions` instead of parsing the hint; Claudine's `document_check/keys.rs` now requires `code == NearMissKey` to keep its behavior. Cost: an object with several wrong keys carries no typed suggestion. Alternative: one evidence entry per key. Reversing reverts both `validate.rs` blocks and the 'no hint' expectations in `dry_run_schema_key_occurrences.rs`.
    - |-
        Native remedies still print under a template that already states the remedy for some codes: the duplicate was removed only at the shell-value and setter producers (`record.hint = None`) and for `md` file-argument setter/glob hints; schema-problem hints (did-you-mean, removed-key replacement, `correct the frontmatter so it satisfies the declared $schema`) and generic notes (`property: x`, `a union type of: …`) still appear after the template text, because the same producer feeds unmigrated families and corpus tests expect `SCHEMA_HINT`. The plan's rule that a classified entry never appends generic notes is therefore not fully enforced yet. Alternative: suppress hints/notes for every classified entry in `document::evidence()` now, which changes every unmigrated family's output. Phase 6 enforcement should remove the remaining duplicates.
    - |-
        For the network-denied schema-slot refusal the producer sends `remedy: per_run_host | setting` (`NetworkRemedy::token()`), and the template words `--allow host=HOST` only for `per_run_host`; Claudine's dry-run config refusals send `real_run: refuses_permission | refuses_file` instead of a prose hint. Alternative: keep the prose remedy in a `hint` field, which the migration rules forbid.
    - |-
        Unmigrated families keep their prose where a Phase 2 producer also feeds them: a slot refusal classified `expression/*` keeps the host sentence as `reason` (`document_schema.rs::admission_detail_reason`), and a list template's expression failure keeps its cause's `reason` instead of the list token. Phase 3 should switch both to tokens when it migrates `expression/*`.
    - |-
        `list/*` and the validation (`parameters/*`) templates keep `data_location.{file,pointer,line,column,byte_offset}` with leaf-level `detail-usage: report` for the coordinates a template may not read, so JSON consumers keep a row's position. Alternative: drop them and rely on `err.location`. Reversing changes the declarations and the `darkmatter.list_error`/`darkmatter.validation_detail` contracts.
    - |-
        The Claudine provider-rejection report (`parameters/invalid-value` `argument_rejected`) names only the option the provider quoted plus `forwarded: true`, not the full list of forwarded switches or whether they followed `--`. Alternative: a typed `forwarded_switches` list. The now-unreachable prose branch in `claudine/cli/src/output/error_report.rs::native_occurrence` (and `tail_summary`) was left in place.
    - |-
        Known residual prose inside a quotation: `setters.rs` appends '(from the setter … at …)' and `schema_validation.rs` appends '(the value came from …)' to the validator's text that becomes `validator_message`. Fixing it needs a typed supplier field carried through `ValidationProblem`; left for a later phase.
    - |-
        `Labeled::into_diagnostic` (registration) no longer writes prose into `reason` for any code and adds entry identity (`reference`, `name`, `property`, `importer`) only when the selected template declares the field; `RegistrationDiagnostic.message` keeps the old prose for compatibility readers. The Claudine/Darkmatter entry-point parity harness reads the failure class from `detail.failure`, falling back to `reference_details.failure` for unmigrated reference families.
    - |-
        Phase 3: about fifty internal parser sentences (directive, collection header, glob, inline-directive parsers) are sent as the quotation `parser_message`, and style validator reasons as `validator_message`, instead of one typed variant per parser failure. These are our own parsers, so this stretches the rule that only external text is quoted. Alternative: typed failure variants per parser (large but mechanical); redoing changes those parsers' error enums, the affected templates, and their producer proofs.
    - |-
        Phase 3: generated hints and notes are dropped per family rather than globally: `document.rs::template_owns_remedy` (data, directive, code-block, heading, style, body) and `template_owns_reference_evidence` (transclude, link, image). Phase 6 is planned to make 'classified entries never append generic notes' universal; if the reviewer prefers that now, both helpers collapse into one rule.
    - |-
        Phase 3: templates that build inline code by concatenating backtick literals inside an expression (`{{ x ? " at `" + x + "`" : "" }}`) show literal backticks in the terminal and `\`` in the JSON `message`, because inserted values are always literal text. This affects 21 templates including Phase 2's config/integration ones (59 sites). Options: rewrite those sentences with `::block` branches (verbose where several optional parts share one sentence), add a template intrinsic that yields an inline-code fragment, or refuse backticks in template string literals during preparation. Left for Phase 6 to settle once; no option is built yet.
    - |-
        Phase 3: for references, `base`/`resolved` and `failure` are justified as lifecycle-only facts, so messages no longer show 'resolved to …'. A link or image that leaves the file tree, found by reference validation, now reads only 'is not a file reference that can resolve', because `ReferenceIssue` keeps only prose for that cause (composition's `::file` path keeps the specific wording). Restoring it needs a typed cause field on `ReferenceIssue` (~22 struct literals).
    - |-
        Phase 3: `transclude/invalid-option`'s `binary` fact is decided in the projector by reading the target's bytes, the same probe the native `TransclusionError::remedy` already made, because `admit_local_target` is documented to read nothing. Alternative: decide it where composition first reads the file and carry it on the variant; that changes the variant and its one construction site.
    - |-
        Phase 3: a remote read refused by an invalid `permissions` configuration quotes Darkmatter's own config error text as `provider_message` (the remote fetch runtime only passes `String` errors). This breaks the rule that native text is never quoted. The fix is to carry a typed config error through the remote fetch runtime and project it as a `config/*` event; not done in this phase.
    - |-
        Phase 3: `expression/not-allowed` gained `literal` (the quoted lifecycle string holding a nested `{{ }}`) and an ICMP refusal branch (`icmp_not_granted`), and Claudine now falls back to the document file as the location for `TaskWhenInvalid`, `LifecycleNestedSpanInLiteral`, and `InlinePromptDirectiveFailed` only. About twenty other Claudine expression variants may have lost their file the same way in sequence preflight; no test showed it, so they were left as they are.
    - |-
        Phase 3: some facts were dropped rather than typed: `data/invalid-type` contract mismatches lose their per-violation kind and the YAML merge-key hint; the heading overflow record loses its count; `collection/*` `reason` is lifecycle-only because each enum has one value; a lifecycle literal argument's `actual_type` is now `boolean` rather than `literal true`. Each is recoverable by adding the typed operand back to its producer and template.
    - |-
        Phase 3: `renderable::output::link_metadata::LinkTitleNotice::Malformed` gained a public `ignored: Vec<String>` field so `link/malformed` can list the ignored title properties without parsing the reason sentence. Only Darkmatter matches on the variant.
    - |-
        Phase 3: the entry-point parity runner (`darkmatter/cli/tests/l1/entry_point_parity.rs`) now re-runs a failed `md compose` cell with `--output json` to read the failure class from `detail.failure`, because classified entries no longer print a `failure:` row. Alternative: have the transclusion templates print the class; that puts a lifecycle-only fact back into the prose.
    - |-
        Phase 3: titles were shortened where they broke parsers or wrapped badly: the argument-family titles dropped the '()' suffix (Claudine's `error_codes` header parser split on it), and `expression/malformed` no longer puts the expression in its title.
    - |-
        Phase 4: untyped native sub-messages are quoted as `description` across the orchestration families (lifecycle stack shape, `LifecycleInvalid`, `LoopInvalid`, `InvalidAction`, prep/proxy/initialize/requeue failures, generic action failures; Claudine's task-option, group, declaration, side-effect, and unsupported-construct rule texts), and `replacement` keeps the lifecycle grammar's own wording. Alternative: one typed variant per rule (large, mechanical). Redoing means typing those native errors and adding template branches; producer contracts and proofs change with them.
    - |-
        Phase 4: `lifecycle/failed` quotes `err.cause.detail.reason` inside blocks that prove the exact cause code (`system/file/not-allowed`, `system/program/launch-failed`, `system/file/not-readable`, `system/file/not-writable`, `session/interrupted`), because those cause families are still legacy and the terminal entry does not render the cause's own message; without it a failed `edit` no longer said which editor failed or why. This bends the plan's 'immediate cause, not a regenerated wrapper explanation' rule. When Phase 5 migrates those families their `reason` becomes a token and these blocks must be rewritten (or the presentation should render the cause's message). Alternative: render the immediate cause's prepared message as its own paragraph in `LogEntry` for every wrapper.
    - |-
        Phase 4: an `edit` refused before anything ran now carries a typed `edit_failure` token (`occupied`, `not_regular_file`, `url_refused`, `no_local_target`, `structured_output`, `parallel_group_member`, five terminal-stream tokens, `no_display_session`, `surface_busy`) and `editor`, shared by Darkmatter and Claudine through `execution::edit_failure_facts`. To make the terminal shortfall typed, `EditError::NoInteractiveTerminal.reason` changed from `&'static str` to a new public `editor::TerminalShortfall` enum (native `Display` unchanged). Alternative: a separate `lifecycle/failed` child per refusal, which the plan rules out ('no additional code splits').
    - |-
        Phase 4: `document.rs::template_owns_remedy` now also covers `lifecycle/*` (including the Phase 1 `not-allowed` family), `loop/*`, `sequence/*`, `command/*`, `changes/*`, and `output/*`, so native hints no longer print beneath their templates (a renamed variable printed its replacement twice). Phase 6 is still expected to make this universal.
    - |-
        Phase 4: wording and classification choices the workers made that a reviewer may reverse: an empty agent body is `output/empty` (`body_empty`) rather than `output/unchanged`; cycle and hop-limit handoff refusals share one sentence with the chain listed; absolute paths stay out of `sequence/*` prose (`resolved` is lifecycle-only); `task_timeout_invalid` no longer names the task (the location and trail do); provider names are lowercase in refusals. Classification differences between Claudine and Darkmatter for the same native variant (`LifecycleInvalid`: `invalid-type` vs `invalid-value`) were left as they were. Review correction (2026-12-07): this item previously claimed the inline-compose mismatch highlighted both `prompt` and `sequence`. At review 2, a direct `claudine inline-compose --goose doc.md` with both keys authored printed only the document link, with no excerpt, while its `--dry-run` counterpart marked `sequence` with context. Review correction (2026-12-07, iteration 3): that statement no longer describes the implementation after the repair. The live route now marks the authored `sequence` key and includes its available neighbors. Verified with `inline_compose_sequence_mismatch::piped_entry_marks_the_sequence_key_and_keeps_distant_frontmatter_out`, the source-bearing `composition::report_diagnostics` tests, and the tmux mismatch capture. The supplied-value controls still acquire no authored anchor.
    - |-
        Phase 4: Claudine's `CapturedOccurrence` `Display` now prints its typed source error's own message when one is attached, falling back to `detail.reason`; after migration `reason` is a token, so `to_string()` had become `approval_mode_conflict` for wrapper-argument refusals. Alternative: have callers assert tokens and accept token `Display`.
    - |-
        Phase 5: every `agent`, `session`, `shell`, `system` template requires or accepts a `reason` token, but the vocabulary is not one canonical token per meaning. A provider signal sends its signal kind (`rate_limited`), a runtime summary sends the runtime's own lowercased label (so aliases such as `rate_limit_error` and `too_many_requests` are all listed in the template), and a restored snapshot sends its native code with dots as underscores (`cap_rate_limit`). The plan only said to restore from retained typed discriminators. The alternative is one canonical token per template, mapping every alias onto it, which gives handlers a shorter list to match but loses which source reported the failure. Choosing it means editing the enums of about fifteen templates, the three Claudine producers in `diagnostics/user_events.rs`, their tests, and the token tables in `darkmatter/docs/errors/user-events.md`.
    - |-
        Phase 5: a provider's own words are sent as `provider_message` (with `line_shown: true` when the provider already printed them, so the message does not repeat them) on the agent, session, shell, and system templates, as the plan names it. The `parameters/missing` and `parameters/invalid-value` templates migrated in Phase 2 still call the same quotation `native_line`. I left those two alone because they are outside this phase. A reviewer who wants one name should rename `native_line` to `provider_message` on those two templates, in `from_runtime_kind`, and in their tests.
    - |-
        Phase 5: `internal/bug` carries an `invariant` token (an open string naming the check that failed, such as `schema_failure_without_problems` or `unclassified_warning`) plus typed operands, and no `reason`. Its message says the tool reached a state it should never reach and names the check; the native error sentence is no longer shown. The plan said internal prose becomes typed invariant and operation facts. Two consequences a reviewer may not want: (a) failures that were classified `internal/bug` only because no better code existed now tell the user it is a tool defect and hide the cause, namely a shell command that was not pre-approved because a file it reads changed after approval (`shell_not_pre_approved`), `TemplateError`, `ReportingPathUnavailable`, and an untyped pre-flight failure; (b) Claudine's top-level handler, for an error with no classification at all, prints the `internal/bug` entry and then the error's own text as a second, unclassified entry, so that text is not lost. Alternatives: enumerate the invariants as a closed enum (every new site must then edit the template), or give each of the author-reachable cases in (a) its own classification. Reclassifying means new producer arms and tests per case; nothing else depends on the current choice.

        Review correction (2026-12-06): this item also listed `LinkingError`, `Sqlite`, and `PolicyApplyFailed` as `internal/bug`. The current `claudine/lib/src/diagnostics/user_events.rs::from_claudine_error` match instead assigns them `system/file/not-writable`, `system/file/not-readable`, and `system/file/not-writable`, respectively. Verified by reading those match arms; they do not send an invariant. The other statements in this item have not been broadened by this correction.
    - |-
        Phase 5: I reclassified one warning rather than let it lose its text. A customized inline guardrails file that still contains retired response-harvesting instructions used to reach the user as `internal/bug` with the full sentence as its reason; after migration it would have said only that an internal check failed. It is now `config/invalid-value` with `reason: retired_guardrails` and `consequence: preserved`, at warning grade, located at the guardrails file, and the template gives the migration advice. The plan adds no classifications and I added none; I added one token to an existing template. The alternative is to leave it on `internal/bug` (wrong: it is the author's file, not a defect) or add a dedicated code. Reverting touches `claudine/lib/src/composition/guardrails.rs::retired_guardrails_warning`, one template block, one producer-index entry, and two tests.
    - |-
        Phase 5: these templates write all supporting evidence themselves, so the display notes producers used to attach to shell, system, and internal events (command stderr, suggested approval rules, `io error: …` lines) were removed rather than shown twice. Facts that had no typed form were dropped instead of quoted: the blacklist rule's own sentence (for example that commands starting with `mkfs` are dangerous; the event now names only the command, and the dry-run footer still shows the rule), the line number of a shell command whose position in the file is not proven (the location has only the file), the `failure: io` row of `md hash` for a candidate that cannot be probed, the task label on a sequence task's shell event, the autocomplete query, the free-text message of a shell resolution failure that has no typed source, the dry-run selection trace's per-link explanation, and the picker-default and `opencode models` tips. Each can be restored by typing the fact at its source (the blacklist check returns a plain string that Claudine also consumes, so that one touches both packages).
    - |-
        Phase 5: three behavior changes beyond wording that came with typing the shell facts in Claudine. (1) A lifecycle shell command that fails template resolution with a typed cause now reports Darkmatter's own event for that cause, so its code can be `shell/malformed` or an `expression/*` code where it was always `shell/failed`; a document handler matching `err.code == 'shell/failed'` for those cases stops matching. (2) A command that first appears after shell approval closed is still classified `shell/failed`, now with `reason: approval_closed`; `shell/not-approved` would describe it better but would change which lifecycle event fires, so I left the code alone. (3) A sequence's changed-approval refusal lists the changed commands as a typed list. Reverting (1) is one arm in `claudine/lib/src/composition/error/user_events.rs` plus a small source change in `darkmatter/lib/src/lifecycle/preflight/shell_walk.rs`.
    - |-
        Phase 5: a few test expectations now assert less than before because the fact they checked is no longer in the message: two `sequence_frozen_graph` tests no longer assert the prompt file name (the `agent/missing` message names the task), `dry_run_discovery_shapes` asserts `topic` instead of `frontmatter.topic`, `implement_plan_commit_message` asserts only that approval is needed, and one DMLS hover test checks a nested `string` member because no shipped template has a nested list member any more. The half of `user_event_templates`' legacy test that proved unread declarations are downgraded for a legacy template was replaced by a check that no shipped template is legacy; the downgrade code path is now unreachable and goes away with the constant in Phase 6. If a reviewer wants the dropped facts asserted, they must first be restored as typed facts (see the previous item).
    - |-
        Phase 5: `SessionTainted` sends its `cause` as `provider_message`, which the template introduces as the provider's words. The cause is normally the provider's earlier error text, but two detectors fall back to Claudine's own wording (`result.is_error=true on success envelope`, `stream error frame`) when the provider gave none. I kept one field. The alternative is to omit the quotation when the detector had no provider text, which needs the signal to say which case it is (a change to `claudine-catalog-types`).
    - |-
        Phase 6: an unread declared fact is now a hard error for every template, with no exemption list. A template that declares a detail field and never reads it (and gives no `detail-usage` reason) fails to load and falls back to the literal "could not be prepared" text. The plan asked for exactly this; the alternative was to keep an empty exemption list as a migration aid. Redoing it means restoring the list and the downgrade branch in `template/usage.rs`.
    - |-
        Phase 6: a classified entry no longer shows source text on its own. Before, every entry with a known line printed that one line under the message. Now source text appears only where the template writes `::code {{ err.location }}`; an entry whose template places nothing keeps only its `file:line` link. This is what the spec decided. It also applies to the literal fallback entry, which now shows the fallback sentence and the location link but no source line; the alternative was to keep the automatic line for fallback entries only, which would cost a second code path in `presentation.rs`.
    - |-
        Phase 6: when a producer captured only a single source line (not the whole surrounding site), that line still fills the template's placement. The plan's Phase 1 test assumed a placement with no captured site shows nothing; with the automatic line removed, that reading would have dropped the source line from every producer that has not been moved to site capture (most link, image, and expression producers). I kept the line and rewrote the test to "a one-line capture fills the placement; no capture places nothing". Redoing it the strict way means deleting the `CapturedSite::from_excerpt` fallback in `catalog.rs::source_for` and accepting that those entries show no source text until their producers capture a site.
    - |-
        Phase 6: producer-written `hint:` lines and free-text record notes never reach a classified entry now; the template's own sentences are the only guidance. Some specific advice was lost because no typed fact carried it and I did not add one: where to supply a missing sequence input ("add `topic` to `with:` beside `prompt:` in review.yaml"), the reason a file picker refused ("autocomplete requires an interactive terminal", "no files matched autocomplete query"), the name of the supplier ("a lifecycle set earlier in the run" now reads "The value comes from a setter."), which flag sets a model ("pass --model"), an example repair line ("prompt: Review this draft."), "a real run skips it", "such as spec=deep/spec.md", and in Darkmatter "or set doc in the frontmatter", "between the leading --- markers", and "(or baseline schema)". One result is arguably wrong rather than merely shorter: in a redirected (non-interactive) run where the picker could not open, the message now says the document "does not exist". Restoring any of these means adding a typed fact to the producer and a `::block` to the template; the picker case is the one I would do first.
    - |-
        Phase 6: the short producer rows under a message (`failure: no-match`, `allowed by: …`, `property: …`, the resolver's source row, Claudine's notes) are kept for every family except references (`transclude`, `link`, `image`) and `shell`, `system`, `internal`, whose templates state that evidence themselves. I first removed them everywhere and put them back, because the rows carry facts that are not in typed detail (for example which rule allowed a command). They now print after a placed excerpt rather than before it. The alternative is to type each of those facts and drop the rows, which is a per-producer migration of roughly the size of one earlier phase.
    - |-
        Phase 6: `find_files()` and the other glob-reading functions reported the literal fallback text when a pattern was refused, because their producer still sent an English sentence as `reason`. I typed the refusal instead of leaving it: `expression/arguments/invalid-value` gained the reasons `invalid_glob`, `malformed_prefix`, `no_positive_pattern` and `expression/not-allowed` gained `rejected_prefix`, `relative_tree_escape`, `outside_repository`, `unresolvable`, `invalid_context`, with one sentence each, a producer contract (`darkmatter.expression_glob`), and two tests through the real producer. This adds reason tokens the plan's ledger did not list. Redoing it means choosing different codes for these refusals; the tokens are only read by these two templates.
    - |-
        Phase 6: the `md` file-argument advice about sigils moved from a `hint:` row written by the CLI into the two parameter templates (`parameters/missing-file`, `parameters/malformed-path`), so it is now part of the JSON `message` and of `err.message` too. The sentence appears whenever a file argument is missing, including a plain misspelled path with no sigil, where it is slightly off topic. The alternative is a typed `sigil` fact so the sentence shows only for `@`, `&`, `^` arguments; that is a small producer change in `darkmatter/cli/src/io/mod.rs`.
    - |-
        Phase 6: a placed excerpt's link keeps the heading anchor (`doc.md#usage`) from the proven location even when the line and column come from a different, column-bearing source. Without this, four reference-report tests and two Markdown baselines lost their anchors. No alternative was considered; it restores earlier behavior.
    - |-
        Phase 6: the gallery (`darkmatter/lib/tests/fixtures/user_event_gallery.md`) shows six views per entry (terminal, HTML, editor Markdown, editor plain text, JSON, lifecycle `err`) and 182 entries: one per template plus focused cases. No shipped template places an excerpt at a related or cause location (all 130 placements target `err.location`), so the gallery's related and cause placement cases use test-only templates. If a shipped related placement is wanted, a template has to be chosen for it.
    - |-
        Phase 6: three presentation oddities are left as they are and visible in the gallery. A multi-line value (such as command stderr) written by `{{ … }}` collapses to one paragraph; the editor Markdown view escapes backticks that a template builds by string concatenation; and terminal wrapping can break inside a code span after a hyphen. Fixing the first needs a decision on how a template asks for a literal block.
    - |-
        Phase 6: two Claudine test names still describe a hint that is no longer shown (`a_referenced_task_names_the_file_that_accepts_its_missing_input`, `a_group_prompt_leg_accepts_the_mapping_named_in_the_missing_input_hint`). Their bodies were changed to assert the template message and typed detail. I did not rename them, to keep the diff reviewable; renaming is a two-line change each.
    - |-
        Phase 6: macOS evidence was gathered by running each area's `just test` directly in the rig's standing clone over SSH, not by `just cross-check --os macos`, which stops on that rig with `just: command not found` before any test (the rig's login PATH lacks Homebrew). The repository's `os` skill documents this direct run. It tests the same tree but skips the archive and verifier steps the cross-check adds. The alternative was to report macOS as untested, as Phase 5 did; because macOS had never run for this fix, that would have hidden twelve failing tests.
    - |-
        Phase 6: twelve tests failed on macOS only, and I changed the tests, not the product. Six looked for a sentence in 80-column terminal output and macOS's longer temp path moved the line break into the sentence; they now collapse line breaks and the bar before looking. Five compared a reported path with an expectation in the other spelling (`/var/…` against `/private/var/…`). One (`http_connection_failure_is_unreachable`) expected a refused connection from a port that is bound but not listening, which macOS times out on; it now connects to a port that was just closed, which leaves a very small chance that another process takes the port first. One of the path fixes deserves a look: `a_disappeared_executable_names_its_selected_row` showed that on macOS the reported file of a re-read sourced sequence keeps the `/var/…` spelling while the test expected the canonical one; I made the test compare canonical forms on both sides instead of deciding which spelling the product should report. Deciding that would mean choosing a spelling rule for `SequenceSite.file` and is outside this fix.
source_files_during_phase_1:
    - "claudine/cli/src/commands/document_check/outcome.rs"
    - "claudine/cli/src/commands/wrap/harness_orch/loop_control.rs"
    - "claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/retry_resume.rs"
    - "claudine/cli/src/commands/wrap/harness_orch/session_key/tests.rs"
    - "claudine/cli/src/output/error_walker.rs"
    - "claudine/cli/tests/l1/compose_initialize_staged_boot.rs"
    - "claudine/cli/tests/l1/dry_run_root_independent.rs"
    - "claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs"
    - "claudine/cli/tests/l1/lifecycle_directive_matrix.rs"
    - "claudine/cli/tests/l1/lifecycle_initialize_zero_attempts.rs"
    - "claudine/cli/tests/l1/lifecycle_traces.rs"
    - "claudine/cli/tests/l1/loop_break.rs"
    - "claudine/cli/tests/l1/sequence_containers.rs"
    - "claudine/cli/tests/l1/sequence_grammar_matrix.rs"
    - "claudine/cli/tests/level2/level2_inline_compose_mismatch_capture.rs"
    - "claudine/cli/tests/level2/level2_lifecycle_control.rs"
    - "claudine/cli/tests/level2/level2_removed_validation_key_capture.rs"
    - "claudine/docs/providers/dispatch-inventory.json"
    - "claudine/lib/generated/globals.lifecycle.json"
    - "claudine/lib/generated/shipped.json"
    - "claudine/lib/src/composition/coordinator/active.rs"
    - "claudine/lib/src/composition/coordinator/mod.rs"
    - "claudine/lib/src/composition/coordinator/tests.rs"
    - "claudine/lib/src/composition/error/mod.rs"
    - "claudine/lib/src/composition/error/render/lifecycle.rs"
    - "claudine/lib/src/composition/error/tests.rs"
    - "claudine/lib/src/composition/error/user_events.rs"
    - "claudine/lib/src/composition/error/user_events/tests.rs"
    - "claudine/lib/src/composition/frontmatter_excerpt.rs"
    - "claudine/lib/src/composition/lifecycle/context.rs"
    - "claudine/lib/src/composition/lifecycle/executor.rs"
    - "claudine/lib/src/composition/lifecycle/mod.rs"
    - "claudine/lib/src/composition/mod.rs"
    - "claudine/lib/src/composition/prepare.rs"
    - "claudine/lib/src/composition/report_diagnostics/failure.rs"
    - "claudine/lib/src/composition/report_diagnostics/tests.rs"
    - "claudine/lib/src/diagnostics/restored.rs"
    - "claudine/lib/src/diagnostics/user_events.rs"
    - "darkmatter/cli/src/commands/compose/lifecycle.rs"
    - "darkmatter/cli/tests/fixtures/findings/notes_json.json"
    - "darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_json.txt"
    - "darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_json.txt"
    - "darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_json.txt"
    - "darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_missing_input_json.txt"
    - "darkmatter/cli/tests/l1/compose_lifecycle.rs"
    - "darkmatter/cli/tests/l1/output_envelope.rs"
    - "darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs"
    - "darkmatter/dmls/src/diagnostics/document_events.rs"
    - "darkmatter/dmls/src/diagnostics/frontmatter.rs"
    - "darkmatter/dmls/src/diagnostics/observed.rs"
    - "darkmatter/dmls/src/overlay/analysis.rs"
    - "darkmatter/dmls/src/providers/dsl.rs"
    - "darkmatter/dmls/src/providers/frontmatter.rs"
    - "darkmatter/dmls/src/providers/mod.rs"
    - "darkmatter/dmls/src/workspace/documents.rs"
    - "darkmatter/dmls/tests/fixtures/response_contracts/a3_diagnostics.json"
    - "darkmatter/dmls/tests/fixtures/response_contracts/a3_lifecycle_faults.json"
    - "darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json"
    - "darkmatter/dmls/tests/l1/document_user_events.rs"
    - "darkmatter/dmls/tests/l1/user_event_occurrences.rs"
    - "darkmatter/dmls/tests/l1/user_event_templates.rs"
    - "darkmatter/lib/examples/user_event_gallery.rs"
    - "darkmatter/lib/generated/shipped.json"
    - "darkmatter/lib/src/findings/presentation/entry.rs"
    - "darkmatter/lib/src/findings/presentation/mod.rs"
    - "darkmatter/lib/src/findings/sink.rs"
    - "darkmatter/lib/src/lifecycle/executor.rs"
    - "darkmatter/lib/src/markdown/compose/expression/binding.rs"
    - "darkmatter/lib/src/markdown/compose/expression/diagnostics.rs"
    - "darkmatter/lib/src/markdown/compose/expression/functions/mod.rs"
    - "darkmatter/lib/src/markdown/compose/expression/mod.rs"
    - "darkmatter/lib/src/markdown/compose/report_diagnostics.rs"
    - "darkmatter/lib/src/markdown/compose/value_origin.rs"
    - "darkmatter/lib/src/user_events/catalog.rs"
    - "darkmatter/lib/src/user_events/classification.rs"
    - "darkmatter/lib/src/user_events/classification_table.rs"
    - "darkmatter/lib/src/user_events/document.rs"
    - "darkmatter/lib/src/user_events/document_schema.rs"
    - "darkmatter/lib/src/user_events/embedded_templates.rs"
    - "darkmatter/lib/src/user_events/execution.rs"
    - "darkmatter/lib/src/user_events/mod.rs"
    - "darkmatter/lib/src/user_events/presentation.rs"
    - "darkmatter/lib/src/user_events/record.rs"
    - "darkmatter/lib/src/user_events/template/expressions.rs"
    - "darkmatter/lib/src/user_events/template/mod.rs"
    - "darkmatter/lib/src/user_events/template/schema.rs"
    - "darkmatter/lib/tests/fixtures/user_event_gallery.md"
    - "darkmatter/lib/tests/l1/diagnostic_excerpts.rs"
    - "darkmatter/lib/tests/l1/execution_user_events.rs"
    - "darkmatter/lib/tests/l1/main.rs"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_warning_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_reference_missing_document_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_slot_network_denied_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_json.snap"
    - "darkmatter/lib/tests/l1/user_event_authoring.rs"
    - "darkmatter/lib/tests/l1/user_event_catalog.rs"
    - "darkmatter/lib/tests/l1/user_event_occurrences.rs"
    - "darkmatter/lib/tests/l1/user_event_presentation.rs"
    - "darkmatter/lib/tests/l1/user_event_records.rs"
    - "darkmatter/lib/tests/l1/user_event_templates.rs"
    - "darkmatter/schemas/partials/classification.yaml"
    - "darkmatter/schemas/partials/error.yaml"
    - "darkmatter/schemas/partials/user-event-template.yaml"
    - "darkmatter/schemas/partials/user-event.yaml"
    - "darkmatter/user-events/lifecycle/not-allowed/event.md"
    - "simplified-schema/lib/src/positions.rs"
    - "simplified-schema/lib/tests/l1/main.rs"
    - "darkmatter/dmls/src/providers/frontmatter/event_template.rs"
    - "darkmatter/lib/src/user_events/producer_contracts.rs"
    - "darkmatter/lib/src/user_events/source.rs"
    - "darkmatter/lib/src/user_events/template/completion.rs"
    - "darkmatter/lib/src/user_events/template/directives.rs"
    - "darkmatter/lib/src/user_events/template/usage.rs"
    - "darkmatter/lib/tests/l1/captured_excerpts.rs"
    - "darkmatter/lib/tests/l1/user_event_lifecycle_refusals.rs"
    - "darkmatter/user-events/lifecycle/not-allowed/resume/event.md"
    - "darkmatter/user-events/lifecycle/not-allowed/shell/event.md"
    - "simplified-schema/lib/tests/l1/exact_ranges.rs"
    - "claudine/cli/tests/l1/snapshots/ (45 insta snapshots: dry_run_check, error_renderer_corpus)"
    - "darkmatter/user-events/**/event.md (all other 153 templates: mechanical `err.` root prefix)"
docs_updated_during_phase_1:
    - "claudine/docs/topics/composition.md"
    - "claudine/docs/topics/error-architecture.md"
    - "claudine/docs/topics/flow-control/flow-control-reference.md"
    - "claudine/docs/topics/flow-control/flow-control.md"
    - "claudine/docs/topics/pre-flight-checks.md"
    - "darkmatter/docs/cli/data-contracts.md"
    - "darkmatter/docs/errors/README.md"
    - "darkmatter/docs/errors/message-standard.md"
    - "darkmatter/docs/errors/user-events.md"
    - "darkmatter/docs/topics/lifecycle/error-handling.md"
    - "darkmatter/docs/topics/lifecycle/index.md"
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - ".claude/skills/claudine/SKILL.md"
    - ".claude/skills/darkmatter/errors.md"
    - ".claude/skills/darkmatter/user-events.md"
    - "claudine/docs/use-skills/use-claudine/lifecycle.md"
    - "darkmatter/docs/use-skills/use-darkmatter/authoring.md"
packages:
    - "darkmatter"
    - "darkmatter-cli"
    - "darkmatter-lsp"
    - "claudine"
    - "claudine-cli"
    - "simplified-schema"
    - "renderable"
source_files_during_phase_2:
    - "claudine/cli/src/commands/document_check/choice.rs"
    - "claudine/cli/src/commands/document_check/keys.rs"
    - "claudine/cli/src/commands/document_check/mod.rs"
    - "claudine/cli/src/commands/document_check/tasks.rs"
    - "claudine/cli/src/commands/wrap/launch_plan/tests.rs"
    - "claudine/cli/src/commands/wrap/profile/opencode.rs"
    - "claudine/cli/src/commands/wrap/profile/resolve.rs"
    - "claudine/cli/src/commands/wrap/profile/tests/apply_yolo.rs"
    - "claudine/cli/src/commands/wrap/resume.rs"
    - "claudine/cli/src/output/error_report.rs"
    - "claudine/cli/src/output/error_report/tests.rs"
    - "claudine/cli/src/output/error_walker.rs"
    - "claudine/cli/src/output/error_walker/tests.rs"
    - "claudine/cli/tests/l1/agent_cwd.rs"
    - "claudine/cli/tests/l1/compose_caller_file_provenance.rs"
    - "claudine/cli/tests/l1/compose_named_type_import.rs"
    - "claudine/cli/tests/l1/compose_removed_validation_keys.rs"
    - "claudine/cli/tests/l1/compose_schema_cli.rs"
    - "claudine/cli/tests/l1/dry_run_authored_trails.rs"
    - "claudine/cli/tests/l1/dry_run_body_mode.rs"
    - "claudine/cli/tests/l1/dry_run_body_source.rs"
    - "claudine/cli/tests/l1/dry_run_check.rs"
    - "claudine/cli/tests/l1/dry_run_file_choices.rs"
    - "claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs"
    - "claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs"
    - "claudine/cli/tests/l1/dry_run_launch_values.rs"
    - "claudine/cli/tests/l1/dry_run_network_approval.rs"
    - "claudine/cli/tests/l1/dry_run_one_row_per_cause.rs"
    - "claudine/cli/tests/l1/dry_run_root_independent.rs"
    - "claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs"
    - "claudine/cli/tests/l1/dry_run_schema_reference_template.rs"
    - "claudine/cli/tests/l1/entry_point_parity.rs"
    - "claudine/cli/tests/l1/guarded_shell_values.rs"
    - "claudine/cli/tests/l1/inline_compose_indented_frontmatter.rs"
    - "claudine/cli/tests/l1/invalid_trigger_warnings.rs"
    - "claudine/cli/tests/l1/level1_compose_autocomplete_failure_pty.rs"
    - "claudine/cli/tests/l1/level1_provided_partial_file_pty.rs"
    - "claudine/cli/tests/l1/level1_review_router_partial_pty.rs"
    - "claudine/cli/tests/l1/literal_glob_hint.rs"
    - "claudine/cli/tests/l1/loop_config_matrix.rs"
    - "claudine/cli/tests/l1/provider_tail_launch.rs"
    - "claudine/cli/tests/l1/section_value_origin.rs"
    - "claudine/cli/tests/l1/sequence_frozen_graph.rs"
    - "claudine/cli/tests/l1/sequence_grammar_matrix.rs"
    - "claudine/cli/tests/l1/sequence_preflight_baselines.rs"
    - "claudine/cli/tests/l1/sequence_schema.rs"
    - "claudine/cli/tests/l1/sequence_shell_templates.rs"
    - "claudine/cli/tests/l1/sequence_sources_cli.rs"
    - "claudine/cli/tests/l1/shell_missing_values.rs"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_yaml_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__05-frontmatter-yaml-syntax.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__08-required-input-missing.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__09-schema-type-mismatch.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo-live.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo.snap"
    - "claudine/cli/tests/l1/supplied_value_origin.rs"
    - "claudine/cli/tests/l1/wrap_basics.rs"
    - "claudine/cli/tests/l1/wrap_compose_validation.rs"
    - "claudine/docs/providers/dispatch-inventory.json"
    - "claudine/lib/generated/globals.lifecycle.json"
    - "claudine/lib/src/composition/closure.rs"
    - "claudine/lib/src/composition/closure/tests.rs"
    - "claudine/lib/src/composition/error/tests.rs"
    - "claudine/lib/src/composition/error/user_events.rs"
    - "claudine/lib/src/composition/error/user_events/tests.rs"
    - "claudine/lib/src/composition/prepare/tests.rs"
    - "claudine/lib/src/composition/registration/published.rs"
    - "claudine/lib/src/composition/report_diagnostics/failure.rs"
    - "claudine/lib/src/composition/report_diagnostics/warning.rs"
    - "claudine/lib/src/composition/schema/translate.rs"
    - "claudine/lib/src/config/json_conversion.rs"
    - "claudine/lib/src/config/load.rs"
    - "claudine/lib/src/diagnostics/user_events.rs"
    - "claudine/lib/src/diagnostics/user_events/tests.rs"
    - "darkmatter/cli/src/commands/compose.rs"
    - "darkmatter/cli/src/commands/init.rs"
    - "darkmatter/cli/src/io/mod.rs"
    - "darkmatter/cli/src/io/tests.rs"
    - "darkmatter/cli/tests/fixtures/error_renderer/md-compose-05-frontmatter-yaml-syntax.stderr.txt"
    - "darkmatter/cli/tests/fixtures/error_renderer/md-compose-08-required-input-missing.stderr.txt"
    - "darkmatter/cli/tests/fixtures/error_renderer/md-compose-09-schema-type-mismatch.stderr.txt"
    - "darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_missing_input_json.txt"
    - "darkmatter/cli/tests/l1/clean_frontmatter.rs"
    - "darkmatter/cli/tests/l1/compose_host_scope.rs"
    - "darkmatter/cli/tests/l1/compose_inclusion_failure_findings.rs"
    - "darkmatter/cli/tests/l1/compose_lifecycle_approval.rs"
    - "darkmatter/cli/tests/l1/compose_refs_and_missing.rs"
    - "darkmatter/cli/tests/l1/compose_remedy_matrix.rs"
    - "darkmatter/cli/tests/l1/compose_schema.rs"
    - "darkmatter/cli/tests/l1/compose_setters.rs"
    - "darkmatter/cli/tests/l1/compose_shell.rs"
    - "darkmatter/cli/tests/l1/compose_shell_template.rs"
    - "darkmatter/cli/tests/l1/compose_state_set.rs"
    - "darkmatter/cli/tests/l1/diagnostic_positions.rs"
    - "darkmatter/cli/tests/l1/dynamic_schema_slots.rs"
    - "darkmatter/cli/tests/l1/error_renderer_corpus.rs"
    - "darkmatter/cli/tests/l1/host_registration.rs"
    - "darkmatter/cli/tests/l1/invalid_trigger_warnings.rs"
    - "darkmatter/cli/tests/l1/list_data.rs"
    - "darkmatter/cli/tests/l1/load_data.rs"
    - "darkmatter/cli/tests/l1/output_envelope.rs"
    - "darkmatter/cli/tests/l1/policy_verbs.rs"
    - "darkmatter/cli/tests/l1/property_paths.rs"
    - "darkmatter/cli/tests/l1/render_dispatch.rs"
    - "darkmatter/cli/tests/l1/render_style_acceptance.rs"
    - "darkmatter/cli/tests/l1/render_style_wiring.rs"
    - "darkmatter/cli/tests/l1/schema_key_hints.rs"
    - "darkmatter/cli/tests/l1/schema_recursive.rs"
    - "darkmatter/cli/tests/l1/schema_trigger_rename.rs"
    - "darkmatter/cli/tests/l1/schema_triggers.rs"
    - "darkmatter/cli/tests/l1/schema_validate_baseline_selection.rs"
    - "darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs"
    - "darkmatter/dmls/src/diagnostics/frontmatter.rs"
    - "darkmatter/dmls/src/diagnostics/yaml_document.rs"
    - "darkmatter/dmls/src/overlay/mod.rs"
    - "darkmatter/dmls/tests/common/mod.rs"
    - "darkmatter/dmls/tests/fixtures/response_contracts/a3_lifecycle_faults.json"
    - "darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json"
    - "darkmatter/dmls/tests/l1/document_user_events.rs"
    - "darkmatter/dmls/tests/l1/lifecycle_list_errors.rs"
    - "darkmatter/dmls/tests/l1/registered_error_codes.rs"
    - "darkmatter/dmls/tests/l1/suggest_constraint_phase1.rs"
    - "darkmatter/dmls/tests/l1/user_event_templates.rs"
    - "darkmatter/dmls/tests/l1/yaml_document_catalog_editor.rs"
    - "darkmatter/lib/src/config/init.rs"
    - "darkmatter/lib/src/config/load.rs"
    - "darkmatter/lib/src/config/load/entries.rs"
    - "darkmatter/lib/src/config/load/error.rs"
    - "darkmatter/lib/src/config/load/reference.rs"
    - "darkmatter/lib/src/config/migration.rs"
    - "darkmatter/lib/src/config/network.rs"
    - "darkmatter/lib/src/config/permissions.rs"
    - "darkmatter/lib/src/config/registration.rs"
    - "darkmatter/lib/src/config/registration/bundle.rs"
    - "darkmatter/lib/src/config/registration/manifest.rs"
    - "darkmatter/lib/src/config/registration/namespaces.rs"
    - "darkmatter/lib/src/config/registration/selection.rs"
    - "darkmatter/lib/src/config/schema.rs"
    - "darkmatter/lib/src/findings/presentation/entry.rs"
    - "darkmatter/lib/src/findings/reference.rs"
    - "darkmatter/lib/src/markdown/compose/context/capture/changes.rs"
    - "darkmatter/lib/src/markdown/compose/expression/data/contract.rs"
    - "darkmatter/lib/src/markdown/compose/expression/data/error.rs"
    - "darkmatter/lib/src/markdown/compose/expression/diagnostics.rs"
    - "darkmatter/lib/src/markdown/compose/expression/error.rs"
    - "darkmatter/lib/src/markdown/compose/link_normalization.rs"
    - "darkmatter/lib/src/markdown/compose/remote_fetch.rs"
    - "darkmatter/lib/src/markdown/compose/report_diagnostics.rs"
    - "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs"
    - "darkmatter/lib/src/markdown/compose/setters.rs"
    - "darkmatter/lib/src/markdown/errors/blocks.rs"
    - "darkmatter/lib/src/markdown/hash/mod.rs"
    - "darkmatter/lib/src/markdown/hash/write.rs"
    - "darkmatter/lib/src/markdown/lists/declaration.rs"
    - "darkmatter/lib/src/markdown/lists/error.rs"
    - "darkmatter/lib/src/markdown/lists/render.rs"
    - "darkmatter/lib/src/markdown/mod.rs"
    - "darkmatter/lib/src/markdown/types.rs"
    - "darkmatter/lib/src/style/layer.rs"
    - "darkmatter/lib/src/user_events/catalog.rs"
    - "darkmatter/lib/src/user_events/document_schema.rs"
    - "darkmatter/lib/src/user_events/execution.rs"
    - "darkmatter/lib/src/user_events/presentation.rs"
    - "darkmatter/lib/src/user_events/producer_contracts.rs"
    - "darkmatter/lib/src/user_events/template/schema.rs"
    - "darkmatter/lib/tests/fixtures/user_event_gallery.md"
    - "darkmatter/lib/tests/l1/document_data_events.rs"
    - "darkmatter/lib/tests/l1/document_schema_events.rs"
    - "darkmatter/lib/tests/l1/document_user_events.rs"
    - "darkmatter/lib/tests/l1/execution_user_events.rs"
    - "darkmatter/lib/tests/l1/inline_document_text.rs"
    - "darkmatter/lib/tests/l1/list_error_catalog.rs"
    - "darkmatter/lib/tests/l1/main.rs"
    - "darkmatter/lib/tests/l1/recursive_schema_types.rs"
    - "darkmatter/lib/tests/l1/schema_aggregate_events.rs"
    - "darkmatter/lib/tests/l1/schema_expression_syntax_checks.rs"
    - "darkmatter/lib/tests/l1/schema_grammar_descriptors.rs"
    - "darkmatter/lib/tests/l1/schemas_alphanumeric_check_cache.rs"
    - "darkmatter/lib/tests/l1/schemas_named_type_merge.rs"
    - "darkmatter/lib/tests/l1/schemas_union_postfix.rs"
    - "darkmatter/lib/tests/l1/shared_acyclic_selection.rs"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_plain.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_plain.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_slot_network_denied_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_slot_network_denied_plain.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_plain.snap"
    - "darkmatter/lib/tests/l1/trigger_spelling_guard.rs"
    - "darkmatter/lib/tests/l1/user_event_catalog.rs"
    - "darkmatter/lib/tests/l1/user_event_config_producers.rs"
    - "darkmatter/lib/tests/l1/user_event_parameters_producers.rs"
    - "darkmatter/lib/tests/l1/user_event_schema_producers.rs"
    - "darkmatter/user-events/config/invalid-value/event.md"
    - "darkmatter/user-events/config/malformed-path/event.md"
    - "darkmatter/user-events/config/malformed/event.md"
    - "darkmatter/user-events/config/missing-file/event.md"
    - "darkmatter/user-events/frontmatter/malformed/event.md"
    - "darkmatter/user-events/integration/always-true/event.md"
    - "darkmatter/user-events/integration/ambiguous/event.md"
    - "darkmatter/user-events/integration/conflict/event.md"
    - "darkmatter/user-events/integration/malformed/event.md"
    - "darkmatter/user-events/integration/missing-file/event.md"
    - "darkmatter/user-events/integration/not-approved/event.md"
    - "darkmatter/user-events/list/cycle/event.md"
    - "darkmatter/user-events/list/empty/event.md"
    - "darkmatter/user-events/list/invalid-type/event.md"
    - "darkmatter/user-events/list/invalid-value/event.md"
    - "darkmatter/user-events/list/malformed/event.md"
    - "darkmatter/user-events/list/missing/event.md"
    - "darkmatter/user-events/list/not-allowed/event.md"
    - "darkmatter/user-events/list/runaway/event.md"
    - "darkmatter/user-events/list/unknown/event.md"
    - "darkmatter/user-events/parameters/ambiguous/event.md"
    - "darkmatter/user-events/parameters/invalid-type/event.md"
    - "darkmatter/user-events/parameters/invalid-value/event.md"
    - "darkmatter/user-events/parameters/malformed-path/event.md"
    - "darkmatter/user-events/parameters/missing-file/event.md"
    - "darkmatter/user-events/parameters/missing/event.md"
    - "darkmatter/user-events/parameters/removed/event.md"
    - "darkmatter/user-events/parameters/unknown/event.md"
    - "darkmatter/user-events/schema/conflict/event.md"
    - "darkmatter/user-events/schema/cycle/event.md"
    - "darkmatter/user-events/schema/empty/event.md"
    - "darkmatter/user-events/schema/invalid-type/event.md"
    - "darkmatter/user-events/schema/malformed-path/event.md"
    - "darkmatter/user-events/schema/malformed/event.md"
    - "darkmatter/user-events/schema/missing-file/event.md"
    - "darkmatter/user-events/schema/not-allowed/event.md"
    - "darkmatter/user-events/schema/not-approved/event.md"
    - "darkmatter/user-events/schema/not-readable/event.md"
    - "darkmatter/user-events/schema/unknown/event.md"
    - "simplified-schema/lib/src/coercion/engine.rs"
    - "simplified-schema/lib/src/coercion/mod.rs"
    - "simplified-schema/lib/src/envelope.rs"
    - "simplified-schema/lib/src/errors.rs"
    - "simplified-schema/lib/src/lib.rs"
    - "simplified-schema/lib/src/resolve.rs"
    - "simplified-schema/lib/src/resolve/inspect.rs"
    - "simplified-schema/lib/src/resolve/recursive.rs"
    - "simplified-schema/lib/src/resolve/select.rs"
    - "simplified-schema/lib/src/schema/layer.rs"
    - "simplified-schema/lib/src/schema/mod.rs"
    - "simplified-schema/lib/src/simplified/convert.rs"
    - "simplified-schema/lib/src/simplified/source.rs"
    - "simplified-schema/lib/src/simplified/standalone.rs"
    - "simplified-schema/lib/src/triggers/assemble.rs"
    - "simplified-schema/lib/src/triggers/envelope.rs"
    - "simplified-schema/lib/src/validate.rs"
    - "simplified-schema/lib/src/validation.rs"
    - "simplified-schema/lib/src/yaml_documents/load.rs"
    - "simplified-schema/lib/src/yaml_documents/registry.rs"
    - "simplified-schema/lib/tests/l1/isolated_constraint.rs"
    - "simplified-schema/lib/tests/l1/object_composition.rs"
    - "simplified-schema/lib/tests/l1/shared_error_order.rs"
docs_updated_during_phase_2:
    - "claudine/docs/cli/sequence.md"
    - "claudine/docs/topics/composition.md"
    - "claudine/docs/topics/configuration.md"
    - "claudine/docs/topics/flow-control/looping.md"
    - "claudine/docs/topics/flow-control/sequences.md"
    - "claudine/docs/topics/schemas.md"
    - "darkmatter/docs/cli/data-contracts.md"
    - "darkmatter/docs/cli/hash.md"
    - "darkmatter/docs/cli/init.md"
    - "darkmatter/docs/cli/policy.md"
    - "darkmatter/docs/errors/README.md"
    - "darkmatter/docs/errors/composition-problems.md"
    - "darkmatter/docs/errors/file-reference-failures.md"
    - "darkmatter/docs/errors/user-events.md"
    - "darkmatter/docs/topics/configuration.md"
    - "darkmatter/docs/topics/host-registration.md"
    - "darkmatter/docs/topics/list-documents.md"
    - "darkmatter/docs/topics/loading-data.md"
    - "darkmatter/docs/topics/permissions.md"
    - "darkmatter/docs/topics/schemas/definition.md"
    - "darkmatter/docs/topics/schemas/schema-slots.md"
    - "darkmatter/docs/topics/schemas/schema-triggers.md"
    - "simplified-schema/docs/topics/diagnostics.md"
    - "simplified-schema/docs/topics/language/objects-and-named-types.md"
    - "simplified-schema/docs/topics/simplified-schema-struct.md"
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - ".claude/skills/claudine/SKILL.md"
    - ".claude/skills/darkmatter/SKILL.md"
    - ".claude/skills/darkmatter/errors.md"
    - ".claude/skills/darkmatter/frontmatter.md"
    - ".claude/skills/darkmatter/schema.md"
    - ".claude/skills/darkmatter/user-events.md"
    - ".claude/skills/simplified-schema/SKILL.md"
    - "claudine/docs/use-skills/use-claudine/config.md"
    - "darkmatter/docs/use-skills/use-darkmatter/authoring.md"
    - "darkmatter/docs/use-skills/use-darkmatter/cli.md"
source_files_during_phase_3:
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/src/commands/document_check/preview.rs
- claudine/cli/src/commands/wrap/launch_plan/tests.rs
- claudine/cli/src/output/error_walker/tests.rs
- claudine/cli/tests/l1/compose_cli.rs
- claudine/cli/tests/l1/ctx_per_run.rs
- claudine/cli/tests/l1/current_boundaries.rs
- claudine/cli/tests/l1/current_pid.rs
- claudine/cli/tests/l1/dry_run_authored_trails.rs
- claudine/cli/tests/l1/dry_run_body_sections.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/dry_run_discovery_shapes.rs
- claudine/cli/tests/l1/dry_run_empty_inline_prompt.rs
- claudine/cli/tests/l1/dry_run_missing_inputs.rs
- claudine/cli/tests/l1/dry_run_network_approval.rs
- claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
- claudine/cli/tests/l1/dry_run_recovery_wrappers.rs
- claudine/cli/tests/l1/dry_run_root_independent.rs
- claudine/cli/tests/l1/effective_diagnostic_render.rs
- claudine/cli/tests/l1/error_renderer_corpus.rs
- claudine/cli/tests/l1/inline_prompt_shell_preflight.rs
- claudine/cli/tests/l1/launch_trigger_schemas.rs
- claudine/cli/tests/l1/lifecycle_mixed_span_validation.rs
- claudine/cli/tests/l1/live_recovered_warnings.rs
- claudine/cli/tests/l1/research_sequence_artifacts.rs
- claudine/cli/tests/l1/section_value_origin.rs
- claudine/cli/tests/l1/sequence_errors_cli.rs
- claudine/cli/tests/l1/sequence_grammar_matrix.rs
- claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
- claudine/cli/tests/l1/sequence_live_empty_prompt.rs
- claudine/cli/tests/l1/sequence_preflight_baselines.rs
- claudine/cli/tests/l1/sequence_sources_cli.rs
- claudine/cli/tests/l1/sequence_task_providers.rs
- claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__01-undeclared-property.snap
- claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__02-expression-parse-error.snap
- claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__03-missing-file-transclusion.snap
- claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__04-missing-prologue.snap
- claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__06-unterminated-block.snap
- claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__07-invalid-block-condition.snap
- claudine/cli/tests/l1/task_guards.rs
- claudine/cli/tests/l1/task_input_precedence.rs
- claudine/cli/tests/l1/with_file_provenance.rs
- claudine/cli/tests/l1/wrap_compose_validation.rs
- claudine/cli/tests/level2/level2_invalid_file_reference_capture.rs
- claudine/cli/tests/prompts/shipped_prompt_contract.rs
- claudine/lib/generated/globals.lifecycle.json
- claudine/lib/src/composition/error/empty_prompt.rs
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/render/provider.rs
- claudine/lib/src/composition/error/tests.rs
- claudine/lib/src/composition/error/user_events.rs
- claudine/lib/src/composition/error/user_events/tests.rs
- claudine/lib/src/composition/sequence/grammar.rs
- claudine/lib/src/composition/sequence/task/tests.rs
- claudine/lib/tests/l1/host_catalog.rs
- darkmatter/cli/src/commands/compose/combined.rs
- darkmatter/cli/src/commands/render.rs
- darkmatter/cli/src/render_style.rs
- darkmatter/cli/tests/fixtures/error_renderer/md-compose-01-undeclared-property.stderr.txt
- darkmatter/cli/tests/fixtures/error_renderer/md-compose-02-expression-parse-error.stderr.txt
- darkmatter/cli/tests/fixtures/error_renderer/md-compose-03-missing-file-transclusion.stderr.txt
- darkmatter/cli/tests/fixtures/error_renderer/md-compose-04-missing-prologue.stderr.txt
- darkmatter/cli/tests/fixtures/error_renderer/md-compose-06-unterminated-block.stderr.txt
- darkmatter/cli/tests/fixtures/error_renderer/md-compose-07-invalid-block-condition.stderr.txt
- darkmatter/cli/tests/fixtures/findings/notes_json.json
- darkmatter/cli/tests/fixtures/findings/notes_plain.txt
- darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_json.txt
- darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_markdown.txt
- darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_plain.txt
- darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_json.txt
- darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_markdown.txt
- darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_plain.txt
- darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_json.txt
- darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_plain.txt
- darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_missing_input_json.txt
- darkmatter/cli/tests/l1/collection_blocks.rs
- darkmatter/cli/tests/l1/compose_after_initialize.rs
- darkmatter/cli/tests/l1/compose_call_warnings.rs
- darkmatter/cli/tests/l1/compose_collection_controls.rs
- darkmatter/cli/tests/l1/compose_combined_report.rs
- darkmatter/cli/tests/l1/compose_data_output.rs
- darkmatter/cli/tests/l1/compose_diagnostic_identity.rs
- darkmatter/cli/tests/l1/compose_expression_failures.rs
- darkmatter/cli/tests/l1/compose_file_interpolate.rs
- darkmatter/cli/tests/l1/compose_file_predicates.rs
- darkmatter/cli/tests/l1/compose_foreign_documents.rs
- darkmatter/cli/tests/l1/compose_host_scope.rs
- darkmatter/cli/tests/l1/compose_inclusion_failure_findings.rs
- darkmatter/cli/tests/l1/compose_interpolation.rs
- darkmatter/cli/tests/l1/compose_member_warnings.rs
- darkmatter/cli/tests/l1/compose_missing_target_recovery.rs
- darkmatter/cli/tests/l1/compose_portable_paths.rs
- darkmatter/cli/tests/l1/compose_refs_and_missing.rs
- darkmatter/cli/tests/l1/compose_report_diagnostics.rs
- darkmatter/cli/tests/l1/compose_schema_enhancements.rs
- darkmatter/cli/tests/l1/compose_state_set.rs
- darkmatter/cli/tests/l1/compose_terminal_detection.rs
- darkmatter/cli/tests/l1/compose_transclusion.rs
- darkmatter/cli/tests/l1/compose_unknown_identifiers.rs
- darkmatter/cli/tests/l1/compose_value_provenance.rs
- darkmatter/cli/tests/l1/config_notices.rs
- darkmatter/cli/tests/l1/entry_point_parity.rs
- darkmatter/cli/tests/l1/error_renderer_corpus.rs
- darkmatter/cli/tests/l1/expression_recovery.rs
- darkmatter/cli/tests/l1/layout_style_frontmatter.rs
- darkmatter/cli/tests/l1/link_titles.rs
- darkmatter/cli/tests/l1/literal_glob_hint.rs
- darkmatter/cli/tests/l1/load_data.rs
- darkmatter/cli/tests/l1/output_envelope.rs
- darkmatter/cli/tests/l1/policy_verbs.rs
- darkmatter/cli/tests/l1/reference_report.rs
- darkmatter/cli/tests/l1/render_basic.rs
- darkmatter/cli/tests/l1/render_dispatch.rs
- darkmatter/cli/tests/l1/render_style_carried_warnings.rs
- darkmatter/cli/tests/l1/schema_recursive.rs
- darkmatter/cli/tests/l1/supplied_section_recovery.rs
- darkmatter/cli/tests/l1/user_event_occurrences.rs
- darkmatter/cli/tests/l1/validate_refs.rs
- darkmatter/cli/tests/level2/level2_errors.rs
- darkmatter/cli/tests/level2/level2_reference_report.rs
- darkmatter/dmls/src/diagnostics/call_check.rs
- darkmatter/dmls/src/diagnostics/document_events.rs
- darkmatter/dmls/src/diagnostics/frontmatter.rs
- darkmatter/dmls/src/diagnostics/nested_span.rs
- darkmatter/dmls/src/overlay/directives.rs
- darkmatter/dmls/src/overlay/error_codes.rs
- darkmatter/dmls/src/overlay/mod.rs
- darkmatter/dmls/src/providers/collections.rs
- darkmatter/dmls/src/providers/diagnostics.rs
- darkmatter/dmls/src/providers/dsl.rs
- darkmatter/dmls/src/providers/wiki.rs
- darkmatter/dmls/tests/fixtures/response_contracts/a3_diagnostics.json
- darkmatter/dmls/tests/fixtures/response_contracts/a3_lifecycle_faults.json
- darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
- darkmatter/dmls/tests/l1/document_user_events.rs
- darkmatter/dmls/tests/l1/lifecycle_event_views.rs
- darkmatter/dmls/tests/l1/lifecycle_list_errors.rs
- darkmatter/dmls/tests/l1/lsp_session.rs
- darkmatter/dmls/tests/l1/registered_error_codes.rs
- darkmatter/dmls/tests/l1/typed_load_data_editor.rs
- darkmatter/dmls/tests/l1/user_event_templates.rs
- darkmatter/lib/src/findings/mod.rs
- darkmatter/lib/src/lifecycle/validate.rs
- darkmatter/lib/src/markdown/cleanup/link_titles.rs
- darkmatter/lib/src/markdown/compose/call_precheck.rs
- darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs
- darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs
- darkmatter/lib/src/markdown/compose/collection_blocks/error.rs
- darkmatter/lib/src/markdown/compose/context/report.rs
- darkmatter/lib/src/markdown/compose/expression/call_check.rs
- darkmatter/lib/src/markdown/compose/expression/current_member_check.rs
- darkmatter/lib/src/markdown/compose/expression/data/error.rs
- darkmatter/lib/src/markdown/compose/expression/data/load.rs
- darkmatter/lib/src/markdown/compose/expression/data/mod.rs
- darkmatter/lib/src/markdown/compose/expression/data/options.rs
- darkmatter/lib/src/markdown/compose/expression/data/parse.rs
- darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
- darkmatter/lib/src/markdown/compose/expression/error.rs
- darkmatter/lib/src/markdown/compose/expression/member_check.rs
- darkmatter/lib/src/markdown/compose/icmp.rs
- darkmatter/lib/src/markdown/compose/interpolation/evaluator.rs
- darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
- darkmatter/lib/src/markdown/compose/link_normalization.rs
- darkmatter/lib/src/markdown/compose/link_title_warnings.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs
- darkmatter/lib/src/markdown/compose/transclusion/engine.rs
- darkmatter/lib/src/markdown/compose/transclusion/mod.rs
- darkmatter/lib/src/markdown/compose/transclusion/parser.rs
- darkmatter/lib/src/markdown/compose/transclusion/types.rs
- darkmatter/lib/src/markdown/compose/unknown_identifiers.rs
- darkmatter/lib/src/markdown/normalize/mod.rs
- darkmatter/lib/src/markdown/normalize/types.rs
- darkmatter/lib/src/markdown/output/code_block.rs
- darkmatter/lib/src/markdown/reference/validate.rs
- darkmatter/lib/src/markdown/types.rs
- darkmatter/lib/src/style/layer.rs
- darkmatter/lib/src/style/mod.rs
- darkmatter/lib/src/user_events/catalog.rs
- darkmatter/lib/src/user_events/document.rs
- darkmatter/lib/src/user_events/document_reference.rs
- darkmatter/lib/src/user_events/document_schema.rs
- darkmatter/lib/src/user_events/execution.rs
- darkmatter/lib/src/user_events/interpolation.rs
- darkmatter/lib/src/user_events/producer_contracts.rs
- darkmatter/lib/tests/fixtures/user_event_gallery.md
- darkmatter/lib/tests/l1/current_root_migration_guard.rs
- darkmatter/lib/tests/l1/diagnostic_projection.rs
- darkmatter/lib/tests/l1/diagnostic_source_provenance.rs
- darkmatter/lib/tests/l1/document_reference_events.rs
- darkmatter/lib/tests/l1/document_schema_events.rs
- darkmatter/lib/tests/l1/document_user_events.rs
- darkmatter/lib/tests/l1/error_snapshots/deferred_set.rs
- darkmatter/lib/tests/l1/error_snapshots/transclusion.rs
- darkmatter/lib/tests/l1/load_data_execution.rs
- darkmatter/lib/tests/l1/load_data_options.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/reference_report.rs
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_json.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_plain.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_json.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_plain.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_json.snap
- darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_plain.snap
- darkmatter/lib/tests/l1/user_event_catalog.rs
- darkmatter/lib/tests/l1/user_event_document_producers.rs
- darkmatter/lib/tests/l1/user_event_expression_producers.rs
- darkmatter/lib/tests/l1/user_event_occurrences.rs
- darkmatter/lib/tests/l1/user_event_parameters_producers.rs
- darkmatter/lib/tests/l1/user_event_presentation.rs
- darkmatter/lib/tests/l1/user_event_reference_producers.rs
- darkmatter/lib/tests/l1/user_event_templates.rs
- darkmatter/user-events/body/empty/event.md
- darkmatter/user-events/code-block/unknown/event.md
- darkmatter/user-events/collection/invalid-type/event.md
- darkmatter/user-events/collection/not-iterable/event.md
- darkmatter/user-events/collection/untyped-source/event.md
- darkmatter/user-events/condition/undefined-untyped/event.md
- darkmatter/user-events/data/ambiguous/event.md
- darkmatter/user-events/data/invalid-option/event.md
- darkmatter/user-events/data/invalid-type/event.md
- darkmatter/user-events/data/malformed/event.md
- darkmatter/user-events/data/not-allowed/event.md
- darkmatter/user-events/data/unsupported/event.md
- darkmatter/user-events/directive/invalid-option/event.md
- darkmatter/user-events/directive/malformed/event.md
- darkmatter/user-events/directive/not-allowed/event.md
- darkmatter/user-events/directive/unclosed/event.md
- darkmatter/user-events/directive/unknown/event.md
- darkmatter/user-events/directive/unopened/event.md
- darkmatter/user-events/expression/arguments/ambiguous/event.md
- darkmatter/user-events/expression/arguments/invalid-type/event.md
- darkmatter/user-events/expression/arguments/invalid-value/event.md
- darkmatter/user-events/expression/arguments/missing/event.md
- darkmatter/user-events/expression/arguments/too-many/event.md
- darkmatter/user-events/expression/invalid-type/event.md
- darkmatter/user-events/expression/malformed/event.md
- darkmatter/user-events/expression/not-allowed/event.md
- darkmatter/user-events/expression/runaway/event.md
- darkmatter/user-events/expression/unknown/event.md
- darkmatter/user-events/heading/conflict/event.md
- darkmatter/user-events/heading/invalid-value/event.md
- darkmatter/user-events/image/empty/event.md
- darkmatter/user-events/image/malformed-url/event.md
- darkmatter/user-events/image/missing-file/event.md
- darkmatter/user-events/image/unsupported/event.md
- darkmatter/user-events/interpolate/not-allowed/event.md
- darkmatter/user-events/interpolate/undefined-untyped/event.md
- darkmatter/user-events/link/deprecated/event.md
- darkmatter/user-events/link/empty/event.md
- darkmatter/user-events/link/malformed-url/event.md
- darkmatter/user-events/link/malformed/event.md
- darkmatter/user-events/link/missing-anchor/event.md
- darkmatter/user-events/link/missing-file/event.md
- darkmatter/user-events/link/not-portable/event.md
- darkmatter/user-events/style/conflict/event.md
- darkmatter/user-events/style/deprecated/event.md
- darkmatter/user-events/style/empty/event.md
- darkmatter/user-events/style/invalid-type/event.md
- darkmatter/user-events/style/invalid-value/event.md
- darkmatter/user-events/style/unknown/event.md
- darkmatter/user-events/transclude/conflict/event.md
- darkmatter/user-events/transclude/cycle/event.md
- darkmatter/user-events/transclude/invalid-option/event.md
- darkmatter/user-events/transclude/malformed-path/event.md
- darkmatter/user-events/transclude/malformed-url/event.md
- darkmatter/user-events/transclude/missing-file/event.md
- darkmatter/user-events/transclude/missing/event.md
- darkmatter/user-events/transclude/not-approved/event.md
- darkmatter/user-events/transclude/not-readable/event.md
- darkmatter/user-events/transclude/not-ready/event.md
- renderable/src/output/link_metadata.rs
docs_updated_during_phase_3:
- darkmatter/docs/cli/data-contracts.md
- darkmatter/docs/cli/graph.md
- darkmatter/docs/cli/policy.md
- darkmatter/docs/cli/validate.md
- darkmatter/docs/errors/composition-problems.md
- darkmatter/docs/errors/file-reference-failures.md
- darkmatter/docs/errors/user-events.md
- darkmatter/docs/inline/preflight-checks.md
- darkmatter/docs/inline/toc-linking.md
- darkmatter/docs/lsp/features.md
- darkmatter/docs/topics/hyperlinking.md
- darkmatter/docs/topics/loading-data.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
- .claude/skills/darkmatter/expressions.md
- .claude/skills/darkmatter/library-surfaces.md
- .claude/skills/darkmatter/user-events.md
source_files_during_phase_4:
    - "claudine/cli/src/commands/compose/mod.rs"
    - "claudine/cli/src/commands/compose/setters.rs"
    - "claudine/cli/src/commands/document_check/mod.rs"
    - "claudine/cli/src/commands/document_check/tasks.rs"
    - "claudine/cli/src/commands/wrap/composition/pipeline.rs"
    - "claudine/cli/src/commands/wrap/flags.rs"
    - "claudine/cli/src/commands/wrap/harness_orch/loop_control.rs"
    - "claudine/cli/src/commands/wrap/harness_orch/loop_control/control_dispatch.rs"
    - "claudine/cli/src/commands/wrap/harness_orch/loop_control/error_routing.rs"
    - "claudine/cli/src/commands/wrap/harness_orch/loop_control/lifecycle_events.rs"
    - "claudine/cli/src/commands/wrap/harness_orch/loop_control/proxy.rs"
    - "claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/terminal_routing.rs"
    - "claudine/cli/src/commands/wrap/system_prompt.rs"
    - "claudine/cli/src/commands/wrap/system_prompt/tests.rs"
    - "claudine/cli/src/output/error_walker.rs"
    - "claudine/cli/src/output/error_walker/tests.rs"
    - "claudine/cli/tests/l1/agent_text_is_data.rs"
    - "claudine/cli/tests/l1/characterization_error_routes.rs"
    - "claudine/cli/tests/l1/compose_presence_parity.rs"
    - "claudine/cli/tests/l1/compose_prompt_tiers.rs"
    - "claudine/cli/tests/l1/contamination_probes.rs"
    - "claudine/cli/tests/l1/dry_run_authored_trails.rs"
    - "claudine/cli/tests/l1/dry_run_body_mode.rs"
    - "claudine/cli/tests/l1/dry_run_body_sections.rs"
    - "claudine/cli/tests/l1/dry_run_check.rs"
    - "claudine/cli/tests/l1/dry_run_duration_flags.rs"
    - "claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs"
    - "claudine/cli/tests/l1/dry_run_loop_caps.rs"
    - "claudine/cli/tests/l1/dry_run_portable_paths.rs"
    - "claudine/cli/tests/l1/dry_run_root_independent.rs"
    - "claudine/cli/tests/l1/dry_run_root_probe.rs"
    - "claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs"
    - "claudine/cli/tests/l1/effective_diagnostic_render.rs"
    - "claudine/cli/tests/l1/error_guards.rs"
    - "claudine/cli/tests/l1/handoff_owners.rs"
    - "claudine/cli/tests/l1/inline_completion_lifecycle.rs"
    - "claudine/cli/tests/l1/inline_compose_sequence_mismatch.rs"
    - "claudine/cli/tests/l1/invalid_setter_events.rs"
    - "claudine/cli/tests/l1/launch_trigger_schemas.rs"
    - "claudine/cli/tests/l1/level1_inline_compose_mismatch_pty.rs"
    - "claudine/cli/tests/l1/lifecycle_directive_matrix.rs"
    - "claudine/cli/tests/l1/lifecycle_downgrade_outcome.rs"
    - "claudine/cli/tests/l1/lifecycle_edit_action.rs"
    - "claudine/cli/tests/l1/lifecycle_prep.rs"
    - "claudine/cli/tests/l1/lifecycle_refusal_reports.rs"
    - "claudine/cli/tests/l1/lifecycle_renamed_events.rs"
    - "claudine/cli/tests/l1/lifecycle_root_preparation.rs"
    - "claudine/cli/tests/l1/lifecycle_set_shell_values.rs"
    - "claudine/cli/tests/l1/lifecycle_wrapper_identity.rs"
    - "claudine/cli/tests/l1/loop_cli.rs"
    - "claudine/cli/tests/l1/loop_initialize_state.rs"
    - "claudine/cli/tests/l1/loop_primitives.rs"
    - "claudine/cli/tests/l1/loop_startup_source.rs"
    - "claudine/cli/tests/l1/mcp_cli.rs"
    - "claudine/cli/tests/l1/provider_tail_notice.rs"
    - "claudine/cli/tests/l1/provider_tail_ownership.rs"
    - "claudine/cli/tests/l1/restored_events.rs"
    - "claudine/cli/tests/l1/sequence_cli.rs"
    - "claudine/cli/tests/l1/sequence_containers.rs"
    - "claudine/cli/tests/l1/sequence_dry_run_parity.rs"
    - "claudine/cli/tests/l1/sequence_errors_cli.rs"
    - "claudine/cli/tests/l1/sequence_grammar_matrix.rs"
    - "claudine/cli/tests/l1/sequence_list_parity.rs"
    - "claudine/cli/tests/l1/sequence_preflight_baselines.rs"
    - "claudine/cli/tests/l1/sequence_prompt_property.rs"
    - "claudine/cli/tests/l1/sequence_sources_cli.rs"
    - "claudine/cli/tests/l1/setter_after_switch.rs"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_undefined_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_undefined_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__10-sequence-missing-prompt-live.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__10-sequence-missing-prompt.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__12-sequence-step-missing-name-live.snap"
    - "claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__12-sequence-step-missing-name.snap"
    - "claudine/cli/tests/l1/wrap_basics.rs"
    - "claudine/cli/tests/l1/wrap_compose_validation.rs"
    - "claudine/cli/tests/l1/wrap_inline_compose.rs"
    - "claudine/cli/tests/l1/wrap_perf.rs"
    - "claudine/cli/tests/l1/wrap_provider_flags.rs"
    - "claudine/cli/tests/level2/level2_inline_compose_mismatch_capture.rs"
    - "claudine/cli/tests/level2/level2_typed_error_render_capture.rs"
    - "claudine/docs/providers/dispatch-inventory.json"
    - "claudine/lib/generated/globals.lifecycle.json"
    - "claudine/lib/src/composition/closure.rs"
    - "claudine/lib/src/composition/closure/persist.rs"
    - "claudine/lib/src/composition/completion.rs"
    - "claudine/lib/src/composition/error/mod.rs"
    - "claudine/lib/src/composition/error/render/sequence_loop.rs"
    - "claudine/lib/src/composition/error/tests.rs"
    - "claudine/lib/src/composition/error/user_events.rs"
    - "claudine/lib/src/composition/error/user_events/lifecycle_facts.rs"
    - "claudine/lib/src/composition/error/user_events/lifecycle_facts/tests.rs"
    - "claudine/lib/src/composition/error/user_events/result_facts.rs"
    - "claudine/lib/src/composition/error/user_events/result_facts/tests.rs"
    - "claudine/lib/src/composition/error/user_events/sequence_facts.rs"
    - "claudine/lib/src/composition/error/user_events/sequence_facts/tests.rs"
    - "claudine/lib/src/composition/error/user_events/tests.rs"
    - "claudine/lib/src/composition/lifecycle/context.rs"
    - "claudine/lib/src/composition/lifecycle/context/tests.rs"
    - "claudine/lib/src/composition/lifecycle/tests/container_runtime.rs"
    - "claudine/lib/src/composition/looping/engine.rs"
    - "claudine/lib/src/composition/looping/engine/tests/lifecycle_control.rs"
    - "claudine/lib/src/composition/mod.rs"
    - "claudine/lib/src/composition/report_diagnostics/failure.rs"
    - "claudine/lib/src/composition/report_diagnostics/tests.rs"
    - "claudine/lib/src/composition/sequence/grammar.rs"
    - "claudine/lib/src/composition/sequence/task/tests.rs"
    - "claudine/lib/src/composition/sequence/tests.rs"
    - "claudine/lib/src/diagnostics/user_events.rs"
    - "claudine/lib/src/diagnostics/user_events/tests.rs"
    - "darkmatter/cli/src/commands/frontmatter.rs"
    - "darkmatter/cli/src/commands/render.rs"
    - "darkmatter/cli/src/commands/schema/triggers.rs"
    - "darkmatter/cli/src/render_style.rs"
    - "darkmatter/cli/tests/l1/compose_data_output.rs"
    - "darkmatter/cli/tests/l1/compose_edit_action.rs"
    - "darkmatter/cli/tests/l1/compose_foreign_documents.rs"
    - "darkmatter/cli/tests/l1/compose_lifecycle.rs"
    - "darkmatter/cli/tests/l1/compose_lifecycle_refusals.rs"
    - "darkmatter/cli/tests/l1/compose_setters.rs"
    - "darkmatter/cli/tests/l1/editor_service.rs"
    - "darkmatter/cli/tests/l1/get_set_rm.rs"
    - "darkmatter/cli/tests/l1/output_envelope.rs"
    - "darkmatter/cli/tests/l1/property_paths.rs"
    - "darkmatter/cli/tests/l1/rm.rs"
    - "darkmatter/cli/tests/l1/user_event_occurrences.rs"
    - "darkmatter/dmls/src/diagnostics/frontmatter.rs"
    - "darkmatter/dmls/src/overlay/sequence_states.rs"
    - "darkmatter/dmls/tests/l1/claudine_schema_discovery.rs"
    - "darkmatter/dmls/tests/l1/registered_host_views.rs"
    - "darkmatter/lib/examples/user_event_gallery.rs"
    - "darkmatter/lib/src/editor/mod.rs"
    - "darkmatter/lib/src/editor/service.rs"
    - "darkmatter/lib/src/findings/reference.rs"
    - "darkmatter/lib/src/lifecycle/action_shape.rs"
    - "darkmatter/lib/src/lifecycle/context.rs"
    - "darkmatter/lib/src/lifecycle/context/tests.rs"
    - "darkmatter/lib/src/lifecycle/md_host.rs"
    - "darkmatter/lib/src/lifecycle/md_host/tests.rs"
    - "darkmatter/lib/src/lifecycle/mod.rs"
    - "darkmatter/lib/src/lifecycle/run_guard.rs"
    - "darkmatter/lib/src/lifecycle/runtime.rs"
    - "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs"
    - "darkmatter/lib/src/user_events/catalog.rs"
    - "darkmatter/lib/src/user_events/document.rs"
    - "darkmatter/lib/src/user_events/execution.rs"
    - "darkmatter/lib/src/user_events/producer_contracts.rs"
    - "darkmatter/lib/tests/fixtures/user_event_gallery.md"
    - "darkmatter/lib/tests/l1/effects_integration.rs"
    - "darkmatter/lib/tests/l1/findings_portable_paths.rs"
    - "darkmatter/lib/tests/l1/list_error_catalog.rs"
    - "darkmatter/lib/tests/l1/main.rs"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_reference_missing_document_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_reference_missing_document_plain.snap"
    - "darkmatter/lib/tests/l1/user_event_catalog.rs"
    - "darkmatter/lib/tests/l1/user_event_occurrences.rs"
    - "darkmatter/lib/tests/l1/user_event_orchestration_producers.rs"
    - "darkmatter/lib/tests/l1/user_event_result_producers.rs"
    - "darkmatter/lib/tests/l1/user_event_sequence_producers.rs"
    - "darkmatter/user-events/changes/missing/event.md"
    - "darkmatter/user-events/changes/unexpected/event.md"
    - "darkmatter/user-events/command/invalid-type/event.md"
    - "darkmatter/user-events/command/invalid-value/event.md"
    - "darkmatter/user-events/command/malformed-url/event.md"
    - "darkmatter/user-events/command/malformed/event.md"
    - "darkmatter/user-events/lifecycle/conflict/event.md"
    - "darkmatter/user-events/lifecycle/failed/event.md"
    - "darkmatter/user-events/lifecycle/invalid-type/event.md"
    - "darkmatter/user-events/lifecycle/invalid-value/event.md"
    - "darkmatter/user-events/lifecycle/removed/event.md"
    - "darkmatter/user-events/lifecycle/unknown/event.md"
    - "darkmatter/user-events/loop/never-ends/event.md"
    - "darkmatter/user-events/output/empty/event.md"
    - "darkmatter/user-events/output/invalid-value/event.md"
    - "darkmatter/user-events/output/missing/event.md"
    - "darkmatter/user-events/output/unchanged/event.md"
    - "darkmatter/user-events/sequence/conflict/event.md"
    - "darkmatter/user-events/sequence/invalid-type/event.md"
    - "darkmatter/user-events/sequence/missing-file/event.md"
    - "darkmatter/user-events/sequence/missing/event.md"
    - "darkmatter/user-events/sequence/not-allowed/event.md"
docs_updated_during_phase_4:
    - "claudine/docs/cli/sequence.md"
    - "claudine/docs/topics/composition.md"
    - "claudine/docs/topics/flow-control/sequences.md"
    - "claudine/docs/topics/pre-flight-checks.md"
    - "darkmatter/dmls/docs/diagnostics.md"
    - "darkmatter/docs/cli/data-contracts.md"
    - "darkmatter/docs/errors/message-standard.md"
    - "darkmatter/docs/errors/user-events.md"
    - "darkmatter/docs/topics/lifecycle/error-handling.md"
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - ".claude/skills/darkmatter/dmls.md"
    - ".claude/skills/darkmatter/user-events.md"
source_files_during_phase_5:
    - "claudine/cli/src/commands/document_check/mod.rs"
    - "claudine/cli/src/commands/document_check/selection.rs"
    - "claudine/cli/src/commands/wrap/launch_plan/tests.rs"
    - "claudine/cli/src/commands/wrap/mod.rs"
    - "claudine/cli/src/commands/wrap/selection_trace.rs"
    - "claudine/cli/src/commands/wrap/system_prompt.rs"
    - "claudine/cli/src/commands/wrap/system_prompt/tests.rs"
    - "claudine/cli/src/commands/wrap/tests.rs"
    - "claudine/cli/src/main.rs"
    - "claudine/cli/src/output/error_report.rs"
    - "claudine/cli/src/output/error_report/tests.rs"
    - "claudine/cli/src/output/error_walker/tests.rs"
    - "claudine/cli/src/output/mod.rs"
    - "claudine/cli/tests/common/mutation_paths.rs"
    - "claudine/cli/tests/l1/codex_app_server.rs"
    - "claudine/cli/tests/l1/compose_interactive_timeout_cli.rs"
    - "claudine/cli/tests/l1/contextual_errors.rs"
    - "claudine/cli/tests/l1/document_environment_routes.rs"
    - "claudine/cli/tests/l1/dry_run_body_mode.rs"
    - "claudine/cli/tests/l1/dry_run_check.rs"
    - "claudine/cli/tests/l1/dry_run_discovery_shapes.rs"
    - "claudine/cli/tests/l1/dry_run_independent_references.rs"
    - "claudine/cli/tests/l1/dry_run_interactive_session.rs"
    - "claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs"
    - "claudine/cli/tests/l1/dry_run_launch_values.rs"
    - "claudine/cli/tests/l1/implement_plan_commit_message.rs"
    - "claudine/cli/tests/l1/inline_completion_lifecycle.rs"
    - "claudine/cli/tests/l1/inline_prompt_shell_preflight.rs"
    - "claudine/cli/tests/l1/launch_refusal_blocks.rs"
    - "claudine/cli/tests/l1/level1_ownership_prompt_pty.rs"
    - "claudine/cli/tests/l1/lifecycle_edit_action.rs"
    - "claudine/cli/tests/l1/lifecycle_mutation_root.rs"
    - "claudine/cli/tests/l1/lifecycle_refusal_reports.rs"
    - "claudine/cli/tests/l1/lifecycle_root_preparation.rs"
    - "claudine/cli/tests/l1/lifecycle_wrapper_identity.rs"
    - "claudine/cli/tests/l1/loop_cli.rs"
    - "claudine/cli/tests/l1/pi_managed_rpc.rs"
    - "claudine/cli/tests/l1/preflight_execution_parity.rs"
    - "claudine/cli/tests/l1/provider_tail_launch.rs"
    - "claudine/cli/tests/l1/provider_tail_ownership.rs"
    - "claudine/cli/tests/l1/retry_unknown_agent.rs"
    - "claudine/cli/tests/l1/sequence_cli.rs"
    - "claudine/cli/tests/l1/sequence_containers.rs"
    - "claudine/cli/tests/l1/sequence_errors_cli.rs"
    - "claudine/cli/tests/l1/sequence_frozen_graph.rs"
    - "claudine/cli/tests/l1/sequence_preflight_baselines.rs"
    - "claudine/cli/tests/l1/sequence_schema.rs"
    - "claudine/cli/tests/l1/sequence_selected_source.rs"
    - "claudine/cli/tests/l1/sequence_sources_cli.rs"
    - "claudine/cli/tests/l1/sequence_task_providers.rs"
    - "claudine/cli/tests/l1/setter_after_switch.rs"
    - "claudine/cli/tests/l1/shell_approval_prompt.rs"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_tail_mismatch_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_tail_mismatch_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_json.snap"
    - "claudine/cli/tests/l1/supplied_launch_origin.rs"
    - "claudine/cli/tests/l1/task_guards.rs"
    - "claudine/cli/tests/l1/task_input_precedence.rs"
    - "claudine/cli/tests/l1/wrap_compose_agent.rs"
    - "claudine/cli/tests/l1/wrap_compose_preflight.rs"
    - "claudine/cli/tests/l1/wrap_inline_compose.rs"
    - "claudine/cli/tests/l1/wrap_inline_compose_interactive.rs"
    - "claudine/cli/tests/l1/wrap_opencode.rs"
    - "claudine/cli/tests/l1/wrap_sequence_composition.rs"
    - "claudine/docs/providers/dispatch-inventory.json"
    - "claudine/lib/generated/globals.lifecycle.json"
    - "claudine/lib/src/composition/error/mod.rs"
    - "claudine/lib/src/composition/error/user_events.rs"
    - "claudine/lib/src/composition/error/user_events/agent_facts.rs"
    - "claudine/lib/src/composition/error/user_events/agent_facts/tests.rs"
    - "claudine/lib/src/composition/error/user_events/system_facts.rs"
    - "claudine/lib/src/composition/error/user_events/system_facts/tests.rs"
    - "claudine/lib/src/composition/error/user_events/tests.rs"
    - "claudine/lib/src/composition/guardrails.rs"
    - "claudine/lib/src/composition/lifecycle/context.rs"
    - "claudine/lib/src/composition/lifecycle/context/tests.rs"
    - "claudine/lib/src/composition/lifecycle/report.rs"
    - "claudine/lib/src/composition/lifecycle/runtime.rs"
    - "claudine/lib/src/composition/looping/engine/tests/gate_action_errors.rs"
    - "claudine/lib/src/composition/preflight.rs"
    - "claudine/lib/src/composition/prepare.rs"
    - "claudine/lib/src/composition/report_diagnostics/tests.rs"
    - "claudine/lib/src/composition/report_diagnostics/warning.rs"
    - "claudine/lib/src/composition/sequence/preflight/containers.rs"
    - "claudine/lib/src/composition/sequence/preflight/mod.rs"
    - "claudine/lib/src/composition/sequence/preflight/providers.rs"
    - "claudine/lib/src/composition/sequence/preflight/reapproval.rs"
    - "claudine/lib/src/composition/sequence/task/mod.rs"
    - "claudine/lib/src/composition/sequence/task/sequence.rs"
    - "claudine/lib/src/composition/sequence/task/templates.rs"
    - "claudine/lib/src/composition/sequence/task/tests.rs"
    - "claudine/lib/src/diagnostics/restored/tests.rs"
    - "claudine/lib/src/diagnostics/user_events.rs"
    - "claudine/lib/src/diagnostics/user_events/runtime_facts.rs"
    - "claudine/lib/src/diagnostics/user_events/tests.rs"
    - "claudine/lib/src/harness/error.rs"
    - "claudine/lib/src/harness/error/tests.rs"
    - "claudine/lib/src/harness/shell.rs"
    - "claudine/lib/src/invocation_context/tests.rs"
    - "darkmatter/cli/src/approval.rs"
    - "darkmatter/cli/src/commands/clean.rs"
    - "darkmatter/cli/src/commands/init.rs"
    - "darkmatter/cli/src/commands/schema/detect.rs"
    - "darkmatter/cli/src/io/mod.rs"
    - "darkmatter/cli/src/io/tests.rs"
    - "darkmatter/cli/src/render_style.rs"
    - "darkmatter/cli/tests/l1/approval_prompt.rs"
    - "darkmatter/cli/tests/l1/collection_blocks.rs"
    - "darkmatter/cli/tests/l1/compose_collection_controls.rs"
    - "darkmatter/cli/tests/l1/compose_combined_report.rs"
    - "darkmatter/cli/tests/l1/compose_lifecycle.rs"
    - "darkmatter/cli/tests/l1/compose_lifecycle_approval.rs"
    - "darkmatter/cli/tests/l1/compose_lifecycle_refusals.rs"
    - "darkmatter/cli/tests/l1/compose_nested_markdown.rs"
    - "darkmatter/cli/tests/l1/compose_remote_caching.rs"
    - "darkmatter/cli/tests/l1/compose_shell.rs"
    - "darkmatter/cli/tests/l1/compose_shell_template.rs"
    - "darkmatter/cli/tests/l1/compose_transclusion.rs"
    - "darkmatter/cli/tests/l1/compose_value_provenance.rs"
    - "darkmatter/cli/tests/l1/error_renderer_corpus.rs"
    - "darkmatter/cli/tests/l1/hash_entry_precedence.rs"
    - "darkmatter/cli/tests/l1/invalid_trigger_warnings.rs"
    - "darkmatter/cli/tests/l1/output_commands.rs"
    - "darkmatter/cli/tests/l1/user_event_occurrences.rs"
    - "darkmatter/cli/tests/l1/validate_refs.rs"
    - "darkmatter/dmls/src/providers/diagnostics.rs"
    - "darkmatter/dmls/src/providers/dsl.rs"
    - "darkmatter/dmls/tests/l1/document_user_events.rs"
    - "darkmatter/dmls/tests/l1/registered_error_codes.rs"
    - "darkmatter/lib/examples/user_event_gallery.rs"
    - "darkmatter/lib/src/config/permissions/persist.rs"
    - "darkmatter/lib/src/config/registration.rs"
    - "darkmatter/lib/src/config/write.rs"
    - "darkmatter/lib/src/editor/service.rs"
    - "darkmatter/lib/src/effects/fs_write.rs"
    - "darkmatter/lib/src/findings/identity.rs"
    - "darkmatter/lib/src/lifecycle/cancellation.rs"
    - "darkmatter/lib/src/lifecycle/md_host/tests.rs"
    - "darkmatter/lib/src/lifecycle/preflight/shell_walk.rs"
    - "darkmatter/lib/src/markdown/compose/context/report.rs"
    - "darkmatter/lib/src/markdown/compose/link_normalization.rs"
    - "darkmatter/lib/src/markdown/compose/report_diagnostics.rs"
    - "darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs"
    - "darkmatter/lib/src/markdown/compose/shell_expansion/mod.rs"
    - "darkmatter/lib/src/markdown/compose/shell_expansion/template/mod.rs"
    - "darkmatter/lib/src/markdown/compose/shell_expansion/template/target.rs"
    - "darkmatter/lib/src/markdown/compose/shell_expansion/types.rs"
    - "darkmatter/lib/src/markdown/reference/validate.rs"
    - "darkmatter/lib/src/markdown/schemas/slots/grants/gate.rs"
    - "darkmatter/lib/src/user_events/catalog.rs"
    - "darkmatter/lib/src/user_events/document.rs"
    - "darkmatter/lib/src/user_events/document_reference.rs"
    - "darkmatter/lib/src/user_events/document_schema.rs"
    - "darkmatter/lib/src/user_events/execution.rs"
    - "darkmatter/lib/src/user_events/producer_contracts.rs"
    - "darkmatter/lib/tests/fixtures/user_event_gallery.md"
    - "darkmatter/lib/tests/l1/diagnostic_excerpts.rs"
    - "darkmatter/lib/tests/l1/document_schema_events.rs"
    - "darkmatter/lib/tests/l1/effects_integration.rs"
    - "darkmatter/lib/tests/l1/execution_user_events.rs"
    - "darkmatter/lib/tests/l1/findings.rs"
    - "darkmatter/lib/tests/l1/inclusion_target_sites.rs"
    - "darkmatter/lib/tests/l1/main.rs"
    - "darkmatter/lib/tests/l1/reference_report.rs"
    - "darkmatter/lib/tests/l1/shell_permissions.rs"
    - "darkmatter/lib/tests/l1/slot_permissions.rs"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_warning_json.snap"
    - "darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_warning_plain.snap"
    - "darkmatter/lib/tests/l1/user_event_catalog.rs"
    - "darkmatter/lib/tests/l1/user_event_occurrences.rs"
    - "darkmatter/lib/tests/l1/user_event_runtime_producers.rs"
    - "darkmatter/lib/tests/l1/user_event_templates.rs"
    - "darkmatter/user-events/agent/exited/event.md"
    - "darkmatter/user-events/agent/launch-failed/event.md"
    - "darkmatter/user-events/agent/malformed/event.md"
    - "darkmatter/user-events/agent/missing/event.md"
    - "darkmatter/user-events/agent/not-authorized/event.md"
    - "darkmatter/user-events/agent/not-installed/event.md"
    - "darkmatter/user-events/agent/out-of-credit/event.md"
    - "darkmatter/user-events/agent/plan-capped/event.md"
    - "darkmatter/user-events/agent/plan-capped/weekly/event.md"
    - "darkmatter/user-events/agent/rate-limited/event.md"
    - "darkmatter/user-events/agent/unknown/event.md"
    - "darkmatter/user-events/agent/unsupported/event.md"
    - "darkmatter/user-events/config/invalid-value/event.md"
    - "darkmatter/user-events/internal/bug/event.md"
    - "darkmatter/user-events/lifecycle/failed/event.md"
    - "darkmatter/user-events/session/conflict/event.md"
    - "darkmatter/user-events/session/context/low/event.md"
    - "darkmatter/user-events/session/incomplete/event.md"
    - "darkmatter/user-events/session/interrupted/event.md"
    - "darkmatter/user-events/session/runaway/event.md"
    - "darkmatter/user-events/session/timed-out/event.md"
    - "darkmatter/user-events/shell/allowlist/malformed/event.md"
    - "darkmatter/user-events/shell/allowlist/missing-file/event.md"
    - "darkmatter/user-events/shell/failed/event.md"
    - "darkmatter/user-events/shell/malformed/event.md"
    - "darkmatter/user-events/shell/not-approved/event.md"
    - "darkmatter/user-events/shell/timed-out/event.md"
    - "darkmatter/user-events/system/file/not-allowed/event.md"
    - "darkmatter/user-events/system/file/not-readable/event.md"
    - "darkmatter/user-events/system/file/not-writable/event.md"
    - "darkmatter/user-events/system/network/error-response/event.md"
    - "darkmatter/user-events/system/network/failed/event.md"
    - "darkmatter/user-events/system/network/slow/event.md"
    - "darkmatter/user-events/system/network/unreachable/event.md"
    - "darkmatter/user-events/system/program/launch-failed/event.md"
docs_updated_during_phase_5:
    - "claudine/docs/cli/sequence.md"
    - "claudine/docs/topics/argv-normalization.md"
    - "claudine/docs/topics/composition.md"
    - "claudine/docs/topics/error-architecture.md"
    - "claudine/docs/topics/flow-control/lifecycle.md"
    - "claudine/docs/topics/flow-control/sequences.md"
    - "claudine/docs/topics/pre-flight-checks.md"
    - "claudine/docs/topics/repo-isolation.md"
    - "darkmatter/docs/errors/user-events.md"
    - "darkmatter/docs/topics/lifecycle/index.md"
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - ".claude/skills/claudine/SKILL.md"
    - ".claude/skills/darkmatter/user-events.md"
    - ".claude/skills/os/SKILL.md"
source_files_during_phase_6:
    - claudine/cli/src/output/error_walker/tests.rs
    - claudine/cli/tests/fixtures/lifecycle_traces/resume-incompatible.md
    - claudine/cli/tests/fixtures/lifecycle_traces/resume-incompatible.trace
    - claudine/cli/tests/l1/compose_initialize_staged_boot.rs
    - claudine/cli/tests/l1/contextual_errors.rs
    - claudine/cli/tests/l1/dry_run_body_sections.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/dry_run_file_choices.rs
    - claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs
    - claudine/cli/tests/l1/dry_run_missing_inputs.rs
    - claudine/cli/tests/l1/inline_completion_lifecycle.rs
    - claudine/cli/tests/l1/launch_trigger_schemas.rs
    - claudine/cli/tests/l1/lifecycle_traces.rs
    - claudine/cli/tests/l1/registrations_command.rs
    - claudine/cli/tests/l1/section_value_origin.rs
    - claudine/cli/tests/l1/sequence_cli.rs
    - claudine/cli/tests/l1/sequence_referenced_state.rs
    - claudine/cli/tests/l1/sequence_task_providers.rs
    - claudine/cli/tests/l1/setup_command.rs
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_human.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__01-undeclared-property.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__02-expression-parse-error.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__03-missing-file-transclusion.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__04-missing-prologue.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__05-frontmatter-yaml-syntax.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__06-unterminated-block.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__07-invalid-block-condition.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__08-required-input-missing.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__09-schema-type-mismatch.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__10-sequence-missing-prompt-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__10-sequence-missing-prompt.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__12-sequence-step-missing-name-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__12-sequence-step-missing-name.snap
    - claudine/cli/tests/l1/supplied_launch_origin.rs
    - claudine/cli/tests/level2/level2_inline_compose_mismatch_capture.rs
    - claudine/cli/tests/level2/level2_removed_validation_key_capture.rs
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/src/composition/sequence/preflight/tests/scoped_graph.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/src/diagnostics/user_events/tests.rs
    - darkmatter/cli/src/io/mod.rs
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-01-undeclared-property.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-02-expression-parse-error.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-03-missing-file-transclusion.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-04-missing-prologue.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-05-frontmatter-yaml-syntax.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-06-unterminated-block.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-07-invalid-block-condition.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-08-required-input-missing.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-09-schema-type-mismatch.stderr.txt
    - darkmatter/cli/tests/fixtures/findings/notes_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_markdown.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_markdown.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_missing_input_json.txt
    - darkmatter/cli/tests/l1/clean_fidelity.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/compose_data_output.rs
    - darkmatter/cli/tests/l1/compose_expression_failures.rs
    - darkmatter/cli/tests/l1/compose_file_interpolate.rs
    - darkmatter/cli/tests/l1/compose_interpolation.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_refusals.rs
    - darkmatter/cli/tests/l1/compose_schema.rs
    - darkmatter/cli/tests/l1/compose_schema_enhancements.rs
    - darkmatter/cli/tests/l1/compose_shared_observations.rs
    - darkmatter/cli/tests/l1/compose_value_provenance.rs
    - darkmatter/cli/tests/l1/error_renderer_corpus.rs
    - darkmatter/cli/tests/l1/get_set_rm.rs
    - darkmatter/cli/tests/l1/link_titles.rs
    - darkmatter/cli/tests/l1/output_envelope.rs
    - darkmatter/cli/tests/l1/reference_report.rs
    - darkmatter/cli/tests/l1/schema_key_hints.rs
    - darkmatter/cli/tests/l1/standalone_baseline.rs
    - darkmatter/lib/examples/user_event_gallery.rs
    - darkmatter/lib/src/findings/presentation/entry.rs
    - darkmatter/lib/src/findings/sink.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/document.rs
    - darkmatter/lib/src/user_events/presentation.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/src/user_events/template/mod.rs
    - darkmatter/lib/src/user_events/template/usage.rs
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/document_user_events.rs
    - darkmatter/lib/tests/l1/findings_portable_paths.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_plain.snap
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_occurrences.rs
    - darkmatter/lib/tests/l1/user_event_presentation.rs
    - darkmatter/lib/tests/l1/user_event_templates.rs
    - darkmatter/user-events/condition/undefined-untyped/event.md
    - darkmatter/user-events/expression/arguments/invalid-value/event.md
    - darkmatter/user-events/expression/not-allowed/event.md
    - darkmatter/user-events/interpolate/undefined-untyped/event.md
    - darkmatter/user-events/parameters/malformed-path/event.md
    - darkmatter/user-events/parameters/missing-file/event.md
docs_updated_during_phase_6:
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/schemas.md
    - darkmatter/docs/cli/clean.md
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/cli/graph.md
    - darkmatter/docs/cli/index.md
    - darkmatter/docs/cli/render.md
    - darkmatter/docs/cli/schema.md
    - darkmatter/docs/cli/validate.md
    - darkmatter/docs/darkmatter-rendering-pipeline.md
    - darkmatter/docs/errors/README.md
    - darkmatter/docs/errors/composition-problems.md
    - darkmatter/docs/errors/file-reference-failures.md
    - darkmatter/docs/errors/message-standard.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/inline/call-check.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - darkmatter/docs/topics/lifecycle/host-artifact.md
    - darkmatter/docs/topics/loading-data.md
    - darkmatter/docs/topics/schemas/schema-slots.md
    - darkmatter/docs/topics/schemas/schema-triggers.md
    - simplified-schema/docs/topics/diagnostics.md
    - simplified-schema/docs/topics/language-core.md
docs_created_during_phase_6: []
skills_files_updated_during_phase_6:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/claudine/architecture.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/errors.md
    - .claude/skills/darkmatter/schema.md
    - .claude/skills/darkmatter/user-events.md
    - .claude/skills/os/build-hosts.md
    - .claude/skills/os/macos.md
    - .claude/skills/simplified-schema/SKILL.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-darkmatter/cli.md
    - darkmatter/docs/use-skills/use-darkmatter/library.md
    - darkmatter/docs/use-skills/use-dmls/features.md
source-code:
    - 'claudine/cli/tests/l1/snapshots/ (45 insta snapshots: dry_run_check, error_renderer_corpus)'
    - 'darkmatter/user-events/**/event.md (all other 153 templates: mechanical `err.` root prefix)'
    - claudine/cli/src/commands/compose/mod.rs
    - claudine/cli/src/commands/compose/setters.rs
    - claudine/cli/src/commands/document_check/choice.rs
    - claudine/cli/src/commands/document_check/keys.rs
    - claudine/cli/src/commands/document_check/mod.rs
    - claudine/cli/src/commands/document_check/outcome.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/src/commands/document_check/selection.rs
    - claudine/cli/src/commands/document_check/tasks.rs
    - claudine/cli/src/commands/wrap/composition/pipeline.rs
    - claudine/cli/src/commands/wrap/flags.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/control_dispatch.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/error_routing.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/lifecycle_events.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/proxy.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/retry_resume.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/tests/terminal_routing.rs
    - claudine/cli/src/commands/wrap/harness_orch/session_key/tests.rs
    - claudine/cli/src/commands/wrap/launch_plan/tests.rs
    - claudine/cli/src/commands/wrap/mod.rs
    - claudine/cli/src/commands/wrap/profile/opencode.rs
    - claudine/cli/src/commands/wrap/profile/resolve.rs
    - claudine/cli/src/commands/wrap/profile/tests/apply_yolo.rs
    - claudine/cli/src/commands/wrap/resume.rs
    - claudine/cli/src/commands/wrap/selection_trace.rs
    - claudine/cli/src/commands/wrap/system_prompt.rs
    - claudine/cli/src/commands/wrap/system_prompt/tests.rs
    - claudine/cli/src/commands/wrap/tests.rs
    - claudine/cli/src/main.rs
    - claudine/cli/src/output/error_report.rs
    - claudine/cli/src/output/error_report/tests.rs
    - claudine/cli/src/output/error_walker.rs
    - claudine/cli/src/output/error_walker/tests.rs
    - claudine/cli/src/output/mod.rs
    - claudine/cli/tests/common/mutation_paths.rs
    - claudine/cli/tests/fixtures/lifecycle_traces/resume-incompatible.md
    - claudine/cli/tests/fixtures/lifecycle_traces/resume-incompatible.trace
    - claudine/cli/tests/l1/agent_cwd.rs
    - claudine/cli/tests/l1/agent_text_is_data.rs
    - claudine/cli/tests/l1/characterization_error_routes.rs
    - claudine/cli/tests/l1/codex_app_server.rs
    - claudine/cli/tests/l1/compose_caller_file_provenance.rs
    - claudine/cli/tests/l1/compose_cli.rs
    - claudine/cli/tests/l1/compose_initialize_staged_boot.rs
    - claudine/cli/tests/l1/compose_interactive_timeout_cli.rs
    - claudine/cli/tests/l1/compose_named_type_import.rs
    - claudine/cli/tests/l1/compose_presence_parity.rs
    - claudine/cli/tests/l1/compose_prompt_tiers.rs
    - claudine/cli/tests/l1/compose_removed_validation_keys.rs
    - claudine/cli/tests/l1/compose_schema_cli.rs
    - claudine/cli/tests/l1/contamination_probes.rs
    - claudine/cli/tests/l1/contextual_errors.rs
    - claudine/cli/tests/l1/ctx_per_run.rs
    - claudine/cli/tests/l1/current_boundaries.rs
    - claudine/cli/tests/l1/current_pid.rs
    - claudine/cli/tests/l1/document_environment_routes.rs
    - claudine/cli/tests/l1/dry_run_authored_trails.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
    - claudine/cli/tests/l1/dry_run_body_sections.rs
    - claudine/cli/tests/l1/dry_run_body_source.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/dry_run_discovery_shapes.rs
    - claudine/cli/tests/l1/dry_run_duration_flags.rs
    - claudine/cli/tests/l1/dry_run_empty_inline_prompt.rs
    - claudine/cli/tests/l1/dry_run_file_choices.rs
    - claudine/cli/tests/l1/dry_run_independent_references.rs
    - claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs
    - claudine/cli/tests/l1/dry_run_interactive_session.rs
    - claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs
    - claudine/cli/tests/l1/dry_run_launch_values.rs
    - claudine/cli/tests/l1/dry_run_loop_caps.rs
    - claudine/cli/tests/l1/dry_run_missing_inputs.rs
    - claudine/cli/tests/l1/dry_run_network_approval.rs
    - claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
    - claudine/cli/tests/l1/dry_run_portable_paths.rs
    - claudine/cli/tests/l1/dry_run_recovery_wrappers.rs
    - claudine/cli/tests/l1/dry_run_root_independent.rs
    - claudine/cli/tests/l1/dry_run_root_probe.rs
    - claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs
    - claudine/cli/tests/l1/dry_run_schema_reference_template.rs
    - claudine/cli/tests/l1/effective_diagnostic_render.rs
    - claudine/cli/tests/l1/entry_point_parity.rs
    - claudine/cli/tests/l1/error_guards.rs
    - claudine/cli/tests/l1/error_renderer_corpus.rs
    - claudine/cli/tests/l1/guarded_shell_values.rs
    - claudine/cli/tests/l1/handoff_owners.rs
    - claudine/cli/tests/l1/implement_plan_commit_message.rs
    - claudine/cli/tests/l1/inline_completion_lifecycle.rs
    - claudine/cli/tests/l1/inline_compose_indented_frontmatter.rs
    - claudine/cli/tests/l1/inline_compose_sequence_mismatch.rs
    - claudine/cli/tests/l1/inline_prompt_shell_preflight.rs
    - claudine/cli/tests/l1/invalid_setter_events.rs
    - claudine/cli/tests/l1/invalid_trigger_warnings.rs
    - claudine/cli/tests/l1/launch_refusal_blocks.rs
    - claudine/cli/tests/l1/launch_trigger_schemas.rs
    - claudine/cli/tests/l1/level1_compose_autocomplete_failure_pty.rs
    - claudine/cli/tests/l1/level1_inline_compose_mismatch_pty.rs
    - claudine/cli/tests/l1/level1_ownership_prompt_pty.rs
    - claudine/cli/tests/l1/level1_provided_partial_file_pty.rs
    - claudine/cli/tests/l1/level1_review_router_partial_pty.rs
    - claudine/cli/tests/l1/lifecycle_directive_matrix.rs
    - claudine/cli/tests/l1/lifecycle_downgrade_outcome.rs
    - claudine/cli/tests/l1/lifecycle_edit_action.rs
    - claudine/cli/tests/l1/lifecycle_initialize_zero_attempts.rs
    - claudine/cli/tests/l1/lifecycle_mixed_span_validation.rs
    - claudine/cli/tests/l1/lifecycle_mutation_root.rs
    - claudine/cli/tests/l1/lifecycle_prep.rs
    - claudine/cli/tests/l1/lifecycle_refusal_reports.rs
    - claudine/cli/tests/l1/lifecycle_renamed_events.rs
    - claudine/cli/tests/l1/lifecycle_root_preparation.rs
    - claudine/cli/tests/l1/lifecycle_set_shell_values.rs
    - claudine/cli/tests/l1/lifecycle_traces.rs
    - claudine/cli/tests/l1/lifecycle_wrapper_identity.rs
    - claudine/cli/tests/l1/literal_glob_hint.rs
    - claudine/cli/tests/l1/live_recovered_warnings.rs
    - claudine/cli/tests/l1/loop_break.rs
    - claudine/cli/tests/l1/loop_cli.rs
    - claudine/cli/tests/l1/loop_config_matrix.rs
    - claudine/cli/tests/l1/loop_initialize_state.rs
    - claudine/cli/tests/l1/loop_primitives.rs
    - claudine/cli/tests/l1/loop_startup_source.rs
    - claudine/cli/tests/l1/mcp_cli.rs
    - claudine/cli/tests/l1/pi_managed_rpc.rs
    - claudine/cli/tests/l1/preflight_execution_parity.rs
    - claudine/cli/tests/l1/provider_tail_launch.rs
    - claudine/cli/tests/l1/provider_tail_notice.rs
    - claudine/cli/tests/l1/provider_tail_ownership.rs
    - claudine/cli/tests/l1/registrations_command.rs
    - claudine/cli/tests/l1/research_sequence_artifacts.rs
    - claudine/cli/tests/l1/restored_events.rs
    - claudine/cli/tests/l1/retry_unknown_agent.rs
    - claudine/cli/tests/l1/section_value_origin.rs
    - claudine/cli/tests/l1/sequence_cli.rs
    - claudine/cli/tests/l1/sequence_containers.rs
    - claudine/cli/tests/l1/sequence_dry_run_parity.rs
    - claudine/cli/tests/l1/sequence_errors_cli.rs
    - claudine/cli/tests/l1/sequence_frozen_graph.rs
    - claudine/cli/tests/l1/sequence_grammar_matrix.rs
    - claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
    - claudine/cli/tests/l1/sequence_list_parity.rs
    - claudine/cli/tests/l1/sequence_live_empty_prompt.rs
    - claudine/cli/tests/l1/sequence_preflight_baselines.rs
    - claudine/cli/tests/l1/sequence_prompt_property.rs
    - claudine/cli/tests/l1/sequence_referenced_state.rs
    - claudine/cli/tests/l1/sequence_schema.rs
    - claudine/cli/tests/l1/sequence_selected_source.rs
    - claudine/cli/tests/l1/sequence_shell_templates.rs
    - claudine/cli/tests/l1/sequence_sources_cli.rs
    - claudine/cli/tests/l1/sequence_task_providers.rs
    - claudine/cli/tests/l1/setter_after_switch.rs
    - claudine/cli/tests/l1/setup_command.rs
    - claudine/cli/tests/l1/shell_approval_prompt.rs
    - claudine/cli/tests/l1/shell_missing_values.rs
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_tail_mismatch_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_tail_mismatch_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_undefined_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_undefined_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_human.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_json.snap
    - claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_yaml_json.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__01-undeclared-property.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__02-expression-parse-error.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__03-missing-file-transclusion.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__04-missing-prologue.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__05-frontmatter-yaml-syntax.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__06-unterminated-block.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__07-invalid-block-condition.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__08-required-input-missing.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__09-schema-type-mismatch.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__10-sequence-missing-prompt-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__10-sequence-missing-prompt.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__11-sequence-with-key-typo.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__12-sequence-step-missing-name-live.snap
    - claudine/cli/tests/l1/snapshots/l1__error_renderer_corpus__12-sequence-step-missing-name.snap
    - claudine/cli/tests/l1/supplied_launch_origin.rs
    - claudine/cli/tests/l1/supplied_value_origin.rs
    - claudine/cli/tests/l1/task_guards.rs
    - claudine/cli/tests/l1/task_input_precedence.rs
    - claudine/cli/tests/l1/with_file_provenance.rs
    - claudine/cli/tests/l1/wrap_basics.rs
    - claudine/cli/tests/l1/wrap_compose_agent.rs
    - claudine/cli/tests/l1/wrap_compose_preflight.rs
    - claudine/cli/tests/l1/wrap_compose_validation.rs
    - claudine/cli/tests/l1/wrap_inline_compose.rs
    - claudine/cli/tests/l1/wrap_inline_compose_interactive.rs
    - claudine/cli/tests/l1/wrap_opencode.rs
    - claudine/cli/tests/l1/wrap_perf.rs
    - claudine/cli/tests/l1/wrap_provider_flags.rs
    - claudine/cli/tests/l1/wrap_sequence_composition.rs
    - claudine/cli/tests/level2/level2_inline_compose_mismatch_capture.rs
    - claudine/cli/tests/level2/level2_invalid_file_reference_capture.rs
    - claudine/cli/tests/level2/level2_lifecycle_control.rs
    - claudine/cli/tests/level2/level2_removed_validation_key_capture.rs
    - claudine/cli/tests/level2/level2_typed_error_render_capture.rs
    - claudine/cli/tests/prompts/shipped_prompt_contract.rs
    - claudine/docs/providers/dispatch-inventory.json
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/closure.rs
    - claudine/lib/src/composition/closure/persist.rs
    - claudine/lib/src/composition/closure/tests.rs
    - claudine/lib/src/composition/completion.rs
    - claudine/lib/src/composition/coordinator/active.rs
    - claudine/lib/src/composition/coordinator/mod.rs
    - claudine/lib/src/composition/coordinator/tests.rs
    - claudine/lib/src/composition/error/empty_prompt.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/render/lifecycle.rs
    - claudine/lib/src/composition/error/render/provider.rs
    - claudine/lib/src/composition/error/render/sequence_loop.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/user_events/agent_facts.rs
    - claudine/lib/src/composition/error/user_events/agent_facts/tests.rs
    - claudine/lib/src/composition/error/user_events/lifecycle_facts.rs
    - claudine/lib/src/composition/error/user_events/lifecycle_facts/tests.rs
    - claudine/lib/src/composition/error/user_events/result_facts.rs
    - claudine/lib/src/composition/error/user_events/result_facts/tests.rs
    - claudine/lib/src/composition/error/user_events/sequence_facts.rs
    - claudine/lib/src/composition/error/user_events/sequence_facts/tests.rs
    - claudine/lib/src/composition/error/user_events/system_facts.rs
    - claudine/lib/src/composition/error/user_events/system_facts/tests.rs
    - claudine/lib/src/composition/error/user_events/tests.rs
    - claudine/lib/src/composition/frontmatter_excerpt.rs
    - claudine/lib/src/composition/guardrails.rs
    - claudine/lib/src/composition/lifecycle/context.rs
    - claudine/lib/src/composition/lifecycle/context/tests.rs
    - claudine/lib/src/composition/lifecycle/executor.rs
    - claudine/lib/src/composition/lifecycle/mod.rs
    - claudine/lib/src/composition/lifecycle/report.rs
    - claudine/lib/src/composition/lifecycle/runtime.rs
    - claudine/lib/src/composition/lifecycle/tests/container_runtime.rs
    - claudine/lib/src/composition/looping/engine.rs
    - claudine/lib/src/composition/looping/engine/tests/gate_action_errors.rs
    - claudine/lib/src/composition/looping/engine/tests/lifecycle_control.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/preflight.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/prepare/tests.rs
    - claudine/lib/src/composition/registration/published.rs
    - claudine/lib/src/composition/report_diagnostics/failure.rs
    - claudine/lib/src/composition/report_diagnostics/tests.rs
    - claudine/lib/src/composition/report_diagnostics/warning.rs
    - claudine/lib/src/composition/schema/translate.rs
    - claudine/lib/src/composition/sequence/grammar.rs
    - claudine/lib/src/composition/sequence/preflight/containers.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/providers.rs
    - claudine/lib/src/composition/sequence/preflight/reapproval.rs
    - claudine/lib/src/composition/sequence/preflight/tests/scoped_graph.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/composition/sequence/task/sequence.rs
    - claudine/lib/src/composition/sequence/task/templates.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/src/composition/sequence/tests.rs
    - claudine/lib/src/config/json_conversion.rs
    - claudine/lib/src/config/load.rs
    - claudine/lib/src/diagnostics/restored.rs
    - claudine/lib/src/diagnostics/restored/tests.rs
    - claudine/lib/src/diagnostics/user_events.rs
    - claudine/lib/src/diagnostics/user_events/runtime_facts.rs
    - claudine/lib/src/diagnostics/user_events/tests.rs
    - claudine/lib/src/harness/error.rs
    - claudine/lib/src/harness/error/tests.rs
    - claudine/lib/src/harness/shell.rs
    - claudine/lib/src/invocation_context/tests.rs
    - claudine/lib/tests/l1/host_catalog.rs
    - darkmatter/cli/src/approval.rs
    - darkmatter/cli/src/commands/clean.rs
    - darkmatter/cli/src/commands/compose.rs
    - darkmatter/cli/src/commands/compose/combined.rs
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/src/commands/frontmatter.rs
    - darkmatter/cli/src/commands/init.rs
    - darkmatter/cli/src/commands/render.rs
    - darkmatter/cli/src/commands/schema/detect.rs
    - darkmatter/cli/src/commands/schema/triggers.rs
    - darkmatter/cli/src/io/mod.rs
    - darkmatter/cli/src/io/tests.rs
    - darkmatter/cli/src/render_style.rs
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-01-undeclared-property.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-02-expression-parse-error.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-03-missing-file-transclusion.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-04-missing-prologue.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-05-frontmatter-yaml-syntax.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-06-unterminated-block.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-07-invalid-block-condition.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-08-required-input-missing.stderr.txt
    - darkmatter/cli/tests/fixtures/error_renderer/md-compose-09-schema-type-mismatch.stderr.txt
    - darkmatter/cli/tests/fixtures/findings/notes_json.json
    - darkmatter/cli/tests/fixtures/findings/notes_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_markdown.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/graph_validate_broken_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_markdown.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_broken_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_json.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_listing_plain.txt
    - darkmatter/cli/tests/fixtures/reference_baselines/validate_refs_missing_input_json.txt
    - darkmatter/cli/tests/l1/approval_prompt.rs
    - darkmatter/cli/tests/l1/clean_fidelity.rs
    - darkmatter/cli/tests/l1/clean_frontmatter.rs
    - darkmatter/cli/tests/l1/collection_blocks.rs
    - darkmatter/cli/tests/l1/compose_after_initialize.rs
    - darkmatter/cli/tests/l1/compose_call_warnings.rs
    - darkmatter/cli/tests/l1/compose_collection_controls.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/compose_data_output.rs
    - darkmatter/cli/tests/l1/compose_diagnostic_identity.rs
    - darkmatter/cli/tests/l1/compose_edit_action.rs
    - darkmatter/cli/tests/l1/compose_expression_failures.rs
    - darkmatter/cli/tests/l1/compose_file_interpolate.rs
    - darkmatter/cli/tests/l1/compose_file_predicates.rs
    - darkmatter/cli/tests/l1/compose_foreign_documents.rs
    - darkmatter/cli/tests/l1/compose_host_scope.rs
    - darkmatter/cli/tests/l1/compose_inclusion_failure_findings.rs
    - darkmatter/cli/tests/l1/compose_interpolation.rs
    - darkmatter/cli/tests/l1/compose_lifecycle.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_approval.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_refusals.rs
    - darkmatter/cli/tests/l1/compose_member_warnings.rs
    - darkmatter/cli/tests/l1/compose_missing_target_recovery.rs
    - darkmatter/cli/tests/l1/compose_nested_markdown.rs
    - darkmatter/cli/tests/l1/compose_portable_paths.rs
    - darkmatter/cli/tests/l1/compose_refs_and_missing.rs
    - darkmatter/cli/tests/l1/compose_remedy_matrix.rs
    - darkmatter/cli/tests/l1/compose_remote_caching.rs
    - darkmatter/cli/tests/l1/compose_report_diagnostics.rs
    - darkmatter/cli/tests/l1/compose_schema.rs
    - darkmatter/cli/tests/l1/compose_schema_enhancements.rs
    - darkmatter/cli/tests/l1/compose_setters.rs
    - darkmatter/cli/tests/l1/compose_shared_observations.rs
    - darkmatter/cli/tests/l1/compose_shell.rs
    - darkmatter/cli/tests/l1/compose_shell_template.rs
    - darkmatter/cli/tests/l1/compose_state_set.rs
    - darkmatter/cli/tests/l1/compose_terminal_detection.rs
    - darkmatter/cli/tests/l1/compose_transclusion.rs
    - darkmatter/cli/tests/l1/compose_unknown_identifiers.rs
    - darkmatter/cli/tests/l1/compose_value_provenance.rs
    - darkmatter/cli/tests/l1/config_notices.rs
    - darkmatter/cli/tests/l1/diagnostic_positions.rs
    - darkmatter/cli/tests/l1/dynamic_schema_slots.rs
    - darkmatter/cli/tests/l1/editor_service.rs
    - darkmatter/cli/tests/l1/entry_point_parity.rs
    - darkmatter/cli/tests/l1/error_renderer_corpus.rs
    - darkmatter/cli/tests/l1/expression_recovery.rs
    - darkmatter/cli/tests/l1/get_set_rm.rs
    - darkmatter/cli/tests/l1/hash_entry_precedence.rs
    - darkmatter/cli/tests/l1/host_registration.rs
    - darkmatter/cli/tests/l1/invalid_trigger_warnings.rs
    - darkmatter/cli/tests/l1/layout_style_frontmatter.rs
    - darkmatter/cli/tests/l1/link_titles.rs
    - darkmatter/cli/tests/l1/list_data.rs
    - darkmatter/cli/tests/l1/literal_glob_hint.rs
    - darkmatter/cli/tests/l1/load_data.rs
    - darkmatter/cli/tests/l1/output_commands.rs
    - darkmatter/cli/tests/l1/output_envelope.rs
    - darkmatter/cli/tests/l1/policy_verbs.rs
    - darkmatter/cli/tests/l1/property_paths.rs
    - darkmatter/cli/tests/l1/reference_report.rs
    - darkmatter/cli/tests/l1/render_basic.rs
    - darkmatter/cli/tests/l1/render_dispatch.rs
    - darkmatter/cli/tests/l1/render_style_acceptance.rs
    - darkmatter/cli/tests/l1/render_style_carried_warnings.rs
    - darkmatter/cli/tests/l1/render_style_wiring.rs
    - darkmatter/cli/tests/l1/rm.rs
    - darkmatter/cli/tests/l1/schema_key_hints.rs
    - darkmatter/cli/tests/l1/schema_recursive.rs
    - darkmatter/cli/tests/l1/schema_trigger_rename.rs
    - darkmatter/cli/tests/l1/schema_triggers.rs
    - darkmatter/cli/tests/l1/schema_validate_baseline_selection.rs
    - darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
    - darkmatter/cli/tests/l1/standalone_baseline.rs
    - darkmatter/cli/tests/l1/supplied_section_recovery.rs
    - darkmatter/cli/tests/l1/user_event_occurrences.rs
    - darkmatter/cli/tests/l1/validate_refs.rs
    - darkmatter/cli/tests/level2/level2_errors.rs
    - darkmatter/cli/tests/level2/level2_reference_report.rs
    - darkmatter/dmls/src/diagnostics/call_check.rs
    - darkmatter/dmls/src/diagnostics/document_events.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/nested_span.rs
    - darkmatter/dmls/src/diagnostics/observed.rs
    - darkmatter/dmls/src/diagnostics/yaml_document.rs
    - darkmatter/dmls/src/overlay/analysis.rs
    - darkmatter/dmls/src/overlay/directives.rs
    - darkmatter/dmls/src/overlay/error_codes.rs
    - darkmatter/dmls/src/overlay/mod.rs
    - darkmatter/dmls/src/overlay/sequence_states.rs
    - darkmatter/dmls/src/providers/collections.rs
    - darkmatter/dmls/src/providers/diagnostics.rs
    - darkmatter/dmls/src/providers/dsl.rs
    - darkmatter/dmls/src/providers/frontmatter.rs
    - darkmatter/dmls/src/providers/frontmatter/event_template.rs
    - darkmatter/dmls/src/providers/mod.rs
    - darkmatter/dmls/src/providers/wiki.rs
    - darkmatter/dmls/src/workspace/documents.rs
    - darkmatter/dmls/tests/common/mod.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_diagnostics.json
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_lifecycle_faults.json
    - darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/dmls/tests/l1/document_user_events.rs
    - darkmatter/dmls/tests/l1/lifecycle_event_views.rs
    - darkmatter/dmls/tests/l1/lifecycle_list_errors.rs
    - darkmatter/dmls/tests/l1/lsp_session.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/registered_host_views.rs
    - darkmatter/dmls/tests/l1/suggest_constraint_phase1.rs
    - darkmatter/dmls/tests/l1/typed_load_data_editor.rs
    - darkmatter/dmls/tests/l1/user_event_occurrences.rs
    - darkmatter/dmls/tests/l1/user_event_templates.rs
    - darkmatter/dmls/tests/l1/yaml_document_catalog_editor.rs
    - darkmatter/lib/examples/user_event_gallery.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/config/init.rs
    - darkmatter/lib/src/config/load.rs
    - darkmatter/lib/src/config/load/entries.rs
    - darkmatter/lib/src/config/load/error.rs
    - darkmatter/lib/src/config/load/reference.rs
    - darkmatter/lib/src/config/migration.rs
    - darkmatter/lib/src/config/network.rs
    - darkmatter/lib/src/config/permissions.rs
    - darkmatter/lib/src/config/permissions/persist.rs
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/src/config/registration/bundle.rs
    - darkmatter/lib/src/config/registration/manifest.rs
    - darkmatter/lib/src/config/registration/namespaces.rs
    - darkmatter/lib/src/config/registration/selection.rs
    - darkmatter/lib/src/config/schema.rs
    - darkmatter/lib/src/config/write.rs
    - darkmatter/lib/src/editor/mod.rs
    - darkmatter/lib/src/editor/service.rs
    - darkmatter/lib/src/effects/fs_write.rs
    - darkmatter/lib/src/findings/identity.rs
    - darkmatter/lib/src/findings/mod.rs
    - darkmatter/lib/src/findings/presentation/entry.rs
    - darkmatter/lib/src/findings/presentation/mod.rs
    - darkmatter/lib/src/findings/reference.rs
    - darkmatter/lib/src/findings/sink.rs
    - darkmatter/lib/src/lifecycle/action_shape.rs
    - darkmatter/lib/src/lifecycle/cancellation.rs
    - darkmatter/lib/src/lifecycle/context.rs
    - darkmatter/lib/src/lifecycle/context/tests.rs
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/lifecycle/md_host.rs
    - darkmatter/lib/src/lifecycle/md_host/tests.rs
    - darkmatter/lib/src/lifecycle/mod.rs
    - darkmatter/lib/src/lifecycle/preflight/shell_walk.rs
    - darkmatter/lib/src/lifecycle/run_guard.rs
    - darkmatter/lib/src/lifecycle/runtime.rs
    - darkmatter/lib/src/lifecycle/validate.rs
    - darkmatter/lib/src/markdown/cleanup/link_titles.rs
    - darkmatter/lib/src/markdown/compose/call_precheck.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/error.rs
    - darkmatter/lib/src/markdown/compose/context/capture/changes.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/expression/binding.rs
    - darkmatter/lib/src/markdown/compose/expression/call_check.rs
    - darkmatter/lib/src/markdown/compose/expression/current_member_check.rs
    - darkmatter/lib/src/markdown/compose/expression/data/contract.rs
    - darkmatter/lib/src/markdown/compose/expression/data/error.rs
    - darkmatter/lib/src/markdown/compose/expression/data/load.rs
    - darkmatter/lib/src/markdown/compose/expression/data/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/data/options.rs
    - darkmatter/lib/src/markdown/compose/expression/data/parse.rs
    - darkmatter/lib/src/markdown/compose/expression/diagnostics.rs
    - darkmatter/lib/src/markdown/compose/expression/error.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/member_check.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/icmp.rs
    - darkmatter/lib/src/markdown/compose/interpolation/evaluator.rs
    - darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
    - darkmatter/lib/src/markdown/compose/link_normalization.rs
    - darkmatter/lib/src/markdown/compose/link_title_warnings.rs
    - darkmatter/lib/src/markdown/compose/remote_fetch.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs
    - darkmatter/lib/src/markdown/compose/setters.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/mod.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/template/mod.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/template/target.rs
    - darkmatter/lib/src/markdown/compose/shell_expansion/types.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/markdown/compose/transclusion/mod.rs
    - darkmatter/lib/src/markdown/compose/transclusion/parser.rs
    - darkmatter/lib/src/markdown/compose/transclusion/types.rs
    - darkmatter/lib/src/markdown/compose/unknown_identifiers.rs
    - darkmatter/lib/src/markdown/compose/value_origin.rs
    - darkmatter/lib/src/markdown/errors/blocks.rs
    - darkmatter/lib/src/markdown/hash/mod.rs
    - darkmatter/lib/src/markdown/hash/write.rs
    - darkmatter/lib/src/markdown/lists/declaration.rs
    - darkmatter/lib/src/markdown/lists/error.rs
    - darkmatter/lib/src/markdown/lists/render.rs
    - darkmatter/lib/src/markdown/mod.rs
    - darkmatter/lib/src/markdown/normalize/mod.rs
    - darkmatter/lib/src/markdown/normalize/types.rs
    - darkmatter/lib/src/markdown/output/code_block.rs
    - darkmatter/lib/src/markdown/reference/validate.rs
    - darkmatter/lib/src/markdown/schemas/slots/grants/gate.rs
    - darkmatter/lib/src/markdown/types.rs
    - darkmatter/lib/src/style/layer.rs
    - darkmatter/lib/src/style/mod.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/document.rs
    - darkmatter/lib/src/user_events/document_reference.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/interpolation.rs
    - darkmatter/lib/src/user_events/mod.rs
    - darkmatter/lib/src/user_events/presentation.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/src/user_events/record.rs
    - darkmatter/lib/src/user_events/source.rs
    - darkmatter/lib/src/user_events/template/completion.rs
    - darkmatter/lib/src/user_events/template/directives.rs
    - darkmatter/lib/src/user_events/template/expressions.rs
    - darkmatter/lib/src/user_events/template/mod.rs
    - darkmatter/lib/src/user_events/template/schema.rs
    - darkmatter/lib/src/user_events/template/usage.rs
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/captured_excerpts.rs
    - darkmatter/lib/tests/l1/current_root_migration_guard.rs
    - darkmatter/lib/tests/l1/diagnostic_excerpts.rs
    - darkmatter/lib/tests/l1/diagnostic_projection.rs
    - darkmatter/lib/tests/l1/diagnostic_source_provenance.rs
    - darkmatter/lib/tests/l1/document_data_events.rs
    - darkmatter/lib/tests/l1/document_reference_events.rs
    - darkmatter/lib/tests/l1/document_schema_events.rs
    - darkmatter/lib/tests/l1/document_user_events.rs
    - darkmatter/lib/tests/l1/effects_integration.rs
    - darkmatter/lib/tests/l1/error_snapshots/deferred_set.rs
    - darkmatter/lib/tests/l1/error_snapshots/transclusion.rs
    - darkmatter/lib/tests/l1/execution_user_events.rs
    - darkmatter/lib/tests/l1/findings.rs
    - darkmatter/lib/tests/l1/findings_portable_paths.rs
    - darkmatter/lib/tests/l1/inclusion_target_sites.rs
    - darkmatter/lib/tests/l1/inline_document_text.rs
    - darkmatter/lib/tests/l1/list_error_catalog.rs
    - darkmatter/lib/tests/l1/load_data_execution.rs
    - darkmatter/lib/tests/l1/load_data_options.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/recursive_schema_types.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/schema_aggregate_events.rs
    - darkmatter/lib/tests/l1/schema_expression_syntax_checks.rs
    - darkmatter/lib/tests/l1/schema_grammar_descriptors.rs
    - darkmatter/lib/tests/l1/schemas_alphanumeric_check_cache.rs
    - darkmatter/lib/tests/l1/schemas_named_type_merge.rs
    - darkmatter/lib/tests/l1/schemas_union_postfix.rs
    - darkmatter/lib/tests/l1/shared_acyclic_selection.rs
    - darkmatter/lib/tests/l1/shell_permissions.rs
    - darkmatter/lib/tests/l1/slot_permissions.rs
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_warning_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_compose_warning_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_reference_missing_document_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_reference_missing_document_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_near_miss_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_removed_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_slot_network_denied_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_slot_network_denied_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_schema_unknown_key_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_failure_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_pending_section_target_plain.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_json.snap
    - darkmatter/lib/tests/l1/snapshots/l1__findings__reported_codes__reported_dm_transclusion_remote_needs_approval_plain.snap
    - darkmatter/lib/tests/l1/trigger_spelling_guard.rs
    - darkmatter/lib/tests/l1/user_event_authoring.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_config_producers.rs
    - darkmatter/lib/tests/l1/user_event_document_producers.rs
    - darkmatter/lib/tests/l1/user_event_expression_producers.rs
    - darkmatter/lib/tests/l1/user_event_lifecycle_refusals.rs
    - darkmatter/lib/tests/l1/user_event_occurrences.rs
    - darkmatter/lib/tests/l1/user_event_orchestration_producers.rs
    - darkmatter/lib/tests/l1/user_event_parameters_producers.rs
    - darkmatter/lib/tests/l1/user_event_presentation.rs
    - darkmatter/lib/tests/l1/user_event_records.rs
    - darkmatter/lib/tests/l1/user_event_reference_producers.rs
    - darkmatter/lib/tests/l1/user_event_result_producers.rs
    - darkmatter/lib/tests/l1/user_event_runtime_producers.rs
    - darkmatter/lib/tests/l1/user_event_schema_producers.rs
    - darkmatter/lib/tests/l1/user_event_sequence_producers.rs
    - darkmatter/lib/tests/l1/user_event_templates.rs
    - darkmatter/schemas/partials/classification.yaml
    - darkmatter/schemas/partials/error.yaml
    - darkmatter/schemas/partials/user-event-template.yaml
    - darkmatter/schemas/partials/user-event.yaml
    - darkmatter/user-events/agent/exited/event.md
    - darkmatter/user-events/agent/launch-failed/event.md
    - darkmatter/user-events/agent/malformed/event.md
    - darkmatter/user-events/agent/missing/event.md
    - darkmatter/user-events/agent/not-authorized/event.md
    - darkmatter/user-events/agent/not-installed/event.md
    - darkmatter/user-events/agent/out-of-credit/event.md
    - darkmatter/user-events/agent/plan-capped/event.md
    - darkmatter/user-events/agent/plan-capped/weekly/event.md
    - darkmatter/user-events/agent/rate-limited/event.md
    - darkmatter/user-events/agent/unknown/event.md
    - darkmatter/user-events/agent/unsupported/event.md
    - darkmatter/user-events/body/empty/event.md
    - darkmatter/user-events/changes/missing/event.md
    - darkmatter/user-events/changes/unexpected/event.md
    - darkmatter/user-events/code-block/unknown/event.md
    - darkmatter/user-events/collection/invalid-type/event.md
    - darkmatter/user-events/collection/not-iterable/event.md
    - darkmatter/user-events/collection/untyped-source/event.md
    - darkmatter/user-events/command/invalid-type/event.md
    - darkmatter/user-events/command/invalid-value/event.md
    - darkmatter/user-events/command/malformed-url/event.md
    - darkmatter/user-events/command/malformed/event.md
    - darkmatter/user-events/condition/undefined-untyped/event.md
    - darkmatter/user-events/config/invalid-value/event.md
    - darkmatter/user-events/config/malformed-path/event.md
    - darkmatter/user-events/config/malformed/event.md
    - darkmatter/user-events/config/missing-file/event.md
    - darkmatter/user-events/data/ambiguous/event.md
    - darkmatter/user-events/data/invalid-option/event.md
    - darkmatter/user-events/data/invalid-type/event.md
    - darkmatter/user-events/data/malformed/event.md
    - darkmatter/user-events/data/not-allowed/event.md
    - darkmatter/user-events/data/unsupported/event.md
    - darkmatter/user-events/directive/invalid-option/event.md
    - darkmatter/user-events/directive/malformed/event.md
    - darkmatter/user-events/directive/not-allowed/event.md
    - darkmatter/user-events/directive/unclosed/event.md
    - darkmatter/user-events/directive/unknown/event.md
    - darkmatter/user-events/directive/unopened/event.md
    - darkmatter/user-events/expression/arguments/ambiguous/event.md
    - darkmatter/user-events/expression/arguments/invalid-type/event.md
    - darkmatter/user-events/expression/arguments/invalid-value/event.md
    - darkmatter/user-events/expression/arguments/missing/event.md
    - darkmatter/user-events/expression/arguments/too-many/event.md
    - darkmatter/user-events/expression/invalid-type/event.md
    - darkmatter/user-events/expression/malformed/event.md
    - darkmatter/user-events/expression/not-allowed/event.md
    - darkmatter/user-events/expression/runaway/event.md
    - darkmatter/user-events/expression/unknown/event.md
    - darkmatter/user-events/frontmatter/malformed/event.md
    - darkmatter/user-events/heading/conflict/event.md
    - darkmatter/user-events/heading/invalid-value/event.md
    - darkmatter/user-events/image/empty/event.md
    - darkmatter/user-events/image/malformed-url/event.md
    - darkmatter/user-events/image/missing-file/event.md
    - darkmatter/user-events/image/unsupported/event.md
    - darkmatter/user-events/integration/always-true/event.md
    - darkmatter/user-events/integration/ambiguous/event.md
    - darkmatter/user-events/integration/conflict/event.md
    - darkmatter/user-events/integration/malformed/event.md
    - darkmatter/user-events/integration/missing-file/event.md
    - darkmatter/user-events/integration/not-approved/event.md
    - darkmatter/user-events/internal/bug/event.md
    - darkmatter/user-events/interpolate/not-allowed/event.md
    - darkmatter/user-events/interpolate/undefined-untyped/event.md
    - darkmatter/user-events/lifecycle/conflict/event.md
    - darkmatter/user-events/lifecycle/failed/event.md
    - darkmatter/user-events/lifecycle/invalid-type/event.md
    - darkmatter/user-events/lifecycle/invalid-value/event.md
    - darkmatter/user-events/lifecycle/not-allowed/event.md
    - darkmatter/user-events/lifecycle/not-allowed/resume/event.md
    - darkmatter/user-events/lifecycle/not-allowed/shell/event.md
    - darkmatter/user-events/lifecycle/removed/event.md
    - darkmatter/user-events/lifecycle/unknown/event.md
    - darkmatter/user-events/link/deprecated/event.md
    - darkmatter/user-events/link/empty/event.md
    - darkmatter/user-events/link/malformed-url/event.md
    - darkmatter/user-events/link/malformed/event.md
    - darkmatter/user-events/link/missing-anchor/event.md
    - darkmatter/user-events/link/missing-file/event.md
    - darkmatter/user-events/link/not-portable/event.md
    - darkmatter/user-events/list/cycle/event.md
    - darkmatter/user-events/list/empty/event.md
    - darkmatter/user-events/list/invalid-type/event.md
    - darkmatter/user-events/list/invalid-value/event.md
    - darkmatter/user-events/list/malformed/event.md
    - darkmatter/user-events/list/missing/event.md
    - darkmatter/user-events/list/not-allowed/event.md
    - darkmatter/user-events/list/runaway/event.md
    - darkmatter/user-events/list/unknown/event.md
    - darkmatter/user-events/loop/never-ends/event.md
    - darkmatter/user-events/output/empty/event.md
    - darkmatter/user-events/output/invalid-value/event.md
    - darkmatter/user-events/output/missing/event.md
    - darkmatter/user-events/output/unchanged/event.md
    - darkmatter/user-events/parameters/ambiguous/event.md
    - darkmatter/user-events/parameters/invalid-type/event.md
    - darkmatter/user-events/parameters/invalid-value/event.md
    - darkmatter/user-events/parameters/malformed-path/event.md
    - darkmatter/user-events/parameters/missing-file/event.md
    - darkmatter/user-events/parameters/missing/event.md
    - darkmatter/user-events/parameters/removed/event.md
    - darkmatter/user-events/parameters/unknown/event.md
    - darkmatter/user-events/schema/conflict/event.md
    - darkmatter/user-events/schema/cycle/event.md
    - darkmatter/user-events/schema/empty/event.md
    - darkmatter/user-events/schema/invalid-type/event.md
    - darkmatter/user-events/schema/malformed-path/event.md
    - darkmatter/user-events/schema/malformed/event.md
    - darkmatter/user-events/schema/missing-file/event.md
    - darkmatter/user-events/schema/not-allowed/event.md
    - darkmatter/user-events/schema/not-approved/event.md
    - darkmatter/user-events/schema/not-readable/event.md
    - darkmatter/user-events/schema/unknown/event.md
    - darkmatter/user-events/sequence/conflict/event.md
    - darkmatter/user-events/sequence/invalid-type/event.md
    - darkmatter/user-events/sequence/missing-file/event.md
    - darkmatter/user-events/sequence/missing/event.md
    - darkmatter/user-events/sequence/not-allowed/event.md
    - darkmatter/user-events/session/conflict/event.md
    - darkmatter/user-events/session/context/low/event.md
    - darkmatter/user-events/session/incomplete/event.md
    - darkmatter/user-events/session/interrupted/event.md
    - darkmatter/user-events/session/runaway/event.md
    - darkmatter/user-events/session/timed-out/event.md
    - darkmatter/user-events/shell/allowlist/malformed/event.md
    - darkmatter/user-events/shell/allowlist/missing-file/event.md
    - darkmatter/user-events/shell/failed/event.md
    - darkmatter/user-events/shell/malformed/event.md
    - darkmatter/user-events/shell/not-approved/event.md
    - darkmatter/user-events/shell/timed-out/event.md
    - darkmatter/user-events/style/conflict/event.md
    - darkmatter/user-events/style/deprecated/event.md
    - darkmatter/user-events/style/empty/event.md
    - darkmatter/user-events/style/invalid-type/event.md
    - darkmatter/user-events/style/invalid-value/event.md
    - darkmatter/user-events/style/unknown/event.md
    - darkmatter/user-events/system/file/not-allowed/event.md
    - darkmatter/user-events/system/file/not-readable/event.md
    - darkmatter/user-events/system/file/not-writable/event.md
    - darkmatter/user-events/system/network/error-response/event.md
    - darkmatter/user-events/system/network/failed/event.md
    - darkmatter/user-events/system/network/slow/event.md
    - darkmatter/user-events/system/network/unreachable/event.md
    - darkmatter/user-events/system/program/launch-failed/event.md
    - darkmatter/user-events/transclude/conflict/event.md
    - darkmatter/user-events/transclude/cycle/event.md
    - darkmatter/user-events/transclude/invalid-option/event.md
    - darkmatter/user-events/transclude/malformed-path/event.md
    - darkmatter/user-events/transclude/malformed-url/event.md
    - darkmatter/user-events/transclude/missing-file/event.md
    - darkmatter/user-events/transclude/missing/event.md
    - darkmatter/user-events/transclude/not-approved/event.md
    - darkmatter/user-events/transclude/not-readable/event.md
    - darkmatter/user-events/transclude/not-ready/event.md
    - renderable/src/output/link_metadata.rs
    - simplified-schema/lib/src/coercion/engine.rs
    - simplified-schema/lib/src/coercion/mod.rs
    - simplified-schema/lib/src/envelope.rs
    - simplified-schema/lib/src/errors.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/positions.rs
    - simplified-schema/lib/src/resolve.rs
    - simplified-schema/lib/src/resolve/inspect.rs
    - simplified-schema/lib/src/resolve/recursive.rs
    - simplified-schema/lib/src/resolve/select.rs
    - simplified-schema/lib/src/schema/layer.rs
    - simplified-schema/lib/src/schema/mod.rs
    - simplified-schema/lib/src/simplified/convert.rs
    - simplified-schema/lib/src/simplified/source.rs
    - simplified-schema/lib/src/simplified/standalone.rs
    - simplified-schema/lib/src/triggers/assemble.rs
    - simplified-schema/lib/src/triggers/envelope.rs
    - simplified-schema/lib/src/validate.rs
    - simplified-schema/lib/src/validation.rs
    - simplified-schema/lib/src/yaml_documents/load.rs
    - simplified-schema/lib/src/yaml_documents/registry.rs
    - simplified-schema/lib/tests/l1/exact_ranges.rs
    - simplified-schema/lib/tests/l1/isolated_constraint.rs
    - simplified-schema/lib/tests/l1/main.rs
    - simplified-schema/lib/tests/l1/object_composition.rs
    - simplified-schema/lib/tests/l1/shared_error_order.rs
documentation:
    - claudine/docs/cli/sequence.md
    - claudine/docs/topics/argv-normalization.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/configuration.md
    - claudine/docs/topics/error-architecture.md
    - claudine/docs/topics/flow-control/flow-control-reference.md
    - claudine/docs/topics/flow-control/flow-control.md
    - claudine/docs/topics/flow-control/lifecycle.md
    - claudine/docs/topics/flow-control/looping.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/repo-isolation.md
    - claudine/docs/topics/schemas.md
    - darkmatter/dmls/docs/diagnostics.md
    - darkmatter/docs/cli/clean.md
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/cli/graph.md
    - darkmatter/docs/cli/hash.md
    - darkmatter/docs/cli/index.md
    - darkmatter/docs/cli/init.md
    - darkmatter/docs/cli/policy.md
    - darkmatter/docs/cli/render.md
    - darkmatter/docs/cli/schema.md
    - darkmatter/docs/cli/validate.md
    - darkmatter/docs/darkmatter-rendering-pipeline.md
    - darkmatter/docs/errors/README.md
    - darkmatter/docs/errors/composition-problems.md
    - darkmatter/docs/errors/file-reference-failures.md
    - darkmatter/docs/errors/message-standard.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/inline/call-check.md
    - darkmatter/docs/inline/preflight-checks.md
    - darkmatter/docs/inline/toc-linking.md
    - darkmatter/docs/lsp/features.md
    - darkmatter/docs/topics/configuration.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/hyperlinking.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - darkmatter/docs/topics/lifecycle/host-artifact.md
    - darkmatter/docs/topics/lifecycle/index.md
    - darkmatter/docs/topics/list-documents.md
    - darkmatter/docs/topics/loading-data.md
    - darkmatter/docs/topics/permissions.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/schemas/schema-slots.md
    - darkmatter/docs/topics/schemas/schema-triggers.md
    - simplified-schema/docs/topics/diagnostics.md
    - simplified-schema/docs/topics/language-core.md
    - simplified-schema/docs/topics/language/objects-and-named-types.md
    - simplified-schema/docs/topics/simplified-schema-struct.md
completed-phase: 6
implemented: true
---

# Implementation Log for 2026-12-05-event-templates-own-their-messages (6 phases)

## Phase 1

- Started from commit `dde17074b`, branch `feat/fix-sequence`, Linux host (16 cores).
- Baseline (Wave 1): `darkmatter` `just test --no-fail-fast` → 19,765 passed, 0 failed, 10 skipped, no test at or above 5 s (log: `baseline/darkmatter-l1.log`, exit 0). Claudine baseline run started after Darkmatter's finished, before any source edit (log: `baseline/claudine-l1.log`).
- Migration ledger written at `implementation.md` (family checklist, parent refusal tokens, producer index entries).
- Wave 2 interfaces (done by the orchestrator, serially, so parallel workers do not collide):
  - `EventApp {Md, Claudine, Dmls}` on `EventFacts` (serialized `app`, default `md`), `app` in the shared `event_common` partial, `normalize_example` fills an omitted `example.app` with `md` and refuses anything else; `EventOccurrence::with_app` (idempotent, recursive into the cause, new preparation cell, same delivery claim).
  - Templates read facts under one `err` root: `FactsLookup` unwraps `err.`; admission refuses any other root with `expression/unknown`. All 154 shipped templates and the template test fixtures were prefixed mechanically (`detail.` → `err.detail.`); wording unchanged.
  - `TemplateError.problem: Option<TemplateProblem>` (`TemplateReason` snake_case tokens from the plan's refusal table), copied into `CatalogProblem.problem`.
  - `detail-usage` frontmatter key admitted and parsed (absent ≠ `{}`), consumers `lifecycle`/`report`.
  - `user_events::source` (`EventAnchor`, `CapturedSite`, `ExcerptTarget`, `CapturedSources`), `DiagnosticDisplay.captured`/`captured_related`, `EventOccurrence::new_with_source`, `captured_sources`, `source_for`.
  - `PresentationPlan`/`PlanBlock` on `PreparedMessage` (prose-only for now).
  - `user_events::producer_contracts` index with `supported_paths`, `observed_paths`, `check_occurrence`.
  - `LEGACY_DETAIL_USAGE` exact-prefix set naming every unmigrated template (the old `lifecycle/not-allowed` parent stays in it until its Wave 4 rewrite).
  - `Lifecycle::NotAllowed(LifecycleRefusalKind)` with optional children `resume` and `shell`; both codes added to `ACTIVE_CLASSIFICATIONS`.
  - Regenerated: root `just shipped-schemas` (twice, before and after the classification partial changed) and `just user-event-catalog --write` (154 templates, 170 active classifications verified; gallery records now carry `"app": "md"`).
- Claudine baseline: `just test --no-fail-fast` → 16,721 passed, 0 failed, 16 skipped, exit 0, 13 min 30 s. 7 tests at or above 5 s on the unmodified tree (pre-existing, load-sensitive spawn-heavy dry runs): `dry_run_interactive_session::model_presence::inline_task::populated` (5.31 s) and six `dry_run_root_independent::*` cases (5.15–5.62 s). The baseline ran concurrently with nothing else on the host except its own build.
- Wave 3 launched as three parallel workers with disjoint file ownership: template language (`template/*`, function dispatch policy), source anchors (`simplified-schema` positions, `user_events/source.rs`, capture seams), Claudine resume changes (`coordinator/active.rs`, `LifecycleResumeIncompatible`, `loop_control.rs`).
- Claudine resume worker finished: `SessionCompatibilityProperty` (12 facet tokens, `Extra(key)` → `extra:<key>`) and `SessionCompatibilityChange { property, before?, after? }`; `incompatibilities` returns typed changes in the old order; the eight plain settings publish `mask_secrets`-redacted strings (absent model omits its side), `system_prompt`/`mcp_servers`/`overlay`/`extra:*` publish only the token. `LifecycleResumeIncompatible { source_path, changed }`; native `Display` lists tokens; the Claudine status block keeps the old human labels via `label()`. No-launch and failure-then-one-finalize unchanged. Tests: `coordinator/tests.rs` (`all_facets_changed_are_named_in_comparison_order`, `provider_specific_keys_follow_the_earlier_key_then_the_later`, `plain_settings_publish_both_sides`, `published_values_never_carry_a_credential`, …), `session_key/tests.rs::a_published_change_never_carries_a_planted_credential` (through the real `session_compat_key` with planted credentials), `error/tests.rs`, `loop_control/tests/retry_resume.rs`. 34-test slice green, `just lint` clean.
- Template language worker finished: `template/directives.rs` (restricted program: `::block when=`, `::map` over a declared `err.detail` array or `err.related` with `i`, `::code` excerpt placements with `context`), `template/usage.rs` (leaf accounting, `detail-usage` checks against `producer_contracts`, legacy migration findings), `FunctionDispatch::{Standard, PureBuiltins}` on `EvaluationLookup` with `builtin_slot_class`, `template_value(err.location)` intrinsic, coordinate-read refusal, `err.cause.detail` exact-code guard, `render_with_sources`, `migration_findings`. Tests added in `user_event_templates.rs` (13), `user_event_authoring.rs` (1), `user_event_catalog.rs` (1); slice 72/72 green; `just user-event-catalog --check` and `just lint` green.
- Source anchors worker finished (partial by its own report): `PositionMap::exact_range`; `CapturedSite::{frontmatter_property, data_property, body_text, from_excerpt}`, `source::excerpt` → `CapturedExcerpt { link_line, lines }`; captures at Darkmatter schema-problem seams, transcluded children's own values, Darkmatter lifecycle refusals in `md compose` (new `report_diagnostics::WithAuthoredSource` wrapper, wired in `cli/src/commands/compose/lifecycle.rs`), Claudine single-property frontmatter excerpts (lifecycle placement refusal, inline-compose `sequence` mismatch when authored). Still uncaptured: inherited parent values (no excerpt, correctly not the receiving document's text), overlay suppliers (`Supplier::with_captured` ready, no producer proves `written_at` yet), tolerated transclusion warning causes, `captured_related`, remaining body-site `DiagnosticExcerpt` callers. Tests: `simplified-schema` `exact_ranges` (4), `darkmatter` `captured_excerpts` (15) + `diagnostic_excerpts` (7), Claudine `report_diagnostics/tests.rs` (2).
- Orchestrator: Darkmatter producers in `execution.rs` now send typed refusal tokens for the family (`initialize_shell` → `lifecycle/not-allowed/shell`, `action_placement`, `action_order`, `with_unsupported`, `function_key_values_unsupported`, `before_preflight`, `break_outside_loop`, `prep_unavailable`, `edit_unsupported`, `cancellation_recovery`); wrote the parent and both child templates (blocks per reason, `::map err.detail.changed`, `::code {{ err.location }}`); the parent left `LEGACY_DETAIL_USAGE`. `just user-event-catalog --write`: 156 templates, 170 active classifications verified.
- Wave 4/5 workers finished (presentation placements, refusal producers, DMLS authoring, docs and skills); see the migration ledger (`implementation.md`) for the producer and test inventory.
- First full Darkmatter gate after the waves: 19,829 run, 16 failed, none slow. Fixed:
  - classification registry tests (two new children, 184 codes / 222 prefixes);
  - `err` catalog gained `app` (`partials/error.yaml`) and root `just shipped-schemas` regenerated;
  - the template "shape-only" function list moved into the function registry (`functions::reveals_only_argument_shape`) for the type-scope guard;
  - DMLS reads the template root from `PreparedTemplate::expression_root()` for the root-catalog guard;
  - the template file-read source guard scans `template/completion.rs`;
  - CLI fixtures/baselines and DMLS goldens: every diff line was an added `"app": …` (43 lines, diffed before blessing).
- Darkmatter gate: `just test --no-fail-fast` → 19,830 passed, 0 failed, 10 skipped, no test ≥ 5 s (4 min 31 s). `just lint` clean. `simplified-schema` `just test` → 2,804 + 2,327 passed; `just lint` clean.
- First full Claudine gate: 16,731 run, 84 failed. Causes and fixes:
  - real bug: several Claudine-delivered records said `app: md` (dry-run JSON envelope, CLI-captured errors, stored occurrences re-attributed per read, which also broke `Arc::ptr_eq` shared-view tests). Fixed by attributing once where an occurrence is stored (`diagnostics/{user_events,restored}.rs`, `composition/prepare.rs`, `cli/src/output/error_walker.rs`, `cli/src/commands/document_check/outcome.rs`);
  - 45 insta snapshots (`dry_run_check`, `error_renderer_corpus`): only `+ "app": "claudine"` lines;
  - lifecycle refusal assertions moved from native prose to the template wording or the `misplaced_when` / `break_outside_loop` tokens (`sequence_grammar_matrix`, `lifecycle_directive_matrix`, `loop_break`, `dry_run_root_independent`, `dry_run_schema_key_occurrences`);
  - `dispatch-inventory.json` regenerated (a new test-fixture reference site, not dispatch);
  - `branch_admission::a_capped_group_keeps_at_most_cap_branches_alive_and_builds_one_per_leg` failed once under full load and passed 3/3 exact-name reruns: load-sensitive, unchanged.
- Regression found while fixing Claudine: a `dm.check.not_checked` row's related note quoted a migrated blocker's `reason` token (`misplaced_when`). Fixed in `findings/sink.rs::blocking_reason` (see decisions); test `user_event_lifecycle_refusals::a_check_blocked_by_a_refusal_quotes_its_rendered_sentence_not_its_token`.
- Final gates after all fixes: Darkmatter 19,830 passed / 0 failed; Claudine `just test --no-fail-fast` → 16,731 passed, 0 failed, 16 skipped, no test ≥ 5 s (11 min 23 s); `just lint` clean in darkmatter, claudine, simplified-schema; `just check-tier-coverage darkmatter claudine simplified-schema` clean.
- Bracket 3 (dependents): `cargo check --tests` of every workspace dependent of darkmatter/claudine/simplified-schema (`biscuit-icon-cli`, `biscuit-speaks-cli`, `biscuit-terminal-cli`, `messenger`, `messenger-cli`, `claudine-contract`, `claudine-gen`, `playa-cli`, `sniff-detection-cli`, `research`) is clean; none reads user-event records, so no further tests were narrowed in.
- Claudine L2 (tmux, headless), run by name: all 10 pass after updates. The six `level2_lifecycle_resume_refuses_when_refresh_changes_*` assert the `lifecycle/not-allowed/resume` title, each case's changed-setting bullet with before/after values, and the `retry` remedy; the two initialize-shell cases pass. `level2_tmux_mismatch_renders_styled_diagnostic_with_yaml` and `level2_tmux_removed_key_renders_styled_diagnostic_with_yaml` were already failing before this phase (slow-test log at commits `e54812dce`, `8de4372c7`; cause `ea9427d28` removed the full-frontmatter appendix by design); updated to that design (no YAML for the two-property mismatch, matching the L1 PTY test; the single `2 │ pre_checks:` excerpt row for the removed key). Their WezTerm twins were updated the same way but skip on this host.
- Cross-OS (`just cross-check <pkg> --os <os>`; criteria met: terminal output and diagnostics changed, blast radius above three packages):
  - WSL2: simplified-schema 2,804 passed; darkmatter 14,180 passed; claudine 7,939 passed.
  - Native Windows: simplified-schema 2,803 passed; darkmatter 14,115 passed; claudine 7,840 passed. The first darkmatter attempt failed to link with `os error 1455` because I ran the Windows and WSL legs concurrently on the one machine (a documented rig trap); the poisoned `target\x86_64-pc-windows-msvc` of this worktree's clone was removed and the legs rerun one after another.
  - macOS: not tested. Every `macos` leg on `bolt` stops with `just: command not found` after building its archive (documented rig trap: `/opt/homebrew/bin` is off the bash login `PATH`; the fix is on the rig, which this session did not change). No test ran, so `os-failing` is not set; a pull request's CI proves macOS.

### Requirement → test mapping (Phase 1)

| Requirement | Tests |
| --- | --- |
| `err` root only; pure built-ins; effectful/host/coordinate reads refused | `darkmatter::l1 user_event_templates::*` (admission, dispatch, coordinate refusal), `user_event_authoring::*` |
| `::block` / `::map` / `::code` restricted program, inactive branches checked | `user_event_templates::*` (zero/one/many map items, nested/callback maps, inactive branches) |
| leaf usage accounting, `detail-usage` matrix, producer-proved unread facts | `user_event_templates::*`, `user_event_catalog::*`, `user_event_lifecycle_refusals::*` (`check_occurrence` over real producers) |
| `example.app` default and validation; `app` on records | `user_event_templates::*`, `user_event_records::*`, `findings::reported_codes` snapshots, CLI `output_envelope`, `schema_validate_shipped_artifacts` |
| exact source capture and slicing | `simplified-schema::l1 exact_ranges` (4), `darkmatter::l1 captured_excerpts` (15), `diagnostic_excerpts` (7), Claudine `report_diagnostics/tests.rs` (2) |
| retained plan, placed excerpts, no file reads in preparation/presentation, machine output excerpt-free | `user_event_presentation::placed_excerpts::*` (12, incl. source guard), `user_event_occurrences::*` |
| typed resume changes, redaction | Claudine `coordinator/tests.rs`, `session_key/tests.rs::a_published_change_never_carries_a_planted_credential`, `error/tests.rs`, `retry_resume.rs`; L2 `level2_lifecycle_resume_refuses_when_refresh_changes_*` |
| `lifecycle/not-allowed/{shell,resume}` selected with no fallback; parent survives; selection forms distinct | `user_event_lifecycle_refusals::*` (7), Claudine `error/user_events/tests.rs::lifecycle_refusals::*` (4), L2 initialize-shell cases |
| `app` attribution per host (md/claudine/dmls) | `user_event_lifecycle_refusals::a_refusal_md_reports_is_attributed_to_md`, Claudine `user_event_occurrences::direct_inline_and_sequence_prompt_preparation_project_the_shared_classified_facts`, `dry_run_check` snapshots, DMLS response-contract goldens |
| DMLS completion/diagnostics for templates | `darkmatter-lsp::l1 user_event_templates::*`, `user_event_occurrences::*`, `document_user_events::*` |
| not-checked rows explain migrated blockers in prose | `user_event_lifecycle_refusals::a_check_blocked_by_a_refusal_quotes_its_rendered_sentence_not_its_token`, `findings::a_skipped_check_retains_its_classified_blockers_original_reason` |

Skipped or pre-existing: macOS cross-check (rig); WezTerm L2 twins (no WezTerm on this host); the two tmux capture L2 tests were red before this phase (updated, now green).

## Phase 2

- Split: three parallel workers by family (A: `schema`/`list`/`frontmatter`; B: `parameters`; C: `config`/`integration`). Shared files (`catalog.rs` legacy set, `producer_contracts.rs`) are edited only at each worker's own lines/markers; the orchestrator owns `implementation.md`, the gallery, this log, and the phase gates.
- Ken's commit job committed most of this phase's work mid-run as `e39595965` ("fix(darkmatter): let user-event templates own diagnostic messages"); the remainder is uncommitted. Phase 2's file lists in frontmatter are that commit's files plus the working tree, excluding other sessions' spec folders and `prompts/`.

### Wave 6-7: migration (three parallel workers)

- All 39 templates are strict: `parameters/*` (8), `schema/*` (11), `list/*` (9), `frontmatter/malformed`, `config/*` (4), `integration/*` (6). None remain in `LEGACY_DETAIL_USAGE`. Each template has a closed declaration shrunk to its real producers, a token `reason` enum, one `::block` per token with an explanation and remedy, and `::code {{ err.location }}`. Per-family ledgers (removed prose → facts, tokens, producer index entries and proving tests) are in `implementation.md`.
- New proving tests: `darkmatter/lib/tests/l1/user_event_{schema,parameters,config}_producers.rs`, `darkmatter/cli/src/io/tests.rs`, Claudine `document_facts_proofs`, `diagnostics/user_events/tests.rs`, `composition/error/user_events/tests.rs`, `output/error_report/tests.rs`, `dry_run_invocation_prerequisites::network_cell`. Each calls the real producer, `check_occurrence`, and rejects the fallback message.
- Orchestrator fixes after the workers: an `expression/*` slot refusal (unmigrated) kept its host sentence (`admission_detail_reason`); a list template's expression failure keeps its cause's `reason` (it printed `template_expression`); the `parameters/unknown` example now uses a realistic `property` (`/titel`).

### Wave 8: broad regression checkpoint

- Darkmatter `just test --no-fail-fast`, round 1: 19,869 run, 30 failed. Grouped by cause:
    - real losses: the JSON parser's duplicate-key text (`schema/malformed`), the key an unsafe frontmatter edit could not place (`frontmatter/malformed`), the function-type cause (`schema/malformed`), literal-glob hints (`schema/missing-file`, `parameters/missing-file`), the network remedy (`schema/not-approved/rejected`), the missing `$state` key name (`list/invalid-value`), the section-shape remedy (`prologue: []`), the setter's parent name, and the column in a placed excerpt's location link;
    - a DMLS validator-cache eviction (`validation_timing_log`): ~150 closed template schemas evicted the document's validator from the shared 64-entry cache. Fixed by `SimplifiedSchema::with_private_validator_cache()` for template schemas;
    - wording-only assertions and snapshots (`findings::reported_codes`, `compose_lifecycle_approval`, `compose_shell*`, `policy_verbs`, `property_paths`, the excerpt gutter in `schema_recursive`), and the stale gallery.
    All fixed by two parallel fix agents plus the orchestrator. Losses were restored as typed facts (see decisions). Relaxations of position assertions made during migration were reverted once the column returned.
- Claudine `just test --no-fail-fast`, round 1: 16,752 run, 92 failed, all `claudine-cli` L1. Real losses: the YAML parser text in `claudine doctor`'s `config/malformed`, the looping document for `CLAUDINE_MAX_ITERATIONS`, the failure class of the `InvalidReference` parameters producer, plus the shared list/expression regression above. Everything else was wording (removed keys, shell-value refusals, provider-tail rejection, frozen graph, autocomplete, grammar matrix) or regenerated artifacts (`dispatch-inventory.json`, one insta snapshot). The entry-point parity harness now reads `detail.failure`.
- Final Linux gates (no other agent running):
    - `darkmatter` `just test --no-fail-fast`: 19,874 run, 19,874 passed, 10 skipped; none at or above 5 s.
    - `claudine` `just test --no-fail-fast`: 16,754 run, 16,754 passed, 16 skipped; none slow.
    - `simplified-schema` `just test --no-fail-fast`: 2,804 + 2,327 run, all passed.
    - `just lint` is clean in `darkmatter`, `claudine` and `simplified-schema`; `just check-tier-coverage darkmatter` shows 0 stranded.
    - Doc edits made after the gates were checked by the tests that read docs: 72 Darkmatter tests (`docs_style_examples`, `current_root_*`, `trigger_spelling_guard`, `render_tree_roundtrip`, `schema_triggers`) and 146 Claudine tests (`loop_startup_source`, `research_sequence_artifacts`, `dispatch_inventory`).
- Artifacts: `just shipped-schemas` from the root (twice: after migration and after the fix round; only `claudine/lib/generated/globals.lifecycle.json` changed), and `just user-event-catalog --write` (156 templates, 170 active classifications; gallery regenerated).
- Docs and skills were updated by two documentation passes; the caller skills were republished (`just publish-skills` in `darkmatter/` and `claudine/`). The stale terminal examples in `darkmatter/docs/errors/file-reference-failures.md` were replaced with real `md` output.
- Slow test (Linux): `darkmatter-lsp::l1 current_member_diagnostics::sequence_task_guard_known`. Phase 1 baseline: 4.58 s in the package run. Now: 4.77–4.79 s in the package runs, 5.06 s in one package run, and 5.08 s alone. Attempt 1 split the `keys(...)` call check into its own test; one LSP session costs ~4.5 s by itself, so the split gained nothing and was reverted. Attempt 2 compared against the baseline: the cost is DMLS session startup and first analysis, not this phase's templates. Pre-existing and borderline; reported, not fixed.
- Requirement-to-test mapping: each migrated template is covered by catalog verification (`user_event_catalog::`, `user_event_templates::`, examples render without fallback), by real-producer proofs (`check_occurrence` plus no fallback) per producer index entry, and by existing CLI/DMLS assertions updated to the template wording. Restored facts each have a named proof (`user_event_schema_producers::{a_refused_hash_edit_names_the_key_it_could_not_place, a_json_schema_that_does_not_parse_quotes_the_json_parser, a_function_type_in_a_value_position_names_its_cause, a_schema_reference_that_looks_like_a_glob_says_it_is_read_literally}`, Claudine `a_yaml_syntax_problem_quotes_the_parser`, `parameter_facts_proofs::an_unresolvable_prompt_argument_sends_its_resolver_class`). The Input Robustness Matrix does not apply: no new configuration reader was added. The YAML `detail-usage`/`example.app` readers are unchanged since Phase 1.

### Cross-OS check

Applies because diagnostic and snapshot text containing paths changed, and the blast radius spans more than three packages. Run with `just cross-check <pkg> --os <os>`, Windows first, then WSL (one machine). macOS (bolt) cannot run `just`, so it was not checked.

| Package | Windows (build-win) | WSL2 (build-wsl) |
| --- | --- | --- |
| simplified-schema | 2,803 passed | 2,804 passed |
| darkmatter | 14,155 passed | 14,220 passed |
| darkmatter-cli | 3,160 passed | 3,179 passed |
| darkmatter-lsp | 2,449 passed | 2,452 passed |
| claudine | 7,860 passed | 7,959 passed |
| claudine-cli | 7,318 passed | 8,474 passed (second run) |

- The first WSL `claudine-cli` run failed to compile with "No space left on device" on the rig (8.5 GiB free); no tests ran. `just sweep build-wsl` reclaimed 42.4 GiB of incremental caches and the rerun passed. This was an environment problem, not a test failure, so `os-failing` is not set.

## Phase 3

- Started 2026-12-06. Scope: 59 templates (16 expression-side, 43 document-side). The working tree still holds Phase 2's uncommitted remainder, so `git status` is not this phase's change set alone; this phase's files are tracked by the workers' reports.
- Split across three parallel workers by family, with one owner per function region of the shared `document_events.rs`: expressions (`expression`, `interpolate`, `condition`, `collection`: 16), references (`transclude`, `link`, `image`: 21), documents (`data`, `directive`, `code-block`, `heading`, `style`, `body`: 22). Each worker added its producer index entries below its own marker in `producer_contracts.rs` and removed its own prefixes from `LEGACY_DETAIL_USAGE`.
- Migration workers (parallel, about 2 h): all 59 templates are strict, out of `LEGACY_DETAIL_USAGE`, and have producer index entries proven by real-producer tests: `darkmatter::l1 user_event_{expression,reference,document}_producers` (16 + 9 + 11 tests), DMLS `document_user_events`/`registered_error_codes`/`user_event_templates`, Claudine `expression_facts_proofs` and `document_facts`, and CLI unit tests for style input, inline rules, and the empty body. Ledger rows are in `implementation.md` (three Phase 3 sections plus the fix round).
- Phase 2 carry-overs done: `document_schema.rs::admission_detail_reason` and the list `TemplateExpression` branch now send tokens.
- Artifacts: `just user-event-catalog --write` (156 templates, 170 active classifications, gallery regenerated) and root `just shipped-schemas` (only `claudine/lib/generated/globals.lifecycle.json` changed). `just user-event-catalog --check` and `just shipped-schemas --check` pass.

### Gates and fix rounds

- First full Darkmatter run: 68 failures, each a test owned by another worker's family (old prose, notes, or detail fields). First Claudine run: cut off at test 12,602/16,760 by a 10-minute foreground wait, with about 60 failures of the same kind. Three fix workers split them by test file. Real fixes they found:
    - ICMP refusal fell back to the literal "could not be prepared" message (prose reason, undeclared fields).
    - Lifecycle `when` call warnings had lost the function name and arguments.
    - A selected task's `when` named an effective path the author never wrote.
    - `transclude/invalid-option` had lost the section key and binary-file remedy.
    - A malformed CSS import fell back to the literal message.
    - The entry-point parity runner read the failure class from a display row that no longer exists.
    - An invalid `style.markdown` rule no longer named the rule.
    - Inline-prompt collection and toc failures no longer named the prompt file.
- Second Claudine run: 13 failures (nested-span wording in `wrap_compose_validation`, the supplier field in `task_input_precedence`, the cycle chain, an `ast_parse` reason). A fourth worker fixed them. It added `literal` to `expression/not-allowed`, because acceptance tests require the quoted string to be named, and a location fallback for `LifecycleNestedSpanInLiteral`.
- I added the missing real-producer proof of `binary`/`construct` (`user_event_reference_producers::composition_reference_failures_send_a_token_and_their_operands`) and fixed "1 arguments" plurals in three argument templates.
- Final Linux gates, all on the final source:
    - `darkmatter`: `just test --no-fail-fast` 19,920 passed; `just lint` clean.
    - `claudine`: 16,760 passed; lint clean.
    - `renderable`: 733 passed; lint clean.
- Bracket 3 was run, not skipped. The seam changed: diagnostic text and detail shapes that Claudine reads, and a public field on `renderable::LinkTitleNotice::Malformed`. Only Darkmatter matches on that variant.

### Slow tests (Linux)

- `darkmatter-lsp::l1 current_member_diagnostics::{sequence_task_guard_known, default_darkmatter_has_no_pid_member_and_placeholders_stay_clean}` reached 5.44 s and 5.07 s in the last package run, while the host load average was 11-15. Earlier package run: 4.63 s and 4.35 s. Alone: 4.36 s and 4.09 s. Their one cause is DMLS session startup, already investigated in Phase 2 (two attempts; the split gained nothing). This phase did not touch the module. Reported, not retried.

### Cross-OS check

Applies: diagnostic and snapshot text with paths changed, and the blast radius is more than three packages. Ran `just cross-check <pkg> --os <os>`, Windows then WSL (one machine). macOS (`bolt`) cannot run `just` from cross-check.

| Package | Windows (build-win) | WSL2 (build-wsl) |
| --- | --- | --- |
| renderable | 733 passed | 733 passed |
| darkmatter | 14,191 passed (after the fix below) | 14,256 passed |
| darkmatter-cli | 3,162 passed | 3,181 passed |
| darkmatter-lsp | 2,457 passed | 2,460 passed |
| claudine | 7,866 passed | 7,965 passed |
| claudine-cli | 7,318 passed | 8,474 passed |

- Windows failed `error_snapshots::markdown_error::shared_error_payloads_fit_the_result_size_budget`. `DataError::Malformed` gained `kind: Box<MalformedKind>` this phase; Windows paths are wider, so the error passed the 136-byte budget there. Fix: `location` is now `Box<DataSourceLocation>`; construction sites and readers were updated. The rerun passed 14,191 on Windows and 14,256 on WSL. The darkmatter-cli, darkmatter-lsp, and claudine-cli cross-OS runs predate this layout-only change; it passed the full Linux suite.
- The first batch printed no summary for `claudine` on either OS, because my log filter sorted and truncated the output. Both were rerun with full logs and passed (table above).
- Every slow-test line on Windows and WSL reported none at or above 5 s.

### Requirement-to-test mapping

- Each migrated template:
    - catalog verification (`user_event_catalog::`, `user_event_templates::`; examples render without the fallback);
    - a real-producer proof per producer index entry (`check_occurrence`, no fallback, native `Display` not quoted);
    - existing CLI, DMLS, and Claudine assertions updated to the template wording, with refusal-before-launch, exit status, location, ordering, and count assertions kept.
- The undefined-function `md`/`claudine` guidance difference: `user_event_expression_producers` and the `expression/unknown` gallery entries.
- The Input Robustness Matrix does not apply: no new configuration reader was added.

## Phase 4

- Started 2026-12-06. Scope: 22 templates — `lifecycle/{conflict,failed,invalid-type,invalid-value,removed,unknown}`, `loop/never-ends`, `sequence/{conflict,invalid-type,missing,missing-file,not-allowed}`, `command/{invalid-type,invalid-value,malformed,malformed-url}`, `changes/{missing,unexpected}`, `output/{empty,invalid-value,missing,unchanged}`.
- Before splitting the work I pre-wired the shared seams so parallel workers own disjoint files: three producer-index markers in `producer_contracts.rs` (`phase-4:lifecycle`, `phase-4:sequence`, `phase-4:results`); one hook in Claudine's `attach_classified` calling three new fact modules (`composition/error/user_events/{lifecycle_facts,sequence_facts,result_facts}.rs`); three new Darkmatter proof files declared in `lib/tests/l1/main.rs` (`user_event_{orchestration,sequence,result}_producers.rs`).
- Three parallel workers, one per family group, each owning its templates, fact module, and proof file:
    - lifecycle and loop (7 templates);
    - sequence (5);
    - command, changes, and output (10).
- All 22 templates are now strict and out of `LEGACY_DETAIL_USAGE`, which holds only Phase 5 families. Each has a closed `detail`, a required `reason` enum naming the native variant, one `::block` per token, and `::code {{ err.location }}`.
- Producer index entries:
    - `phase-4:lifecycle`: `darkmatter.{lifecycle_grammar,lifecycle_expression,lifecycle_run_failure,lifecycle_action_failure}`, `dmls.lifecycle_host_events`, `claudine.{lifecycle_facts,lifecycle_action_failure}`.
    - `phase-4:sequence`: `claudine.sequence_facts`, `claudine_cli.document_check_sequence`, `darkmatter.missing_document.sequence`, `dmls.sequence_states`.
    - `phase-4:results`: `darkmatter.{execution.results,document_events.setters}`, `darkmatter_cli.{frontmatter_arguments,command_inputs}`, `claudine.{result_facts,claudine_error.commands,runtime_results}`, `claudine_cli.{cli_arguments,wrapper_arguments,document_check_arguments}`.
- Specific behavior carried by the migration:
    - An authored `error(...)` publishes its text as `authored_message` and names the raising `event`.
    - A failed `edit` keeps its typed failure as the immediate cause.
    - Loop limits carry `limit` and `iteration`.
    - Completion `problems[]` keep order with typed `kind`, a problem `reason` token, and constraint operands, and no generated `message`.
    - The inline-compose mismatch's two display notes are gone. The template words the remedy with `claudine sequence`, and the speculative `sections` advice is dropped.
    - Missing and unchanged outputs stay separate codes.

### Gates and fix rounds

- Artifacts: `just user-event-catalog --write` (156 templates, 170 active classifications, gallery regenerated) and root `just shipped-schemas` (only `claudine/lib/generated/globals.lifecycle.json` changed). Both were re-run after the last template change.
- First full Darkmatter run: 19,932 tests, 10 failed. Three causes:
    - A catalog test still expected completion problems with a `message`. Updated it to the typed item, and added a case that refuses a generated `message`.
    - A foreign-document test matched the old stack-shape prose. It now checks `stack_invalid_shape` and `property`.
    - The `edit` action's failures had lost their specific reason (`create_new` occupied, terminal editor without a terminal, URL refused, editor launch failure). Fixed at the root:
        - `edit_failure` and `editor` facts come from a shared `execution::edit_failure_facts`, used by Darkmatter and Claudine's `LifecycleEditFailed`.
        - `EditError::NoInteractiveTerminal.reason` became the typed `editor::TerminalShortfall`.
        - `lifecycle/failed` gained one block per `edit_failure`, plus blocks quoting a still-legacy cause's reason under its exact cause code.
- First full Claudine run: 16,783 tests, 72 failed. They were the cross-family expectations each worker had left to the others, plus four profile unit tests. Two fix workers split them by family and test file:
    - lifecycle side: 48 tests. All were assertion updates. Two template wording fixes: the `set` long-form advice was wrong, and `removed` repeated its first sentence.
    - sequence and results side: 27 tests. One source fix restored native `Display` for Claudine's `CapturedOccurrence`, which had started printing the token. The dispatch inventory was regenerated (line shifts plus test references only).
    - No information-losing producer was found in that round besides `edit` above.
- Added `lifecycle` and `loop` to `document.rs::template_owns_remedy`. A removed lifecycle variable had printed its replacement twice.
- Final Linux gates, all on the final source:
    - `darkmatter`: `just test --no-fail-fast` 19,932 passed; `just lint` clean.
    - `claudine`: 16,783 passed; `just lint` clean.
    - No L1 test at or above 5 s in either run.
- Bracket 1 was not run separately: three workers changed overlapping seams, so the packages were run in full (bracket 2) once merged.
- Bracket 3: the seam changed. That covers diagnostic text and detail shapes, plus the public `EditError::NoInteractiveTerminal` field type. Claudine, the only dependent reading `editor`, `user_events`, or `lifecycle`, ran in full. The other Darkmatter dependents (messenger, sniff, research, biscuit-speaks, biscuit-terminal, biscuit-icon, playa) reference none of the changed modules (`rg`), so they were not run.
- The affected-scope skip does not apply: source changed, and both gates ran.

### Requirement-to-test mapping

| Requirement | Tests |
| --- | --- |
| Each migrated template prepares, its examples render, and its reads are accounted for | `user_event_catalog::`, `user_event_templates::`, `user_event_gallery::`, `just user-event-catalog --check` |
| Every producer index entry is supplied by its real producer, with no fallback and no quoted native `Display` | Darkmatter `user_event_{orchestration,sequence,result}_producers`; Claudine `composition::error::user_events::{lifecycle_facts,sequence_facts,result_facts}::tests`, `diagnostics::user_events::tests`, `error_walker::tests::results_proofs`, `dry_run_check::document_check_task_findings_send_tokens_their_producer_claims`; DMLS `registered_host_views`, `claudine_schema_discovery` |
| `authored_message` and the event of an authored `error` | `user_event_orchestration_producers::action_failures_and_authored_errors_keep_their_own_words_apart`, `compose_lifecycle::*_err_authored_message_whole` |
| `edit` refusals keep their reason and launch nothing | `compose_edit_action::*` (no-launch and no-creation assertions kept), `editor_service::*`, `user_event_orchestration_producers::a_failed_edit_names_its_target_and_keeps_the_typed_cause` |
| Ordered completion problems, typed only | `user_event_catalog::event_templates_require_closed_completion_problem_items`, `result_facts::tests` |
| Inline-compose mismatch: no notes, `claudine sequence` remedy | `inline_compose_sequence_mismatch`, `dry_run_inline_prompt_declarations`, `level2_inline_compose_mismatch_capture` (L2, updated, not run) |
| Exit status, location, order, count, and refusal before launch kept | the existing Claudine CLI and Darkmatter CLI suites, with assertions updated only for wording and tokens |

- The Input Robustness Matrix does not apply: no configuration reader changed.
- Pre-existing items worker reports flagged that this phase did not fix:
    - a second `lifecycle/removed` for `state[...]` reads at `render`;
    - `RemovedGrammar` reports `body:4`-style properties.

### Cross-OS check

Applies: diagnostic and snapshot text containing paths changed, and the blast radius is five packages. I ran `just cross-check <pkg> --os <os>` on Windows and then WSL, one after the other, because they share one machine. macOS (`bolt`) cannot run `just` from cross-check.

| Package | Windows (build-win) | WSL2 (build-wsl) |
| --- | --- | --- |
| darkmatter | 14,203 passed | 14,268 passed |
| darkmatter-cli | 3,162 passed (4 slow) | 3,181 passed |
| darkmatter-lsp | 2,457 passed (59 slow) | 2,460 passed (41 slow) |
| claudine | 7,883 passed | 7,982 passed |
| claudine-cli | 7,316 passed, 8 failed, then fixed (76 slow) | 8,480 passed |

- Windows failed 8 tests, all `dry_run_body_mode::*` collision tests (`competing_groups_*`, `same_group_keeps_*`, `registration_between_competing_groups`, `referenced_*`). The longer Windows temp path moved the line wrap so it split `inline-compose` at its hyphen, and the test's whitespace-joined match missed the remedy sentence. The matcher (`assert_collision_guidance`) now joins a line that ends in `-` to the next. `dry_run_body_mode::` passed 129/129 on Linux and on Windows (round 1 of 3).
- No OS is still failing, so `os-failing` is not set.

### Slow tests

Linux: none at or above 5 s in either final package run.

The rigs report slow tests that Phase 3 did not:

- **DMLS session startup** (`darkmatter-lsp`, the `claudine_*`, `current_member_diagnostics`, and `registered_error_codes` modules): Windows 59 tests, up to 8.49 s; WSL 41 tests, up to 8.49 s. Two named tests:
    - `current_member_diagnostics::sequence_task_guard_known`: Linux 4.22 s alone (4.36 s alone at Phase 3); Windows 5.39 s alone; WSL 7.05 s alone.
    - `claudine_task_guards::task_guards_check_pid_arguments_and_group_when_stays_unknown`: Linux 3.96 s; Windows 5.03 s; WSL 6.90 s alone.
- Attempt 1 measured where the time goes. A full catalog preparation costs about 1.45 s on Linux (`user_event_catalog::*`), and the 22 migrated templates grew from about 65 KB to about 85 KB. Linux timings did not move against Phase 3, so the growth is not visible on this host.
- Attempt 2 made `host_profile::builtin_error_codes`, which DMLS calls at session start, read field names from the template frontmatter instead of preparing the whole catalog, with a guard test proving the names were identical. The time stayed the same: 4.32 s against 4.22 s. Something else in the session still prepares the catalog, or the time goes elsewhere. I reverted the change and stopped, as the two-attempt rule requires.
- **CLI process spawns on Windows** (`claudine-cli` 76 tests: 20 in `initialize_state_matrix`, 4 in `dry_run_body_mode`, and others, 5.0–6.48 s; `darkmatter-cli` 4 tests in `compose_after_initialize` and `supplied_section_recovery`, up to 5.48 s). I measured `dry_run_body_mode::` run as one module on Windows: 7 of its 129 tests were still 5.0–5.68 s. No code change was attempted for this group. WSL and Linux report none of them.

## Phase 5

- Started from the uncommitted Phase 4 tree on `feat/fix-sequence`, Linux host. The working tree still held Phase 4's edits, so this phase's file lists come from a `git stash create` snapshot taken before the first edit (nothing was stashed or staged).
- Migrated all 33 `agent`, `session`, `shell`, `system`, and `internal` templates to closed, strict contracts. `catalog::LEGACY_DETAIL_USAGE` is an empty list; the catalog verifies 156 templates and 170 active classifications with no migration findings.
- Work was split so that no two workers edited the same file:
    - Round 1, in parallel: (A) the 16 `shell/*`, `system/*`, `internal/bug`, `session/interrupted` templates with every Darkmatter library, CLI, and DMLS producer, and the `lifecycle/failed` cause blocks; (B) the 17 `agent/*` and other `session/*` templates with their Claudine producers.
    - Round 2, in parallel: (C) Claudine's producers of the round 1 (A) codes; (D) Darkmatter test leftovers and two missing producer proofs.
    - Then, by the orchestrator: the retired-guardrails warning, gallery inputs, artifact regeneration, a documentation pass, and the gates.
- Producers send a snake_case `reason` token and typed operands. The only free text is a named quotation: `provider_message`, `os_error`, `stderr`, `parser_message`, `prompt`, `git_error`. `internal/bug` sends an `invariant` token and typed operands instead of `reason`.
- Prose fallbacks removed from Claudine's `from_signal` (`"Provider signal: …"`), `from_runtime_kind` (`"The run reported …"`), `from_snapshot` (the snapshot's `message` as `reason`), and the `error.to_string()` tails of `from_claudine_error` and `from_harness_error`. A snapshot restores only the typed facts its template declares (`runtime_facts::{admitted, retained}`); ambiguous legacy snapshot codes still restore nothing.
- `agent/plan-capped` and its `weekly` override were migrated together with identical contracts; the five-hour child still inherits the parent.
- `document.rs::template_owns_remedy` covers the five families, and `template_states_all_evidence` clears display notes for `shell`, `system`, and `internal`.
- New Claudine modules: `diagnostics/user_events/runtime_facts.rs`, `composition/error/user_events/{agent_facts,system_facts}.rs` (each hooked once in `attach_classified`).
- Producer index: 13 Darkmatter-side entries under `// phase-5:darkmatter-runtime`, 8 under `// phase-5:claudine-agent-session`, 8 under `// phase-5:claudine-runtime`, and `claudine.retired_guardrails`.
- Found and fixed during the phase:
    - The retired inline-guardrails warning would have become an `internal/bug` with no advice. It is now `config/invalid-value` / `reason: retired_guardrails` (see decisions-for-review).
    - Four hand-built gallery inputs from earlier families (`parameters/missing` twice, `parameters/invalid-type`, `transclude/missing-file`) still sent prose facts and rendered the fallback message. They now send typed facts; the only fallback entry left in the gallery is the intentional "Template refusal: literal fallback".
- Regenerated with `just user-event-catalog --write` (inventory, gallery) and root `just shipped-schemas` (`claudine/lib/generated/globals.lifecycle.json`; the other artifacts were current).
- Comment and code drift resolved in favor of the code: the skill's "Temporary legacy set" and "Slot refusals across families" bullets, `darkmatter/docs/errors/user-events.md` (token tables, removed `hint`/`notes`/`native_line` statements, a `detail.reference` example that should read `url`, completion `problems[]` fields), `darkmatter/docs/topics/lifecycle/index.md` (the old mutation-root sentence), `claudine/docs/topics/pre-flight-checks.md` ("Error Messages" examples that no longer exist), and `claudine/docs/topics/error-architecture.md` (`detail.failure == 'blacklisted'` is `detail.reason`).
- Not done, left for Phase 6 (see `message-to-agent`): removing the now-dead `LEGACY_DETAIL_USAGE` constant and its downgrade branch.

### Gates and fix rounds

- Bracket 1: `hug blast-radius` was not used. The change spans five packages and 35 templates that tests reach by spawning binaries and reading rendered text, which a symbol search does not see; each worker instead ran module-anchored `just test-slice` runs over the modules it touched (Claudine CLI: every `tests/l1` module, 6,258 tests in 95 slices).
- Bracket 2, Darkmatter: `just test --no-fail-fast` from `darkmatter/`: 19,955 run, 19,955 passed, 10 skipped, 41 slow. `just lint`: clean (including the Zed WASM check). `just check-tier-coverage darkmatter` (root recipe): 0 stranded.
- Bracket 3, Claudine (the only dependent that reads the changed seam; both its library and CLI were changed): `just test --no-fail-fast` from `claudine/`: 16,832 run, 16,831 passed, 1 failed, 16 skipped, 2 slow. The failure, `composition::error::execution_user_events::a_forwarded_argument_reports_its_redacted_spelling_and_mismatch_kind`, asserted a display note and a display-name provider that the migrated `agent/unsupported` template replaced; its expectation now reads the template-written message and the provider slug, and it passes by exact name. The suite was not rerun in full after that one-test fix. `just lint` from `claudine/`: clean, rerun after the last source edit. `just check-tier-coverage claudine`: 0 stranded.
- Other dependents of Darkmatter or Claudine (`biscuit-icon-cli`, `biscuit-speaks-cli`, `biscuit-terminal-cli`, `messenger`, `messenger-cli`, `claudine-contract`, `claudine-gen`, `playa-cli`, `sniff-detection-cli`, `research`): none references the changed codes, facts, or error types; `cargo check --all-targets` over all ten passes. Their tests were not run.
- No pre-existing failures and no skipped tests beyond nextest's default-filter skips.

### Requirement-to-test mapping

| Requirement | Tests |
| --- | --- |
| All 33 templates strict, examples render, inheritance kept | `user_event_catalog::*` (incl. `embedded_examples_and_active_classifications_are_verified`, `five_hour_gallery_child_inherits_and_weekly_overrides_the_parent_template`), `user_event_templates::no_shipped_template_is_legacy_and_an_unread_declaration_fails_strictly`, `user_event_gallery::*` |
| Darkmatter shell, system, internal, interruption producers send tokens and claimed facts only; no fallback | `user_event_runtime_producers::*` (17), `execution_user_events::*`, `effects_integration::*`, CLI `render_style`, `io::tests`, `commands::init`, `approval` unit tests, DMLS `document_user_events::*` |
| `lifecycle/failed` words a typed cause | `user_event_orchestration_producers::a_failed_edit_*`, CLI `compose_edit_action::*` |
| Claudine signals, runtime kinds, snapshots, `ClaudineError`, `HarnessError` send typed facts; secrets masked; ambiguous snapshot restores nothing | `diagnostics::user_events::tests::*` (incl. `runtime_proofs`), `diagnostics::restored::tests::*`, `harness::error::tests::*` |
| Claudine composition wrappers | `composition::error::user_events::agent_facts::tests::*`, `…::system_facts::tests::*`, `composition::error::execution_user_events::*` |
| End-to-end through the real binaries | Claudine CLI `tests/l1` (`dry_run_check::codes::*` snapshots, `contextual_errors`, `inline_prompt_shell_preflight`, `lifecycle_shell_templates`, `wrap_compose_preflight`, `sequence_errors_cli`, …), Darkmatter CLI `compose_shell*`, `compose_lifecycle*`, `error_renderer_corpus`, `validate_refs` |
| Editor sees the new detail members | DMLS `registered_error_codes::*`, `nested_event_fields::*` |
| Retired guardrails warning keeps its advice | `composition::guardrails::tests::a_retired_guardrails_warning_is_a_config_event_at_the_guardrails_file`, CLI `dry_run_invocation_prerequisites::retired_guardrails_are_one_warning_at_the_guardrails_file` |
| Regenerated artifacts are current | `user_event_gallery::gallery_matches_the_compiled_example`, `just shipped-schemas` ("every shipped artifact is current"), `dispatch_inventory::dispatch_inventory_matches_committed_file` |

The Input Robustness Matrix does not apply to this phase: it changed templates, producers, and renderers, not a configuration reader.

### Slow tests

Linux, one list. The host's load average was 10 to 22 during both full runs (other sessions share it).

| Tests | In the package run | Alone | Attempts |
| --- | --- | --- | --- |
| 41 DMLS tests: 35 in `claudine_schema_discovery::*` and 6 in `claudine_schema_key_parity::*` (one cause) | 5.0 to 9.1 s | about 3.0 to 3.4 s (`markdown_states_map_observation` 2.99 s, `a_catalog_root_keeps_its_open_data` 3.35 s) | One. Measured alone and in the run: fast alone, slow under CPU competition. Each test starts a server that prepares an installed Claudine bundle from source. The recorded history shows the same group slow at earlier commits (54 tests up to 11.7 s, 17 up to 6.1 s), and the lifecycle artifact they load shrank this phase (120 KB to 55 KB), so the phase did not add the cost. No profiler is installed on the host and `ptrace` is restricted, so I could not attribute the 3 s further and changed nothing. |
| `dry_run_body_mode::rejected_standalone_task_group_does_not_register`, `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt` (Claudine CLI) | 5.01 s, 5.65 s | 3.29 s, 3.49 s | One. Measured alone and in the run: each spawns `claudine` several times and crossed 5 s only under host load. This phase changed only expectations in that file. Nothing changed. |

No second attempt was made for either group; both are still slow in a loaded package run.

### Second run of the phase (2026-12-06 to 2026-12-07): gates rerun, cross-OS check

The phase was started again on a tree that already held the work above (task checked, frontmatter set). Nothing in the 33 templates or their producers changed in this run. It reran the gates, because the tree had changed after they last ran, and added the cross-OS check the first run did not make.

- Three files were edited after the gates above ran (file times 21:56 to 21:58 UTC, the log closed at 21:45): `darkmatter/lib/src/findings/identity.rs` and `darkmatter/lib/src/markdown/compose/report_diagnostics.rs` (a failed inclusion reached through a symbolic link gets the same finding key as the reference check's row, through a new `FindingKey::with_local_aliases_resolved`), and a new test `inclusion_target_sites::a_symlinked_repository_reports_a_failed_inclusion_once`. Nothing in this log or the plan records who made them. The test did not compile (`failure.error` on a `MarkdownError`, which has no such field), so the whole Darkmatter test build failed. Fixed by passing the error itself (`error_diagnostics(&failure)`), as the file's other tests do; the test passes and the two files are now in `source_files_during_phase_5`.
- `compose_lifecycle_refusals::an_edit_refusal_names_the_whole_long_target_and_root_on_the_terminal` failed in the first full Darkmatter run. Its "longer than the old 240-character limit" check adds the target and root lengths, which came to 239 with a five-digit process ID in the temp directory name (the host had just rebooted; the earlier runs had longer IDs). The two fixture directory names are now 100 characters each, so the sum passes wherever the workspace is. Test-only change.
- Windows: 22 tests in Claudine CLI's `lifecycle_refusal_reports` failed. They built the expected target and root with `path.display()` (backslashes), and the migrated `system/file/not-allowed` message spells paths with forward slashes on every OS. The helpers now use `biscuit_file::to_forward_slash_string`, as Darkmatter's own refusal tests already did. Test-only change; recorded as a symptom row in the `os` skill.

#### Gates on Linux (this run)

- Darkmatter `just test --no-fail-fast`: first run 19,957 run, 19,956 passed, 1 failed (the fixture above); after the fix, rerun in full: 19,957 passed, 10 skipped, 0 slow. `just lint`: clean. `just check-tier-coverage darkmatter`: 0 stranded.
- Claudine `just test --no-fail-fast`: 16,832 run, 16,832 passed, 16 skipped, 0 slow (760 s). `just lint`: clean. `just check-tier-coverage claudine`: 0 stranded. After the Windows fix, `just test-slice 'test(/^lifecycle_refusal_reports::/)'`: 34 passed; the full suite was not rerun for that one test file.
- The 43 tests the first run listed as slow on Linux were all under 5 s in these runs (the host was otherwise idle for Darkmatter; load about 20 during Claudine).

#### Cross-OS check

Needed: the phase changes diagnostic text that tests compare and that contains paths, and touches five packages. `just cross-check <package> --os <os>` for `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine`, `claudine-cli`; macOS in one process, Windows then WSL in another (they share a machine).

| OS | Package | Run | Passed | Failed | Slow (5 s or more) |
| --- | --- | --- | --- | --- | --- |
| Windows (build-win) | `darkmatter` | 14,220 | 14,220 | 0 | 0 |
| Windows | `darkmatter-cli` | 3,165 | 3,165 | 0 | 2 |
| Windows | `darkmatter-lsp` | 2,458 | 2,458 | 0 | 13 |
| Windows | `claudine` | 7,932 | 7,932 | 0 | 3 |
| Windows | `claudine-cli`, first run | 7,324 | 7,302 | 22 | 89 |
| Windows | `claudine-cli`, full rerun after the fix | 7,324 | 7,324 | 0 | 139 |
| WSL (build-wsl) | `darkmatter` | 14,287 | 14,287 | 0 | 0 |
| WSL | `darkmatter-cli` | 3,185 | 3,185 | 0 | 0 |
| WSL | `darkmatter-lsp` | 2,462 | 2,462 | 0 | 6 |
| WSL | `claudine` | 8,031 | 8,031 | 0 | 0 |
| WSL | `claudine-cli` | 8,480 | 8,480 | 0 | 0 |
| macOS (bolt) | all five | 0 | 0 | 0 | not measured |

- Windows needed one round of fixes (the 22 `lifecycle_refusal_reports` tests, one cause). The other four Windows packages were not rerun after it; the fix touched one Claudine CLI test file.
- macOS ran no test. Each of the five legs built its archive and then stopped with `just: command not found`: on bolt `just` is only at `/opt/homebrew/bin`, which the bash login profile leaves off `PATH`. This is the rig condition the `os` skill (`build-hosts.md`) already records, and its fix is on the rig (the profile, or `just` in `~/.cargo/bin`), which this run did not change. macOS evidence for this phase is missing, not passed; CI's `macos-latest` cells are the first macOS run of this work.
- The cross-check runs published no rig observation: the log and plan frontmatter were edited while they ran, so the tested tree was not the head's tree.

#### Slow tests (this run)

Linux: none in either full suite. Every slow test below is from the cross-OS runs, in a full package run on a rig; none was measured alone there.

| Tests | OS | In the package run | On Linux |
| --- | --- | --- | --- |
| DMLS tests that start a server over the installed Claudine bundle: `current_member_diagnostics` (3), `claudine_schema_key_parity` (3), `edit_action_editor` (2), `claudine_schema_discovery` (2), `claudine_task_guards`, `entry_point_parity::dmls_entry_points_agree_on_every_reference_part_00`, `registered_error_codes::nested_event_fields::wrapper_and_aggregate_facts_reach_nested_lifecycle_fields` | Windows 13, WSL 6 | 5.0 to 6.0 s | 3.5 to 3.9 s in a four-test slice, under 5 s in the full run |
| `supplied_section_recovery::lifecycle_repeated_supplied_slots_keep_their_rows`, `…::lifecycle_denial_keeps_one_supplied_section_row` (Darkmatter CLI) | Windows | 5.1 s, 5.3 s | 2.8 s each in a four-test slice |
| `messaging::send::tests::{failure_hint_recognizes_channel_not_found, failure_hint_recognizes_auth_failures, build_payload_keeps_image_only_message_for_discord}` (Claudine library) | Windows | 6.2 to 6.3 s | 0.02 s |
| Claudine CLI, 139 tests in the rerun (89 in the first run): `dry_run_task_turn_writes` 48, `initialize_state_matrix` 20, `compose_caller_file_provenance` 10, `dry_run_body_mode` 9, `current_pid` 9, `ctx_per_run` 8, `doctor` 6, `implement_plan_commit_message` 4, `dry_run_group_scope` 4, `dry_run_body_sections` 4, `compose_prompt_tiers` 3, `codex_app_server` 2, `caller_schema_override` 2, and one each in `section_value_origin`, `pi_managed_rpc`, `loop_gate_ambient`, `guarded_shell_values`, `dry_run_root_independent`, `dry_run_later_state`, `context_command`, `completion_delayed`, `completion_committed_prompt_schema`, `argv_normalization` | Windows | 5.0 to 9.5 s (`codex_app_server` 7.9 and 9.5 s, `context_command` 9.1 s) | all under 5 s |

Attempts: one, and it changed no test. I read the two Darkmatter CLI tests and the DMLS fixture. Each CLI test loops over about 24 `md` spawns in one test, and each DMLS test starts a server that prepares the 23-file Claudine bundle. The three `messaging` tests are pure functions that took 6 s only on Windows, three neighbors at once, which points at process start on the rig and not at the tests. I did not split or change any of them: the fix `2026-12-06-log-entries-leftovers`, being planned in this worktree while this run was under way, already schedules the split of `supplied_section_recovery`, `initialize_state_matrix`, and `dry_run_body_mode` and the Windows timing of the DMLS group, under test names its plan fixes; a second split here would collide with it. The remaining Claudine CLI modules are spawn-per-case tests of the same kind and are not in that plan. No second attempt was made; all of the above are still slow on Windows.

#### Tests added or changed in this run

| Behavior | Test |
| --- | --- |
| A failed inclusion reached through a symbolic link is one finding with the reference check's row (the unrecorded late edit) | `inclusion_target_sites::a_symlinked_repository_reports_a_failed_inclusion_once` (made to compile; passes) |
| The edit refusal names the whole long target and root, whatever the temp directory's length | `compose_lifecycle_refusals::*` (6, fixture lengthened) |
| The `system/file/not-allowed` message names target and root with forward slashes on Windows | `lifecycle_refusal_reports::*` (34; Linux, WSL, and the Windows rerun) |

## Phase 6

- Started from a clean `feat/fix-sequence` tree on the Linux host (Phases 1 to 5 were already committed), so this phase's file lists are the working tree's uncommitted changes.
- Final state: implementation complete, ready for review. Nothing was committed or staged, and the fix stays in its active directory.

### What changed

- **Strict accounting has no exemption.** `LEGACY_DETAIL_USAGE`, the template's `migration` findings, and the downgrade branch in `template/usage.rs::account` are gone. A declared detail leaf that the body never reads, with no `detail-usage` reason, is a `schema/not-allowed` template error with `detail.reason: unread_detail`.
- **The template is the only writer of guidance.** `document.rs` no longer copies a record's `hint` or `notes` into a classified entry or its detail, and `template_owns_remedy` is deleted. `findings/sink.rs::blocking_reason` always takes the first rendered paragraph.
- **The template is the only placer of source text.** `LogEntry::new` builds its evidence with `without_excerpt()` unconditionally. A `::code {{ err.location }}` placement shows the captured site, or the producer's one-line capture when no site was captured (`catalog.rs::source_for`); with neither, the placement shows nothing and the location link stays.
- **Display notes follow one rule per family.** Reference families (`transclude`, `link`, `image`) reduce reference rows to name suggestions, and `shell`, `system`, `internal` clear display notes because their templates state that evidence. Every other family keeps the producer's short rows (`failure:`, `allowed by:`, `property:`, the resolver's source row).
- **A placed excerpt's link keeps its heading anchor** (`findings/presentation/entry.rs`, `presentation.rs`): line and column come from a column-bearing proving source, the section from any proving source.
- **Glob refusals are typed.** `document_events.rs::glob_placement` sends a reason token for every `GlobReferenceError` variant through `glob_refusal_placement`; `expression/arguments/invalid-value` and `expression/not-allowed` each gained the reasons, fields, and one sentence per reason; the producer index gained `darkmatter.expression_glob`. Before this, `find_files()` with a refused pattern printed the literal preparation-failure text.
- **The `md` file-argument sigil advice is in the templates.** `parameters/missing-file` and `parameters/malformed-path` write it; `DocumentArgumentError::entry()` in `darkmatter/cli/src/io/mod.rs` no longer adds a `hint:` row.
- **Two templates now place their source line**: `interpolate/undefined-untyped` and `condition/undefined-untyped` ended without `::code {{ err.location }}` and lost the line when the automatic excerpt was removed.

### Drift found and resolved

- `darkmatter/docs/errors/composition-problems.md` still described a `hint` carried by every problem, printed as a `hint:` line and a JSON `hint` field. The code has neither for classified entries; the section now describes the remedy sentence inside the message.
- Four doc examples (`errors/file-reference-failures.md` twice, `cli/render.md`, `cli/index.md`) showed the CLI's `hint:` row. They now show the template's sentence in its real position.
- Doc comments on `PlacedExcerpt::new` and `LogEntry::new` described the automatic one-line excerpt; they were rewritten with the behavior change.

### Regenerated outputs

- Gallery: `darkmatter/lib/tests/fixtures/user_event_gallery.md`, 182 entries, each in six views (terminal, HTML, editor Markdown, editor plain text, JSON, lifecycle `err`). `darkmatter/lib/examples/user_event_gallery.rs` gained the Markdown and plain views and 15 focused cases: typed remedies, an absent optional fact, a map of zero, one, and many items, both applications' guidance, primary, related, and cause placements, a missing capture, a multiline value, and the two real refusal payloads.
- Chain, run twice from the worktree: `just user-event-catalog --write` (in `darkmatter/`), root `just shipped-schemas`, then `just user-event-catalog --check` and `just shipped-schemas --check` in `darkmatter/` and `claudine/`. The second run changed no file (the `git status` listing and the hash of `git diff` were identical), and every check passed: 156 embedded templates, 170 active classifications.
- The gallery's only fallback entry is still the intentional "Template refusal: literal fallback".

### Notes for the reviewer

- No shipped template places an excerpt at a related or cause location; all 130 placements target `err.location`. The related and cause placement cases in the gallery and tests use test-only templates.
- A multi-line value written by `{{ … }}` collapses to one paragraph in every view.
- The editor Markdown view escapes backticks that a template builds by string concatenation.
- Terminal wrapping can break inside a code span after a hyphen.
- A near-miss `parameters/unknown` retains the authored key's line and column and its captured excerpt with surrounding source. Review correction (2026-12-08, iteration 5): the previous note described the pre-repair warning as still lacking an excerpt. The repaired `key_advice_diagnostic` retains the loaded property's site. This review reran the shipped CLI through `schema_key_hints::compose_near_miss_advice_shows_the_authored_key_and_edit_once` and `denied_near_miss_advice_shows_the_authored_key_and_edit_once`: both pass and assert `doc.md:6:1` and the marked `promt: x` with its neighbors exactly once. `compose_reports_near_miss_advice_as_a_warning_and_still_succeeds` separately confirms JSON keeps line 6 and column 1 while its message excludes excerpt text. The iteration-4 correction correctly established the coordinates at that time; its claim about the missing capture no longer describes the implementation.
- `level2_wezterm_removed_key_renders_yaml_codeblock` had its expectation updated with its tmux twin but was not executed: this host has no WezTerm backend. It is missing evidence, not a pass.

### Requirements and the tests that prove them

| Behavior | Test |
| --- | --- |
| Every shipped template refuses a declared fact it never reads | `user_event_catalog::every_template_refuses_an_unread_detail_declaration` (lib L1) |
| An unread declaration is a hard template error, and `detail-usage` entries are themselves checked | `user_event_templates::an_unread_declaration_fails_strictly_and_usage_entries_are_checked` (lib L1) |
| A one-line capture fills a placement; no capture places nothing and keeps the location link | `user_event_presentation::placed_excerpts::a_one_line_excerpt_fills_the_placement_when_no_site_was_captured`, `::no_excerpt_and_no_site_places_nothing_and_keeps_the_location_link` |
| A template without a placement shows no source text | `placed_excerpts::a_template_without_a_placement_shows_no_source_text` |
| A record's `hint` and `notes` never reach a classified entry | `placed_excerpts::a_record_hint_and_notes_never_reach_a_classified_entry` |
| A placed excerpt's link keeps its heading anchor | `reference_report` (lib L1, 4 tests) and the `reference_baselines` Markdown baselines |
| Every glob refusal variant selects a typed reason, through the real producer | `document_user_events::a_function_glob_refusal_selects_a_typed_reason_for_every_native_variant`, `::a_composed_find_files_with_a_malformed_reference_reports_its_template_message` |
| A real `md` run reports a removed key from its shipped template in plain and JSON, with the excerpt placed for people and excluded for machines, and no fallback | `schema_key_hints::compose_reports_a_removed_key_from_its_shipped_template_in_plain_and_json` (CLI L1, spawns `md`) |
| A real `md` file-argument failure carries the template's sigil sentence and no `hint:` row | `output_envelope` (CLI L1), `reference_report_baselines::validate_refs_missing_input_json` |
| Claudine's resume refusal reports shipped wording, code, typed detail, and no fallback through the real binary | `lifecycle_traces::resume_incompatible` (CLI L1, fixture `lifecycle_traces/resume-incompatible.md`) |
| Claudine's initialize-shell refusal does the same | `compose_initialize_staged_boot::an_unapproved_initialize_shell_is_refused_before_the_body_is_discovered` |
| The same refusals in a real terminal | the ten `claudine-cli::level2` cases the plan names: 10 run, 10 passed on tmux, none skipped |
| Every view of every template, and the focused cases | the gallery fixture, checked by `just user-event-catalog --check` |

Test doubles: none added. The boundary tests spawn the real `md` and `claudine` binaries; the library tests drive the real producers.

The migration of existing expectations (58 in Darkmatter, 59 in Claudine, 39 insta snapshots, the `error_renderer` corpus, and the `reference_baselines`) changed expected text only where the message, the excerpt rule, or the `hint:` row changed. Two Claudine tests keep names that mention a hint no longer shown (see `decisions-for-review`).

### Gates (Linux, this host)

| Area | `just test` | `just lint` |
| --- | --- | --- |
| Darkmatter (library, CLI, DMLS) | 19,962 run, 19,962 passed, 10 skipped | clean |
| Claudine (library, CLI, catalog, contract, generator) | 16,832 run, 16,832 passed, 16 skipped | clean |
| Simplified Schema | 2,804 and 2,327 run, all passed | clean |

- `just check-tier-coverage darkmatter claudine simplified-schema`: no stranded tests.
- `just publish-skills` ran in `darkmatter/` and `claudine/`; the published `use-darkmatter`, `use-dmls`, and `use-claudine` skills were read for the new message rules and for literal examples (fenced examples are verbatim; no directive leaked into prose).
- A first full Claudine run was cut off by a 10-minute limit on my own background command after 11,229 tests; the 14 tests it reported as failed were killed by that limit. The rerun above is the gate.
- Before the final Darkmatter run, one test failed once: `reference_report_baselines::validate_refs_missing_input_json`, whose baseline lacked the new sigil sentence. The baseline was regenerated and the diff is that one sentence.

#### Slow tests

| Test | OS | In the package run | Alone |
| --- | --- | --- | --- |
| `claudine-cli::l1 lifecycle_prep::a_helper_called_on_every_outer_pass_runs_each_time` | Linux | 5.6 s | 2.3 s |
| 98 `darkmatter-lsp` tests (`claudine_schema_discovery`, `claudine_schema_key_parity`, `claudine_task_guards`, `claudine_editor_parity`, `current_member_diagnostics`, `registered_error_codes`) | Linux | 5.0 to 9.7 s in one loaded run; none in the next quiet run; two in the final run (`current_member_diagnostics::sequence_task_guard_known` 5.11 s, `::sequence_task_guard_unknown` 5.07 s) | about 3 s |

Attempts: one for each, and neither changed a test. The Claudine test was slow only while the host's load average was above 30 (the full suite ran beside a cross-check build); it spawns the real binary several times. The DMLS group was slow in one Darkmatter run that overlapped other work on the host, had no slow test in the next quiet run (277 s), and had two just over the line in the final run (263 s). The Claudine test was not slow in the final run. Each of those tests starts a server that prepares an installed Claudine bundle; sharing that preparation is the fix if they become slow on a quiet host.

### Departures from the spec and plan

- The plan's Phase 1 premise "a placement with no captured site shows nothing" became "a one-line capture fills the placement" (see `decisions-for-review`).
- Display notes were not made a universal rule; the per-family rule stays.
- New reason tokens on `expression/arguments/invalid-value` and `expression/not-allowed` that the ledger did not list.
- The plan names `implementation.md` for this record; it is written here, in `implementation-log.md`.
- Docs were corrected to match; the spec is unchanged apart from its `implemented` flags.

### Cross-OS evidence

Bracket 3: the change alters text that tests compare and reaches more than three packages, so every OS was run for `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine`, and `claudine-cli`.

| Package | Windows | WSL | macOS |
| --- | --- | --- | --- |
| `darkmatter` | 14,225 passed | 14,292 passed | in the area run below |
| `darkmatter-cli` | 3,165 passed | 3,185 passed | in the area run below |
| `darkmatter-lsp` | 2,458 passed | 2,462 passed | in the area run below |
| `claudine` | 7,932 passed | 8,031 passed | in the area run below |
| `claudine-cli` | 7,324 passed | 8,480 passed | in the area run below |

- Windows and WSL: `just cross-check <package> --os windows`, then `--os wsl`, one leg at a time. No failure, no fix round, and no slow test on either.
- macOS: every `just cross-check … --os macos` leg built its archive and stopped with `just: command not found` (the rig's login `PATH` lacks `/opt/homebrew/bin`), so no test ran through it. Following the `os` skill, each area's `just test --no-fail-fast` was then run directly in the rig's standing clone over SSH, at the tree the cross-check had checked out.
    - Darkmatter area: 19,966 run, 19,964 passed, 2 failed.
    - Claudine area: 16,831 run, 16,821 passed, 10 failed, 38 slow.
- macOS fix round 1 (of at most three), tests only; no product code changed:

    | Tests | Cause | Change |
    | --- | --- | --- |
    | `error_renderer_corpus::malformed_compose_baseline_is_a_document_failure`, `::unreadable_compose_baseline_is_a_document_failure` (Darkmatter CLI) | the record names `/private/var/…`; the test expected `/var/…` | the expectation is canonicalized, as the neighboring tests do |
    | `group_definitions::an_external_group_set_failure_keeps_its_authored_document_and_property`, `::an_externalized_group_task_set_failure_uses_the_task_document_root` (Claudine library) | `reported_source` tried the raw spelling first, and `/var/…` is a substring of `/private/var/…` | it tries the canonical spelling first |
    | `scoped_graph_tests::a_disappeared_executable_names_its_selected_row` (Claudine library) | the site keeps `/var/…`; the test expected the canonical path | both sides are canonicalized (see `decisions-for-review`) |
    | `diagnostics::user_events::tests::http_connection_failure_is_unreachable` (Claudine library) | macOS times out (error 60, 7.9 s) on a port that is bound but not listening | the test connects to a port it has just closed |
    | `dry_run_body_sections::{a_nested_raw_yaml_list_still_requires_a_markdown_body_source, nested_body_in_referenced_yaml, nested_body_in_yaml_invocation}`, `inline_completion_lifecycle::a_failed_rollback_reports_the_typed_cause_and_keeps_the_initiating_error`, `registrations_command::registrations_publish_failure_exits_nonzero_with_the_cause_on_stderr`, `setup_command::setup_refuses_a_newer_claudines_registration_and_changes_nothing` (Claudine CLI) | the longer macOS temp path moved the 80-column wrap into the sentence the test looks for | the output is searched with the bar removed and whitespace collapsed |

- After the round: the 12 tests and their modules passed on the macOS rig (2 of 2 in Darkmatter, 94 of 94 in Claudine, with the eight changed test files copied into the clone, which was then restored). The full macOS suites were not rerun after the fix. The same modules passed again on Windows (33, 70, 108 tests) and WSL (33, 70, 133 tests) through `scripts/cross-check.sh` with plain name filters, and on Linux in slices; `just lint` was rerun clean in both areas. Both Linux full suites were then rerun on the final tree and are the figures in the gate table.
- None of the twelve was touched by this phase before the round. Phase 5's macOS legs stopped the same way and ran nothing, so this is the first macOS run for this fix; `scoped_graph.rs` is not one of this fix's files at all.
- No `os-failing` flag was set on the spec: no known failure remains on any OS.
- No rig observation was published: the plan and log were edited while legs ran, so the tested trees are not the final tree.

#### Slow tests on macOS

| Tests | In the Claudine area run | Alone |
| --- | --- | --- |
| `claudine-cli::l1 initialize_state_matrix` (29) | up to 6.4 s | not measured |
| `claudine doctor` (3), `claudine::l1 installed_registration` (2) | up to 5.9 s and 7.8 s | not measured |
| `claudine-cli::l1` `pi_managed_rpc`, `loop_gate_ambient`, `context_command`, `codex_app_server` (1 each) | 5.1 to 6.4 s | not measured |

Attempts: one, and it changed no test. The `os` skill already records that on this rig every `CliProcessFixture` spawn of `claudine` takes about 5 s where the same command takes 1 s outside the fixture, cause not diagnosed; these are spawn-per-case tests. None is slow on Linux, Windows, or WSL. Darkmatter had no slow test on macOS.

### Lessons recorded in the `os` skill

- `macos.md`: `/var/…` is a substring of `/private/var/…`; a macOS temp path is long enough to move an 80-column wrap into an asserted sentence; a bound, non-listening port times out instead of refusing.
- `build-hosts.md`: the direct `just test` run on the macOS rig, and that a `-E 'test(…)'` filterset does not survive a cross-check leg while plain name filters do.
