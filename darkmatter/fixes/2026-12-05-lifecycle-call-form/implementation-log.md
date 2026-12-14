---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/fixes/2026-12-05-lifecycle-call-form/spec.md"
plan: "darkmatter/fixes/2026-12-05-lifecycle-call-form/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
decisions-for-review:
- |-
    Until Phase 2 registers `lifecycle/invalid-value/call-shape` and
    `lifecycle/invalid-value/set-destination`, a call that is not one call is
    reported as `lifecycle/invalid-type` (reason `stack_invalid_shape`, rule
    `item_type`, actual_type `expression`), and a computed `set` destination as
    `lifecycle/invalid-value` (reason `set_dynamic_key`). The plan registers the
    new codes in Phase 2. The alternative was emitting the unregistered codes
    now, which the catalog checks refuse. Phase 2 only has to change
    `LifecycleCallFailure::code`/`facts` in `darkmatter/lib/src/lifecycle/error.rs`
    and the one producer-contract entry `darkmatter.lifecycle_call`.
- |-
    `mapping_options` is derived as "every long-form key minus the positional
    ones", as the plan's rule says. That gives `resume` the options
    `max_attempts`, `delay`, and `backoff`; the plan's own list named only
    `max_attempts` for `resume`, but `resume`'s long form takes all three. The
    alternative is a hand-written list per verb, which could drift from the
    long-form builder. Reversing it means editing the `long_form` arrays in
    `parser_verb_shape` (`action_shape.rs`).
- |-
    A literal call operand whose type a parser-owned verb never takes is
    refused at parse time as `expression/arguments/invalid-type`, located at the
    operand: `shell` and `prep` and `break` take a string, `retry` a number,
    and `edit` a string (a number or boolean still names a file, as in the
    mapping). For calls this check runs before the mapping builder, so
    `break(5)` reports `invalid-type` where the mapping `break: 5` keeps its
    older `expression/arguments/invalid-value` (`invalid_args`). The
    alternative was to keep the mapping codes for calls too, which would give
    calls two codes for one kind of type fault once Phase 2 adds catalog type
    checks. Reversing it means removing `call_operand_types` in
    `action_shape.rs` and the matching test.
- |-
    An empty or interpolated literal destination in a call (`set('', 1)`) keeps
    the existing `LifecycleSetInvalidKey` error, as the plan says, with its
    property built as `<call path>` plus `set`, so it renders as
    `start[0].set` although no `set` key was written. The alternatives were a
    call failure (which would need a new reason) or a path without the suffix
    (which the shared `{property}.{path}` rendering cannot express). Phase 2's
    located delivery can correct the rendering if the reviewer wants it.
- |-
    An ignored call (an unknown verb under `md`, or a verb the host does not
    provide) keeps no `call` payload, so nothing downstream can read or
    evaluate its operands. Its action path is the scalar's own path. The
    alternative was to keep the payload for editor features. Reversing it means
    passing the call into `ignored_action` in `parse.rs`.
- |-
    A dotted outer name such as `ctx.foo('x')` is treated as an outer verb
    name, so Claudine reports it as an unknown verb and `md` keeps it as an
    ignored action, instead of reporting a call-shape error. A bare dotted list
    item (`- foo.bar`) is no longer a bare verb and is refused as a call shape.
    Reversing either means adjusting `parse_call_scalar` or `is_bare_verb_text`
    in `parse.rs`.
- |-
    A call's operands are checked as expression surfaces at the call's own
    path (`initialize[0]`), not at made-up mapping paths such as
    `initialize[0].set_frontmatter.arg[0]`. The source map records the call text
    once, at that path. The plan said to retain each call scalar once and did
    not name operand paths. The alternative was a separate checker used only for
    calls, which would duplicate the guard-fact walk that mappings use.
    Reversing it means changing every consumer of `Surface` in `validate.rs`.
- |-
    Passive checking gives a parser-owned verb's operand the type the
    parser already enforces for literals (`shell`, `break` and `prep` take a
    string, `retry` a number, `edit` a string, number or boolean). Every other
    position of `info`, `proxy`, `resume` and the like is `unknown | null`,
    because the executor converts those values to text. Stricter types would
    catch more mistakes before launch, but they could refuse documents that run
    today. Reversing it is a one-table change in `action_shape.rs`
    (`parser_verb_registration`).
- |-
    `lifecycle/not-allowed/shell-call` is registered as an active code, and
    its producer already exists as `LifecycleCallFailureKind::LateBoundShell`.
    The plan only asked for the registration in this phase. An active code is
    needed so both hosts and DMLS export it, and so its template's declared
    facts are tied to a producer contract that a test proves. Phase 3 only has
    to raise it from the shell preflight walk. The alternative, an inactive
    registration, would not be exported until Phase 3. Reversing it means
    removing one enum arm and its producer contract.
- |-
    When the passive checker rejects a lifecycle call's outer verb (a wrong
    type or an ambiguous overload), the finding now carries `property` and
    `event`, plus `mapping_options` when there are too many operands. The spec's
    table lists `event` only on the new lifecycle codes. A call nested inside an
    operand keeps the plain expression record, without `event`. The
    classification is done once where the call is checked, and Claudine reuses
    that record instead of rebuilding it. The alternative was to leave passive
    findings without `event`; a handler then could not tell which event's call
    failed. Reversing it means removing `classify_outer_verb_rejection` in
    `validate.rs`, the `darkmatter.lifecycle_call_check` contract, and the two
    Claudine arms that prefer the classified record.
- |-
    Schema validation reports a refused call string once, with the lifecycle
    parser's own code, and drops the schema's structural complaints at that
    path. It runs the call checks without the document's declared frontmatter
    types, so operands computed from frontmatter are not typed during schema
    validation (preparation types them). Event placement and directive-order
    rules are left to the parser. Enforcing them in the schema broke the
    md/Claudine parity suite (`skip` in `finalize`). The alternative was to type
    operands in the schema too, which needs the effective schema at every
    validation call. Reversing it touches only `bound_operands.rs`.
- |-
    Schema validation skips the call-form check for a bare verb (such as
    `stop`) when the schema at that position already lists that name in an
    `enum`. Without this, a verb added by an edited schema bundle was refused
    as an unknown action, though the schema accepted it before this change.
    Every verb in the shipped lists is also known to the parser, so this only
    matters for custom bundles. The alternative was to refuse any name the
    parser does not know, even one the schema names. Reversing it means
    removing the `enumerated` field in `bound_operands.rs` and changing the
    `disk_bundle_resolves_its_relative_imports_from_disk` expectation.
- |-
    Splitting Claudine's stack root from its branch body means the root is
    now written out inline at each event instead of stored as a shared
    `stack` definition. As a result, DMLS hovers on `start:` and `loop.gate`
    list the root's named alternatives, including the new call string, and
    item hovers count 8 alternatives instead of 7. Completions and diagnostics
    are unchanged. These hover changes were accepted and the goldens updated.
    The alternative was to keep a stored root definition through a schema or
    resolver change, only to preserve the hover text. Reversing it means
    restoring six fixture lines in
    `darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json`
    and making the schema store the root again.
- |-
    The executor tells call operands from mapping operands with one mode
    field on `StackExecutor` (`OperandForm::Call`), entered when it runs an
    action that carries a `call`, instead of a flag passed to every verb
    function. Every operand evaluation (`evaluate_operand`,
    `invoke_expression_function`) asks `is_template`, so no verb can forget
    that a call literal is data. Directives that run a nested stack (`prep`
    returning a stack, control flow) re-enter in mapping mode for that stack.
    Reversing it means threading a flag through the verb functions in
    `executor.rs`.
- |-
    A `shell` call whose command reads a value that is absent at preflight,
    and does not handle the absence (`absent || 'none'` does), is refused with
    the same missing-value error a mapping `{{ }}` placeholder gets, rather
    than running `echo ` with the read dropped. The spec named only late reads
    (`lifecycle/not-allowed/shell-call`) and non-string values. A command that
    is not a string is refused as `expression/arguments/invalid-type` with the
    signature `shell(command: string)`. Reversing the absent-read rule means
    removing the `static_variable_reads` check in `resolve_shell_call`
    (`preflight/shell_walk.rs`).
- |-
    A refused `shell` call reaches hosts as a new
    `PreflightError::LifecycleCall(Box<LifecycleError>)` variant, so the
    lifecycle error keeps its registered code, facts, and site; Claudine
    converts it to the `LifecycleError` it carries and `md` renders it through
    the classified document path (`shell_walk_failure` in
    `darkmatter/cli/src/commands/compose/lifecycle.rs`). The alternative was
    a string-carrying `PreflightError` arm, which would lose the code.
- |-
    A call's resolved bytes are carried beside, not inside, the template
    candidates: `LifecycleShellAudit.exact_calls` and
    `ExtraShellSources.exact`, and in Claudine `DiscoveredCommand.exact_call`.
    Exact entries always need a byte approval; a shape (template) approval of
    the same text never covers them, and the open-sequence `shape_only` path
    excludes them. Reversing it means folding the lists back together and
    losing that distinction.
