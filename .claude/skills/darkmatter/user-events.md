# User-event implementation

Start here when changing an event producer, template, projection, or selector.
The public record, authoring examples, and lifecycle usage are in the
[user-event guide](darkmatter/docs/errors/user-events.md).

## Registry and templates

- `user_events::{Classification, ClassificationPrefix}` use the declarative
  registry in `classification_table.rs`. `Classification::as_schema()`
  generates `darkmatter/registration/partials/classification.yaml`. The companion
  `user-event.yaml` defines `EventFacts`, `UserEvent`, and `UserEventCause`
  shapes for schema consumers. An occurrence keeps its UTC observation time
  and at most one immediate classified cause.
- `user_events::{catalog, template, authoring}` embed, prepare, and check the
  templates. Runtime preparation caches the longest matching template and its
  ancestors, including the template needed to validate a known cause. The
  five-hour plan cap inherits the parent template and the weekly cap has an
  override. Explicit full-catalog consumers prepare all declarations once.
  `catalog::embedded_detail(code)` is the detail-only accessor
  (`Result<Option<&'static DetailDeclaration>, TemplateError>`); use it, never
  `embedded_catalog`, for names or types on an open, edit, or report path.
  `EMBEDDED` holds one `EmbeddedEntry` per compiled-in template (its detail
  declaration, prepared template, and inheritance check, each a `OnceLock`),
  so it is bounded and each declaration compiles once per process. Full
  preparation reuses the entry's `Arc<DetailDeclaration>`, whose private
  `facts` cell is filled only then. Nothing is shared between templates.
  The detail reader (`DetailDeclaration::of_frontmatter`) must not call the
  catalog: cause checks read it during full preparation, and that direction
  is what prevents reentrant initialization. Caller and editor-buffer text
  (`PreparedTemplate::parse`, `parse_declaration`, `PreparedCatalog::parse`)
  gets private entries. Cached refusals are unlocated; `locate` runs per
  reader. The work counters are `Work::UserEvent{Full,Detail,Facts}Preparation`,
  plus `Work::EventContractPreparation` where `embedded_detail` fills a cell.
  The verifier checks the entire inventory, examples, and inheritance.
  `template/schema.rs::compile` builds each template's `detail` schema with
  `SimplifiedSchema::with_private_validator_cache()`: ~150 process-lifetime
  template validators must never occupy or evict document validators in the
  64-entry `SHARED_VALIDATOR_CACHE`.
- `user_events::contracts` judges a public error record by the contract its own
  `code` selects. `user-event.yaml` marks records `error-record: classified`
  or `public`, and `document_validator_cache()` (`markdown/schemas/mod.rs`)
  installs `record_check()` on every `DarkmatterSchemas` and `rewrite.rs`
  validation. The check reports only what the structural schema cannot, and
  `PreparedTemplate::validate_facts` uses the same functions.
  `verify_detail_contracts` fails artifact generation for an active code
  without a template.
