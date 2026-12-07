# Variant D: the author's tree

This variant maps every current error and warning code onto the author's
draft classification tree (`./alt-mapping.yaml`, draft 2) and follows its
rules as written: a path is `type/subtype[/kind]`, only leaves are raised, a
deeper segment is a narrower kind and never a location, and every mistake
word comes from the closed vocabulary. Where a code does not fit, it is not
forced: it goes to [Codes with no leaf](#codes-with-no-leaf) with a proposed
addition, and every new vocabulary word is marked as one.

The facts (what triggers each code, severity, duplicates) come from the
221-code inventory of 2026-11-30, checked against source where it was
unclear. Tools: **md** is the Darkmatter library and `md` CLI (Claudine
reaches these codes through composition too), **DMLS** is the editor,
**Claudine dry run** is a code the dry-run report emits as a finding, and
**Claudine real run** is a code only a launched agent can produce. A
Claudine code marked just **Claudine** stops either run. Severity "not
stated" means the code's documentation does not fix one; it varies by site.

Each code is placed exactly once, on a line starting with the code. A leaf
that receives a code placed elsewhere (by site or by a detail value) says so
in prose.

## Mapping

### parameters

#### parameters/missing

- `dm.schema.missing_required`: md, DMLS, not stated. Detail: `property`, `via` (frontmatter, `with:`, setter, parent state), `document`. Gallery case 8.
- `composition.missing_properties`: Claudine dry run, error. Detail: `missing`, `pointer_paths`. Claudine's own check of the same mistake; collapses onto this leaf.

#### parameters/invalid-type

- `dm.schema.type_mismatch`: md, not stated. Detail: `property`, `expected`, `actual`, `via` (frontmatter, `with:`, setter, parent state), `document`. Gallery case 9: `md` fails.
- `composition.optional_dropped`: Claudine dry run, warning. Detail: `property`, `expected`, `actual`, `via`, `consequence: dropped`. Gallery case 9 in Claudine: the value is dropped and the run continues. Same leaf; the severity and the consequence are detail.
- `dm.context.ctx_override`: md, not stated. Detail: `property: ctx`, `actual`, `consequence: replaced`. A non-object `ctx` frontmatter value is replaced by the run context.

#### parameters/invalid-value

- `dm.schema.constraint`: md, not stated. Detail: `property`, `constraint` (range, length, pattern, enum), `value`, `via` (frontmatter, `with:`, setter, parent state), `document`.
- `dm.schema.kind_check`: md, not stated. Detail: `property`, `kind`, `rule`. A document-kind rule beyond the schema definition; the author fixes the value the same way.

#### parameters/unknown

- `dm.schema.unknown_key`: md, not stated. Detail: `property`, `suggestion`, `via` (frontmatter, `with:`, setter, parent state), `document`.
- `dm.schema.near_miss_key`: md, not stated. Detail: `property`, `suggestion`. Merged here as the tree says: the likely typo is `err.suggestion`, not a leaf. Today it is advice only and never reaches a step's `with:` (gallery case 11).

#### parameters/deprecated

No code today. `dm.schema.removed_key` is not this: a removed key is no longer accepted (see `parameters/removed`).

### frontmatter

#### frontmatter/malformed

- `dm.frontmatter.yaml_parse`: md, DMLS, not stated. Detail: `document`, `line`, `column`, `message`. Gallery case 5.
- `composition.frontmatter_parse`: Claudine, error. Detail: `source_path`. Claudine's name for the same mistake.

### schema

#### schema/malformed

- `composition.schema_parse`: Claudine, error. Detail: `source_path`, `property`, `message`.
- `dm.schema.invalid_schema_shape`: DMLS, not stated. Detail: `document`, `property: $schema`. The `$schema` value is not a valid shape.
- `dm.schema.document_malformed`: DMLS, not stated. Detail: `schema`, `message`. A standalone schema file's envelope.
- `dm.schema.invalid_suggestion`: DMLS, not stated. Detail: `schema`, `property`, `constraint`. A `suggest(...)` candidate fails its own type or constraint: an invalid constraint in the schema, fixed in the schema.
- `dm.schema.invalid_trigger`: md, warning. Detail: `schema`, `trigger`. Discovery skips the trigger.
- `dm.schema.slot_not_a_type`: md, not stated. Detail: `schema`, `property`, `template`. A template type's value is not a type definition.
- `dm.schema.slot_wrong_shape`: md, not stated. Detail: `schema`, `property`, `template`, `expected`. A template's value has the wrong shape for its position.
- `dm.schema.slot_pattern_rejected`: md, not stated. Detail: `schema`, `property`, `pattern`. A template-supplied pattern the regex engine refuses: an invalid constraint.
- `dm.schema.slot_suffix_conflict`: md, not stated. Detail: `schema`, `property`, `template`, `suffix`. The returned definition contradicts the suffix written after it.
- `dm.schema.slot_invalid_expansion`: md, not stated. Detail: `schema`, `property`, `template`. The returned definition cannot stand at its position.

#### schema/missing-file

No dedicated code today: the mistake is reported only inside `dm.schema.prepare` and `composition.schema_load` (see Catch-alls).

#### schema/malformed-path

No dedicated code today; inside the same two catch-alls.

#### schema/unknown

No dedicated code today; inside `dm.schema.invalid_type_definition` (see Catch-alls).

#### schema/cycle

- `dm.schema.slot_cycle`: md, not stated. Detail: `schema`, `template`, `chain`. Resolving a template type needs the template it belongs to. Whether the loop runs through a template or an import is detail.

### expression

#### expression/malformed

- `dm.expression.parse_failure`: md, not stated. Detail: `expression`, `expected`, `position`, `site`. Gallery cases 2 and 7. `site` (body, frontmatter, `when=`, lifecycle) is detail.
- `dm.expression.malformed`: DMLS, not stated. Detail: `expression`, `expected`, `position`, `site`. DMLS's name for the same mistake.
- `composition.expression_invalid`: Claudine, error. Detail: `expression`, `message`. Claudine's name for it; `message` is free text today, so `expected` must become typed detail.
- `dm.schema.slot_syntax`: md, not stated. Detail: `expression`, `schema`, `property`. A template slot's text is not an expression: an expression problem written inside a schema; the schema is detail.

#### expression/unknown-function

- `dm.expression.unknown_function`: md, not stated. Detail: `name`, `suggestions`.
- `composition.unknown_function`: Claudine, error. Detail: `name`, `suggestions`. Claudine's name for it.

#### expression/invalid-arguments/missing

No dedicated code today; inside `dm.expression.incompatible_call` (see Catch-alls).

#### expression/invalid-arguments/invalid-type

- `dm.expression.uncertain_call`: md, warning. Detail: `function`, `argument`, `expected`, `actual`, `certain: false`. An argument that might not bind. A possible mistake is the same kind with `certain: false`, not a leaf of its own (see Rule strain).

#### expression/invalid-arguments/too-many

No dedicated code today; inside `dm.expression.incompatible_call`.

### interpolate

#### interpolate/undefined-value

- `dm.expression.undeclared_property`: md, DMLS, warning. Detail: `name`, `site`, `suggestion`. Gallery case 1. The same code fires in a `when=`; there it is `condition/undefined-value` (see that leaf).
- `dm.expression.undeclared_member`: md, warning. Detail: `name`, `member`, `declared_type`, `site`. `a.b` where the known type of `a` has no `b`: no declaration of `b` and no value at run time. Splits by site like the row above.
- `dm.host.runtime_only`: md, not stated. Detail: `name`, `host`, `reason: host-only`. A host global (for example a Claudine one) has no value when another process composes the document; it renders empty, the same consequence.

### condition

#### condition/undefined-value

No code of its own: `dm.expression.undeclared_property` and `dm.expression.undeclared_member` (placed under `interpolate/undefined-value`) land here when the name is read in a `::block when=`, a lifecycle `when:`, or a loop condition. The raising site must pick the leaf, because the consequence differs (false, not empty text).

#### condition/always-true

No code today (new detection).

#### condition/always-false

No code today (new detection). `dm.expression.always_false_call` is a call that is always false wherever it is written, so it is placed as an argument problem (see Codes with no leaf).

### directive

#### directive/malformed

- `dm.directive.malformed_disclosure`: DMLS, not stated. Detail: `directive: disclosure`. DMLS.

#### directive/unclosed

- `dm.directive.unclosed_block`: DMLS, not stated. Detail: `directive`, `opened_at`. Gallery case 6 in DMLS; `md` reports the same mistake as `dm.directive.parse_failure` (see Catch-alls).

#### directive/unknown

- `dm.directive.unknown`: DMLS, not stated. Detail: `directive`, `suggestion`. DMLS.

#### directive/unknown-option

- `dm.directive.malformed_option`: DMLS, not stated. Detail: `directive`, `option`, `suggestion`. DMLS. Despite its name, an option key the directive does not recognize.

#### directive/invalid-option

- `dm.directive.invalid_option_value`: DMLS, not stated. Detail: `directive`, `option`, `value`, `expected`. DMLS.
- `dm.toc_linking.invalid_level`: md, not stated. Detail: `directive: toc-linking`, `option: level`, `value`.
- `dm.toc_linking.invalid_cleanup`: md, not stated. Detail: `directive: toc-linking`, `option: cleanup`, `value`. An unknown cleanup service is a bad option value.
- `dm.toc_linking.invalid_filter`: md, not stated. Detail: `directive: toc-linking`, `option: filter`, `value`.
- `dm.file_links.invalid_depth`: md, not stated. Detail: `directive: file-links`, `option: depth`, `value`.
- `dm.file_links.not_a_directory`: md, not stated. Detail: `directive: file-links`, `option: dir`, `path`. The `--dir` target exists but is a file.
- `dm.collection.invalid_sort_key`: md, not stated. Detail: `directive` (map, filter), `option: sort`, `value`. Which collection directive is detail.

### transclude

#### transclude/missing-file

- `dm.reference.missing_transclusion`: md, not stated. Detail: `directive` (file, code, prologue, epilogue), `reference`, `base_dir`, `suggestions`. Gallery cases 3 and 4.
- `dm.transclusion.broken_path`: DMLS, not stated. Detail: `directive`, `reference`. DMLS's name for it.

#### transclude/not-readable

No dedicated code today; inside `dm.transclusion.failure` and `composition.invalid_file_reference` (`failure: permission_io`).

#### transclude/malformed-path

No dedicated code today; inside `composition.invalid_file_reference` (`failure: invalid_syntax`) and `dm.reference.failure`.

#### transclude/malformed-url

No dedicated code today; inside the same catch-alls.

#### transclude/invalid-option

- `dm.transclusion.invalid_frontmatter_assignment`: md, not stated. Detail: `directive: file`, `option: set`, `property`, `value`. Skipped while the transclusion proceeds.

#### transclude/cycle

- `dm.transclusion.cycle`: DMLS, not stated. Detail: `directive`, `chain`. DMLS; `md` reports the cycle through `dm.transclusion.failure` (see Catch-alls).

#### transclude/not-approved

- `dm.transclusion.remote_needs_approval`: md, not stated. Detail: `url`, `host`, `permission: network`.

### map

#### map/untyped-source

- `dm.collection.untyped_map_source`: md, not stated. Detail: `source`, `form` (directive or function).

#### map/not-iterable

- `dm.collection.invalid_source`: md, not stated. Detail: `directive` (map, filter), `source`, `actual`. One code for both directives: `filter/not-iterable` when the directive is `::filter` (see Rule strain).

### filter

#### filter/untyped-source

- `dm.collection.untyped_filter_source`: md, not stated. Detail: `source`, `form`.

#### filter/not-iterable

No code of its own: `dm.collection.invalid_source` (placed under `map/not-iterable`) when the directive is `::filter`.

### link

#### link/empty

No code today (new detection).

#### link/missing-file

- `dm.reference.missing_hyperlink`: md, not stated. Detail: `reference`, `base_dir`, `suggestions`.
- `dm.links.broken_path`: DMLS, not stated. Detail: `reference`. DMLS's name for it.

#### link/malformed-url

No code today (new detection).

#### link/missing-anchor

- `dm.links.missing_anchor`: DMLS, not stated. Detail: `reference`, `anchor`, `suggestions`. DMLS.

### image

#### image/empty

No code today (new detection).

#### image/missing-file

- `dm.reference.missing_image`: md, not stated. Detail: `reference`, `base_dir`.

#### image/malformed-url

No code today (new detection).

#### image/unsupported-format

No code today (new detection).

### loop

#### loop/never-ends

No code today (new detection).

#### loop/never-runs

No code today (new detection).

### shell

#### shell/not-approved/rejected

- `dm.security.disallowed_command`: DMLS, not stated. Detail: `command`, `site` (`::shell`, `::shell-block`, `$( )`), `rule`. DMLS predicts the policy's refusal before a run.

#### shell/not-approved/non-interactive

From `composition.shell_approval` (placed in Catch-alls) when its `reason` is no handler or a dry run.

#### shell/allowlist/malformed

No code today; an unreadable policy file surfaces through `dm.config.invalid` (see Catch-alls).

#### shell/allowlist/missing-file

No code today; a policy file reference surfaces through `dm.config.reference` (see Catch-alls).

#### shell/failed

- `composition.shell_expansion`: Claudine, error. Detail: `command`. Claudine's `ShellExpansionFailed`; needs `exit_code` and `stderr` in its detail.

#### shell/timed-out

- `dm.shell.timeout_recovered`: md, warning. Detail: `command`, `limit_ms`, `consequence: empty string`.

### lifecycle

#### lifecycle/invalid-type

No dedicated code today; inside `composition.lifecycle_invalid` (see Catch-alls).

#### lifecycle/unknown

- `dm.lifecycle.unknown_host`: DMLS, not stated. Detail: `event`, `host`. DMLS: an event name only a registered host defines, used where that host does not apply.

### system

#### system/storage/low

No code today (new detection).

#### system/storage/full

No code today (new detection).

#### system/cpu/high

No code today (new detection).

#### system/cpu/critical

No code today (new detection).

#### system/cpu/unstable

No code today (new detection).

#### system/network/unreachable

No code today (new detection).

#### system/network/slow

No code today (new detection).

#### system/network/error-response

No code today (new detection).

### agent

#### agent/not-installed

- `composition.provider_not_installed`: Claudine dry run, error. Detail: `provider`. Dry run.
- `provider.unavailable`: Claudine real run, error. Detail: `provider`, `path`. Real run.

#### agent/plan-capped/5-hour

From `cap.plan_limit` (placed in Catch-alls) when `limit_kind` is the five-hour session window.

#### agent/plan-capped/daily

No code today: no provider Claudine reads reports a daily window.

#### agent/plan-capped/weekly

From `cap.plan_limit` when `limit_kind` is a seven-day window (Claude also reports a model-specific weekly window, which is detail).

#### agent/rate-limited

- `cap.rate_limit`: Claudine real run, error. Detail: `provider`, `reset_at`, `retry_after_ms`, `scope`.

#### agent/not-authorized/invalid-key

From `auth.invalid` (placed in Catch-alls), split by its `reason`.

#### agent/not-authorized/missing-key

From `auth.invalid`, split by its `reason`.

#### agent/not-authorized/logged-out

From `auth.invalid`, split by its `reason`.

#### agent/launch-failed

- `provider.launch_failed`: Claudine real run, error. Detail: `provider`.
- `provider.overlay_failed`: Claudine real run, error. Detail: `provider`, `reason`, `stage`, `message`. Setting up the provider's isolation overlay failed before launch; `stage` is detail.

#### agent/exited

- `provider.exited`: Claudine real run, error. Detail: `provider`, `exit_code`, `signal`.

### session

#### session/timed-out/wall-clock

- `timeout.wall_clock`: Claudine real run, error. Detail: `elapsed_ms`, `limit_ms`.

#### session/timed-out/silence

- `timeout.step_silence`: Claudine real run, error. Detail: `elapsed_ms`, `limit_ms`.

#### session/runaway/repeating

- `runaway.repetition`: Claudine real run, error. Detail: `cycles`.

#### session/runaway/too-much-output

- `runaway.volume`: Claudine real run, error. Detail: `measure`, `cap`.

### sequence

#### sequence/missing-file

- `dm.reference.missing_document`: md, not stated. Detail: `executable` (prompt, task, group, sequence), `reference`, `suggestions`. Gallery case 10.

#### sequence/malformed

No dedicated code today; a sequence file's YAML error is reported as `composition.frontmatter_parse` (placed under `frontmatter/malformed`), since a sequence is frontmatter. Recommend dropping this leaf (see Rule strain).

#### sequence/missing-name

No code today: gallery case 12 lands in `composition.failed` (see Catch-alls).

### internal

#### internal/bug

- `internal.bug`: Claudine, error. Detail: `message`.
- `internal.serialization`: Claudine, error. Detail: `message`. A defect the author cannot fix; which defect is detail.
- `dm.output.serialization_failed`: md, not stated. Detail: `format`, `message`. `md` could not serialize its own output: a defect.

## Codes with no leaf

Each group proposes additions that follow the rules. "Existing word" means
the mistake word is already in the vocabulary and only the leaf is new. A
proposed leaf with no code listed is one a catch-all below needs as a target.

### Supplied values (`parameters`)

#### parameters/removed (proposed)

Word: **vocabulary extension**: `removed`, a name that was accepted once and is now refused; the pair of `deprecated`.

- `dm.schema.removed_key`: md, not stated. Detail: `property`, `replacement`, `since`. The schema declares the key `removed(...)`. Not `deprecated` (still accepted) and not `unknown` (the schema knows it and names the replacement).

#### parameters/ambiguous (proposed)

Word: **vocabulary extension**: `ambiguous`, more than one candidate fits and none was chosen.

- `composition.file_choice_pending`: Claudine dry run, warning. Detail: `property`, `candidates`. A `file(...)` value matching several files; a real run would ask. Also the home of the ambiguous-overload case of `dm.expression.incompatible_call`.

#### parameters/malformed-path (proposed)

Word: existing word.

- `dm.compose.parameter_binding`: md, not stated. Detail: `property`, `provided`, `reason`. A caller-supplied `file(...)` value could not take a stable path shape. Its `reason` is free text today; it also carries the file-classification-changed case, which should be its own kind once named.

#### parameters/missing-file (proposed)

Word: existing word.

No code today; a target for the catch-alls.

### Schemas (`schema`)

#### schema/missing (proposed)

Word: existing word.

- `dm.schema.missing_simplified_envelope`: md, not stated. Detail: `schema`. Advisory: a schema file without its `$schema` envelope.

#### schema/invalid-type (proposed)

Word: existing word.

- `dm.schema.callable_catalog`: md, not stated. Detail: `schema`, `kind`. `$schema` names a callable catalog (`kind: expression-schema` / `mutation-schema`), which is not a schema.

#### schema/empty (proposed)

Word: existing word.

- `dm.schema.slot_empty`: md, not stated. Detail: `schema`, `property`, `template`. A list's template slots produced no members.

#### schema/not-approved (proposed)

Word: existing word.

- `dm.schema.slot_approval_required`: md, not stated. Detail: `schema`, `template`, `reads`. A template reads something no grant covers.
- `dm.schema.slot_denied`: md, not stated. Detail: `schema`, `template`, `reads`, `decision: denied`.
- `dm.schema.slot_network_denied`: md, not stated. Detail: `schema`, `template`, `url`, `permission: network`. The permission that refused it is detail, as on `transclude/not-approved`.

#### schema/not-allowed (proposed)

Word: **vocabulary extension**: `not-allowed`, valid in general but refused in this position; the position is detail.

- `dm.schema.slot_not_allowed_in_baseline`: md, not stated. Detail: `schema`, `template`, `position: baseline`.
- `dm.schema.slot_not_allowed_in_kind`: md, not stated. Detail: `schema`, `template`, `position: kind`.
- `dm.schema.slot_nested`: md, not stated. Detail: `schema`, `template`. A template's returned definition holds a template slot.
- `dm.schema.slot_reachable`: md, not stated. Detail: `schema`, `template`, `imported`. A type the returned definition imports holds a template slot.
- `dm.schema.slot_local_reference`: md, not stated. Detail: `schema`, `template`, `type`. The returned definition names a local type (`Name`, `Name@this`).

#### schema/not-readable (proposed)

Word: existing word.

No code today; a target for the catch-alls.

#### schema/conflict (proposed)

Word: **vocabulary extension**: `conflict`, two declarations of one thing; one wins, or neither does.

No code today; a target for the catch-alls.

### Expressions (`expression`)

#### expression/unknown (proposed)

Word: existing word; replaces `expression/unknown-function` (see Rule strain), with what kind of name as detail (`what`: function, ctx property, current member).

- `dm.expression.unknown_context_variable`: md, warning. Detail: `name`, `what: ctx`, `suggestions`. An unknown `ctx.*` name. Not `undefined-value`: `ctx` is a closed namespace, so the name is unrecognized, not merely without a value.

#### expression/not-allowed (proposed)

Word: **vocabulary extension**: `not-allowed` (as above).

- `dm.expression.unavailable_global`: DMLS, not stated. Detail: `name`, `available_in`. DMLS: `err` read outside an error event.
- `dm.schema.slot_forbidden_binding`: md, not stated. Detail: `name`, `schema`, `template`. A template slot reads `fm`, a document property, a host global, `ctx.cwd`, identity, or a nonce.
- `dm.schema.slot_forbidden_function`: md, not stated. Detail: `function`, `schema`, `template`. A template slot calls a function a schema may never run.

#### expression/invalid-type (proposed)

Word: existing word.

- `dm.expression.invalid_spread_operand`: md, error. Detail: `expression`, `actual`. `...x` where `x` is not an object or null.

#### expression/invalid-arguments/invalid-value (proposed)

Word: existing word; a fourth kind beside `missing`, `invalid-type`, `too-many`.

- `dm.expression.always_false_call`: md, warning. Detail: `function`, `argument`, `value`. `file_exists("https://")`: the literal can never be a file reference, so the call is always false wherever it is written.

#### expression/invalid-arguments/ambiguous (proposed)

Word: **vocabulary extension**: `ambiguous`; a fifth kind.

No code today; a target for the catch-alls.

#### expression/runaway (proposed)

Word: **vocabulary extension**: `runaway`, work that grew past a guard; already used as `session/runaway`.

- `dm.iteration.visit_limit`: md, not stated. Detail: `limit: visits`, `cap`.
- `dm.iteration.expansion_limit`: md, not stated. Detail: `limit: bytes`, `cap`. Which allowance ran out is detail; the author's fix (smaller data, no self-expansion) is the same.

### Interpolation (`interpolate`)

#### interpolate/not-allowed (proposed)

Word: **vocabulary extension**: `not-allowed`.

- `dm.expression.nested_span_in_literal`: DMLS, not stated. Detail: `expression`, `event`. DMLS: an interpolation span inside a quoted lifecycle string, which is never interpolated, so the author's intent is lost.

### Directives (`directive`)

#### directive/unopened (proposed)

Word: **vocabulary extension**: `unopened`, with `unclosed` (which the tree already uses) promoted to the vocabulary as its pair.

- `dm.directive.unmatched_end`: DMLS, not stated. Detail: `directive`. DMLS: an end marker with nothing open. The fix is the opposite of `unclosed`, so it is a separate kind.

#### directive/not-allowed (proposed)

Word: **vocabulary extension**: `not-allowed`.

- `dm.file_links.missing_source`: md, not stated. Detail: `directive: file-links`. `::file-links` in a document with no source file (stdin, a library string).

### Transclusion (`transclude`)

#### transclude/conflict (proposed)

Word: **vocabulary extension**: `conflict`.

- `dm.transclusion.reassigned_frontmatter_property`: md, not stated. Detail: `directive: file`, `property`, `winner`. `set=` assigns one property twice; the rightmost wins.

#### transclude/missing (proposed)

Word: existing word.

- `dm.transclusion.nullable_target`: DMLS, not stated. Detail: `directive`, `expression`, `certain: false`. DMLS: a whole-value target that may be null at run time.

#### transclude/not-ready (proposed)

Word: **vocabulary extension**: `not-ready`, a value that exists but not yet at the point it is needed. Weakest proposal; the alternative is `undefined-value` with `reason: pending`.

- `dm.transclusion.pending_section_target`: md, not stated. Detail: `directive`, `section`, `command`. A section cannot supply a target before a frontmatter command runs.

### Collections (`map`, `filter`)

#### map/invalid-type (proposed)

Word: existing word; `filter/invalid-type` by the same split as `not-iterable`.

- `dm.collection.pattern_mismatch`: md, not stated. Detail: `directive`, `pattern`, `item_type`. The destructuring pattern does not fit the items.

### Links (`link`)

#### link/malformed (proposed)

Word: existing word.

- `dm.link.malformed_structured_title`: md, not stated. Detail: `reference`, `title`. A structured link title that does not parse; read as plain text.

#### link/deprecated (proposed)

Word: existing word.

- `dm.link.legacy_structured_title`: md, not stated. Detail: `reference`, `title`, `replacement`. A leftover `key=value` title, read as plain text.

### Shell (`shell`)

#### shell/malformed (proposed)

Word: existing word.

- `dm.shell.invalid_suffix`: DMLS, not stated. Detail: `suffix`, `property`. DMLS: a frontmatter `$( … )` suffix that is unknown, empty, repeated, or followed by other text.

### Lifecycle (`lifecycle`)

#### lifecycle/failed (proposed)

Word: **vocabulary extension**: `failed`, an action ran and did not succeed; already used as `shell/failed`.

- `composition.lifecycle_edit_failed`: Claudine, error. Detail: `source_path`, `property`, `target`, `reason`. An `edit` action could not change its target; `reason` is detail.

#### lifecycle/invalid-value (proposed)

Word: existing word.

No code today; a target for the catch-alls.

#### lifecycle/removed (proposed)

Word: **vocabulary extension**: `removed` (as above).

No code today; a target for the catch-alls.

#### lifecycle/not-allowed (proposed)

Word: **vocabulary extension**: `not-allowed`.

No code today; a target for the catch-alls.

#### lifecycle/conflict (proposed)

Word: **vocabulary extension**: `conflict`.

No code today; a target for the catch-alls.

### Sequences (`sequence`)

#### sequence/missing (proposed)

Word: existing word; absorbs `sequence/missing-name` (see Rule strain).

- `composition.sequence_undefined`: Claudine dry run, error. Detail: `what: sequence`. The `sequence` command on a document with no `sequence:`.
- `composition.no_executable`: Claudine dry run, error. Detail: `step`, `what: executable`. A step with no `prompt:`/`task:`/`group:`/`sequence:`/`shell:`.

#### sequence/invalid-type (proposed)

Word: existing word.

- `composition.sequence_shape`: Claudine dry run, error. Detail: `actual_type`. `sequence:` is not a list.
- `composition.operation_mismatch`: Claudine dry run, error. Detail: `source_path`, `property`, `executable`, `target`, `class`. An executable names a document of the wrong kind (`class`).

#### sequence/conflict (proposed)

Word: **vocabulary extension**: `conflict`.

- `composition.multiple_executables`: Claudine dry run, error. Detail: `step`, `executables`. A step declares two executables.

#### sequence/not-allowed (proposed)

Word: **vocabulary extension**: `not-allowed`.

- `composition.task_option_invalid`: Claudine dry run, error. Detail: `source_path`, `property`, `option`, `executable`. An option the executable does not take (`when` on a task, `with:` where it is refused).
- `composition.task_target_invalid`: Claudine dry run, error. Detail: `source_path`, `property`, `executable`, `authored`. `-> offset`, `::operator`, or a whole `$( … )` in a target that takes a plain file reference.
- `composition.selection_key_as_data`: Claudine dry run, error. Detail: `step`, `key` (agent, model). A step-level `agent:`/`model:` that would be read as data. The registry declares no detail today.

### Agent (`agent`)

#### agent/missing (proposed)

Word: existing word.

- `composition.provider_unresolved`: Claudine dry run, error. Detail: `what: provider`. No agent chosen anywhere. The registry declares no detail today.
- `composition.model_required`: Claudine dry run, error. Detail: `provider`. The chosen provider needs a model; `what: model` is detail.

#### agent/unknown (proposed)

Word: existing word.

- `composition.provider_unknown`: Claudine dry run, error. Detail: `provider`, `suggestions`. The registry declares no detail today.

#### agent/unsupported (proposed)

Word: **vocabulary extension**: `unsupported`, a valid request this tool or format cannot honor; recommend `image/unsupported-format` becomes `image/unsupported` to share it.

- `provider.overlay_unsupported`: Claudine real run, error. Detail: `provider`, `reason`, `selector`, `next_action`. For example `--repo` on a provider with no isolation mechanism.
- `usage.unsupported`: Claudine, error. Detail: `operation`, `provider`.
- `composition.provider_tail_mismatch`: Claudine dry run, error. Detail: `provider`, `switch`, `reason`. A switch before `--` that the chosen provider cannot take.
- `composition.inline_interactive_unsupported`: Claudine dry run, error. Detail: `provider`, `source`. The provider cannot run an interactive inline session.

#### agent/malformed (proposed)

Word: existing word.

- `provider.stream_error`: Claudine real run, error. Detail: `provider`, `raw`. The agent's event stream cannot be parsed (repeatedly). `raw` is detail.

#### agent/not-authorized/forbidden (proposed)

Word: new kind under an existing subtype.

- `auth.permission`: Claudine real run, error. Detail: `provider`, `action`. Credentials are accepted but the account may not do `action`; the fix is account or plan permissions, not a key.

#### agent/out-of-credit (proposed)

Word: new subtype (a kind name, like `plan-capped`).

- `cap.billing`: Claudine real run, error. Detail: `provider`, `reason`. Billing or credit exhaustion. Not `plan-capped`: waiting does not clear it.

### Session (`session`)

#### session/runaway/exit-pattern (proposed)

Word: new kind under an existing subtype.

- `runaway.exit_expression`: Claudine real run, error. Detail: `pattern`, `line`. An author-declared `exit_expressions` pattern matched the agent's output. The registry's `expression` detail is the pattern.

#### session/interrupted (proposed)

Word: **vocabulary extension**: `interrupted`, stopped by a person or a signal.

- `provider.interrupted`: Claudine real run, error. Detail: `signal`. Ctrl-C or another signal. Alternative: no leaf, only the `cancelled` lifecycle event.

#### session/incomplete (proposed)

Word: **vocabulary extension**: `incomplete`, ended before its work finished.

- `provider.incomplete_subagents`: Claudine real run, error. Detail: `provider`, `incomplete_count`.

#### session/context/low (proposed)

Word: new subtype with the kinds `system/storage` uses (`low`, later `full`).

- `provider.context_pressure`: Claudine real run, warning. Detail: `provider`.

#### session/conflict (proposed)

Word: **vocabulary extension**: `conflict`.

- `composition.interactive_timeout_conflict`: Claudine dry run, error. Detail: `source`, `flag`. Interactive mode with a timeout. Where the timeout came from (flag, frontmatter, environment) is detail, so this is not a command-line leaf.

### Agent output (new type `output`)

#### output/missing (proposed)

Word: existing word.

- `document.missing_frontmatter`: Claudine real run, error. Detail: `doc`, `property`. The agent's document lacks a required frontmatter property.

#### output/invalid-value (proposed)

Word: existing word.

- `document.invalid_frontmatter`: Claudine real run, error. Detail: `doc`, `property`, `problems`.
- `composition.completion_schema`: Claudine, error. Detail: `source_path`, `properties`. The same mistake checked against a completion schema; collapses onto this leaf.

#### output/empty (proposed)

Word: existing word.

- `document.empty`: Claudine real run, error. Detail: `doc`.

#### output/unchanged (proposed)

Word: **vocabulary extension**: `unchanged`.

No code today; a target for the catch-alls.

### Repository changes (new type `changes`)

#### changes/unexpected (proposed)

Word: **vocabulary extension**: `unexpected`, present but should not be; the opposite of `missing`.

- `vcs.unexpected_dirty_files`: Claudine real run, error. Detail: `scope`, `files`. `what: files`.
- `vcs.unexpected_commits`: Claudine real run, error. Detail: `commits`. `what: commits`. Files and commits are handled alike (reject or revert the run), so they share the leaf.

#### changes/missing (proposed)

Word: existing word.

- `vcs.missing_dirty_files`: Claudine real run, error. Detail: `scope`. The run was expected to change files and did not.

### Composed body (new type `body`, the pair of `frontmatter`)

#### body/empty (proposed)

Word: existing word.

- `dm.compose.empty_body`: md, not stated. Detail: `reason` (all blocks excluded, no body). Claudine renders it as `ComposedBodyEmpty`.

### Headings (new type `heading`)

#### heading/invalid-value (proposed)

Word: existing word.

- `dm.normalization.level_overflow`: md, not stated. Detail: `heading`, `level`. Re-leveling would push a heading past H6.
- `dm.transclusion.heading_overflow`: md, not stated. Detail: `heading`, `level`, `directive`, `consequence: bold text`. The same mistake met through a transclusion; collapses onto this leaf.

#### heading/conflict (proposed)

Word: **vocabulary extension**: `conflict`.

- `dm.links.duplicate_heading`: DMLS, not stated. Detail: `heading`, `slug`, `other`. DMLS: two headings with one slug, so one anchor is unreachable.

### Fenced code (new type `code-block`)

#### code-block/unknown (proposed)

Word: existing word.

- `dm.fence.unknown_language`: DMLS, not stated. Detail: `language`, `suggestion`. DMLS: no grammar recognizes the info string.

### Loading data (new type `data`, for `load_data`)

#### data/unsupported-format (proposed)

Word: the tree's `image` word; `data/unsupported` if `unsupported` is adopted.

- `dm.data.unsupported_format`: md, not stated. Detail: `path`, `format`.

#### data/malformed (proposed)

Word: existing word.

- `dm.data.malformed`: md, not stated. Detail: `path`, `format`, `line`, `message`.

#### data/invalid-type (proposed)

Word: existing word.

- `dm.data.contract_mismatch`: md, not stated. Detail: `path`, `as`, `problems`. Parsed data does not satisfy `as`.

#### data/invalid-option (proposed)

Word: the tree's `invalid-option`.

- `dm.data.invalid_options`: md, not stated. Detail: `option`, `value`. Delimiter and tabular options.
- `dm.data.not_a_container`: md, DMLS, error. Detail: `option: as`, `value`. `as` names no list or mapping type.

#### data/ambiguous (proposed)

Word: **vocabulary extension**: `ambiguous`.

- `dm.data.row_shape_conflict`: md, not stated. Detail: `as`, `candidates`. `as` cannot pick one CSV/TSV row shape.

#### data/not-allowed (proposed)

Word: **vocabulary extension**: `not-allowed`.

- `dm.data.this_import_rejected`: md, not stated. Detail: `option: as`, `type`. `as` names `Name@this`.

### Style settings (new type `style`)

#### style/unknown (proposed)

Word: existing word.

- `dm.style.unknown_key`: md, DMLS, not stated. Detail: `key`, `suggestion`, `file`.

#### style/deprecated (proposed)

Word: existing word.

- `dm.style.deprecated`: md, not stated. Detail: `key`, `replacement`.
- `dm.style.deprecated_key`: DMLS, not stated. Detail: `key`, `replacement`. DMLS's name for it.

#### style/invalid-value (proposed)

Word: existing word.

- `dm.style.invalid_value`: md, not stated. Detail: `key`, `value`, `expected`.
- `dm.style.invalid_setter`: md, not stated. Detail: `key`, `value`, `via: setter`. A `style.*` setter on the command line; the route is detail.

#### style/conflict (proposed)

Word: **vocabulary extension**: `conflict`.

- `dm.style.conflict`: md, not stated. Detail: `keys`. Two spellings of one field.

#### style/empty (proposed)

Word: existing word.

- `dm.style.empty_file`: md, not stated. Detail: `file`.

#### style/invalid-type (proposed)

Word: existing word.

- `dm.style.invalid_root`: md, not stated. Detail: `file`, `actual`. The style file is not a mapping.

### Configuration (new type `config`)

#### config/invalid-value (proposed)

Word: existing word.

- `config.invalid`: Claudine, error. Detail: `field`, `message`.
- `config.mcp_invalid`: Claudine, error. Detail: `server`, `message`. Which server is detail.

#### config/malformed (proposed)

Word: existing word.

No code today; a target for the catch-alls.

#### config/missing-file (proposed)

Word: existing word.

No code today; a target for the catch-alls.

#### config/malformed-path (proposed)

Word: existing word.

No code today; a target for the catch-alls.

### Command line (new type `command`, for problems with the command itself, not values it supplies)

#### command/invalid-value (proposed)

Word: existing word.

- `usage.invalid_argument`: Claudine, error. Detail: `argument`, `expected`.
- `composition.invalid_arguments`: Claudine dry run, error. Dry run. The registry declares no detail; it should carry `argument` and `expected` like `usage.invalid_argument`.
- `dm.output.fractional_width`: md, warning. Detail: `option: width`, `value`, `consequence: rounded`.

#### command/invalid-type (proposed)

Word: existing word.

- `composition.inline_sequence_mismatch`: Claudine dry run, error. Detail: `source_path`. `inline-compose` on a sequence document: the document is the wrong kind for the command.

#### command/malformed (proposed)

Word: existing word.

No code today; a target for the catch-alls.

### The machine (`system`)

#### system/file/not-readable (proposed)

Word: new subtype `file` beside `storage`, `cpu`, `network`.

- `io.read_failed`: Claudine, error. Detail: `path`.
- `dm.input.read_failure`: md, not stated. Detail: `path`. `md` cannot read the document it was given.

#### system/file/not-writable (proposed)

Word: **vocabulary extension**: `not-writable`, the pair of `not-readable`.

- `io.write_failed`: Claudine, error. Detail: `path`.
- `dm.config.not_saved`: md, not stated. Detail: `path`, `approval`. An approval could not be saved to configuration.
- `dm.remote_cache.io_failure`: md, not stated. Detail: `path`, `operation`. The remote-content cache failed; the fetch still happened. Arguably a notice.

#### system/program/launch-failed (proposed)

Word: new subtype `program`, reusing the agent's `launch-failed`.

- `dm.output.open_failed`: md, not stated. Detail: `artifact`, `program`. `md` could not open its output (a browser or viewer).

### Host integrations (new type `integration`, for whoever registers a host)

#### integration/ambiguous (proposed)

Word: **vocabulary extension**: `ambiguous`.

- `dm.host.ambiguous`: md, not stated. Detail: `hosts`, `document`. Two registered hosts identify the same document.

#### integration/conflict (proposed)

Word: **vocabulary extension**: `conflict`.

- `dm.host.trigger_conflict`: md, not stated. Detail: `host`, `triggers`.

#### integration/always-true (proposed)

Word: existing word.

- `dm.host.identify_too_broad`: md, warning. Detail: `host`, `trigger`. An identifying trigger that holds on Darkmatter-owned keys alone, so it is true for almost any document.

#### integration/malformed (proposed)

Word: existing word.

No code today; a target for the catch-alls.

#### integration/missing-file (proposed)

Word: existing word.

No code today; a target for the catch-alls.

#### integration/not-approved (proposed)

Word: existing word.

No code today; a target for the catch-alls.

### Codes added after the snapshot

Not among the 221 and not counted below; listed so the next pass does not
miss them.

- `composition.unknown_current_member` (post-snapshot): Claudine, error. A `current.*` read naming no member (for example `current.claudine_pidd`). Proposed leaf `expression/unknown`. Detail: `path`, `what: current member`.
- `dm.expression.unknown_current_member` (post-snapshot): Darkmatter's counterpart, named in Claudine's tests and comments but not in the snapshot's Darkmatter source. Same proposed leaf. Detail: `path`.

## Catch-alls

Codes that hide several mistakes. None of them gets a leaf; each must be
split into the leaves listed before migration.

- `dm.compose.failure`: md, not stated. Splits into: Every composition failure no narrower code classifies. Each producer that reaches it must name its leaf; the fallback becomes `internal/bug` (a missing code is a defect), never an author-facing leaf.
- `dm.compose.warning`: md, not stated. Splits into: A warning whose producer declares no code. Same treatment: each producer gets a leaf, and the fallback is `internal/bug`.
- `composition.failed`: Claudine, error. Detail today: `source_path`. Splits into: Claudine's catch-all. Known members: gallery case 12 (`sequence/missing-name`, or `sequence/missing` with `key: name`), an inline baseline that cannot be stamped, a failed inline prompt directive. Everything else must be enumerated before migration.
- `dm.reference.failure`: md, not stated. Splits into: Any unresolved file reference: `transclude/missing-file`, `transclude/malformed-path`, `transclude/malformed-url`, `transclude/not-readable`, `link/missing-file`, `image/missing-file`, `sequence/missing-file`, `schema/missing-file`, with the directive or property as detail.
- `composition.invalid_file_reference`: Claudine, error. Detail today: `reference`, `kind`, `base_dir`, `suggestions`, `fallback_dir`, `source_path`, `property`, `event`, `repository_root`, `candidates`, `failure`, `effective_kind`. Splits into: One code for every Claudine file reference (proxy, expressions, schemas, transclusion). Its `failure` already names the leaf: `invalid_syntax` → `*/malformed-path`, `no_match` → `*/missing-file`, `permission_io` → `*/not-readable`, `unsupported_remote` → `*/malformed-url` or `*/not-allowed`, `missing_context` → `internal/bug` or a notice. The type comes from `kind`/`property`: `transclude`, `schema`, `sequence`, `parameters`.
- `dm.transclusion.failure`: md, not stated. Splits into: Any non-content transclusion failure: `transclude/cycle`, `transclude/not-readable`, `transclude/malformed-path`, `transclude/malformed-url`, `transclude/not-approved`.
- `dm.shell.failure`: md, not stated. Splits into: Failed, timed out, or refused: `shell/failed`, `shell/timed-out`, `shell/not-approved/rejected`, `shell/not-approved/non-interactive`.
- `composition.shell_approval`: Claudine dry run, error. Detail today: `command`, `source_path`, `line`, `property`, `reason`. Splits into: Its `reason` already separates the leaves: declined or blacklisted → `shell/not-approved/rejected`; no handler or dry run → `shell/not-approved/non-interactive`.
- `dm.lifecycle.failure`: md, not stated. Splits into: Any lifecycle event failure: `lifecycle/unknown`, `lifecycle/invalid-type`, `lifecycle/failed`, and the `expression/*` leaves for a broken `when:`.
- `composition.lifecycle_invalid`: Claudine, error. Detail today: `property`, `message`. Splits into: About 27 Rust variants under one code. Unknown verb or effect → `lifecycle/unknown`; invalid shape, a `with:`/`set` that is not a mapping, an invalid short or long form → `lifecycle/invalid-type`; a bad `timeout`/`step_timeout`/`timeout_warn` → proposed `lifecycle/invalid-value`; wrong arity or invalid args → `expression/invalid-arguments/*`; a broken `when:` → `expression/malformed`; `err` outside an error event → `expression/not-allowed`; a nested span in a literal → `interpolate/not-allowed`; a renamed event or removed grammar → `lifecycle/removed` (with the proposed `removed` word); action placement, order, or several lifecycle actions → `lifecycle/not-allowed` or `lifecycle/conflict`.
- `composition.schema_validation`: Claudine, error. Detail today: `source_path`, `problems`, `pointer_paths`. Splits into: A `problems` list under one code; probably gallery case 11's real-run message. Each problem becomes its own `parameters/*` event (`missing`, `invalid-type`, `invalid-value`, `unknown`); an unresolved file reference becomes `parameters/missing-file`.
- `dm.schema.invalid_file_reference`: md, DMLS, not stated. Detail today: `property`, `value`, `failure`. Splits into: A `file(...)` value that does not parse, resolve, or match: `parameters/malformed-path`, `parameters/missing-file`, `parameters/invalid-value`.
- `dm.schema.prepare`: md, DMLS, not stated. Splits into: A schema that could not be resolved, merged, or compiled: `schema/missing-file`, `schema/malformed-path`, `schema/not-readable`, `schema/malformed`, `schema/cycle`, `schema/unknown`.
- `composition.schema_load`: Claudine, error. Detail today: `source_path`, `message`. Splits into: Claudine's name for the same load failure, with a free-text `message`; the same split.
- `dm.schema.baseline`: md, not stated. Splits into: `md schema validate`'s baseline load: the same split as `dm.schema.prepare` (a baseline holding a template slot already keeps the `schema/not-allowed` code).
- `dm.schema.invalid_type_definition`: DMLS, not stated. Splits into: DMLS: unknown name → `schema/unknown`; cycle → `schema/cycle`; conflict → proposed `schema/conflict`; bad composition target → `schema/invalid-type`.
- `dm.schema.slot_failed`: md, not stated. Splits into: A template slot's expression failed with no narrower code: the `expression/*` leaf of the underlying failure, or `internal/bug`.
- `composition.schema_slot_failed`: Claudine, error. Detail today: `source_path`, `slot_code`, `message`. Splits into: A wrapper carrying `slot_code`: it should raise the leaf of that code instead.
- `dm.expression.evaluation_failure`: md, not stated. Splits into: A lenient evaluation failure: what an author did to cause it is not established. Known candidates: `expression/invalid-type`, `expression/invalid-arguments/*`, `interpolate/undefined-value`. Enumerate its sites before migration.
- `dm.expression.incompatible_call`: md, DMLS, error. Splits into: Wrong argument type, wrong count, or an ambiguous overload: `expression/invalid-arguments/invalid-type`, `…/missing`, `…/too-many`, and a proposed `…/ambiguous`.
- `dm.expression.invalid_callback`: md, DMLS, not stated. Splits into: A callback that does not parse → `expression/malformed`; one that binds a protected name → `expression/not-allowed`.
- `dm.collection.malformed`: md, not stated. Splits into: Invalid region, header, or options of `::map`/`::filter`: `directive/malformed`, `directive/unclosed`, `directive/unknown-option`, `directive/invalid-option`.
- `dm.collection.callback_failed`: md, not stated. Splits into: A wrapper with a typed cause: raise the cause's leaf (`expression/*`), with the collection directive as detail.
- `dm.directive.parse_failure`: md, not stated. Splits into: `md`'s one directive code: `directive/malformed`, `directive/unclosed` (gallery case 6, which DMLS already separates), `directive/unopened`.
- `dm.file_links.invalid_glob`: md, not stated. Splits into: A glob that is invalid → `directive/invalid-option`; one that leaves the file tree or cannot be rooted → `directive/not-allowed`.
- `dm.normalization.validation_failed`: md, not stated. Splits into: A list of heading-structure rule violations: each rule becomes a `heading/*` event; the rules are not enumerated in this pass.
- `composition.default_values_invalid`: Claudine dry run, error. Detail today: `source_path`, `property`, `key`. Splits into: `default-values:` that is not a mapping → `sequence/invalid-type`; a reserved key (`seq`, `group`, `loop`, `index`, `template`) → `sequence/not-allowed`.
- `composition.body_unchanged`: Claudine, error. Detail today: `source_path`, `reason`. Splits into: Its `reason` already splits it: `empty` → `output/empty`, `unchanged` → `output/unchanged`.
- `cap.plan_limit`: Claudine real run, error. Detail today: `provider`, `reset_at`, `retry_after_ms`, `limit_kind`, `scope`. Splits into: The flagship example: `limit_kind` already names the kind, so it splits into `agent/plan-capped/5-hour` and `agent/plan-capped/weekly`. A cap whose window the provider does not name has no leaf (see Rule strain).
- `auth.invalid`: Claudine real run, error. Detail today: `provider`, `reason`. Splits into: `reason` must separate `agent/not-authorized/invalid-key`, `…/missing-key`, `…/logged-out`; today it is passed through from the provider.
- `io.permission_denied`: Claudine, error. Detail today: `path`. Splits into: `system/file/not-readable` or `system/file/not-writable` by the operation; permission is the `reason`.
- `io.network`: Claudine, error. Detail today: `url`, `message`. Splits into: `system/network/unreachable`, `system/network/error-response`, or `system/network/slow` by cause; `message` is free text today.
- `dm.setter.invalid`: md, not stated. Detail today: `argument`, `path`, `reason`. Splits into: A `name=value` that could not be applied, with free-text `reason`: a value the schema refuses → `parameters/*` with `via: setter`; a setter that does not parse → `command/malformed`; a path into a scalar → `parameters/invalid-type`.
- `dm.config.invalid`: md, not stated. Splits into: A configuration file that cannot be loaded or has an invalid setting: `config/malformed`, `config/invalid-value`, `system/file/not-readable`; a shell policy file → `shell/allowlist/malformed`.
- `dm.config.reference`: md, not stated. Splits into: A `permissions` file reference that is malformed, remote, or names a missing or invalid target: `config/malformed-path`, `config/missing-file`, `shell/allowlist/missing-file`, `shell/allowlist/malformed`.
- `dm.host.registration`: md, not stated. Splits into: A `register` entry that failed to load (missing or invalid manifest, refused artifact, host mismatch) or two manifests for one host: `integration/missing-file`, `integration/malformed`, `integration/conflict`, `integration/not-approved`.

## Not events

### Strings that are not codes

Not among the 221 codes; listed for completeness.

- `dm.collection.untyped` (not a code): a policy selector prefix matching both `untyped_*_source` codes; under the tree it becomes a prefix over `map/untyped-source` and `filter/untyped-source`, which the tree cannot express (see Rule strain).
- `dm.expression.rewrite_concatenation` (not a code): a DMLS code-action discriminator.
- `dm.test.first` (not a code): a test fixture in non-test code.
- `dm.test.warned` (not a code): a test fixture in non-test code.

### Notices (an `info` level, outside the problem tree)

- `dm.check.not_checked`: md, info. A check that could not run. Belongs to the report as a coverage note.
- `dm.config.migration`: md, not stated. A temporary conversion notice; leaves the catalog when the migration ends.
- `dm.config.missing`: md, not stated. No user configuration; defaults apply.
- `dm.config.created`: md, not stated. A default configuration was written.
- `dm.host.foreign_document`: md, info. `md compose` on a document a host owns.
- `config.provider_default_unreadable`: Claudine, info. Already `info` in the registry.
- `dm.glob.skipped_symlink`: md, warning. A symlink outside the file tree left out of `find_files()` or `::file-links`. It explains an omission; nothing in the document is wrong. If the author wants it as a problem, it is `directive/not-allowed`.
- `dm.context.build_failure`: DMLS, not stated. DMLS: the document has no file-resolution context (an unsaved buffer, no workspace), so no reference in it is resolved. An editor-state notice, once per document.
- `composition.cancelled`: Claudine, warning. A group leg cancelled because another leg failed. It is what the `cancelled` lifecycle event reports, not a mistake.

### Command results (leave the catalog: an exit status, not an event)

- `dm.hash.changed`: md, error. `md hash` comparing and finding a difference is its answer.
- `dm.hash.no_stored_hash`: md, error. As above: nothing stored to compare with.

### Not author-facing (internal)

- `dm.schema.slot_pending`: md, not stated. The schema holds template slots not resolved for this run: a pipeline state. If it reaches an author it is `internal/bug`.
- `dm.schema.slot_canceled`: md, not stated. A newer editor request superseded the resolution. Leaves the catalog (DMLS bookkeeping).
- `dm.expression.incomplete_analysis`: md, not stated. A host function's analysis metadata is incomplete: a defect of the host integration, `internal/bug` for the document author (or `integration/*` for whoever registered the host).

## Rule strain

Places where the rules or the vocabulary did not fit cleanly, most important
first. Each ends with a recommendation.

### 1. The vocabulary is not closed against the tree itself

Rule 4 says every mistake word comes from the closed list, but the tree uses
more than 30 words that are not on it: `unknown-function`, `invalid-arguments`,
`too-many`, `unclosed`, `unknown-option`, `invalid-option`, `untyped-source`,
`not-iterable`, `missing-anchor`, `unsupported-format`, `never-ends`,
`never-runs`, `rejected`, `non-interactive`, `allowlist`, `failed`,
`plan-capped`, `rate-limited`, `launch-failed`, `exited`, `runaway`,
`repeating`, `too-much-output`, `missing-name`, `wall-clock`, `silence`, and
the `system` kinds (`low`, `full`, `high`, `critical`, `unstable`,
`unreachable`, `slow`, `error-response`). They are three different things:

- **mistake words** used, or usable, under several types: `failed`,
  `unclosed`, `invalid-option`, `unknown-option`, `not-iterable`, `runaway`;
- **thing words** that name a sub-area: `allowlist`, `storage`, `cpu`,
  `network`, `invalid-arguments`;
- **kind words** that only make sense under one parent: `5-hour`, `weekly`,
  `wall-clock`, `silence`, `repeating`.

**Recommendation:** close only the mistake words. Promote `failed`,
`unclosed`, `invalid-option`, and `runaway` to the vocabulary; let thing
words appear only as a middle segment (as `shell/allowlist/…` does) and kind
words only as a third segment. Then rule 4 can be checked mechanically: the
last segment of a two-segment path, and the middle segment of a three-segment
path whose parent is not a thing word, must be on the list.

### 2. `unknown` and its compounds

The vocabulary defines `unknown` as "a name that is not recognized
(function, key, option)", yet the tree has `expression/unknown-function`,
`directive/unknown`, and `directive/unknown-option` side by side. That is one
mistake spelled three ways, and the inventory adds two more unknown names
(`ctx.*`, `current.*`) that fit none of them.

**Recommendation:** `expression/unknown` with `what` in the detail
(function, ctx property, current member). Keep `directive/unknown` for the
directive name, and adopt `unknown-option` and `invalid-option` as vocabulary
words, since `directive`, `transclude`, `data`, and `sequence` all need them.

### 3. Some types split by location after all

Rule 3 says location is detail, but two pairs of types are split only by
where the code ran:

- `interpolate/undefined-value` and `condition/undefined-value`: one code
  (`dm.expression.undeclared_property`, and `undeclared_member`) is raised for
  both. Here the split is justified, because the consequence differs (empty
  text versus false), which is what rule 3 calls a different kind. It does
  mean the raising site, not the code, must choose the leaf.
- `map/*` and `filter/*`: every leaf is duplicated, the directive is the only
  difference, and `dm.collection.invalid_source` and `pattern_mismatch` serve
  both. Nothing an author does differs between them. The inventory's
  `dm.collection.untyped` prefix cannot even be written against two types.

**Recommendation:** keep `interpolate`/`condition` and say in rule 3 that a
different consequence makes a different kind. Merge `map` and `filter` into
one `collection` type with `directive` in the detail.

### 4. "Not here" is a mistake, not a location

Fourteen placed codes, and parts of several catch-alls, say "this is valid, but not in this position": `err` outside
an error event, a template slot in a baseline or kind, a forbidden function
in a template, `Name@this` in `as`, `::file-links` with no source file, a
task option on the wrong executable, a reserved `default-values` key. The
position is detail, but the mistake (being in the wrong position) is not
expressed by any vocabulary word; `invalid-value` reads wrong for a function
call, and `unknown` is false.

**Recommendation:** add `not-allowed` to the vocabulary: "valid in general
but refused in this position; the position is detail".

### 5. Other missing words

Proposed vocabulary extensions, each needed by codes that exist today:

| word | meaning | used by |
|---|---|---|
| `not-allowed` | valid, but refused in this position | `schema`, `expression`, `interpolate`, `directive`, `sequence`, `data`, `lifecycle` |
| `conflict` | two declarations of one thing; one wins or neither does | `transclude`, `sequence`, `session`, `heading`, `style`, `integration`, `schema`, `lifecycle` |
| `ambiguous` | several candidates fit and none was chosen | `parameters`, `data`, `integration`, `expression/invalid-arguments` |
| `removed` | accepted once, now refused; the pair of `deprecated` | `parameters`, `lifecycle` |
| `unsupported` | a valid request this tool or format cannot honor | `agent`; replaces `image/unsupported-format` |
| `failed` | an action ran and did not succeed | `shell` (already), `lifecycle` |
| `runaway` | work that grew past a guard | `session` (already), `expression` |
| `unexpected` | present but should not be; the opposite of `missing` | `changes` |
| `unchanged` | an output that should have changed did not | `output` |
| `not-writable` | the pair of `not-readable` | `system/file` |
| `interrupted` | stopped by a person or a signal | `session` |
| `incomplete` | ended before its work finished | `session` |
| `unopened` | an end marker with nothing open; the pair of `unclosed` | `directive` |
| `not-ready` | exists, but not yet where it is needed (weakest; could be `undefined-value` with a reason) | `transclude` |

### 6. Only leaves are raised, but some inputs cannot pick a leaf

Rule 2 forbids raising an inner node, yet `cap.plan_limit` can arrive with a
window the provider does not name, and `auth.invalid` passes the provider's
reason through, which may not say whether the key is invalid, missing, or
logged out. Neither has a leaf to land on. No provider reports a daily
window, so `plan-capped/daily` has no source at all.

**Recommendation:** give every subtype with kinds an explicit fallback kind
(`plan-capped/other`, `not-authorized/other`) rather than relaxing rule 2,
and drop `plan-capped/daily` until a provider reports one.

### 7. Approval kinds differ by type

`shell/not-approved` has kinds (`rejected`, `non-interactive`), while
`transclude/not-approved` and the proposed `schema/not-approved` are leaves.
The same two situations (someone said no; no one could be asked) occur for
all three. A handler that wants "any non-interactive refusal" cannot write it.

**Recommendation:** either give every `not-approved` the same two kinds, or
none, with `decision` as detail. The first is better for the gallery's
headless runs.

### 8. Who must act is not a location

The agent's output failing a schema (`document.invalid_frontmatter`,
`composition.completion_schema`) is the same shape as `parameters/invalid-value`,
but the author handles it differently: retry or re-prompt the agent rather
than fix a value. Rule 3's list of locations (directive, body or frontmatter,
route) could be read to fold it into `parameters` with `via: agent`.