- |-
    A prompt task finds the stamps its sequence preflight recorded by the
    reference's path and position, then by equality of the approval-time
    `with:` values, falling back to the first stamp recorded for that path and
    position (`PreflightGraph::call_stamps_for`). A task whose stamps are
    missing is refused at launch ("the `shell` call was not approved at
    sequence preflight") rather than evaluating the call again. The
    alternative was keying stamps by a hash of the full inputs, which the
    graph does not keep for every reference.
- |-
    Loop documents prepare each iteration without stamps
    (`compose/prep.rs` loop options and `wrap/sequence/iterate.rs` pass
    `None`), so a `shell` call in a loop body is resolved again in that
    iteration's preparation and approved there like any other single-document
    call. `loop.*` reads in a call are not given any special pending-loop
    treatment. Reversing it means recording per-iteration stamps in the loop
    runner.
- |-
    Passive write accounting (subagent task): `collect_written_keys` now
    takes the parsed stack (`&[LifecycleNode]`) so calls and mappings are read
    alike; a task action that fails to parse gives no write evidence;
    setup/teardown are parsed with `parse_task_action_stack`; the row
    lookahead was kept. Reversing it means restoring the YAML-value walk in
    `sequence/preflight/providers.rs`.
- |-
    `created_files` (the dry-run list of files an `ensure_file` would
    create) treats every call operand as data, never as a template, so a
    call literal containing `{{ }}` names that exact file. It is covered by
    unit tests in `created_files.rs` and one L1 case in
    `darkmatter/lib/tests/l1/lifecycle_created_files.rs`. The alternative
    was to mark such a file as unknown until run time.
- |-
    A `shell` call that reads a value missing at approval, where an
    enclosing guard (`when: "dirty && message"`) proves it present, is refused
    as a late read (`lifecycle/not-allowed/shell-call`, reason code
    `lifecycle.read-when-guard-holds`). The mapping form instead defers such a
    placeholder until the guarded action runs; a call's bytes are frozen at
    approval and cannot wait, so an author who needs that keeps the mapping
    form. The repository guard `type_scope_ownership_guard` requires every
    missing-value refusal to consult `placeholder_guard`. Sequence
    container events pass no type scope (as their mapping sites carry no
    guard facts), so there the read stays a missing value. Reversing it
    means dropping the `guards` parameter of `resolve_shell_call`, which
    the guard test will refuse.
- |-
    Phase 4, editor: when the editor gives a call action a precise finding
    (a parser refusal, or a rejection of its outer verb, each with its
    registered code), it removes schema validation's generic
    `parameters/invalid-value` / `parameters/invalid-type` problem at the same
    scalar, so one scalar gets one finding. The alternative is the reverse
    (keep the schema problem, drop the editor's), which loses the code and
    the operand range. Reversing it means removing the filter in
    `darkmatter/dmls/src/diagnostics/frontmatter/action_calls.rs`.
- |-
    Phase 4, editor: the editor flags a late `shell(...)` read using only the
    static approval scope Darkmatter itself uses (`err`, `timing`, `current`
    are not available at approval). A value that only a host knows to be
    late, such as Claudine's `seq.index`, and a read a guard proves present
    are not flagged in the editor; the host's own preflight still refuses
    them before anything runs. The alternative is to carry each host's
    approval scope into the editor's host profile, which is new profile
    data. Reversing it means teaching `action_calls.rs` the host's late
    roots.
- |-
    Phase 4, editor: completion at a call's outer name offers effects,
    `edit`, `set`, `shell`, communication, and flow verbs, but not pure
    expression functions (`length`, `snake_case`), which the parser accepts
    as actions but which change nothing. Accepting an item inserts the name
    only. The alternative is to offer every verb the parser accepts.
    Reversing it is a filter change in
    `darkmatter/dmls/src/providers/frontmatter/action_call.rs`.
- |-
    Phase 4, editor: a caret inside a call (an operand or insertion point) is
    exact only for single-line plain or quoted values; folded and literal
    block values, tagged values, and aliases are ranged on the whole value
    (the alias token for an alias). The spec allows a caret only where its
    position is proven. Finer ranges in block values would extend
    `ScalarProjection` use in `action_calls.rs`.
- |-
    Phase 4, library: the editor needed the parser's own scalar verdict and
    outer-verb classification, so `scalar_action` and
    `classify_outer_verb_rejection` became `#[doc(hidden)] pub`, and
    `call_signatures(verb)` was added to `action_shape.rs`. The alternative
    was to duplicate that logic in DMLS, which would drift. Reversing it
    means moving that logic behind a single public editor-facing API.
- |-
    Phase 4, capability report: the Example column now shows the call as a
    YAML list item (`- set("ready", true)`, or `- |-` plus an indented line
    when the call holds `: ` or ` #`) and no longer shows the old
    `→ result`. It prints the catalog's double-quoted invocations rather
    than the plan's `set('ready', true)`, because the catalog in
    `darkmatter/lib/src/effects/catalog.rs` was left unchanged. The `shell`
    row is report-only, in its own `Shell` group with a local safety label.
    Alternatives: keep the result text beside the item, or switch the
    catalog to single quotes. Either is a change to
    `claudine/cli/src/commands/context/{effects,format}.rs` (and the catalog
    for quotes) plus the decode test.
- |-
    Phase 4, guides: `lifecycle/invalid-value/call-shape` and
    `lifecycle/invalid-value/set-destination` are found while the document
    is prepared, so the document's own handlers never see them. Their
    `when: "err.code == '…'"` examples are therefore shown in a Claudine
    `prep` caller, relying on the documented rule that a `prep` target's
    failure with its own code reaches the caller's handler with that code.
    No test yet proves this path for call errors. The alternative is to show
    them only as report output, with no handler example (which the plan
    asks for). Phase 5's invocation tests should confirm or correct
    `claudine/docs/topics/flow-control/lifecycle.md#errors-in-a-call` and
    `darkmatter/docs/topics/lifecycle/error-handling.md`.
- |-
    Phase 5, Claudine: a call refused while a document is prepared was
    reported by Claudine (on the command line and to a `prep` caller's
    `failure` handler) as the generic schema problem
    `parameters/invalid-value`, because the registered schema refuses the
    text before the lifecycle parser classifies it. The spec asks for the
    registered call codes in every host, and `md` and the editor already
    used them. Claudine now reports the parser's code for parser-admission
    failures instead
    (`expression/malformed`, `lifecycle/invalid-value/call-shape`,
    `expression/arguments/*`, `lifecycle/invalid-value/set-destination`,
    and `lifecycle/unknown` for a call naming an unknown verb), reusing the
    rule that already did this for retired spellings. A bare unknown verb
    (`- bogus`) and a mapping (`- bogus: x`) still get the schema's
    `parameters/*` finding, so a call and its mapping can now report
    different codes for the same mistake. Alternatives: extend the
    preference to mappings and bare verbs too (consistent, but changes
    long-standing codes that existing tests and handlers match), or leave
    calls on `parameters/*` (and correct the guides, which promise the
    call codes). Reversing it is a revert of `prefer_removed_grammar` in
    `claudine/lib/src/composition/schema/mod.rs` and of the expected codes
    in `claudine/cli/tests/l1/lifecycle_call_form_invocation.rs`.
    Review 1 verified on 2026-12-13 that this preference did not yet cover
    every `expression/arguments/*` failure: direct `compose` and
    `inline-compose` reported catalog and nested operand type failures as
    `parameters/invalid-type`. The repair added the shared passive call
    check to this preference. Review 2 verified that these paths now report
    `expression/arguments/invalid-type`; the dated notes below distinguish
    the earlier reproductions from the repaired behavior.
source_files_during_phase_1:
- darkmatter/lib/src/lifecycle/actions.rs
- darkmatter/lib/src/lifecycle/actions/tests.rs
- darkmatter/lib/src/lifecycle/action_shape.rs
- darkmatter/lib/src/lifecycle/parse.rs
- darkmatter/lib/src/lifecycle/error.rs
- darkmatter/lib/src/lifecycle/mod.rs
- darkmatter/lib/src/lifecycle/tests.rs
- darkmatter/lib/src/lifecycle/tests/lifecycle_call_form.rs
- darkmatter/lib/src/lifecycle/md_host/tests.rs
- darkmatter/lib/src/user_events/execution.rs
- darkmatter/lib/src/user_events/producer_contracts.rs
- darkmatter/lib/tests/l1/user_event_orchestration_producers.rs
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/lifecycle_authoring.rs
- claudine/lib/src/composition/error/user_events.rs
- claudine/lib/src/composition/error/render/mod.rs
- claudine/lib/src/composition/error/render/lifecycle.rs
- claudine/lib/src/composition/report_diagnostics/failure.rs
- claudine/lib/src/composition/lifecycle/tests/action_shape_control.rs
- claudine/lib/src/composition/lifecycle/tests/grammar.rs
- claudine/lib/src/composition/lifecycle/executor/tests/runtime_set.rs
- claudine/lib/src/composition/sequence/task/tests.rs
- claudine/cli/tests/l1/lifecycle_root_preparation.rs
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
- darkmatter
- claudine
- claudine-cli
- darkmatter-lsp
- darkmatter-cli
source_files_during_phase_2:
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/error/lifecycle_authoring.rs
    - claudine/lib/src/composition/error/lifecycle_authoring/tests.rs
    - claudine/lib/src/composition/error/lifecycle_authoring/tests/lifecycle_call_form.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/render/lifecycle.rs
    - claudine/lib/src/composition/error/render/mod.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/user_events/lifecycle_facts.rs
    - claudine/lib/src/composition/error/user_events/lifecycle_facts/tests.rs
    - claudine/lib/src/composition/frontmatter_excerpt.rs
    - claudine/lib/src/composition/lifecycle/binding_checks.rs
    - claudine/lib/src/composition/lifecycle/bindings/rename.rs
    - claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_checks.rs
    - claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_containers.rs
    - claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_schema.rs
    - claudine/lib/src/composition/lifecycle/tests/mod.rs
    - claudine/lib/src/composition/report_diagnostics/failure.rs
    - claudine/lib/src/composition/report_diagnostics/tests.rs
    - claudine/lib/src/composition/report_diagnostics/tests/lifecycle_call_form.rs
    - claudine/lib/src/composition/sequence/grammar.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/tests/container_calls.rs
    - claudine/lib/src/composition/sequence/preflight/tests/lifecycle_call_form_sites.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/tests/l1/claudine_schemas_embedded.rs
    - claudine/lib/tests/l1/shipped_artifacts.rs
    - claudine/registration/lifecycle-events.yaml
    - claudine/registration/sequence.yaml
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_fault_item_hovers.json
    - darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json
    - darkmatter/dmls/tests/l1/recursive_schema_editor.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/lifecycle/action_shape.rs
    - darkmatter/lib/src/lifecycle/error.rs
    - darkmatter/lib/src/lifecycle/mod.rs
    - darkmatter/lib/src/lifecycle/parse.rs
    - darkmatter/lib/src/lifecycle/source_map.rs
    - darkmatter/lib/src/lifecycle/tests.rs
    - darkmatter/lib/src/lifecycle/tests/lifecycle_call_form.rs
    - darkmatter/lib/src/lifecycle/tests/lifecycle_call_form_checks.rs
    - darkmatter/lib/src/lifecycle/validate.rs
    - darkmatter/lib/src/markdown/compose/expression/call_check.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/schemas/bound_operands.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-darkmatter-schema-body.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-fm.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
    - darkmatter/lib/tests/fixtures/registration_baseline/document_baseline.json
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/registration_baseline/fm.json
    - darkmatter/lib/tests/fixtures/registration_baseline/verdicts.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/diagnostic_excerpts.rs
    - darkmatter/lib/tests/l1/execution_user_events.rs
    - darkmatter/lib/tests/l1/lifecycle_call_form_schema.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/type_scope_ownership_guard.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_orchestration_producers.rs
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/registration/partials/md-lifecycle.yaml
    - darkmatter/user-events/expression/arguments/ambiguous/event.md
    - darkmatter/user-events/expression/arguments/invalid-type/event.md
    - darkmatter/user-events/expression/arguments/missing/event.md
    - darkmatter/user-events/expression/arguments/too-many/event.md
    - darkmatter/user-events/expression/malformed/event.md
    - darkmatter/user-events/lifecycle/invalid-value/call-shape/event.md
    - darkmatter/user-events/lifecycle/invalid-value/duration/event.md
    - darkmatter/user-events/lifecycle/invalid-value/event.md
    - darkmatter/user-events/lifecycle/invalid-value/set-destination/event.md
    - darkmatter/user-events/lifecycle/not-allowed/event.md
    - darkmatter/user-events/lifecycle/not-allowed/resume-setting/event.md
    - darkmatter/user-events/lifecycle/not-allowed/resume/event.md
    - darkmatter/user-events/lifecycle/not-allowed/shell-call/event.md
    - darkmatter/user-events/lifecycle/not-allowed/shell/event.md
    - darkmatter/user-events/lifecycle/removed/event.md
docs_updated_during_phase_2:
    - claudine/docs/topics/schemas.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/schemas/definition.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/claudine/SKILL.md
source_files_during_phase_3:
- darkmatter/lib/src/lifecycle/executor.rs
- darkmatter/lib/src/lifecycle/executor/tests.rs
- darkmatter/lib/src/lifecycle/executor/tests/call_form.rs
- darkmatter/lib/src/lifecycle/created_files.rs
- darkmatter/lib/tests/l1/lifecycle_created_files.rs
- darkmatter/lib/src/lifecycle/preflight.rs
- darkmatter/lib/src/lifecycle/preflight/shell_walk.rs
- darkmatter/lib/src/lifecycle/preflight/candidates.rs
- darkmatter/lib/src/lifecycle/preflight/tests.rs
- darkmatter/lib/src/lifecycle/validate.rs
- darkmatter/lib/src/lifecycle/mod.rs
- darkmatter/lib/src/lifecycle/md_host.rs
- darkmatter/lib/src/markdown/compose/preflight/lifecycle.rs
- darkmatter/cli/src/commands/compose/lifecycle.rs
- darkmatter/cli/tests/l1/compose_lifecycle_approval.rs
- claudine/lib/src/composition/lifecycle/prewarm/collect.rs
- claudine/lib/src/composition/lifecycle/prewarm/collect/tests.rs
- claudine/lib/src/composition/error/lifecycle_preflight.rs
- claudine/lib/src/composition/error/tests.rs
- claudine/lib/src/composition/preflight.rs
- claudine/lib/src/composition/preflight/tests.rs
- claudine/lib/src/composition/preflight/tests/lifecycle_call_form.rs
- claudine/lib/src/composition/prepare.rs
- claudine/lib/src/composition/prepare/tests.rs
- claudine/lib/src/composition/prepare/tests/lifecycle_call_form_shell.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/containers.rs
- claudine/lib/src/composition/sequence/preflight/check.rs
- claudine/lib/src/composition/sequence/preflight/providers.rs
- claudine/lib/src/composition/sequence/preflight/providers/tests.rs
- claudine/lib/src/composition/sequence/preflight/providers/tests/lifecycle_call_form.rs
- claudine/lib/src/composition/sequence/preflight/tests.rs
- claudine/lib/src/composition/sequence/preflight/tests/lifecycle_call_form_shell.rs
- claudine/lib/src/composition/sequence/task/mod.rs
- claudine/lib/src/composition/sequence/task/tests.rs
- claudine/lib/src/composition/sequence/task/tests/lifecycle_call_form_stamps.rs
- claudine/cli/src/commands/document_check/initialized.rs
- claudine/cli/src/commands/compose/prep.rs
- claudine/cli/src/commands/wrap/sequence/jit.rs
- claudine/cli/src/commands/wrap/sequence/jit/tests.rs
- claudine/cli/src/commands/wrap/sequence/mod.rs
- claudine/cli/src/commands/wrap/sequence/iterate.rs
- claudine/cli/src/commands/wrap/sequence/task_run.rs
- claudine/cli/tests/l1/dry_run_initialized_files.rs
- claudine/cli/tests/l1/initialize_state_matrix.rs
- claudine/cli/tests/l1/lifecycle_shell_templates.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
source_files_during_phase_4:
    - darkmatter/lib/src/lifecycle/action_shape.rs
    - darkmatter/lib/src/lifecycle/mod.rs
    - darkmatter/lib/src/lifecycle/parse.rs
    - darkmatter/lib/src/lifecycle/validate.rs
    - darkmatter/dmls/src/diagnostics/call_check.rs
    - darkmatter/dmls/src/diagnostics/codes.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/frontmatter/action_calls.rs
    - darkmatter/dmls/src/diagnostics/frontmatter/lifecycle_call_form_tests.rs
    - darkmatter/dmls/src/overlay/event_views.rs
    - darkmatter/dmls/src/overlay/expressions.rs
    - darkmatter/dmls/src/providers/frontmatter.rs
    - darkmatter/dmls/src/providers/frontmatter/action_call.rs
    - darkmatter/dmls/src/providers/frontmatter/cursor_expression.rs
    - darkmatter/dmls/src/providers/frontmatter/lifecycle_call_form_tests.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/registered_host_views.rs
    - darkmatter/dmls/tests/l1/user_event_migration.rs
    - claudine/cli/src/commands/context/effects.rs
    - claudine/cli/src/commands/context/format.rs
    - claudine/cli/src/commands/context/tests.rs
    - claudine/cli/src/commands/context/tests/lifecycle_call_form.rs
    - claudine/cli/tests/l1/context_command.rs
docs_updated_during_phase_4:
    - claudine/README.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/flow-control.md
    - claudine/docs/topics/flow-control/lifecycle.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/frontmatter-properties.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/state-management/side-effects.md
    - darkmatter/README.md
    - darkmatter/dmls/docs/autocomplete.md
    - darkmatter/dmls/docs/diagnostics.md
    - darkmatter/dmls/docs/hover.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - darkmatter/docs/topics/lifecycle/index.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/dmls.md
    - .claude/skills/darkmatter/lifecycle.md
    - .claude/skills/darkmatter/user-events.md
    - claudine/docs/use-skills/use-claudine/SKILL.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-dmls/features.md
source_files_during_phase_5:
    - claudine/lib/src/composition/schema/mod.rs
    - claudine/cli/tests/l1/lifecycle_call_form_invocation.rs
    - claudine/cli/tests/l1/main.rs
    - darkmatter/cli/tests/l1/compose_lifecycle.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_approval.rs
docs_updated_during_phase_5:
    - claudine/docs/topics/flow-control/lifecycle.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/claudine/SKILL.md
source-code:
    - claudine/cli/src/commands/compose/prep.rs
    - claudine/cli/src/commands/context/effects.rs
    - claudine/cli/src/commands/context/format.rs
    - claudine/cli/src/commands/context/tests.rs
    - claudine/cli/src/commands/context/tests/lifecycle_call_form.rs
    - claudine/cli/src/commands/document_check/initialized.rs
    - claudine/cli/src/commands/wrap/sequence/iterate.rs
    - claudine/cli/src/commands/wrap/sequence/jit.rs
    - claudine/cli/src/commands/wrap/sequence/jit/tests.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/commands/wrap/sequence/task_run.rs
    - claudine/cli/tests/l1/context_command.rs
    - claudine/cli/tests/l1/dry_run_initialized_files.rs
    - claudine/cli/tests/l1/initialize_state_matrix.rs
    - claudine/cli/tests/l1/lifecycle_call_form_invocation.rs
    - claudine/cli/tests/l1/lifecycle_root_preparation.rs
    - claudine/cli/tests/l1/lifecycle_shell_templates.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/error/lifecycle_authoring.rs
    - claudine/lib/src/composition/error/lifecycle_authoring/tests.rs
    - claudine/lib/src/composition/error/lifecycle_authoring/tests/lifecycle_call_form.rs
    - claudine/lib/src/composition/error/lifecycle_preflight.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/render/lifecycle.rs
    - claudine/lib/src/composition/error/render/mod.rs
    - claudine/lib/src/composition/error/tests.rs
    - claudine/lib/src/composition/error/user_events.rs
    - claudine/lib/src/composition/error/user_events/lifecycle_facts.rs
    - claudine/lib/src/composition/error/user_events/lifecycle_facts/tests.rs
    - claudine/lib/src/composition/frontmatter_excerpt.rs
    - claudine/lib/src/composition/lifecycle/binding_checks.rs
    - claudine/lib/src/composition/lifecycle/bindings/rename.rs
    - claudine/lib/src/composition/lifecycle/executor/tests/runtime_set.rs
    - claudine/lib/src/composition/lifecycle/prewarm/collect.rs
    - claudine/lib/src/composition/lifecycle/prewarm/collect/tests.rs
    - claudine/lib/src/composition/lifecycle/tests/action_shape_control.rs
    - claudine/lib/src/composition/lifecycle/tests/grammar.rs
    - claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_checks.rs
    - claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_containers.rs
    - claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_schema.rs
    - claudine/lib/src/composition/lifecycle/tests/mod.rs
    - claudine/lib/src/composition/preflight.rs
    - claudine/lib/src/composition/preflight/tests.rs
    - claudine/lib/src/composition/preflight/tests/lifecycle_call_form.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/prepare/tests.rs
    - claudine/lib/src/composition/prepare/tests/lifecycle_call_form_shell.rs
    - claudine/lib/src/composition/report_diagnostics/failure.rs
    - claudine/lib/src/composition/report_diagnostics/tests.rs
    - claudine/lib/src/composition/report_diagnostics/tests/lifecycle_call_form.rs
    - claudine/lib/src/composition/schema/mod.rs
    - claudine/lib/src/composition/sequence/grammar.rs
    - claudine/lib/src/composition/sequence/preflight/check.rs
    - claudine/lib/src/composition/sequence/preflight/containers.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/providers.rs
    - claudine/lib/src/composition/sequence/preflight/providers/tests.rs
    - claudine/lib/src/composition/sequence/preflight/providers/tests/lifecycle_call_form.rs
    - claudine/lib/src/composition/sequence/preflight/tests.rs
    - claudine/lib/src/composition/sequence/preflight/tests/container_calls.rs
    - claudine/lib/src/composition/sequence/preflight/tests/lifecycle_call_form_shell.rs
    - claudine/lib/src/composition/sequence/preflight/tests/lifecycle_call_form_sites.rs
    - claudine/lib/src/composition/sequence/task/mod.rs
    - claudine/lib/src/composition/sequence/task/tests.rs
    - claudine/lib/src/composition/sequence/task/tests/lifecycle_call_form_stamps.rs
    - claudine/lib/tests/l1/claudine_schemas_embedded.rs
    - claudine/lib/tests/l1/shipped_artifacts.rs
    - claudine/registration/lifecycle-events.yaml
    - claudine/registration/sequence.yaml
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/tests/l1/compose_lifecycle.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_approval.rs
    - darkmatter/dmls/src/diagnostics/call_check.rs
    - darkmatter/dmls/src/diagnostics/codes.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/frontmatter/action_calls.rs
    - darkmatter/dmls/src/diagnostics/frontmatter/lifecycle_call_form_tests.rs
    - darkmatter/dmls/src/overlay/event_views.rs
    - darkmatter/dmls/src/overlay/expressions.rs
    - darkmatter/dmls/src/providers/frontmatter.rs
    - darkmatter/dmls/src/providers/frontmatter/action_call.rs
    - darkmatter/dmls/src/providers/frontmatter/cursor_expression.rs
    - darkmatter/dmls/src/providers/frontmatter/lifecycle_call_form_tests.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_fault_item_hovers.json
    - darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json
    - darkmatter/dmls/tests/l1/recursive_schema_editor.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/registered_host_views.rs
    - darkmatter/dmls/tests/l1/user_event_migration.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/lifecycle/action_shape.rs
    - darkmatter/lib/src/lifecycle/actions.rs
    - darkmatter/lib/src/lifecycle/actions/tests.rs
    - darkmatter/lib/src/lifecycle/created_files.rs
    - darkmatter/lib/src/lifecycle/error.rs
    - darkmatter/lib/src/lifecycle/executor.rs
    - darkmatter/lib/src/lifecycle/executor/tests.rs
    - darkmatter/lib/src/lifecycle/executor/tests/call_form.rs
    - darkmatter/lib/src/lifecycle/md_host.rs
    - darkmatter/lib/src/lifecycle/md_host/tests.rs
    - darkmatter/lib/src/lifecycle/mod.rs
    - darkmatter/lib/src/lifecycle/parse.rs
    - darkmatter/lib/src/lifecycle/preflight.rs
    - darkmatter/lib/src/lifecycle/preflight/candidates.rs
    - darkmatter/lib/src/lifecycle/preflight/shell_walk.rs
    - darkmatter/lib/src/lifecycle/preflight/tests.rs
    - darkmatter/lib/src/lifecycle/source_map.rs
    - darkmatter/lib/src/lifecycle/tests.rs
    - darkmatter/lib/src/lifecycle/tests/lifecycle_call_form.rs
    - darkmatter/lib/src/lifecycle/tests/lifecycle_call_form_checks.rs
    - darkmatter/lib/src/lifecycle/validate.rs
    - darkmatter/lib/src/markdown/compose/expression/call_check.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/preflight/lifecycle.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/schemas/bound_operands.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/execution.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-darkmatter-schema-body.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-fm.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
    - darkmatter/lib/tests/fixtures/registration_baseline/document_baseline.json
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/registration_baseline/fm.json
    - darkmatter/lib/tests/fixtures/registration_baseline/verdicts.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/diagnostic_excerpts.rs
    - darkmatter/lib/tests/l1/execution_user_events.rs
    - darkmatter/lib/tests/l1/lifecycle_call_form_schema.rs
    - darkmatter/lib/tests/l1/lifecycle_created_files.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/type_scope_ownership_guard.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_orchestration_producers.rs
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/registration/partials/md-lifecycle.yaml
    - darkmatter/user-events/expression/arguments/ambiguous/event.md
    - darkmatter/user-events/expression/arguments/invalid-type/event.md
    - darkmatter/user-events/expression/arguments/missing/event.md
    - darkmatter/user-events/expression/arguments/too-many/event.md
    - darkmatter/user-events/expression/malformed/event.md
    - darkmatter/user-events/lifecycle/invalid-value/call-shape/event.md
    - darkmatter/user-events/lifecycle/invalid-value/duration/event.md
    - darkmatter/user-events/lifecycle/invalid-value/event.md
    - darkmatter/user-events/lifecycle/invalid-value/set-destination/event.md
    - darkmatter/user-events/lifecycle/not-allowed/event.md
    - darkmatter/user-events/lifecycle/not-allowed/resume-setting/event.md
    - darkmatter/user-events/lifecycle/not-allowed/resume/event.md
    - darkmatter/user-events/lifecycle/not-allowed/shell-call/event.md
    - darkmatter/user-events/lifecycle/not-allowed/shell/event.md
    - darkmatter/user-events/lifecycle/removed/event.md
documentation:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/dmls.md
    - .claude/skills/darkmatter/lifecycle.md
    - .claude/skills/darkmatter/user-events.md
    - claudine/README.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/flow-control.md
    - claudine/docs/topics/flow-control/lifecycle.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/frontmatter-properties.md
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/schemas.md
    - claudine/docs/topics/state-management/side-effects.md
    - claudine/docs/use-skills/use-claudine/SKILL.md
    - claudine/docs/use-skills/use-claudine/lifecycle.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/README.md
    - darkmatter/dmls/docs/autocomplete.md
    - darkmatter/dmls/docs/diagnostics.md
    - darkmatter/dmls/docs/hover.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - darkmatter/docs/topics/lifecycle/index.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-dmls/features.md
completed-phase: 5
implemented: true
---

# Implementation Log for 2026-12-05-lifecycle-call-form (5 phases)

## Phase 1

### What changed

The working tree already held uncommitted changes from
`2026-12-04-guarded-inclusion-targets` (compose, reference graph, and their
tests) when this phase started. They were left untouched; the gates below ran
over the tree as it stands, so they include those changes.

**Darkmatter (`darkmatter/lib/src/lifecycle/`)**

- `actions.rs`: new `LifecycleCall` (verb, decoded scalar, whole/name spans,
  closing-parenthesis offset, `SpannedExpr` operands) held as
  `LifecycleAction.call: Option<Box<LifecycleCall>>`. Mappings, bare verbs, and
  ignored actions carry `None`. `RuntimeSet::from_call(destination, value)`
  shares `check_destination` with `new_with_order`. `rewrite_to_positional`,
  `split_short_form_args`, `yaml_like_arg`, and `unwrap_matching_quotes` are
  removed with their tests.
- `parse.rs`: `parse_call_scalar` (public, `#[doc(hidden)]`, shared with
  preflight and DMLS later) parses the scalar with `parse_spanned`, then uses
  `lex_spanned` to require `identifier (` whose matching `)` is the last
  token, so `a(x) && b(y)` (lowered to `and(...)`), `info('x').text`,
  `(info('x'))`, and `f(a) + 1` are call-shape refusals. A whole-operand
  callback is refused at the callback's span. `StackParser::parse_call` applies
  `UnknownVerbPolicy` before binding, then binds, then runs
  `check_placement`/`check_effect`; the existing list-order, initialize-shell,
  and undeclared-action-type checks apply unchanged. `parse_stack` sends every
  string root to `parse_call`; `parse_item` keeps `parse_bare_verb` for empty
  text and one lexer identifier without a dot, and sends other strings to
  `parse_call`. `is_set_call` and the `LifecycleShortFormRemoved` production
  are gone; bare `set` and `set: [k, v]` keep their diagnostics.
- `action_shape.rs`: `ParserVerbShape`/`PositionalParameter`/`parser_verb_shape`
  is the one positional table for parser-owned verbs (directives,
  communication, `shell`, `edit`); `validate_positional_arity_and_build` and
  `positional_operand_field` now read it. `CallArity` gives per-signature
  counts for parser verbs and catalog overloads; its `refuse` reports missing
  operands at the closing parenthesis and too many at the first surplus
  operand, choosing too-many against the nearest shorter signature across an
  overload gap. `build_call_action` checks the count, the `set` literal
  destination, and literal operand types the verb never takes, then hands
  erased operands to the existing builder so its `prep`/`edit`/`break` checks
  still apply.
- `error.rs`: `LifecycleError::Call(Box<LifecycleCallFailure>)` with
  `LifecycleCallFailureKind::{Malformed, Shape, Arity, ArgumentType,
  SetDestination}`, the event name, the decoded scalar, and an optional span
  into it. `code()`/`facts()` produce the event; `user_events/execution.rs`
  attaches it, and `producer_contracts.rs` registers the producer
  `darkmatter.lifecycle_call`.

**Claudine**: `CompositionError::LifecycleCall` is the transparent twin; its
event comes from Darkmatter's projection (`user_events.rs`), its code from
`failure.code()`, and it joins the lifecycle render, highlight, and failure
families. Two test constructors gained `call: None`.

### Tests (requirement → test)

| Requirement | Test |
| --- | --- |
| Motivating initializer gives typed operands (`spec` variable, string, `[]` array) and proven spans | `lifecycle::tests::lifecycle_call_form::the_motivating_initializer_writes_typed_operands` |
| Call = mapping for fixed effect, both `ensure_file` overloads, variadic `and`, communication, directives, `edit`, `shell` | `…::a_call_builds_the_same_action_as_its_positional_mapping`; Claudine `action_shape_control::a_call_builds_the_same_action_as_its_positional_mapping` |
| Root and `loop.gate` scalar; branch item yes, whole branch no | `…::a_call_can_stand_for_a_whole_stack_root_and_a_loop_gate`, `…::a_call_is_a_branch_item_but_not_a_whole_branch`; Claudine `claudine_accepts_a_call_at_roots_items_and_branch_items`, `claudine_refuses_misplaced_calls_with_the_mapping_diagnostics` |
| Whitespace and nested parentheses | `…::surrounding_whitespace_is_allowed_and_spans_index_the_decoded_scalar` |
| Non-call expressions (`&&`, suffix, wrapped, operators, bare root name) | `…::a_valid_expression_that_is_not_one_call_is_refused_as_a_call_shape` |
| Callback operand | `…::a_callback_operand_is_refused_at_the_callback` |
| Malformed text at the token / insertion point | `…::text_that_does_not_parse_is_malformed_at_the_offending_token`; Claudine `rejects_missing_closing_paren`, `a_say_call_takes_its_quoted_text_as_a_typed_operand` |
| Unknown verb under Reject, Ignore, IgnoreUnprovided (operands unread) | `…::an_unknown_outer_name_follows_the_host_policy_before_operands_are_read` |
| Arity, `mapping_options`, overload signatures, gap rule | `…::surplus_operands_point_at_the_first_extra_and_name_mapping_options`, `…::missing_operands_point_at_the_closing_parenthesis`, `…::an_arity_gap_between_overloads_reports_too_many_for_the_nearest_shorter`; Claudine `claudine_reports_a_surplus_call_operand_with_its_mapping_options` |
| Literal operand types; existing builder checks | `…::a_literal_operand_of_a_type_the_verb_never_takes_is_refused_at_the_operand`, `…::the_mapping_builders_operand_checks_apply_to_calls` |
| Placement, directive order, returning `prep`, initialize shell ban, effect catalog | `…::placement_order_and_the_initialize_shell_ban_apply_to_calls`, `…::a_literal_effect_name_is_checked_against_the_catalog` |
| `set` call = one-key mapping, write set, `$( … )` text is data, computed destination, empty key, arity | `…::a_set_call_writes_one_literal_destination_with_a_typed_value`, `…::a_computed_set_destination_is_refused_at_the_first_operand`; Claudine `a_set_call_is_the_one_key_mapping_and_refuses_a_computed_destination` |
| Bare `set` and positional `set` unchanged | `…::bare_set_and_a_positional_set_keep_their_diagnostics` |
| `side_effect:` stays a one-verb mapping | `…::a_side_effect_task_keeps_its_one_verb_mapping` |
| Classification through the public record and producer contract | `…::a_call_failure_classifies_under_its_registered_code_with_typed_facts`; `darkmatter::l1 user_event_orchestration_producers::the_lifecycle_parser_classifies_each_call_refusal` (replaces the `short_form_removed` row) |

Boundary: in-process parse of decoded frontmatter values (F1) through the
public `parse_lifecycle_config_with` and Claudine's `parse_lifecycle_config`;
the event projection goes through `md_host::parse_lifecycle` and
`error_diagnostics`. No CLI spawn is needed: Phase 2 owns schema admission and
delivery, and Phase 5 owns the process-level invocation paths. The input
robustness matrix does not apply (expression grammar inside already decoded
YAML; the stack-field shape matrix is Phase 2's schema task).

Focused runs: `just test-slice 'test(/lifecycle_call_form::/) |
test(/user_event_orchestration_producers::/)'` in `darkmatter/` (32 passed)
and `just test-slice 'test(/lifecycle::tests::action_shape_control::/)'` in
`claudine/` (100 passed).

Bracket 1 was skipped: the changed entry points (`parse_lifecycle_config_with`
and the action builder) feed nearly every lifecycle test in both areas, so a
dependents slice would exceed 200 tests. Bracket 2 runs the full areas.

### Gates

The scope calculator was not used to skip anything: source files changed in
both areas, so every gate ran.

- **Bracket 2, Darkmatter** (`just test --no-fail-fast` in `darkmatter/`). The first
  run had 21211 tests, 2 failed. Both asserted the old grammar this phase
  changes: `lifecycle::tests::ignore_still_rejects_a_malformed_known_verb`
  used `say("hi")` as its malformed example, and
  `lifecycle::md_host::tests::a_provided_verb_stays_strict_and_its_event_rules_hold`
  expected `composed: "not a stack"` to be a stack-type error. Their cases now
  use a surplus operand, an unclosed call, and a number root, plus a string
  root that reports the call's parse failure. The rerun passed all 21211
  tests, with 10 skipped.
- **Bracket 2/3, Claudine** (`just test --no-fail-fast` in `claudine/`; the
  only dependent area of the changed lifecycle surface). The first run had
  17868 tests, 4 failed, all for one cause: a string stack root used to be a
  wrong-type stack, and it is now one call (`grammar::a_stack_of_the_wrong_type_is_rejected_not_read_as_empty`,
  `grammar::cancelled_empty_stacks_and_invalid_shapes_are_distinct`,
  `sequence::task::tests::stages::a_stack_that_is_neither_a_list_nor_a_dictionary_is_rejected`,
  `claudine-cli::l1 lifecycle_root_preparation::a_malformed_stack_keeps_the_well_formed_cleanup_stacks_beside_it_from_running`).
  They keep their wrong-type coverage with number roots, and the grammar
  tests also assert that a bare-name string root fails as a call. The rerun
  passed all 17868 tests, with 16 skipped.
- **Slow tests:** none. Neither run printed a `🐌` line.
- **Lint:** `just lint` passes in `darkmatter/` and `claudine/`.
- **Tier coverage:** `just check-tier-coverage darkmatter` and `just check-tier-coverage claudine`
  both report 0 stranded tests. The new tests are L1 unit tests inside the
  `darkmatter` lib target and Claudine's lib and `l1` targets.
- **Cross-OS:** not required for this phase. It adds no `#[cfg]` code and does
  not touch path handling, file-system access, or process spawning, so the
  check is left to the final phase.
- **Skills and docs:** not updated in this phase. The plan gives guides and
  skills to Phase 4. Until then, the docs still describe `verb(args)` as
  removed.

## Phase 2

Started 2026-12-13. Work split: "Check Scoped Operands" and "Register Typed Events" ran in parallel subagents with disjoint file ownership; "Admit Stack Scalars" ran after the passive checker landed, since it reuses that checker; the integration checkpoint ran last.

### Check Scoped Operands (Task A)

- **Defect found and fixed.** `LifecycleSourceMap` recorded nothing for a call scalar while the walker reported call operands, so `md_host::parse_lifecycle` refused every `md` document with an operand-bearing call (`LifecycleInvalid`/`MissingAuthoredSource`) and Claudine's passive checks silently skipped calls. The source map now records each call scalar once at its own path (`initialize[0]`).
- `validate.rs`: `Surface` carries `call: Option<CallOperand>`; a call's operands are surfaces at the scalar's path, and a `set` destination is not a surface. `lifecycle_call_checks_with_event_types` yields one surface per call whose checks are the outer verb's binding check (new `call_check.rs::check_call_with_registration`, fed by `action_shape.rs::inspect_call_registration` / `parser_verb_registration`) followed by the ordinary checks of nested calls, typed at the guarded scope, in both branches. Nested-span linting reads a call operand's authored text as an expression (`{{ … }}` inside a call literal → `LifecycleNestedSpanInLiteral`).
- Claudine: the `err` availability, `_loop_*`, and retired sequence-name checks read call operands as expressions (`binding_checks.rs`, `bindings/rename.rs`); `sequence/preflight/mod.rs::call_failure_in_container` names a container's parse-time call failure by its authored container property. `prepare.rs`, `lifecycle/mod.rs`, and the `md` precheck needed no edits: they already call the shared functions.
- Tests: `darkmatter/lib/src/lifecycle/tests/lifecycle_call_form_checks.rs`, `claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_checks.rs`, and a container case in `claudine/lib/src/composition/sequence/preflight/tests/container_calls.rs` (guarded nullable operands per branch, `set` call guard invalidation, invalid nested call in a never-run branch, deferred `err`, outer-verb rejection located in plain/quoted/block scalars, nested span refusal, retired reads, motivating initializer clean in both hosts).
- Slices: Darkmatter `test(/lifecycle_call_form/)` 32/32 plus 12 neighboring module slices (all green); Claudine `test(/lifecycle_call_form/)` 12/12 plus grammar, validation, bindings, container-call, and guard slices (all green). Slowest test ≈1.7 s.

### Register Typed Events (Task B)

- Registered `lifecycle/invalid-value/call-shape` (`call_shape`), `lifecycle/invalid-value/set-destination` (`set_destination`; `property`, `event`, `action`, `certain`), and `lifecycle/not-allowed/shell-call` (`late_bound_shell_call`, cause = the unavailable read). Added optional `event` to `expression/malformed` and the four argument contracts and `mapping_options` to `expression/arguments/too-many` with the `::block when="err.detail.mapping_options"` mapping advice. Classification table, catalog, producer contracts, host profile export, and the generated templates/gallery/classification partial were updated (`just user-event-catalog --write`, then `--check`: 162 templates, 176 active classifications).
- Removed `LifecycleShortFormRemoved` from both hosts, its renderer and fact code, the `short_form_removed` reason, and the `authored`/`suggestion` declarations of `lifecycle/removed`.
- Located delivery: `LifecycleCallFailure::located_site` projects the decoded span through `locate_frontmatter_span`/`locate_yaml_span`, treats an alias or a decoded mismatch as unproven (property anchor, no caret), and keeps zero-width insertion points. `md` gets it through `report_diagnostics.rs::WithAuthoredSource::capture_properties`; Claudine through a new `FrontmatterHighlight::Call` and `frontmatter_excerpt.rs::capture_call`. The located-diagnostic guard counts are unchanged and pass.
- Tests: producer, template, and host-profile cases in `darkmatter/lib/tests/l1/user_event_orchestration_producers.rs` and `user_event_catalog`; location cases in `claudine/lib/src/composition/report_diagnostics/tests/lifecycle_call_form.rs` and `darkmatter` `diagnostic_excerpts`; replaced short-form renderer tests in `composition/error/tests.rs`.
- Slices: Darkmatter 4 slices, 480 tests, all green; Claudine 4 slices, 469 tests, all green. About 100 `shipped_artifacts::*` tests wait on root `just shipped-schemas` (integration checkpoint).

### Delivery gaps closed (follow-up task D)

Tasks A and B each reported a gap only the other's files could close; one follow-up task closed both.

- **`event` on passive outer-verb findings.** `reject_incompatible_calls_at` now classifies a rejection whose span is the whole outer call (`LifecycleSurfaceCalls::outer_call`) where it is found, adding `property`, `event` (`loop` for a gate), and `mapping_options` for an `expression/arguments/too-many` on a verb that has mapping-only options. Each fact is added only when the code's template declares it. New producer contract `darkmatter.lifecycle_call_check`. Claudine's `user_events.rs` and `report_diagnostics/failure.rs` reuse that classified record instead of re-deriving it, so `err.detail.event` reaches a Claudine handler. A call nested inside an operand keeps its ordinary expression record (no `event`, no `mapping_options`).
- **Container call failures located in their own file.** `sequence/grammar.rs::validate_container_events` prefixes a container call failure's property (`sequence[0].failure[0]`); `sequence/preflight/mod.rs::walk_plan` locates it in the walk's captured copy of the file that wrote it, and `error/mod.rs::locate_sequence_refusal` locates a container written by the root file. A failure is never located in another file's text.
- Tests: 3 in `darkmatter/lib/src/lifecycle/tests/lifecycle_call_form_checks.rs`; `claudine/lib/src/composition/error/lifecycle_authoring/tests/lifecycle_call_form.rs` (handler and report `event`, nested-call record); `claudine/lib/src/composition/sequence/preflight/tests/lifecycle_call_form_sites.rs` (all 8 container placements through `resolve_sequence_plan` + `build_preflight_graph`, block scalar, no locating in another file's text).
- Slices: Darkmatter 132/132; Claudine 72/73 plus 501 in neighboring slices. The one failure was a scratch test in Task C's file that no longer exists; Task C's final runs were green.

### Admit Stack Scalars (Task C)

- `darkmatter/registration/partials/md-lifecycle.yaml` (the plan's `darkmatter/schemas/partials/` path is stale; the partials live under `registration/`) gains `md-call-action`, admitted by `md-stack` and `md-initialize-stack`; list items keep their string arm.
- `claudine/registration/lifecycle-events.yaml`: `stack`, `initialize-stack`, and `cancelled-stack` (and their item types) admit `call-action: string`; conditional `then`/`else` now use the new `branch-stack`, `initialize-branch-stack`, and `cancelled-branch-stack`, which do not. `loop.gate` stays a root. Only `sequence.yaml`'s header comment changed; `side_effect` and the generated per-verb mappings are untouched.
- `bound_operands.rs` finds a stack's string positions from the JSON Schema shape and runs the parser's scalar admission (`parse.rs::scalar_action`, factored out of `StackParser` without behavior change) and the shared call checks on each; the parser's finding replaces the schema's structural problems at that path, so a refused scalar is reported once.
- Tests: `darkmatter/lib/tests/l1/lifecycle_call_form_schema.rs`, `claudine/lib/src/composition/lifecycle/tests/{lifecycle_call_form_schema,lifecycle_call_form_containers}.rs`, a `side_effect` call refusal in `sequence/task/tests.rs`, and probes in `claudine/lib/tests/l1/claudine_schemas_embedded.rs`. The input matrix is walked once per shared stack validator (Darkmatter: two; Claudine: `start`, `initialize`, `cancelled`, `loop.gate`): control call root, whole-field number, mixed list, all-invalid list, empty string, omitted, null, empty containers. `cancelled: []` opts in and `cancelled: null` fails; `gate: []` is an empty gate and `gate: null`/`{}` fail; `then: info('Ready')`, an action beside `when:` that is not a mapping, and the `action:` wrapper are refused. Containers are covered inline and in a referenced group file.
- Docs: `claudine/docs/topics/schemas.md` (call form, root/branch type table) and `darkmatter/docs/topics/schemas/definition.md`.
- Slices: Darkmatter 184 + 131 + 55, Claudine 189 + 116, all green; longest test ≈2.8 s. `base_schema_end_to_end::claudine_registration_load_does_fixed_work` failed before the shipped-schema refresh, and also with the three YAML files reverted to HEAD (it predates this task); it is rechecked in the gate below.

### Refresh Shipped Contracts (integration checkpoint)

- Root `just shipped-schemas` regenerated `darkmatter/lib/generated/shipped.json`, `claudine/lib/generated/shipped.json`, and `claudine/lib/generated/globals.lifecycle.json`. The lifecycle profile diff adds `event` to `expression/malformed` and the argument codes, `mapping_options` to `expression/arguments/too-many`, and the three new codes with their parent's detail fields.
- `cargo run -p darkmatter --example lifecycle_schema_generator` (read-only): its four marked regions (`types`, `expression`, `bundle`, `initialize-bundle`) match `darkmatter/registration/partials/lifecycle.yaml` line for line, so per-verb generation is unchanged.
- `just -f darkmatter/justfile user-event-catalog --check` (162 templates, 176 active classifications), `just -f darkmatter/justfile shipped-schemas --check`, and `just -f claudine/justfile shipped-schemas --check` pass.

### Full-gate fix-ups

The first full runs found 11 Darkmatter failures and 3 Claudine failures. Grouped by cause:

- **Goldens following the intended schema change (10, re-blessed after checking each diff).** `recursive_schema_golden::*` (4) and `registration_baseline::*` (3) differed only by the md `call-action` arm and `bare-verb` description, plus the `cancelled: text` verdict now coming from the call-shape check. `frontmatter_response_contracts::a3_fault_item_hovers_are_unchanged` gained the three new `err.kind` subtypes. In `recursive_schema_editor::{claudine_completion_opens_the_stored_loop_and_bundle_bodies, claudine_loop_and_bundle_keep_their_completion_hover_and_diagnostics}`, the root `stack` is now inlined and `branch-stack` is stored; assertions and the hover fixture were updated, and completions are unchanged. New `recursive_schema_editor::lifecycle_call_form_branch_bodies_complete_like_stack_roots` pins completion at a root item, a gate item, a `then:` item, and an `else:` entry.
- **Guard.** `type_scope_ownership_guard::static_presence_decisions_read_the_shared_type_scope` flagged `bound_operands.rs` `Walker::refused_scalar`'s unguarded scope; it got an allowlist entry with its reason (schema-time checks have no declarations to narrow).
- **Claudine shipped-artifact tests (2) following the split.** `shipped_artifacts::{each_lifecycle_bundle_is_referenced_by_its_item_and_stack, the_inline_composition_union_keeps_its_arms_and_recursive_definitions}` now assert the body types and that each root is the body's arms plus one no-coerce call arm.
- **Real defect (1).** `claudine_schemas_embedded::disk_bundle_resolves_its_relative_imports_from_disk`: the schema-time check refused a bare verb that the slot's own `enum` lists. Fixed in `bound_operands.rs`, which now leaves such a verb to the schema's own verdict.
- `.claude/skills/claudine/SKILL.md` described the old `stack → item[]` cycle and was corrected.

### Gates and test scope

- **Bracket 1/2.** Each task ran its anchored slices (see above). Final full runs: Darkmatter `just test --no-fail-fast` passed all 21233 tests (1 slow, 10 skipped); Claudine `just test --no-fail-fast` passed all 17895 (230 slow, 16 skipped). `just lint` passed in both areas.
- **Bracket 3.** The exported surface changed (removed `LifecycleShortFormRemoved`, new codes, schema output), so dependents were checked. Outside these two areas, only `messenger` reads the changed seam: research schema validation through `DarkmatterSchemas`/`EffectiveSchema`. `just test-slice 'test(/research_validation|research_corpus/) | binary(/research_validation|research_corpus/)'` in `messenger/`: 65/65. `biscuit-icon-cli`, `biscuit-speaks-cli`, `biscuit-terminal-cli`, `playa-cli`, `sniff-detection-cli`, and `research` use only terminal-output, link, and test-utility types, which did not change.
- **Catalog and shipped checks.** `user-event-catalog --check` and both areas' `shipped-schemas --check` pass. Lifecycle schema generator regions are unchanged.

### Slow tests

- **Darkmatter (Linux).** `darkmatter-lsp::l1 claudine_task_guards::task_guards_check_pid_arguments_and_group_when_stays_unknown`: 5.96 s in the package run. This phase did not touch it, and it was not investigated further.
- **Claudine (Linux).** 230 tests at or above 5 s in the package run, at host load average 14–17 from other work on this host (earlier full runs recorded 7–43). Almost all are `claudine-cli::l1` dry-run, sequence-provider, and task-input-precedence process-spawn tests. One investigation (attempt 1) measured three of them alone: `dry_run_check::an_unknown_task_field_offers_its_near_miss` 6.97 s, `task_input_precedence::a_task_file_with_decides_without_a_setter` 7.13 s, `dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group` 7.71 s. The first and third were already 6–10 s before this phase. With timers, the new schema-time string checks cost 4–16 µs per slot and the whole `validate_instance` 2–4.5 ms per document. A HEAD build (Phase 1 only) gave median dry-run times of 3.33/3.15/2.12 s against 3.41/3.24/1.65 s for this tree, the same within noise. Stack sampling puts the time in `simplified_schema::DefaultPlan::compile`, about 1.5 s per YAML kind per process in a debug build, paid by every spawned process. That cost predates this phase and lives in simplified-schema/Darkmatter schema preparation. No speed change was made; no second attempt, since the cause is not this phase's code.

### Cross-OS

This phase adds no `#[cfg]` code and does not change process spawning. It does add reading of the authored text a container file was captured from, but only through existing captures. It adds no file-system or path logic of its own; the `.yaml`/`.yml`/`.json` extension check that picks Markdown or YAML projection already existed in `validate.rs`. The cross-OS check is left to the final phase.

### Gate skip check

Not applicable: both gates ran in full.

## Phase 3

### Account Passive Writes (subagent)

- `created_files` never treats a call's string literal as a template (file
  path or `set_frontmatter` key); a computed call operand takes the existing
  whole-value route (`{{ expr }}`, template, pattern-bounded). The old doc on
  `created_files` claimed whole-value operands were left out while the code
  listed them as templates; the doc was corrected (code assumed right).
- Claudine provider prediction now collects `RuntimeSet` destinations from
  parsed stacks (`providers.rs`: `collect_written_keys(&[LifecycleNode])`,
  `collect_config_written_keys`, `collect_events_written_keys`,
  `collect_rows_written_keys`, `side_effect_action`); the raw YAML `set:` scan
  is gone. `side_effect:` rows are read only through `parse_single_action`.
  `document_check/initialized.rs` and `sequence/preflight/check.rs` read the
  parsed root `initialize`.
- Tests: `lifecycle_created_files::lifecycle_call_form_*` (3, darkmatter L1),
  `lifecycle::created_files::tests::lifecycle_call_form_a_call_literal_is_never_a_template`,
  `providers::tests::lifecycle_call_form::*` (2),
  `dry_run_initialized_files::lifecycle_call_form_*`,
  `initialize_state_matrix::lifecycle_call_form_*` (claudine-cli L1).

### Run Typed Operands

- `StackExecutor` carries an `OperandForm` (`Mapping` | `Call`).
  `execute_action_inner` re-enters itself through `for_call()` when the
  action keeps a `LifecycleCall`, so every path below it (`dispatch_side_effect`,
  `invoke_expression_function`, communication, `dispatch_edit`,
  `resolve_control`, `run_prep`, `dispatch_runtime_set`, `with:` values)
  evaluates operands with `eval_expr` only; `is_template` is false for a call.
  Nothing else changes: the bound values go to the same dispatch, resolver,
  commit, and editor calls, and each operand is evaluated in exactly one place
  on its existing eager or lazy path.
- Claudine prewarm (`prewarm/collect.rs`) skips a `say`/`speak` written as a
  call, so its expression is never resolved before the event.
- Tests: `lifecycle::executor::tests::call_form::*` (11; empty array written
  to a document, both `ensure_file` overloads, fixed effect, `info(and(…))`,
  `length(items)`, typed `set` values read by the next action, literal `$( )`
  / backtick / brace text as data with no shell run, executor-level
  no-interpolation of a call literal, `edit` via the fake editor, returning
  `prep`, control directives, binding failure = evaluation error with its own
  site, dispatch failure keeps route and code);
  `prewarm::collect::tests::lifecycle_call_form_a_speech_call_is_never_collected`.

### Freeze Shell Commands

Shared (Darkmatter):

- `preflight/shell_walk.rs`: `ShellCallScope`, `resolve_shell_call`,
  `stamp_shell_call`. A `shell` call's one operand is checked with the host's
  `approval_findings` (wrapped as one whole-value span), then evaluated once
  with the host's approval bindings and early-binding state; no guard or other
  action runs. Outcomes: a string → stamped bytes (`pre_resolved`, no
  template); a refused/unavailable read or a read of a sequence deferred root
  → `LifecycleCallFailureKind::LateBoundShell` (`lifecycle/not-allowed/shell-call`);
  a non-string → `ArgumentType` (`expression/arguments/invalid-type`); an
  unhandled absent read (per `static_variable_reads().handles_absence`) →
  the mapping's missing-value refusal; any other failure →
  `LifecycleShellResolution`. `LifecycleShellSites::stamp` routes every call
  (both branches) through it, or, with `ShellWalkOptions::call_stamps`, takes
  the approval-time bytes for the call's property and refuses a call with none.
- `PreflightError::LifecycleCall(Box<LifecycleError>)` carries the refusal;
  `md` (`cli/.../compose/lifecycle.rs::shell_walk_failure`) reports it as a
  classified document failure (renders the registered template at the call),
  Claudine maps it to `CompositionError::LifecycleCall`.
- `validate.rs`: `collect_lifecycle_shell_commands_for` skips calls; new
  `collect_lifecycle_shell_calls_for`; `preflight_shell_locations` skips calls.
  `LifecycleShellAudit::exact_calls`. `md_host::lifecycle_shell_sources` puts
  call bytes in new `ExtraShellSources::exact`, which `approve_collected`
  always decides on their bytes (a site's shape resolving to the same text no
  longer hides them).
- Executor: a call that preflight never stamped is refused (`not_approved`)
  without evaluating its operand; a stamped one runs its bytes through the
  normal runner (denial/exit reporting unchanged).

Claudine:

- `preflight.rs::approve_commands` takes the `exact` call bytes: closed
  approvals require `contains_exact` for them; open approval removes them from
  `shape_only`. All four audit consumers feed `exact_calls`.
- `DiscoveredCommand::exact_call`; container events resolve calls with the
  shared resolver (`containers.rs::Loader::prepare_shell_call`, deferred
  roots = `sequence_deferred_roots()`), record exact provenance, and locate a
  refusal at the container's authored file/property (subagent fix).
- Stamp carry: `PreflightGraph::{record_call_stamps, call_stamps_for}`;
  `resolve_graph_shell_approvals` records each prompt reference's call bytes;
  `PromptTaskRequest::shell_call_stamps` (matched by path, position, then the
  approval-time `with`) → claudine-cli `StepComposeContext` →
  `PrepareOptions::shell_call_stamps` → `ShellWalkOptions::call_stamps`.

Tests (Darkmatter): `lifecycle::preflight::tests::lifecycle_call_form_*` (5),
`executor::tests::call_form::lifecycle_call_form_a_shell_call_*` /
`…the_initialize_shell_ban_holds_for_a_stamped_call` (3),
`markdown::compose::preflight::lifecycle::…::lifecycle_call_form_a_shell_calls_bytes_need_an_exact_approval_beside_a_shape_of_the_same_text`,
`darkmatter-cli l1 compose_lifecycle_approval::lifecycle_call_form_*` (3).
Tests (Claudine, subagent): `composition::preflight::tests::lifecycle_call_form::*`,
`composition::prepare::tests::lifecycle_call_form_shell::*`,
`sequence::preflight::lifecycle_call_form_shell_tests::*`,
`sequence::task::tests::lifecycle_call_form_stamps::*`,
`composition::error::lifecycle_preflight::tests::a_refused_shell_call_converts_to_the_lifecycle_call_it_carries`,
claudine-cli `lifecycle_shell_templates::lifecycle_call_form_*` (2).

### Gates

- Gate-skip check: `affected_scope.py` over the working tree selects
  `claudine`, `claudine-cli`, `darkmatter`, `darkmatter-cli`,
  `darkmatter-lsp` (plus `simplified-schema` and `test-toolkit` from earlier
  phases' test inputs), so gates ran.
- Darkmatter `just test --no-fail-fast`: 21260 passed, 10 skipped. `just lint`
  first failed on three `clone_on_copy` lints in the new
  `executor/tests/call_form.rs`; fixed, then clean. `just check-tier-coverage
  darkmatter`: clean.
- Claudine `just test --no-fail-fast`: 17935 passed, 1 failed:
  `type_scope_ownership_guard::static_presence_decisions_go_through_the_type_scope`.
  `resolve_shell_call` refused a missing value without asking
  `placeholder_guard` whether a guard proves it present. Fixed: the resolver
  now takes the site's `TypeScope` (`None` for a sequence container's events,
  which carry no guard facts, as their mapping sites do not), and a missing
  read a guard proves present is refused as
  `lifecycle/not-allowed/shell-call` (reason code
  `lifecycle.read-when-guard-holds`), since bytes frozen at approval cannot
  wait for the guard. New test
  `lifecycle_call_form_a_missing_read_a_guard_proves_present_is_late_for_a_shell_call`.
  Re-verified with `just test-slice` (darkmatter `lifecycle::preflight` and
  all `lifecycle_call_form` tests: 80 passed; claudine guard and
  `lifecycle_call_form` tests: 75 passed). `just lint` (both areas) and
  `just check-tier-coverage claudine`: clean.
- Bracket 3: the public seam changed (new fields on `ShellWalkOptions`,
  `PrepareOptions`, `ExtraShellSources`, `LifecycleShellAudit`; a new
  `PreflightError` variant; `resolve_shell_call`). Darkmatter's dependents
  are `darkmatter-lsp` (in the Darkmatter run) and Claudine (its full run);
  no other reverse dependency names any changed type (text search), so no
  further dependent tests were needed.
- Slow tests: Darkmatter's three at or above 5 s (`darkmatter-lsp`
  `claudine_task_guards::task_guards_check_pid_arguments_and_group_when_stays_unknown`,
  `registered_error_codes::container_events::reads::{inline_group,task_file}`,
  5.0–5.4 s) ran in 4.1–4.6 s alone, so the full run's load slowed them.
  Claudine recorded 245, the existing `claudine-cli` dry-run spawn baseline
  (about 230 in Phase 2); no new Phase 3 test is among them.
- Cross-OS: this phase adds no `#[cfg]` and changes no path, filesystem, or
  process-spawning logic (a stamped command is spawned by the existing shell
  runner), so the cross-OS check is left to the final phase.

## Phase 4

- Work split into three file-disjoint slices run by parallel foreground
  subagents: DMLS editor support (`darkmatter/dmls`), the Claudine
  capability report (`claudine/cli/src/commands/context/`), and the author
  guides and skills (docs only). The phase gates (`just test`, `just lint`,
  `just check-tier-coverage`) run once afterward, from this session.
- The first launch started the three subagents in the background by
  mistake. They were stopped within seconds, before any file changed, and
  relaunched in the foreground.

### Complete Lifecycle Calls (DMLS)

- `overlay/event_views.rs`: `ActionSlot` and `StackSite::action_slot` decide
  which scalars may hold a call: a stack root, or a list item, never a whole
  `then:`/`else:`, a value beside `when:`, or a `side_effect:` task.
  `scalar_stack_expressions` now yields the whole decoded call scalar there,
  including an alias to a scalar (`ScalarProjection::for_alias`).
- `diagnostics/frontmatter/action_calls.rs` (new) runs the host's own
  `scalar_action` on each action scalar. A refusal becomes one diagnostic
  with the registered code and typed detail, projected through the scalar,
  and the schema's generic problem at that scalar is removed. The same file
  holds the late-`shell(...)` read check (static approval scope).
  `frontmatter.rs` checks an admitted call's operands as ordinary
  expressions and never reports the outer verb as an unknown function. The
  outer verb's rejection is classified by the library's
  `classify_outer_verb_rejection`, carrying `property` and `event`.
- `providers/frontmatter/action_call.rs` (new): at the outer name,
  completion offers the event's applicable verbs with positional signatures;
  inside the parentheses, normal expression completion. Hover covers the
  verb. Unfinished quoted and block values follow `decode_scalar_node_prefix`.
- Library: `scalar_action` and `classify_outer_verb_rejection` are now
  `#[doc(hidden)] pub`, and `call_signatures` was added (additions only).
- Tests: `diagnostics::frontmatter::lifecycle_call_form_tests` (10) and
  `providers::frontmatter::lifecycle_call_form_tests` (6) in-crate, plus L1
  `registered_error_codes::lifecycle_call_form` (3) and
  `registered_host_views::lifecycle_call_form` (1). The plan's cases are all
  covered: projected name and operand ranges, a missing-argument insertion
  point, CRLF/UTF-16/multibyte, aliases, quoted/escaped/literal/folded
  values, the late shell read in an unselected branch, `md` ignored verbs,
  Claudine/relay `lifecycle/unknown`, a gate root, error-code and detail
  completion and validation, and a temp-dir marker proving no action runs.
- Docs: `darkmatter/dmls/docs/{diagnostics,autocomplete,hover}.md`,
  `.claude/skills/darkmatter/dmls.md`, `use-dmls/features.md`.

### Verify Capability Examples (claudine-cli)

- `context/effects.rs::capability_rows()` is the one row source for the
  renderer and tests: one row per descriptor, plus a report-only
  `shell(command)` row (`shell('echo ' + ctx.current_package_area)`). The
  introduction states that signatures use placeholder names and the
  examples show how to write a call. `format.rs::format_effect_example`
  emits `- <call>`, or `- |-` with a four-space-indented call when it holds
  `: ` or ` #`.
- Tests: `commands::context::tests::lifecycle_call_form::*` (5). Every row
  has an example; each item decodes back to its call as YAML; each example
  is admitted in `start` by Claudine's parse and passive checks and binds its
  row's overload (both `ensure_file` arities); no file is created. The shell
  example resolves to exactly `echo claudine` from supplied package evidence,
  and a recording approval handler is asked once, about those bytes. L1
  `context_command::lifecycle_call_form_side_effects_report_prints_call_examples`
  proves the CLI wiring. A temporary sabotage (block form removed, shell
  example reading `err.message`) failed 3 of the 5 tests as intended, and
  was then reverted.
- Docs: `claudine/docs/topics/state-management/side-effects.md`.

### Update Author Guides

- `darkmatter/docs/topics/lifecycle/index.md`: the three forms side by side
  (with the motivating initializer), "Writing an action as a call"
  (accepted sites, YAML quoting and block scalars, typed single-pass
  operands, the mapping-only options table, `set` snapshots compared with
  one mapping, `shell` byte approval and the `seq.index` mapping remedy),
  and a Mermaid flow covering parse, passive check, approval, and dispatch.
  `error-handling.md`: "Errors in actions written as calls", with when
  each code arises and a `when:` example per new code plus a run-time
  `system/file/not-allowed` example.
- Claudine `flow-control/lifecycle.md`: the removed `verb(args)` section is
  replaced by "Actions written as calls" (including "Errors in a call").
  Stale "only `set: {…}`" and "every value is literal text" statements were
  fixed in `lifecycle.md`, `sequences.md`, and `composition.md`. Short
  additions in `pre-flight-checks.md`, `flow-control.md`,
  `frontmatter-properties.md`, and both READMEs.
- Skills: `.claude/skills/darkmatter/{lifecycle,user-events}.md`,
  `.claude/skills/claudine/SKILL.md`; caller skills
  `use-darkmatter/authoring.md` and `use-claudine/{SKILL,lifecycle,sequences}.md`
  (with `{{{ … }}}` escaping; not published, which is Phase 5's job).
- The docs agent documented `resolve_shell_call` as the code behaves: a read
  a guard proves present gives `shell-call`, while an unguarded absent read
  gives the mapping's missing-value refusal.

### Gates

- Bracket 1/2: darkmatter-area `just test --no-fail-fast` at first had 1
  failure: `user_event_migration::editor_codes_have_exact_replacements_and_no_table_entry_is_unchecked`,
  because the new DMLS code constant `LIFECYCLE_CALL` was not listed in the
  guard. It was added; the slice passed (8/8), and the full rerun passed
  21282/21282.
- Claudine-area `just test --no-fail-fast`: 17942/17942 passed.
- `just lint` (darkmatter) passed. `just lint` (claudine) first failed in
  `lint-lifecycle-doc-facets`: the new guide prose named `info(err.message)`.
  It now says `info(err.code)`, and the rerun passed.
  `just check-tier-coverage darkmatter` and `just check-tier-coverage claudine`
  report no stranded tests.
- Bracket 3 skipped beyond Claudine (which ran in full). The library change
  only adds exports (`call_signatures`, plus visibility on `scalar_action` and
  `classify_outer_verb_rejection`), with no changed signature, and no
  package glob-imports `darkmatter::lifecycle`.
- Slow tests (Linux), all pre-existing DMLS L1 LSP-session tests that were
  slow at earlier commits (except two siblings), and none touched here:
  `claudine_task_guards::{task_guards_check_pid_arguments_and_group_when_stays_unknown,
  task_guards_leave_data_when_untyped, task_guards_nested_lifecycle}`,
  `registered_error_codes::container_events::reads::{task_file,inline_group,catalog_file}`,
  `lifecycle_host_profile::resume_pacing::{a_malformed_resume_delay_is_flagged_at_its_delay_key,
  resume_completes_delay_backoff_and_backoff_values}`. In the package run
  they took 5.0–5.9 s; alone, 3.7–4.8 s (four of them measured: 4.1, 4.1,
  4.4, 4.8 s; `catalog_file` 3.7 s; `resume_completes…` 4.0 s). So the
  excess is package-run contention on DMLS server start-up against a
  registered Claudine host. No speed-up attempt was made in this phase, and
  it is out of scope. Claudine has 228 slow tests, all pre-existing
  (225 `claudine-cli::l1`, 3 `claudine::l1`), and none is from this fix.
- Cross-OS: this phase adds no `#[cfg]` and changes no path handling,
  filesystem access, or process spawning, so the check is left to the final
  phase.

## Phase 5

### Exercise Invocation Paths

Survey first: Phases 1–4 already cover parser cases in-process
(`darkmatter/lib/src/lifecycle/tests/lifecycle_call_form*.rs`,
`executor/tests/call_form.rs`, Claudine's `lifecycle/tests/lifecycle_call_form_*`)
and several process paths (`compose_lifecycle_approval.rs` shell calls,
`initialize_state_matrix.rs`, `dry_run_initialized_files.rs`,
`lifecycle_shell_templates.rs`). This phase added the process paths still
missing.

**Defect found and partially fixed (Claudine).** Running the `claudine` binary showed
that every call refused at preparation reached the CLI, and a `prep`
caller's `err.code`, as the generic `parameters/invalid-value` (or
`parameters/invalid-type`): the registered schema's string arm refuses the
scalar before the lifecycle parser classifies it. `md` already reported the
registered codes. So both Phase 4 guide claims about Claudine (CLI reports
the code and property; a `prep` caller's `failure` can match
`lifecycle/invalid-value/set-destination` etc.) were false. Fix in
`claudine/lib/src/composition/schema/mod.rs`: `prefer_removed_grammar`,
which already swapped a schema verdict for the parser's `RemovedGrammar`,
now also prefers the parser's `LifecycleCall` / `LifecycleCallRejected`, and
a `LifecycleUnknownVerb` whose value is a call scalar (a bare verb or a
mapping key keeps the schema's `parameters/*` finding, as before).

Verified with the binary before and after: `set(key, true)`,
`info('a') + 1`, `info('a'`, `bogus('x')`, `info('a', 'b')`,
`append_line('trace.log')`, `retry('x')`, `proxy('./next.md', 'extra')`.

Tests added (all L1, `lifecycle_call_form` prefix):

| Requirement | Test |
| --- | --- |
| Motivating initializer through Claudine: actual array read back as an array, same bytes as the mapping, rerun round trip | `claudine-cli::l1 lifecycle_call_form_invocation::lifecycle_call_form_the_motivating_initializer_writes_an_actual_empty_array`, `…_the_motivating_initializers_mapping_writes_the_same_array` |
| Same through `md` | `darkmatter-cli::l1 compose_lifecycle::lifecycle_call_form_the_motivating_initializer_writes_the_array_its_mapping_writes` |
| `prep` call returns; next action runs; child's `./` path resolves beside the child | `…::lifecycle_call_form_a_prep_call_returns_and_its_childs_call_resolves_beside_the_child` |
| `proxy` target's call resolves beside the target | `…::lifecycle_call_form_a_proxy_targets_call_resolves_beside_the_target` |
| Exact code + property: caller `failure` view, live CLI (code, file:line), dry-run JSON record (code, `detail.property`, file); target's `initialize` never ran, nothing launched, `note.md` unchanged | `…::lifecycle_call_form_refused_{malformed,call_shape,unknown_verb,missing_argument,surplus_argument,type_mismatch,set_destination}` |
| `proxy` surplus argument → `mapping_options: [with]` in the caller's `err.detail`, and the CLI's mapping remedy | `…::lifecycle_call_form_a_proxy_calls_extra_argument_sends_its_mapping_options`, `…_is_reported_with_its_mapping_remedy` |
| Mutation outside the launch scope: same code/detail as the mapping, nothing written | `…::lifecycle_call_form_a_mutation_outside_the_launch_scope_is_refused_when_it_runs`, `…_reads_as_its_mappings` |
| Inline vs referenced group stacks run the same calls, each resolving beside its writer | `…::lifecycle_call_form_a_groups_inline_call_stack_resolves_beside_the_sequence`, `…_referenced_call_stack_resolves_beside_its_file` |
| `isolated` parent state is not passed by a group's `prep` call (control: passed without it) | `…::lifecycle_call_form_a_groups_prep_call_does_not_pass_an_isolated_value`, `…_passes_a_value_that_is_not_isolated` |
| `md`: refused call runs no handler, changes no file, reports code and property | `darkmatter-cli::l1 compose_lifecycle::lifecycle_call_form_a_refused_call_runs_no_handler_and_changes_nothing` |
| `md`: refused `shell(...)` call runs `failed` (matching `err.code`, reading `property`/`name`) then `finalize` | `darkmatter-cli::l1 compose_lifecycle_approval::lifecycle_call_form_a_refused_shell_call_runs_failed_which_matches_its_code` |

Notes from the runs:

- Overload ambiguity (`expression/arguments/ambiguous`) cannot arise at a
  lifecycle call's outer verb with the shipped catalogs: no side effect has
  two overloads of the same arity (`ensure_file` has 1 and 2). It can arise
  only in a nested expression call, which keeps its own code and is covered
  by the expression suites.
- A nested call's type error (`warn(keys(true))`) is checked by Claudine
  after `initialize` runs, exactly as the mapping form's
  `warn: "{{ keys(true) }}"` is; `md` checks it before. Unchanged here
  (pre-existing, form-independent); the test uses the outer literal
  mismatch `retry('x')`, which both hosts refuse before `initialize`.
- `system/file/not-allowed` has no `property` fact; the Claudine guide said
  "Only the property differs: `start[0]` for the call, `start[0].append_line`
  for the mapping". Corrected in
  `claudine/docs/topics/flow-control/lifecycle.md` to say the codes and
  detail are the same.
- Pre-existing, not changed: Claudine's `--dry-run` lists a refused action
  twice, the lifecycle code and the schema's `parameters/*` row at the same
  scalar; mapping forms do the same (`bogus: x` → `lifecycle/unknown` +
  `parameters/unknown`). Its JSON location carries the file but no line.
- Pre-existing, not changed: `set_frontmatter` drops the target body's
  trailing newline (call and mapping alike); the tests assert parity, not
  that newline.

### Run Package Gates

Brackets (Linux, this host):

1. **Changed symbols.** The one production change is
   `prefer_removed_grammar` in Claudine's `composition/schema/mod.rs`; its
   readers are the removed-grammar and call-form paths. Slice
   `test(lifecycle_call_form) | test(/^compose_removed_grammar::/)` in
   `claudine/`: 121 passed. The `md` tests:
   `test(/compose_lifecycle::lifecycle_call_form/) | test(/compose_lifecycle_approval::lifecycle_call_form/)`
   in `darkmatter/`: 6 passed.
2. **Changed packages in full.**
   - `darkmatter/` `just test --no-fail-fast`: 21285 passed, 10 skipped,
     2 slow (both pre-existing, below).
   - `claudine/` `just test --no-fail-fast`: the first run hung for 20 min
     in nextest's test listing (the `claudine` lib test binary blocked writing
     its `--list` output to a pipe nextest had stopped reading; every nextest
     thread waited on a futex). Killed it; the rerun completed: 17958 passed,
     16 skipped, 240 slow.
   - `just lint` in `darkmatter/` and `claudine/`: pass.
   - `just check-tier-coverage claudine` / `darkmatter`: nothing stranded.
   - `just -f darkmatter/justfile user-event-catalog --check` (162 templates,
     176 classifications), `just -f darkmatter/justfile shipped-schemas --check`,
     `just -f claudine/justfile shipped-schemas --check`: pass. The event
     gallery and registered host profile are checked by the darkmatter suite
     (`user_event_catalog`, `registered_host_views`), which passed.
   - `is_set_call`, `rewrite_to_positional`, `LifecycleShortFormRemoved`, and
     `short_form_removed` have no live references outside specs; the other
     `lifecycle/removed` cases (`compose_removed_grammar::*`, the catalog and
     gallery tests) pass.
3. **Dependents.** `claudine`'s only dependents are `claudine-cli` and
   `claudine-contract`, both in the `claudine` area run above. Darkmatter
   changed only tests this phase. The scope calculator also schedules a
   `test-toolkit` lint row; `just lint` in `tools/`: pass.

Scope calculator (`git status … | xargs python3 scripts/ci/affected_scope.py`):
`packages: [claudine, claudine-cli, darkmatter, darkmatter-cli, darkmatter-lsp, test-toolkit]`,
`change_class: package`, so no gate was skipped.

Slow tests (Linux):

| Test | Alone | Package run | Notes |
| --- | --- | --- | --- |
| `darkmatter-lsp::l1 claudine_task_guards::task_guards_check_pid_arguments_and_group_when_stays_unknown` | 3.7–4.8 s (Phase 4) | 5.13 s | pre-existing, untouched by this fix |
| `darkmatter-lsp::l1 registered_error_codes::container_events::reads::task_file` | 3.7–4.8 s (Phase 4) | 5.73 s | pre-existing |
| `claudine-cli::l1 dry_run_initialized_files::lifecycle_call_form_a_referenced_prompts_inclusion_of_a_call_initialized_file_is_not_checked::unrelated` | 3.86 s | 5.21 s | Phase 3 test; fast alone, slow only under the package's load; shares its cost (a dry run over a prompts tree) with 14 pre-existing slow peers in `dry_run_initialized_files` |
| 239 other `claudine-cli::l1` tests (72 `dry_run_task_turn_writes`, 32 `dry_run_body_mode`, 20 `dry_run_later_state`, …) | — | ≥ 5 s | pre-existing; Phase 4 counted 228 |

No attempt changed these tests: none is from this phase, and the
call-form one is a row of a pre-existing dry-run fixture whose cost is
the dry run itself. The new tests in this phase were split to one process
run per test after the first measurement put two sequence tests at 5.3 and
6.0 s; they now run in 2.6–3.4 s in the slice.

### Publish Caller Skills

`just publish-skills /tmp/p5-skills` in `darkmatter/` and `claudine/` first
(builds the repository `md` through `_repo_md`), then inspected: the
motivating `set_frontmatter(spec, 'open-rulings', [])` examples, the
`err.code == '…'` handlers, `err.detail.mapping_options`, and the
`lifecycle/not-allowed/shell-call` text compose intact; no escaped
`{{{ … }}}` remains outside the one fenced triple-brace literal example in
`use-claudine/lifecycle.md`, which is meant to stay verbatim. Then
`just publish-skills` in both areas installed `use-darkmatter`, `use-dmls`,
and `use-claudine` in `~/.claude/skills/`; each installed copy is identical
to the inspected one (`diff -rq`).

### Cross-OS check

Needed for the plan as a whole: earlier phases changed diagnostics text and
process spawning (`shell` calls), and the blast radius is five packages.
`just cross-check <package> --os <os>` for `darkmatter`, `darkmatter-cli`,
`darkmatter-lsp`, `claudine`, `claudine-cli`, one process per OS, run
concurrently, every run to completion:

| OS (rig) | darkmatter | darkmatter-cli | darkmatter-lsp | claudine | claudine-cli |
| --- | --- | --- | --- | --- | --- |
| macOS (`bolt`) | 15120 pass | 3424 pass | 2722 pass | 8279 pass | 9357 pass |
| Windows (`build-win`) | 15036 pass | 3400 pass | 2715 pass | 8180 pass | 7940 pass |
| WSL2 (`build-wsl`) | 15119 pass | 3422 pass | 2721 pass | 8279 pass | 9358 pass |

No failures, so no fix rounds. On Windows the new Claudine CLI tests are not
compiled: like the other `launch_recorder` suites (`lifecycle_prep`,
`container_prep_state`) the module is `#[cfg(unix)]`, because the recording
provider stub is Unix-only. The `md` tests ran on all three.

Timing on the rigs: the rigs' own load puts many pre-existing tests at or
over 5 s (WSL `claudine-cli` took 49 min). Of this phase's tests, only
`lifecycle_call_form_the_motivating_initializer_writes_the_array_its_mapping_writes`
(Claudine) reached 5.4 s, on macOS; it spawned four runs. It, the `proxy`
surplus test (4.7 s on macOS, four runs), and the outside-root test were
then split so each test spawns at most three runs; the slice now runs all
19 in 0.8–3.8 s on Linux (slowest: the referenced group, 3.8 s). The rigs
ran the tree before that split; the split changes only the test file.

### Departures and limits for review

- Claudine reports parser-admission refusals and passive call-check refusals
  under their registered codes; a bare unknown verb and a mapping keep
  `parameters/*` (see the last `decisions-for-review` item). Review 2 verified
  the repaired direct, inline, and referenced-prompt paths, including catalog
  and nested operand type errors, as recorded below.
- `expression/arguments/ambiguous` is unreachable at a lifecycle call's
  outer verb with the shipped catalogs, so no invocation test asserts it.
- `lifecycle/unknown`'s message for an unknown verb does not name the
  property in prose; the record's `detail.property` and the excerpt's
  marked line do. Template unchanged.
- Pre-existing and form-independent, left as they are: Claudine's dry run
  lists a refused action twice (the lifecycle code and the schema's
  `parameters/*` row), with no line in its JSON location; Claudine checks a
  nested call's type error after `initialize` (as for a mapping's template);
  `set_frontmatter` drops the body's trailing newline.

## Review correction — 2026-12-13

The Phase 5 account overstated how completely Claudine preserved call-error
classifications before the first review's repair. It handled parser-admission
failures, including the tested `retry('x')`, but did not preserve catalog or
nested operand type failures in direct composition. The reproductions below
describe that earlier tree; the second review's note records the repair.

Verified with this worktree's `target/debug/claudine`, temporary documents,
an isolated home/configuration, and a local recording-provider stub:

- `claudine compose --claude --no-interactive doc.md` with
  `start: ["merge_frontmatter('./x.md', 5)"]` reported
  `parameters/invalid-type`, not `expression/arguments/invalid-type`.
- `start: ["warn(keys(true))"]` had the same classification loss.
- `inline-compose` with a valid `prompt: Body` property also reported
  `parameters/invalid-type` for both calls. A sequence's referenced prompt
  followed the same behavior.
- A `prep('./target.md')` caller's `failure` handler did receive
  `expression/arguments/invalid-type` for these target errors. The target's
  `initialize` ran first, consistent with the earlier note about nested
  checks after initialization. Neither reproduction launched the provider.

This corrects the implementation record only. The implementation defect was
listed in the first review and subsequently repaired; the specification remains
unchanged.

## Review 2 record correction — 2026-12-13

The preceding account still described the pre-repair classification loss as
current behavior. That is now false: direct `compose`, `inline-compose`, and
a sequence's referenced prompt preserve `expression/arguments/invalid-type`
for `merge_frontmatter('./x.md', 5)`, `warn(keys(true))`, and `keys(true)`.
The earlier reproduction is retained above as history, and the current-behavior
statements have been corrected in place.

Verification: the second review ran the canonical Claudine
`just test-slice 'test(/lifecycle_call_form/)'` on Linux (125 passed), including
the direct/inline/pre-validation object-operand matrix and the three
`lifecycle_call_form_routes_refuse_a_*_operand_type` invocation tests, whose
routes include a referenced prompt. Independent temporary-document runs of
`claudine compose --claude --no-interactive doc.md` and `inline-compose` checked
all three calls: each exited 1 with the expression code, no
`parameters/invalid-type`, and no launch of the local provider stub. This is a
record correction, not a new finding or an author decision.