- `user_events::inspection::EventTypeCatalog` is the contract index:
  `builtin(host)` (`md`, `claudine`) or `external(published)`.
  `record_members(path, facts)` types any path below `err`, asking `facts`
  once per record (`err`, `cause`, and a cancellation's `detail.cause`).
  Several selected codes expose only the members they all prove. Template
  admission must not call it, which would re-enter template preparation.
- Run `just user-event-catalog --check` from `darkmatter/` to verify the
  catalog. The `--write` mode also regenerates the embedded inventory, the
  classification partial, and the gallery golden. After changing the
  partial, run the root `just shipped-schemas` to regenerate the artifact
  chain. A stale artifact falls back to preparing source at startup, breaking
  cold-start work bounds. See [testing.md](./testing.md).

## Template language and verifier

Templates write the message; producers send facts only (no prose
`reason`/`hint`/`notes`/`explanation`). Public rules and examples are in the
guide's "Author and verify a template"; internals:

- **One root, `err`.** `template/expressions.rs` admits reads only under `err`
  (and `i` inside a map); `FactsLookup` unwraps `err.` at evaluation. There is
  no `detail.*` alias. `line`/`column` reads, and printing a whole
  coordinate-bearing object (`WHOLE_COORDINATE_OBJECTS`), are
  `TemplateReason::CoordinateRead`. Inside `err.detail` (and a proven
  `err.cause.detail`) the declaration decides, per member
  (`expressions.rs::coordinate_among`): a number named `line`, `line_number`,
  or `*_line`, and a number named `column` or `*_column` declared beside one.
  Such a member is refused in every branch, condition, map item, and callback
  local, and printing an object that declares or contains one is refused
  (`holds_position`); completion omits it (`is_coordinate`). It stays
  declared with a `detail-usage: report` entry. A `column` beside no line
  (CSV ordinal), `lines`, `byte_offset`, and a string `native_line` are
  readable. `err.cause.detail.*` is typed only inside
  a `::block` whose condition proves the cause's exact code
  (`proven_cause`).
- **Pure built-ins only.** Template evaluation sets
  `FunctionDispatch::PureBuiltins` on its `EvaluationLookup`; admission uses
  `functions::builtin_slot_class` and refuses host (`HostCall`) and
  non-`Pure` (`EffectfulCall`) calls in every branch. `template_value` is an
  intrinsic, not a function: admitted only as `template_value(err.location)`
  and lowered to a string literal of `CapturedSite::value_text` (or `""`)
  before evaluation (`render_with_sources`).
- **Body program.** `template/directives.rs::compile` builds
  `Node::{Fragment, Block, Map, Excerpt}`; unknown `::word` lines, other
  directives, nested maps, and map callbacks/options are refused, every
  branch admitted before anything is evaluated. Rendering yields a
  `PreparedMessage` whose prose is the machine `message` and whose
  `PresentationPlan` (`PlanBlock::Excerpt { target, context }` between prose
  blocks) is retained on the `UserEvent` (`UserEvent::plan`, never
  serialized). A fallback event has no plan. `LogEntry` renders a
  `PlanBlock::Excerpt` as a `PlacedExcerpt` under the site's file name, which
  never carries a line or column; the marked lines show the place. The first
  record location (primary or related) that the site proves
  (`CapturedSite::proves`) supplies the heading a portable link keeps. `LogEntry::new` always builds its evidence with
  `DiagnosticEntry::without_excerpt`: a classified entry never shows the
  one-line `DiagnosticExcerpt`, only what the plan places. A location a
  placement links is dropped from the evidence (`without_location`,
  `without_related_location`), per site, not per file name. A fallback
  record has no plan and renders its message as one literal paragraph.
- **Refusals are typed.** `TemplateError.problem` carries a
  `TemplateReason` token copied into `CatalogProblem.problem`; codes reuse
  `expression/*`, `directive/*`, `schema/*`. Add a reason variant rather
  than a new message-only refusal.
- **Declaration accounting.** `template/usage.rs::account` walks declared
  leaves (`changed[].property` style) against recorded reads and the
  `detail-usage` map (`UsageConsumer::{Lifecycle, Report}`). A usage path
  must be declared, unread, and in `producer_contracts::supported_paths` for
  a code this template selects (`selected_codes`: a deeper shipped template
  takes its codes away). It runs inside `PreparedTemplate::parse` for every
  template, with no exemption list, so it is a hard failure at every caller:
  the catalog check, `md schema validate`, DMLS, and lazy runtime
  preparation (where it would show as the literal fallback). Refusals:
  `schema/not-allowed` with `unread_detail`, `read_usage_entry`, or
  `unproven_usage_entry`; `schema/unknown` with `unknown_usage_path` or
  `unknown_consumer`; `schema/invalid-type` with
  `invalid_detail_usage_shape` or `invalid_consumer_type`
  (`template/schema.rs::detail_usage`); `schema/conflict` with
  `inherited_contract_changed` (`check_inherits`). `parse_declaration`
  skips accounting so an editor can complete an unfinished body.
- **Producer index.** `user_events::producer_contracts::PRODUCER_CONTRACTS`
  lists producer IDs, codes, and supplied leaf paths, no types or text. Each
  entry is proven by a test in the owning crate that drives the real producer
  through `observed_paths`/`check_occurrence`
  (`lib/tests/l1/user_event_lifecycle_refusals.rs`; Claudine's
  `composition::error::execution_user_events::lifecycle_refusals`). A
  catalog example never proves supply. `check_occurrence` also validates the
  finished record as `user_event` and as `user_event_cause`;
  `check_record` judges the `code` and `detail` of a command's JSON row.
  `just user-event-catalog` fails when no Rust source quotes an indexed ID,
  and `tests/l1/error_contract_domains.rs` (Darkmatter and Claudine) pins a
  template's enum to the Rust tokens that fill it. Update the entry and its test when a
  producer's detail changes. A reason whose causes have different
  corrections sends a second typed fact that tells them apart, never a
  coarser token: `failure` (`config::load::error::{GlobFailure,
  ShellRuleFailure}`), `functions[].cause` (`host::artifact::FactsCause`),
  `cause` from `registration::schema_cause`, `rule`
  (`simplified_schema::TriggerMatchRule`), `violation`
  (`expression::diagnostics::ContractViolation`, carried on
  `Diagnostic::contract_violation` because the expression wrapper owns the
  occurrence), and Claudine's `ConfigRule`. The template words one remedy per
  value; do not add a reason token per wording. The migrated families' producers:
    - `schema/*`, `list/*`, `frontmatter/malformed`:
      `darkmatter.schema_error`, `darkmatter.list_error`,
      `darkmatter.document_events`, `darkmatter.validation_detail.schema`,
      `darkmatter.registration_schema`, `darkmatter_cli.baseline_schema`,
      `claudine.document_facts` (DMLS: `dmls.schema_documents`); proofs in
      `lib/tests/l1/user_event_schema_producers.rs`
    - `parameters/*`: `darkmatter.validation_detail`,
      `darkmatter.document_events.parameters`, `darkmatter.execution`,
      `darkmatter.missing_document`, `darkmatter.document_argument`,
      `claudine.parameter_facts`, `claudine.diagnostics`,
      `claudine.report_diagnostics`, `claudine.cli_arguments`,
      `claudine.document_check`; proofs in
      `lib/tests/l1/user_event_parameters_producers.rs`
        - A value a host discarded (`consequence: dropped`, Claudine's
          `claudine.report_diagnostics`) sends the discarded top-level
          property as `property` and the member that failed as `pointer`,
          with that member's operands. Each template that words a drop
          (`parameters/{unknown,removed,missing,missing-file,malformed-path}`,
          `system/file/not-readable`) names `pointer` when both are present;
          `darkmatter.validation_detail` sends the key's pointer as
          `property` and no `pointer`.
    - `config/*`, `integration/*`: `darkmatter.config_problem`,
      `darkmatter.init_failure`, `darkmatter.link_normalization`,
      `darkmatter.registration`, `claudine.claudine_error`,
      `claudine.config_problem`, `claudine.document_check_config`,
      `claudine.composition_error_config`; proofs in
      `lib/tests/l1/user_event_config_producers.rs`.
      `integration/not-approved` has no active producer.
    - `data/*`, `directive/*`, `code-block/unknown`, `heading/*`, `style/*`,
      `body/empty`: `darkmatter.document_events.{data,directives,headings,styles}`
      (`report_diagnostics/document_events.rs::{data_facts,markdown_placement,
      directive_glob_placement,style_kind_placement,document_warning_placement}`),
      `darkmatter.execution.directives`, `darkmatter.normalization_records`,
      `darkmatter_cli.{style_inputs,inline_rule,empty_body}`,
      `dmls.{directives,template_directives,heading_slugs,style_keys}`,
      `claudine.composition_error_documents`, `claudine_cli.document_check_body`;
      proofs in `lib/tests/l1/user_event_document_producers.rs`, the CLI's
      `render_style::tests`, `commands::render::inline_rule_tests`,
      `commands::compose::combined::tests`, DMLS
      `tests/l1/document_user_events.rs`, and Claudine's
      `composition::error::user_events::tests::document_facts`. The typed
      operands come from `MalformedKind`, `InvalidOption`, `StyleProblemKind`,
      `StructureIssue` levels, and `EmptyBodyCause::event_detail`; a
      transcluded heading's overflow defers its facts with
      `defer_heading_overflow`. `Relevel` and `MalformedCssImport` have no
      active producer.
    - The `transclude/*`, `link/*`, and `image/*` producers are indexed
      under `// phase-3:references`: `darkmatter.document_reference`
      (`document_reference.rs::facts`), `darkmatter.document_events.references`
      (`file_placement`, `transclusion_placement`, `reference_failure_placement`,
      …; `with_reference_facts` fills `reference`/`construct`/`failure` from
      `reference_details`), `darkmatter.link_title`,
      `darkmatter.execution.references`, `darkmatter.link_normalization.links`,
      and `dmls.{dsl_transclusions,wiki_links,link_diagnostics}`; proofs in
      `lib/tests/l1/user_event_reference_producers.rs` and DMLS
      `tests/l1/document_user_events.rs`. `document.rs::template_owns_reference_evidence`
      keeps resolver rows out of these events' display evidence (their
      templates list `searched` and `suggestions` themselves); a missing
      file's `base` and `resolved` are lifecycle-only (absolute paths), and a
      cycle's `chain` comes from `document_reference::cycle_chain`. An
      expression call (`frontmatter()`, `load_data()`, …) adds `name`,
      `expression`, and `via`, which every template a read function reaches
      must declare.
    - The `lifecycle/*` (other than `not-allowed*`) and `loop/*` producers
      are indexed under `// phase-4:lifecycle`:
      `darkmatter.{lifecycle_grammar,lifecycle_expression,lifecycle_run_failure,lifecycle_action_failure}`
      (`execution.rs::{lifecycle_error,attach_error,attach_run_failure}`,
      `context.rs::{from_action_failure_with,from_explicit_error_with}`),
      `dmls.lifecycle_host_events`, and
      `claudine.{lifecycle_facts,lifecycle_action_failure}`; proofs in
      `lib/tests/l1/user_event_orchestration_producers.rs`, DMLS
      `registered_host_views.rs`, and Claudine's
      `composition::error::user_events::lifecycle_facts::tests`. An authored
      `error` goes through `from_explicit_error_with` (Claudine:
      `LifecycleErrorInfoExt::from_explicit_error`), which publishes its text
      as `authored_message`, names the raising `event` when one owns the
      stack, and keeps a host default out of the facts; every
      other action failure without a classified cause is `action_failed`
      with its `action` and, when proven, an `ActionFault` (`action_failure`
      plus operands); no producer sends a `description`. A host seam that
      returns an erased error (`LifecycleHost::commit_set`) returns a boxed
      `lifecycle::error::ActionFaultError`, which `from_reported_error_with`
      finds with `ActionFaultError::fault_in` (it also types a
      `FileReferenceError` in the chain as `ActionFault::file_reference`).
      A refused `set` shell value is `ActionExprError::ShellValue` →
      `shell/malformed` with the `ShellSyntax` facts. A failed `edit` keeps its
      typed failure as the immediate cause; a refusal with no classified
      cause sends `edit_failure` (and `editor`) from the shared
      `execution::edit_failure_facts` (`editor::TerminalShortfall::token`
      names the missing terminal stream). `lifecycle/failed` words a typed
      cause from that cause's own facts (`reason`, `root`, `exit_code`,
      `variable`, `os_error`) inside a block proving that exact cause code.
    - Lifecycle call failures have two producers:
      `darkmatter.lifecycle_call` (`lifecycle/error.rs::facts` over
      `LifecycleCallFailure`: `expression/malformed`, the
      `expression/arguments/*` arity and type codes,
      `lifecycle/invalid-value/{call-shape,set-destination}`, and
      `lifecycle/not-allowed/shell-call`, whose `cause` is the unavailable
      read) and `darkmatter.lifecycle_call_check`
      (`lifecycle/validate.rs::classify_outer_verb_rejection`, the passive
      check's verdict on an outer verb). Only a lifecycle call's outer verb
      sends `event` and `mapping_options`; a call nested in its arguments keeps
      the plain expression record. Proofs in
      `lib/tests/l1/user_event_orchestration_producers.rs` (including
      `an_ordinary_too_many_call_omits_the_lifecycle_call_facts`) and
      `lifecycle/tests/lifecycle_call_form{,_checks}.rs`.
    - `sequence/*` producers sit under `// phase-4:sequence`:
      `claudine.sequence_facts` (`composition/error/user_events/sequence_facts.rs`),
      `claudine_cli.document_check_sequence`, `darkmatter.missing_document.sequence`,
      `dmls.sequence_states`; proofs in `sequence_facts::tests`,
      `lib/tests/l1/user_event_sequence_producers.rs`, DMLS
      `claudine_schema_discovery.rs`, and `dry_run_check`.
    - `command/*`, `changes/*`, `output/*` producers sit under
      `// phase-4:results`: `darkmatter.{execution.results,document_events.setters}`,
      `darkmatter_cli.{frontmatter_arguments,command_inputs}`,
      `claudine.{result_facts,claudine_error.commands,runtime_results}`,
      `claudine_cli.{cli_arguments,wrapper_arguments,document_check_arguments}`;
      proofs in `lib/tests/l1/user_event_result_producers.rs`, `result_facts::tests`,
      Claudine `diagnostics::user_events::tests`, and `error_walker::tests`.
      Completion `problems[]` carry `property`, `kind`, a problem `reason`
      token and constraint operands, never a generated `message`. A key
      problem is one row per key, named by the key's dotted path, with
      `suggestions` or `replacement`
      (`completion.rs::declaration_ordered_problems`).
    - `condition/always-false`: `darkmatter.constant_false_condition`
      (`markdown/compose/conditions.rs::ConditionSite::evaluate_gate`, fed by
      the page, collection, and inclusion gates through `AuthoredGuards`);
      proofs in `lib/tests/l1/guarded_inclusion.rs`. It sends only
      `directive` (plus `certain`), deduplicates per document report by the
      condition's loaded range, and a cache hit reissues it with
      `ComposeReport::reissue_constant_false_conditions`
      (`EventAttachment::replayed`), so each inclusion of a cached child is
      its own occurrence.
    - `agent/*` and `session/*` (all but `session/interrupted`) producers sit
      under `// phase-5:claudine-agent-session`:
      `claudine.{signals,runtime_kinds,snapshots,claudine_error.agents,agent_facts,agent_advisory}`,
      `claudine_cli.{document_check_selection,wrapper_binary}`; proofs in
      `diagnostics::user_events::tests::agent_session_proofs`,
      `agent_facts::tests`, and the CLI `launch_refusal_blocks` and
      `dry_run_check` suites. `reason` is the signal kind, the lowercased
      runtime label, the restored native code with `.` as `_`, or the native
      variant's token; a provider's own words travel as `provider_message`.
      These templates are closed, so a run summary's or snapshot's loose bag
      goes through `diagnostics/user_events/runtime_facts.rs::retained`, a
      per-template list of admitted keys and types that must change with the
      template. `composition/error/user_events/agent_facts.rs` is the fourth
      fact module `attach_classified` calls, last.
    - `shell/*`, `system/*`, `internal/bug`, and `session/interrupted`
      producers in Darkmatter sit under `// phase-5:darkmatter-runtime`:
      `darkmatter.{execution.shell,execution.shell_allowlist,execution.system,cancellation,internal,document_reference.system,validation_detail.system,registration.system,link_normalization.system,grant_not_saved}`,
      `darkmatter_cli.system_inputs`, `dmls.{system_links,shell_directives}`;
      proofs in `lib/tests/l1/user_event_runtime_producers.rs`.
        - `reason` names the native variant (`execution_failed`,
          `outside_mutation_root`, `editor_non_zero_exit`, `http_status`, …)
          and every operand is its own fact: `command`, `exit_code`,
          `timeout_ms`, `path`, `root`, `stream`, `io_kind`, `url`,
          `status_code`, `variable`. The only free text is a named quotation:
          `stderr`, `os_error`, `parser_message`, `validator_message`, and a
          provider's `provider_message`.
        - `internal/bug` has no `reason`: `invariant` names the check that
          failed and `operation`, `name`, `expression`, `command`,
          `property`, `group` are its operands. It is an open string so
          Claudine can name its own checks.
        - Add a token where the variant is defined
          (`TemplateGrammarError::token`, `TemplateTargetError::token`,
          `NotSavedReason::token`, `ConfigWriteError::token`,
          `execution::io_kind_token`), not at the attach site.
        - A tolerated failure records what the run used instead as a
          `recovery` token (`ComposeWarning::with_recovery`), never a
          sentence.
        - Stderr, an operating-system message, or approving rules reach
          the reader only through the template, so a new one needs a fact,
          not a `with_display_note` (see "No producer prose" below).
        - Backticks built inside a `{{ … }}` string with `+` are
          Markdown-escaped in `message` (they render the same); tests that
          compare wording strip the backslashes or read the facts.
    - `blast-radius/*` producers sit under `// blast-radius`:
      `darkmatter.blast_radius_{entries,errors,listing}`
      (`blast_radius/findings.rs::{entry_diagnostic,error_diagnostic,listing_invalid_diagnostic}`);
      proofs in `lib/tests/l1/blast_radius_events.rs`, reason domains in
      `error_contract_domains.rs::blast_radius_reasons_are_the_rust_tokens`.
      An entry finding captures its YAML list item from the document text
      the caller holds (`EntrySite`); a fatal error is unlocated.
    - Claudine's `attach_classified` calls the three fact modules
      (`lifecycle_facts`, `sequence_facts`, `result_facts`) after
      `wrapper_facts`; each returns `Some` only for its own codes.
- **No producer prose.** `document.rs::evidence` clears `notes` on the
  display evidence of every classified occurrence, and
  `attach_with_origin` copies no `hint`, `notes`, or `reference_details`
  into `detail`. So `Diagnostic::hint`, `with_note`, and `with_display_note`
  never reach a classified entry, `err.detail`, or the message; they stay on
  the `Diagnostic` for an unclassified `DiagnosticEntry`. No template
  declares `hint`, `notes`, `explanation`, `context`, or
  `reference_details`. For every template, `detail.reason` is a snake_case
  token naming the native variant (`internal/bug` sends an `invariant` token
  instead of `reason`), and the only free text is a named quotation
  (`parser_message`, `parser_error`, `validator_message`, `os_error`,
  `authored_message`, `provider_message`, `stderr`, `prompt`, `git_error`,
  `native_line` on the two `parameters` codes a provider can raise).
  A quotation is someone else's words only: a sentence Darkmatter's own
  parser, grammar, or validator wrote is sent as a rule token with operands
  instead (`ParseError::failure` → `syntax`/`expected`/`found`;
  `DirectiveFailure` → `failure`; `lifecycle::ShapeFault` → `rule`,
  `subject`, `parameters`, …; `RemovedRule`; `LinkFailure`; `RemoteCause` →
  `remote_failure`; `SuffixRule` → `suffix_failure`; `StoredHashFault` →
  `hash_failure`), and the template words it. The native `message` field
  beside each stays for `Display` alone. `lib/tests/l1/user_event_sentences.rs`
  holds `assert_no_inner_sentence` (use it in every producer test of a typed
  refusal) and the corpus guard, whose lists name every sentence-shaped
  detail field with its owner; `PENDING_CLAUDINE`, `PENDING_DARKMATTER`, and
  `QUOTED_BUT_ALSO_OWN` are empty, and no producer adds to them. A
  SimplifiedSchema keyword's refusal (`ValidationEvidence::Keyword`, also on
  `SchemaError::InvalidDefault::fault` and `StyleProblemKind::Keyword`) is
  the nested `keyword` fact from `document_schema::keyword_facts`, never
  `validator_message`, which is left for the `jsonschema` crate's words. An action
  failure with no classified error is a `lifecycle::error::ActionFault`
  (`LifecycleErrorInfo::from_action_fault_with` → `action_failure`);
  `from_action_failure_with` sends the action and no cause. A function failure is an `expression::FunctionFault`
  (`FunctionRule` → `fault`, operands by field name) on
  `ExpressionError::ContractViolation`/`Other`, built with
  `ExpressionError::failed`/`violated` or returned by a handler as
  `FunctionFailure`; a shell parse failure is a
  `shell_expansion::ShellSyntax` (`ShellSyntaxRule` → `syntax`) on
  `ShellExpansionError::ParseDirective` and `ShellBlockError::Parse`; an
  allowlist template is `config::load::error::TemplateShapeFault` →
  `shape_failure`; a lifecycle value rule is
  `LifecycleExprError::Rule`/`LifecycleValueRule` → `value_rule`
  (`LifecycleExprError::Prose` sends its reason alone). A new failure adds a
  variant and a template block, never a message read. Typed in the same way:
  `simplified_schema::GrammarFault` → `grammar` and its operands
  (`document_schema::grammar_facts`), `CatalogFault` → `catalog`, `callable`
  (`catalog_facts`), a style value's `rule` and `allowed`, and
  `yaml_documents::YamlLoadFault` → `rule`, `number` wherever a YAML load
  quotes no parser. A schema problem's supplier is `via` (a
  `SupplySite` token, or `file` when `style_problem` judges a `--style` file;
  only the six `parameters/*` codes it can place declare `file`, pinned by
  `error_contract_domains.rs`), `origin`, and the `SupplyFacts` operands
  (`supplier_action`, `supplier_key`, `supplier_event`, `setter_argument`;
  `ProblemSupplier` on `ValidationProblem::supplier`), never its noun; the clause the native message appends
  (`ValidationProblem::attribute`) is cut from `validator_message` by
  `ValidationProblem::validator_words`, so append through `attribute`, never
  by assigning `message`. A remote
  read refused because the `permissions` block is invalid is reported as
  that configuration finding, not as a transclusion failure.
  A host can still add display lines after capture with
  `EventOccurrence::with_evidence` (Claudine does, for the provider and exit
  code, a lifecycle phase, and a boundary's context); use that only for
  neutral context, never for an explanation or a remedy.
- **Fallback.** A template that cannot be prepared for an occurrence yields
  a record whose title is the classification and whose message is the
  literal "The message for this event could not be prepared."
  (`catalog.rs`), keeping the producer's severity, time, cause, delivery
  claim, and the operation's own result. Nothing renders a second event
  about the failure. A test that sees that sentence has found a producer
  sending a fact its template does not declare.

## Add a template, a code, or a fact

Choose the code by [Errors Are for Document Authors](errors.md#errors-are-for-document-authors).

1. **Code.** Register it in `classification_table.rs` (an `optional { … }`
   child keeps its parent raisable, as `lifecycle/not-allowed` does for
   `resume` and `shell`) and list it in `catalog::ACTIVE_CLASSIFICATIONS`
   once a producer raises it.
2. **Template.** `darkmatter/user-events/<code…>/event.md`: `title`,
   `severity`, closed `$schema.detail`, `example`, optional `detail-usage`,
   and a body that writes the whole message. A child keeps every inherited
   field's type, constraints, and presence (`check_inherits`) and justifies
   its own unread inherited leaves.
3. **Fact.** Send it typed from the producer; declare it; read it in the
   title or body or list it in `detail-usage`; add its leaf path to the
   producer's `PRODUCER_CONTRACTS` entry and extend that entry's proof test.
   For Claudine's `agent/*`, `session/*`, and `system/*` templates also add
   it to `claudine/lib/src/diagnostics/user_events/runtime_facts.rs::admitted`,
   a hand-kept list per template that filters loose bags.
4. **Source.** If the message should show the site, capture it where the
   producer already holds the text (`EventOccurrence::new_with_source`) and
   place it with `::code {{ err.location }}`. Every production construction
   of a located position (`DiagnosticSource::at`, a `DiagnosticSource`,
   `EventLocation`, or `WarningLocation` literal with a line, a
   `source.line =` assignment) must be accounted for in the crate's
   `tests/l1/located_diagnostic_guard.rs` table: `Captures`/`CapturedBy`, or
   `NoSite` with the one reason no site is kept. That table, not a reviewer's
   reading, defines which producers must capture; a listed exception is
   accepted behavior.
5. **Regenerate**, in this order: `just user-event-catalog --write` from
   `darkmatter/` (embedded inventory, classification partial, and the
   gallery `lib/tests/fixtures/user_event_gallery.md`), then
   `just shipped-schemas` from the repository root (shipped schemas,
   including `claudine/lib/generated/globals.lifecycle.json`), then
   `just user-event-catalog --check`. Then update
   `darkmatter/docs/errors/user-events.md` and the caller skills.
- **Slot refusals across families.** A refused schema slot becomes a
  `schema/*` event with a `slot_*` token (`document_schema.rs::admission_reason`).
  `document_schema.rs::admission_detail_reason` sends that same token as
  `reason` whatever the slot's registered code, `expression/*` included;
  `admission_detail` adds a `remedy` token for a `permissions.network: deny`
  refusal.
- **`app`.** `EventFacts.app: EventApp {Md, Claudine, Dmls}` defaults to `md`
  and serializes in records, causes, and lifecycle `err`.
  `EventOccurrence::with_app` is idempotent, recurses into the cause, and
  keeps time and the delivery claim while starting a new preparation cell.
  An example's omitted `app` is filled with `md`.

## Capture the producer's verdict

- Carry `catalog::EventAttachment` through `ComposeWarning`, `Diagnostic`,
  and lifecycle adapters. Their `user_event()` readers reuse the finished
  `Arc<UserEvent>`. Evidence-only refinements preserve the shared preparation
  cell. `EventOccurrence::with_severity` preserves time, cause, and evidence
  at an explicit recovery boundary. A policy stop keeps the original grade.
- `interpolation::{UndefinedValue, ValueSite}` retain what the producer has
  proved. A runtime root can prove a null result. Reaching a member selector
  proves no returned value, so omit the consequence. Take the declared type
  from `MemberFinding::declared_type`. Lenient interpolation defers typed
  facts in its existing attachment until authored warning placement is known
  and keeps the original observation time.
- `user_events::execution` projects typed lifecycle, shell, configuration, and
  registration verdicts. In Claudine, wrappers carry the original occurrence
  beside the native snapshot. The snapshot-only restore path uses retained
  typed facts. An observed provider verdict keeps its grade and takes
  precedence over a label-only fallback. Routine notices retain their
  producer-owned identity and existing wire shape.
- Use the most specific verdict the producer proves. Generic evidence can
  support `system/network/failed`, `command/malformed-url`, or
  `system/file/not-allowed`. Use a proven stream, operation, or underlying
  typed failure when one is available. Never derive a classification from
  rendered error prose or from the selector migration table.

## Preserve placement and provenance

- `user_events::{document, document_schema, document_reference}` project
  typed document verdicts after placement. `Supplier::with_site(SupplySite)`
  records the operation and `Supplier::with_origin(EventOrigin)` records
  the actor. The caller's command-line setter and the author's lifecycle
  setter both use the setter site. `ProblemOrigins` carries the winning
  supplier through parameter projection. A supplied value without proven
  coordinates gets no line from the displaced value. Use `pin_location` to
  retain a checker-proven site through wrapping.
- Schema-typed values use parameter events and schema declarations use
  schema events. Validation problems retain their report order. When multiple
  problems survive, the first selects the handler's classification and
  `detail.validation_problems` retains the typed facts and independently
  known locations of every retained problem; each entry's `reason` is a
  problem-kind token (`missing_required`, `unknown_key`, …) and the
  template's `::map` writes its sentence. List events retain row, pointer
  (`data_location`), a `ListReason` token, the rows-key `suggestion`, and,
  for requirement and state failures only, `validator_message`. Heading
  findings keep validation order.
- Reference views reuse the issue's captured candidate evidence and its
  immediate typed target-load cause where available. Preserve any candidates
  already captured by validation. The shared `add_terminal_file_suggestions`
  helper can add display evidence for an eligible local runtime read miss.
  Machine reports and passive checks skip that terminal-only search.
  [errors.md](./errors.md) covers excerpts, display metadata, and rendering.
- Anchored sources: `user_events::source` (`EventAnchor::{Property, Text}`,
  `CapturedSite`, `CapturedSources`, `ExcerptTarget`). A producer that holds
  the authored text captures it with `EventOccurrence::new_with_source`; the
  sources are frozen there, so later evidence can add excerpt context
  (`DiagnosticDisplay.captured`/`captured_related`) but never changes what
  `template_value` quotes. `source_for(target)` returns a site only while it
  proves the occurrence's current location; a moved finding drops it. For
  the primary target it tries `display.captured`, the frozen sources, then
  the site the record's `DiagnosticExcerpt` retained
  (`DiagnosticExcerpt::site`, region bounded by `CapturedSite::authored_text`
  to the frontmatter block or the body), and only then a one-line site built
  from the excerpt (`CapturedSite::from_excerpt`). Share
  the `Arc<str>` source across occurrences of one document; never read a
  file to build a site.

## Deliver the same occurrence

- `user_events::presentation::LogEntry` uses the shared render tree for
  terminal and browser output and supplies the plain and Markdown editor
  views. It reuses the `DiagnosticEntry` evidence builder and a fixed-offset
  test seam for timestamps. `--timestamps` enables observation-time headers
  on human `md` output. Claudine enables them for its user-event entries.
- On `md compose`, keep the selected blocking occurrence for `failed` or
  `finalize` even when a combined report displays supplemental findings first.
  Hand the same capture to lifecycle, data output, and terminal rendering.
  Suppress duplicate delivery with `EventAttachment::shares_capture_with` so
  that a separate cleanup occurrence still renders if its reason repeats.
- `user_events::migration::CROSSWALK` expands exact legacy selectors.
  Each CLI command offers only the active codes it supports. Named recoveries
  retain their own policy identity, and an exact active denial matches the
  reported classification.
- DMLS attaches passive findings with `detail.certain: false` and keeps the
  finished record in `data.user_event`. Snapshot-scoped occurrences keep
  repeated publication stable. Published classification changes preserve
  the original ranges, protocol severity, and action payloads.
  `ClientProfile::user_event_hover` selects the negotiated view of that
  occurrence. Host artifacts publish active codes and detail names. DMLS
  narrows prepared detail types using independent proofs for `err` and its
  cause. See [dmls.md](./dmls.md) for guard narrowing and code-action identity.