**Recommendation:** state in rule 3 that the actor who must fix it (author,
caller, agent, machine) is never a location; that is what justifies the new
`output` and `changes` types.

### 9. "Possibly" is not a kind

DMLS and the call checker warn about mistakes that *may* happen
(`dm.expression.uncertain_call`, `dm.transclusion.nullable_target`). A
`maybe-invalid-type` leaf would double the tree.

**Recommendation:** a `certain: false` detail on the same leaf, with
severity `warning`.

### 10. Same mistake, different severity per surface

`dm.schema.type_mismatch` fails `md`, while `composition.optional_dropped`
warns and drops the value in Claudine; both map to `parameters/invalid-type`.
The tree handles this correctly by not encoding severity, but the event must
then carry the consequence (`dropped`, `failed`) so a `when:` can tell them
apart.

**Recommendation:** a `consequence` detail on every leaf where a tool
recovers (dropped, replaced, empty text, bold text, skipped).

### 11. Small leaves that repeat a word with a thing attached

`sequence/missing-name` is `missing` plus the thing that is missing, which
rule 4 says is detail; `sequence/malformed` has no code because a sequence
file's YAML is frontmatter and is already `frontmatter/malformed`.

**Recommendation:** `sequence/missing` with `key` in the detail (covering a
missing name, a missing executable, and no `sequence:` at all), and drop
`sequence/malformed`.

### 12. `system` is described as new detections, but codes exist today

The tree says `system` belongs to a later slice, but `io.read_failed`,
`io.write_failed`, `io.permission_denied`, `io.network`, `dm.input.read_failure`,
and `dm.output.open_failed` are environment failures raised today, with no
other home.

**Recommendation:** add `system/file` and `system/program` now, and leave
`cpu` and `storage` for the later slice.

## Counts

Computed by the script that wrote this page, which also checks that each of
the 221 codes is placed exactly once across Mapping, Codes with no leaf,
Catch-alls, and Not events.

| Measure | Count |
|---|---|
| leaves in the author's tree | 80 |
| leaves with at least one current code placed | 40 |
| leaves with no code placed (new detection, or reached only via a catch-all or another leaf's code) | 40 |
| codes mapped onto existing leaves | 73 |
| codes needing a new leaf | 98 |
| proposed leaves | 85 |
| proposed new types | 10 (`body`, `changes`, `code-block`, `command`, `config`, `data`, `heading`, `integration`, `output`, `style`) |
| catch-alls | 36 |
| not events (notices, command results, internal) | 14 |
| total codes placed | 221 of 221 |
| post-snapshot codes listed, not counted | 2 |
