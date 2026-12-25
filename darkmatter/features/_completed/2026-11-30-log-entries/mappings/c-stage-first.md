# Variant C: stage first

## Premise

- **A type is a stage on the author's timeline, and it says who must act.**
  The stages, in order: `setup` (the command line, configuration, and
  machine, before any document is read), `document` (what the author wrote in
  the document itself), `schema` (the schema the document declares), `files`
  (things the document points at), `inputs` (values handed to the document),
  `approval` (a side effect waiting on permission), `sequence` (how steps
  are arranged), `provider` (the agent CLI and its account), and `run` (the
  work once started: guards, shell commands, and what the agent produced).
  `internal` sits off the timeline: nobody but the tool's maintainers can act.
  A handler catches a whole stage with one `err.type` test.
- **A subtype is specific enough to stand alone in a log line**
  (`files/missing-transclusion`, not `files/missing`). It gets its own name
  only when the author would fix or handle it differently; otherwise the
  difference is detail (which directive, which option, which surface).
- **Subtype names carry shared suffixes and prefixes on purpose**, so a
  cross-stage question is one string test: every syntax subtype ends in
  `syntax`, every missing-file subtype starts with `missing-` under `files`,
  every unknown name starts with `undefined-` under `document`, every guard
  stop starts with `stopped-` under `run`, every account cap ends in `-limit`
  under `provider`, and every output check starts with `result-` under `run`.
- **Tie-break when a code fits two types:** the type of the person who must
  change something wins (a missing step file is a `files` problem: the path or
  the file is wrong, not the sequence's shape). If the same person owns both,
  the **narrower, cross-cutting** type wins: `approval` over everything,
  then `files` over `document` and `sequence`, then `inputs` over `document`.
- **The same mistake gets one classification on every surface** (`md`,
  DMLS, Claudine's dry run, Claudine's run); severity and origin differ in
  their own fields.

Legend for the code lists: **md** is the Darkmatter library and `md` CLI
(these codes also reach DMLS and Claudine wherever they compose); **DMLS** is
DMLS-only; **CL dry** is a Claudine code its dry run reports (and its run
too); **CL run** is a Claudine code only a real run reports. Severity `—`
means it varies or was not established. Flags: **dup** (another code reports
the same mistake), **info**, **not author-facing**, **?** (placement or
meaning unconfirmed).

## Mapping

### setup

"I haven't got to my document yet." The command I typed, my configuration
files, my editor workspace, or a registered host (an integration such as
Claudine) is wrong. I fix the command line or a config file, not the
document.

#### setup/invalid-arguments

The command line has an argument the command does not accept or cannot parse.

- `composition.invalid_arguments` — CL dry, error, dup
- `usage.invalid_argument` — CL run, error

#### setup/unsupported-command

The command or option combination is not supported on this platform or in
this mode.

- `usage.unsupported` — CL run, error

#### setup/wrong-command-for-document

The command does not match the kind of document given (for example,
`claudine compose` on a sequence document).

- `composition.inline_sequence_mismatch` — CL dry, error

#### setup/unsupported-provider-argument

Arguments passed through to the agent CLI are not accepted by that provider.

- `composition.provider_tail_mismatch` — CL dry, error

#### setup/timeout-with-interactive

A timeout was asked for on an interactive session, which cannot have one.

- `composition.interactive_timeout_conflict` — CL dry, error

#### setup/fractional-width

An output width was given as a fraction; it was rounded.

- `dm.output.fractional_width` — md, warning

#### setup/invalid-config

A Claudine or Darkmatter configuration file does not parse or fails its
schema.

- `dm.config.invalid` — md, —, dup
- `config.invalid` — CL run, error

#### setup/invalid-mcp-server

An MCP server entry in the configuration is invalid.

- `config.mcp_invalid` — CL run, error

#### setup/unreadable-provider-default

The provider default in configuration could not be read; the built-in default
applies.

- `config.provider_default_unreadable` — CL run, info

#### setup/invalid-config-reference

The configuration names a file or path that does not resolve.

- `dm.config.reference` — md, —

#### setup/config-not-saved

A configuration change could not be written back.

- `dm.config.not_saved` — md, —

#### setup/no-file-resolution

The editor could not work out how to resolve file references for this
document (usually a broken workspace configuration), so none are checked.

- `dm.context.build_failure` — DMLS, —

#### setup/no-source-file

The document was given without a file on disk (for example on standard
input), and a directive needs one.

- `dm.file_links.missing_source` — md, —

#### setup/host-registration-failed

A host's registration manifest could not be used; analysis continues without
that host.

- `dm.host.registration` — md, —, ? (many causes)

#### setup/ambiguous-host

More than one registered host claims the document.

- `dm.host.ambiguous` — md, —

#### setup/host-trigger-conflict

Two hosts' identification rules conflict.

- `dm.host.trigger_conflict` — md, —

#### setup/host-identifies-too-much

A host's identification rule matches far more documents than intended.

- `dm.host.identify_too_broad` — md, warning

#### setup/host-only-value

A host value (for example a Claudine global) has no value because the host
is not the one composing this document.

- `dm.host.runtime_only` — md, —

#### setup/incomplete-host-metadata

A host function's description is incomplete, so calls to it cannot be fully
checked.

- `dm.expression.incomplete_analysis` — md, —, not author-facing

### document

"Something I wrote in this document can't be read or doesn't hang together."
It covers frontmatter syntax, interpolations and conditions, function calls,
directives, links and headings, `::map`/`::filter` blocks, and lifecycle
handlers. I fix it by editing the document.

#### document/frontmatter-syntax

The YAML between the `---` lines does not parse.

- `dm.frontmatter.yaml_parse` — md, —
- `composition.frontmatter_parse` — CL run, error, dup

#### document/reserved-key

The frontmatter sets a key the tool owns (a non-object `ctx`), which was
replaced.

- `dm.context.ctx_override` — md, —

#### document/undefined-value

An interpolation or condition uses a name that nothing defines: no
frontmatter key, schema property, namespace, or function.

- `dm.expression.undeclared_property` — md, warning

#### document/undefined-member

`a.b` where `a` is known but has no `b`.

- `dm.expression.undeclared_member` — md, warning

#### document/undefined-context-value

A `ctx.*` name that does not exist.

- `dm.expression.unknown_context_variable` — md, warning

#### document/value-unavailable-here

A value is used where it is never set (for example `err` outside an error
event).

- `dm.expression.unavailable_global` — DMLS, —

#### document/interpolation-syntax

An interpolation span does not parse. **Planned split:** a `when=` /
`when:` test that does not parse becomes `document/condition-syntax`; today
both share these codes.

- `dm.expression.parse_failure` — md, —
- `dm.expression.malformed` — DMLS, —, dup
- `composition.expression_invalid` — CL run, error, dup (free-text detail)

#### document/condition-syntax

A `when=` / `when:` test does not parse. No code of its own today (see
`document/interpolation-syntax`).

#### document/quoted-interpolation

An interpolation sits inside a quoted lifecycle string, where it is never
evaluated.

- `dm.expression.nested_span_in_literal` — DMLS, —

#### document/invalid-spread

`...x` where `x` is not an object or null.

- `dm.expression.invalid_spread_operand` — md, error

#### document/unknown-function

A call to a function that does not exist.

- `dm.expression.unknown_function` — md, —
- `composition.unknown_function` — CL run, error, dup

#### document/wrong-function-arguments

A function call has the wrong number or type of arguments.

- `dm.expression.incompatible_call` — md, error

#### document/argument-may-not-fit

An argument might not be the type the function needs.

- `dm.expression.uncertain_call` — md, warning

#### document/always-false-call

A call that can never be true (for example `file_exists` on a URL).

- `dm.expression.always_false_call` — md, warning

#### document/invalid-callback

A `::map` / `::filter` callback does not parse or rebinds a protected name.

- `dm.expression.invalid_callback` — md, —

#### document/collection-syntax

A `::map` / `::filter` block's header, options, or region is malformed.

- `dm.collection.malformed` — md, —

#### document/untyped-collection

The source of `::map` / `::filter` has no declared list type, so its items
cannot be checked.

- `dm.collection.untyped_map_source` — md, —
- `dm.collection.untyped_filter_source` — md, —

#### document/not-a-list

The source of `::map` / `::filter` is not something that can be iterated.

- `dm.collection.invalid_source` — md, —

#### document/collection-pattern-mismatch

A destructuring pattern does not fit the items.

- `dm.collection.pattern_mismatch` — md, —

#### document/invalid-sort-key

A sort key cannot be applied to the items.

- `dm.collection.invalid_sort_key` — md, —

#### document/data-type-not-a-list

The `as` type given to `load_data` is not a list or other container.

- `dm.data.not_a_container` — md, error

#### document/ambiguous-data-rows

The `as` type does not settle which row shape a CSV/TSV file has.

- `dm.data.row_shape_conflict` — md, —

#### document/data-type-local

The `as` type names a type local to this document (`Name@this`), which
`load_data` cannot use.

- `dm.data.this_import_rejected` — md, —

#### document/invalid-data-option

A `load_data` option (delimiter, tabular settings) is invalid.

- `dm.data.invalid_options` — md, —

#### document/directive-syntax

A `::` directive is malformed: unclosed, an end with no start, or a broken
disclosure. Which one is detail.

- `dm.directive.parse_failure` — md, —
- `dm.directive.unclosed_block` — DMLS, —, dup (`md` reports the same case
  as the code above)
- `dm.directive.unmatched_end` — DMLS, —
- `dm.directive.malformed_disclosure` — md, —

#### document/unknown-directive

A `::name` that is not a directive.

- `dm.directive.unknown` — DMLS, —

#### document/unknown-directive-option

A directive option key the directive does not recognize.

- `dm.directive.malformed_option` — DMLS, —

#### document/invalid-directive-option

A directive option has a value it cannot accept. The directive and option
are detail.

- `dm.directive.invalid_option_value` — DMLS, —
- `dm.toc_linking.invalid_level` — md, —
- `dm.toc_linking.invalid_cleanup` — md, —
- `dm.toc_linking.invalid_filter` — md, —
- `dm.file_links.invalid_depth` — md, —
- `dm.file_links.invalid_glob` — md, —
- `dm.file_links.not_a_directory` — md, —, ? (could be a `files` problem)

#### document/shell-suffix-syntax

A frontmatter `$( … )` has an invalid suffix.

- `dm.shell.invalid_suffix` — DMLS, —

#### document/transclusion-cycle

Files include each other in a loop.

- `dm.transclusion.cycle` — md, —

#### document/transclusion-target-may-be-null

A `::file` target is a value that may be null.

- `dm.transclusion.nullable_target` — DMLS, —

#### document/section-target-not-ready

A section is used as a target before the frontmatter command that fills it
has run.

- `dm.transclusion.pending_section_target` — md, —

#### document/heading-too-deep

After including or nesting, a heading went past H6 and became bold text.

- `dm.transclusion.heading_overflow` — md, —
- `dm.normalization.level_overflow` — md, —, dup

#### document/heading-structure

A heading structure rule was broken.

- `dm.normalization.validation_failed` — md, —, ? (may cover several rules)

#### document/missing-anchor

A link points at a heading that does not exist.

- `dm.links.missing_anchor` — md, —

#### document/duplicate-anchor

Two headings produce the same link anchor.

- `dm.links.duplicate_heading` — md, —

#### document/link-title-syntax

A structured `key=value` link title does not parse.

- `dm.link.malformed_structured_title` — md, —

#### document/legacy-link-title

A link title uses an old form; it was read as plain text.

- `dm.link.legacy_structured_title` — md, —

#### document/unknown-code-language

A fenced code block names a language nothing recognizes.

- `dm.fence.unknown_language` — DMLS, —, ?

#### document/empty-after-composing

Every part of the body was excluded (each `::block` false, or no body), so
nothing is left.

- `dm.compose.empty_body` — md, —

#### document/lifecycle-event-not-available

A lifecycle event that only a host provides is used where that host does not
apply.

- `dm.lifecycle.unknown_host` — DMLS, —

#### document/invalid-lifecycle-handler

A lifecycle handler (`failure:`, `success:`, …) is malformed.

- `composition.lifecycle_invalid` — CL run, error, ? (free-text detail; may
  be a catch-all)

### schema

"The schema is wrong, not my values." The `$schema` the document declares,
a schema file, a type library, a trigger, or a template type is itself
broken. Whoever owns the schema fixes it; changing the document's values
will not help.

#### schema/syntax

The schema does not parse, or its `$schema` value is not a valid shape.

- `composition.schema_parse` — CL run, error
- `dm.schema.invalid_schema_shape` — md, —

#### schema/invalid-type

A type definition is wrong: unknown name, conflict, cycle, or bad
composition target.

- `dm.schema.invalid_type_definition` — md, —, ? (may need splitting)

#### schema/invalid-schema-file

A standalone schema document's envelope is malformed.

- `dm.schema.document_malformed` — md, —

#### schema/missing-envelope

A schema file lacks its declaring envelope (advisory).

- `dm.schema.missing_simplified_envelope` — md, —

#### schema/invalid-suggestion

A `suggest(...)` candidate does not satisfy its own property's type or
constraints.

- `dm.schema.invalid_suggestion` — DMLS, —

#### schema/kind-rule-failed

A schema file fails a rule of its kind beyond its definition (for example a
trigger file's pattern).

- `dm.schema.kind_check` — md, —

#### schema/invalid-trigger

A schema trigger is invalid and was skipped.

- `dm.schema.invalid_trigger` — md, warning

#### schema/invalid-callable-catalog

A function or mutation catalog file is invalid.

- `dm.schema.callable_catalog` — md, —

#### schema/unreadable-baseline

The baseline schema given to `md schema validate` could not be loaded.

- `dm.schema.baseline` — md, —

#### schema/template-syntax

A template type's placeholder does not parse.

- `dm.schema.slot_syntax` — md, —

#### schema/template-forbidden-value

A template type reads a value it is not allowed to read.

- `dm.schema.slot_forbidden_binding` — md, —

#### schema/template-forbidden-function

A template type calls a function it is not allowed to call.

- `dm.schema.slot_forbidden_function` — md, —

#### schema/template-wrong-shape

A template type returned something that is not a type definition.

- `dm.schema.slot_wrong_shape` — md, —

#### schema/template-empty

A template type returned nothing.

- `dm.schema.slot_empty` — md, —

#### schema/template-invalid-pattern

A template type returned a pattern that is rejected.

- `dm.schema.slot_pattern_rejected` — md, —

#### schema/template-cycle

Template types depend on each other in a loop.

- `dm.schema.slot_cycle` — md, —

#### schema/template-not-allowed-here

A template type is used where templates are not allowed (a baseline, or a
schema kind that forbids them). Which is detail.

- `dm.schema.slot_not_allowed_in_baseline` — md, —
- `dm.schema.slot_not_allowed_in_kind` — md, —

#### schema/template-not-a-type

A template type's result is not a type.

- `dm.schema.slot_not_a_type` — md, —

#### schema/template-nested

A template type's result holds another template.

- `dm.schema.slot_nested` — md, —

#### schema/template-imports-template

A type a template's result imports holds a template.

- `dm.schema.slot_reachable` — md, —

#### schema/template-local-type

A template's result names a type local to the schema.

- `dm.schema.slot_local_reference` — md, —

#### schema/template-suffix-conflict

A template's result conflicts with the suffix written after it.

- `dm.schema.slot_suffix_conflict` — md, —

#### schema/template-invalid-expansion

A template's result cannot stand where the template was written.

- `dm.schema.slot_invalid_expansion` — md, —

### files

"Something I pointed at isn't there or can't be read." A transcluded file,
a link or image target, a sequence step's file, a data file, or a remote URL.
I fix the path, create the file, or fix the machine.

#### files/missing-transclusion

A `::file`, `::code`, `prologue`, or `epilogue` target does not exist.

- `dm.reference.missing_transclusion` — md, —
- `dm.transclusion.broken_path` — DMLS, —, dup

#### files/missing-link-target

A Markdown link points at a file that does not exist.

- `dm.reference.missing_hyperlink` — md, —
- `dm.links.broken_path` — DMLS, —, dup

#### files/missing-image

An image points at a file that does not exist.

- `dm.reference.missing_image` — md, —

#### files/missing-step-file

A sequence step's `prompt:`, `task:`, `group:`, or `sequence:` names a
document that does not exist.

- `dm.reference.missing_document` — md, —

#### files/missing-schema

The `$schema` reference names a schema file that does not exist. No code of
its own today: it is inside a catch-all (see [Catch-alls](#catch-alls)).

#### files/missing-data-file

`load_data` names a file that does not exist. No code of its own today: it
is inside a catch-all (see [Catch-alls](#catch-alls)).

#### files/unsupported-data-format

A data file is in a format `load_data` does not read.

- `dm.data.unsupported_format` — md, —

#### files/data-syntax

A data file does not parse in its own format.

- `dm.data.malformed` — md, —

#### files/data-wrong-shape

A data file parses but does not match the `as` type.

- `dm.data.contract_mismatch` — md, —

#### files/skipped-symlink

A glob found a symbolic link and skipped it.

- `dm.glob.skipped_symlink` — md, warning

#### files/unreadable

A file exists but could not be read.

- `dm.input.read_failure` — md, —, dup
- `io.read_failed` — CL run, error

#### files/not-writable

An output file could not be opened or written.

- `dm.output.open_failed` — md, —
- `io.write_failed` — CL run, error

#### files/permission-denied

The operating system refused access to a file.

- `io.permission_denied` — CL run, error

#### files/network-unreachable

A remote resource could not be reached.

- `io.network` — CL run, error

#### files/cache-unavailable

The remote-content cache could not be read or written.

- `dm.remote_cache.io_failure` — md, —, ? (arguably not author-facing)

### inputs

"The values handed to this document don't fit its schema." The values come
from frontmatter, `name=value` setters, a parent's `set=` on `::file`, a
sequence step's `with:`, `style:` settings and style files. Whoever supplies
the value fixes it.

#### inputs/missing-required

A required property has no value.

- `dm.schema.missing_required` — md, —
- `composition.missing_properties` — CL dry, error, dup

#### inputs/wrong-type

A value is the wrong type (Claudine drops it with a warning; `md` fails).

- `dm.schema.type_mismatch` — md, —
- `composition.optional_dropped` — CL dry, warning, dup

#### inputs/value-not-allowed

A value has the right type but breaks a rule: range, length, pattern, enum,
or a style value's own rule.

- `dm.schema.constraint` — md, —
- `dm.style.invalid_value` — md, —

#### inputs/unknown-key

A key the schema (or the style schema) does not declare.

- `dm.schema.unknown_key` — md, —
- `dm.style.unknown_key` — md, —

#### inputs/possible-typo

An undeclared key that looks like a declared one. **Planned:** also applied
to a sequence step's `with:`.

- `dm.schema.near_miss_key` — md, —

#### inputs/removed-key

A key the schema has removed.

- `dm.schema.removed_key` — md, —

#### inputs/deprecated-key

A key that still works but has a replacement.

- `dm.style.deprecated` — md, —
- `dm.style.deprecated_key` — DMLS, —, dup

#### inputs/conflicting-keys

Two spellings of one setting are given together.

- `dm.style.conflict` — md, —

#### inputs/unusable-style-file

A style file supplies no values, or is not a mapping.

- `dm.style.empty_file` — md, —
- `dm.style.invalid_root` — md, —

#### inputs/invalid-file-value

A `file(...)` value does not parse, resolve, or match a file.

- `dm.schema.invalid_file_reference` — md, —

#### inputs/file-choice-needed

A `file(...)` value matches several files; a real run would ask which.

- `composition.file_choice_pending` — CL dry, warning

#### inputs/unusable-setter

A `name=value` setter, a `style.*` setter, a `::file set=`, or a library
caller's value could not be applied at all. Which one is detail.

- `dm.setter.invalid` — md, —
- `dm.style.invalid_setter` — md, —
- `dm.transclusion.invalid_frontmatter_assignment` — md, —
- `dm.compose.parameter_binding` — md, —, ?

#### inputs/value-set-twice

The same property is set twice in one `::file`; the rightmost wins.

- `dm.transclusion.reassigned_frontmatter_property` — md, —

### approval

"This needed my permission." A shell command, a remote read, or a network
access was refused or is waiting for an approval. I approve it, change my
policy, or remove the side effect.

#### approval/shell-refused

A shell command was declined, blocked, or had no one to approve it (the
reason is detail).

- `composition.shell_approval` — CL dry, error
- `dm.security.disallowed_command` — DMLS, —, dup

#### approval/remote-read-needed

Reading remote content needs approval.

- `dm.transclusion.remote_needs_approval` — md, —

#### approval/schema-read-needed

A template type in a schema reads something that needs approval.

- `dm.schema.slot_approval_required` — md, —

#### approval/schema-read-denied

That read was refused.

- `dm.schema.slot_denied` — md, —

#### approval/network-denied

A network read is refused by the `permissions.network` policy.

- `dm.schema.slot_network_denied` — md, —

### sequence

"My sequence is put together wrong." The list of steps, a step's shape,
its target, or its options. I fix the sequence document.

#### sequence/no-steps

The document is run as a sequence but declares no steps.

- `composition.sequence_undefined` — CL dry, error

#### sequence/not-a-list

`sequence:` is not a list.

- `composition.sequence_shape` — CL dry, error

#### sequence/step-does-nothing

A step names nothing to run.

- `composition.no_executable` — CL dry, error

#### sequence/step-does-too-much

A step names more than one thing to run.

- `composition.multiple_executables` — CL dry, error

#### sequence/wrong-document-kind

A step's `compose:` / `inline-compose:` / `sequence:` names a document of
another kind.

- `composition.operation_mismatch` — CL dry, error

#### sequence/option-not-allowed

A step uses an option its kind of task does not take.

- `composition.task_option_invalid` — CL dry, error

#### sequence/invalid-target

A step's target is not usable.

- `composition.task_target_invalid` — CL dry, error

#### sequence/invalid-default-values

`default-values` is invalid.

- `composition.default_values_invalid` — CL dry, error

#### sequence/agent-key-in-with

An `agent:` / `model:` written where it is read as data, so it does not
choose the agent.

- `composition.selection_key_as_data` — CL dry, error

#### sequence/unnamed-step

A step has no `name`. No code of its own today: it lands in Claudine's general
catch-all (see [Catch-alls](#catch-alls)).

### provider

"The agent CLI or my account with it is the problem." Choosing,
installing, signing in, its account limits, and its process failing. I fix
my install or account, wait, or pick another provider.

#### provider/none-chosen

No provider was given or configured.

- `composition.provider_unresolved` — CL dry, error

#### provider/unknown

The provider name is not one Claudine knows.

- `composition.provider_unknown` — CL dry, error

#### provider/not-installed

The provider's CLI is not installed or not on the path.

- `composition.provider_not_installed` — CL dry, error
- `provider.unavailable` — CL run, error, dup

#### provider/model-required

This provider needs a model and none was given.

- `composition.model_required` — CL dry, error

#### provider/cannot-capture-interactive

The provider cannot run interactively in this mode.

- `composition.inline_interactive_unsupported` — CL dry, error

#### provider/launch-failed

The provider's process could not start.

- `provider.launch_failed` — CL run, error

#### provider/exited

The provider exited with a failure.

- `provider.exited` — CL run, error

#### provider/interrupted

The provider was interrupted.

- `provider.interrupted` — CL run, error

#### provider/unreadable-output

The provider's output stream could not be read.

- `provider.stream_error` — CL run, error, ? (may be a catch-all)

#### provider/context-nearly-full

The agent's context window is close to full.

- `provider.context_pressure` — CL run, warning

#### provider/abandoned-subagents

The agent finished with subagents still running.

- `provider.incomplete_subagents` — CL run, error

#### provider/mode-unsupported

The provider does not support the requested mode.

- `provider.overlay_unsupported` — CL run, error

#### provider/mode-setup-failed

Setting up the requested mode failed.

- `provider.overlay_failed` — CL run, error

#### provider/not-signed-in

The provider's credentials are missing or invalid.

- `auth.invalid` — CL run, error

#### provider/not-permitted

The account is signed in but not allowed to do this.

- `auth.permission` — CL run, error

#### provider/rate-limit

Too many requests in a short time; waiting helps.

- `cap.rate_limit` — CL run, error

#### provider/plan-limit

The plan's usage allowance (5-hour or weekly; which is detail) is used up.

- `cap.plan_limit` — CL run, error

#### provider/billing-limit

The account is out of credit or has a billing problem.

- `cap.billing` — CL run, error

### run

"It started, and then stopped or ended badly." A guard stopped the work, a
shell command failed during composing, or what the agent produced is not
what the document expected. I adjust a limit, the command, or the prompt.

#### run/stopped-silent

No output for longer than the step's silence limit.

- `timeout.step_silence` — CL run, error

#### run/stopped-too-long

The run passed its wall-clock limit.

- `timeout.wall_clock` — CL run, error

#### run/stopped-output-volume

The agent produced more output than allowed.

- `runaway.volume` — CL run, error

#### run/stopped-repeating

The agent kept repeating itself.

- `runaway.repetition` — CL run, error

#### run/stopped-exit-condition

The document's own exit condition stopped the run.

- `runaway.exit_expression` — CL run, error

#### run/stopped-visit-limit

Composing visited more `::map` / `::filter` items than the visit limit.

- `dm.iteration.visit_limit` — md, —

#### run/stopped-expansion-limit

Composing produced more text than the expansion limit.

- `dm.iteration.expansion_limit` — md, —

#### run/shell-failed

A `$( … )` or `::shell` command failed.

- `composition.shell_expansion` — CL run, error, ?

#### run/shell-timed-out

A shell command timed out and was replaced by empty text.

- `dm.shell.timeout_recovered` — md, warning

#### run/leg-cancelled

A group leg was cancelled (for example because another leg failed).

- `composition.cancelled` — CL run, warning

#### run/edit-unavailable

A lifecycle `edit` could not open an editor.

- `composition.lifecycle_edit_failed` — CL run, error

#### run/result-unchanged

The agent was asked to write the document and did not change it.

- `composition.body_unchanged` — CL run, error

#### run/result-missing-frontmatter

The agent's output has no frontmatter.

- `document.missing_frontmatter` — CL run, error

#### run/result-invalid-frontmatter

The agent's output frontmatter does not satisfy the completion schema.

- `document.invalid_frontmatter` — CL run, error
- `composition.completion_schema` — CL run, error, dup?

#### run/result-empty

The agent's output document is empty.

- `document.empty` — CL run, error

#### run/result-unexpected-changes

The working tree has changes the step did not expect.

- `vcs.unexpected_dirty_files` — CL run, error

#### run/result-unexpected-commits

New commits appeared that the step did not expect.

- `vcs.unexpected_commits` — CL run, error

#### run/result-no-changes

The step was expected to change files and changed none.

- `vcs.missing_dirty_files` — CL run, error

### internal

"Not my fault." A defect in the tool; report it.

#### internal/defect

- `internal.bug` — CL run, error, not author-facing
- `internal.serialization` — CL run, error, not author-facing
- `dm.output.serialization_failed` — md, —, not author-facing

## Catch-alls

None of these is a classification. Each must be split, or must surface the
classification of the cause it wraps.

| code | what it hides | split under this scheme |
|---|---|---|
| `dm.compose.failure` | any composition failure with no narrower code | find the producers; each goes to its stage |
| `dm.compose.warning` | any warning whose producer declares no code | as above |
| `composition.failed` | everything else in Claudine | at least `sequence/unnamed-step`; the rest by producer |
| `dm.reference.failure` | any unresolved file reference | `files/missing-*` by what referenced it |
| `composition.invalid_file_reference` | every file reference in Claudine; its `failure` detail is the real subtype | `invalid_syntax` to `document/*`, `no_match` to `files/missing-*`, `permission_io` to `files/permission-denied`, `unsupported_remote` to `files/network-unreachable`, `missing_context` to `setup/no-file-resolution` |
| `dm.transclusion.failure` | any non-content transclusion failure (a cycle lands here in `md`) | `document/transclusion-cycle`, `files/*` |
| `dm.shell.failure` | failed, timed out, or refused | `run/shell-failed`, `run/shell-timed-out`, `approval/shell-refused` |
| `dm.lifecycle.failure` | any lifecycle event failure | by what the handler did |
| `dm.schema.slot_failed` | template-type failures with no narrower code | `schema/template-*` |
| `composition.schema_slot_failed` | wraps a template code | surface the wrapped code's classification |
| `composition.schema_validation` | a list of input problems under one code | one entry per problem, each `inputs/*` |
| `dm.schema.prepare` | a missing schema file and an unknown type name alike | `files/missing-schema`, `schema/invalid-type` |
| `composition.schema_load` | Claudine's name for the same | as above |
| `dm.expression.evaluation_failure` | division by zero, a missing `load_data` file, an unknown member at run time | `files/missing-data-file`, `document/undefined-member`, and a new `document/calculation-failed` |
| `dm.collection.callback_failed` | wraps a typed cause from a callback | surface the cause's classification |

## Not codes

The four strings the inventory lists as not codes (`dm.collection.untyped`,
`dm.expression.rewrite_concatenation`, `dm.test.first`, `dm.test.warned`)
stay out. Under this scheme these codes stay out too: none is a problem
anyone must act on, or the author never sees it.

| code | why it has no classification |
|---|---|
| `dm.check.not_checked` | info: a check that could not run; a report fact |
| `dm.hash.changed` | the answer `md hash` was asked for, carried as exit status |
| `dm.hash.no_stored_hash` | as above |
| `dm.config.migration` | info: a temporary conversion notice |
| `dm.config.missing` | info: no user config, defaults apply |
| `dm.config.created` | info: a default config was written |
| `dm.host.foreign_document` | info: `md compose` on a document a host owns |
| `dm.schema.slot_pending` | not author-facing: template types not resolved for this run |
| `dm.schema.slot_canceled` | not author-facing: a newer editor request superseded it |

## Mistakes with no code

| mistake | where it goes |
|---|---|
| A key typo in a sequence step's `with:` (`topc` for `topic`) | `inputs/possible-typo`, the same subtype as a frontmatter typo |
| A sequence step with no `name` | `sequence/unnamed-step` |
| A real Claudine run on a wrong-type value or an undefined value launches the provider | no new classification: `inputs/wrong-type` and `document/undefined-value` already exist; the fix is severity |
| A `when=` test that does not parse | `document/condition-syntax` (shares codes with interpolation today) |
| A `$schema` file that does not exist | `files/missing-schema` |
| A `load_data` file that does not exist | `files/missing-data-file` |

## Handlers

| # | scenario | `when:` | needs an `\|\|` list? |
|---|---|---|---|
| 1 | any undefined value anywhere | `"err.type == 'document' && starts_with(err.subtype, 'undefined-')"` | no; leaves out `document/value-unavailable-here` and `setup/host-only-value` by design |
| 2 | any missing file anywhere | `"err.type == 'files' && starts_with(err.subtype, 'missing-')"` | no; `inputs/invalid-file-value` (a `file(...)` value with no match) is not caught |
| 3 | anything wrong in a sequence | `"err.type == 'sequence' \|\| err.code == 'files/missing-step-file'"` | yes, one extra code, because the tie-break sent a missing step file to `files` |
| 4 | the provider hit an account or usage limit | `"err.type == 'provider' && ends_with(err.subtype, '-limit')"` | no; `err.code == 'provider/plan-limit'` for the usage cap alone |
| 5 | anything that needed an approval | `"err.type == 'approval'"` | no |
| 6 | any syntax error in anything the author wrote | `"ends_with(err.subtype, 'syntax')"` | no, but it also catches `files/data-syntax`, which the author may not have written |
| 7 | anything Claudine's run guards stopped | `"err.type == 'run' && starts_with(err.subtype, 'stopped-')"` | no; it also catches Darkmatter's visit and expansion limits |
| 8 | any problem with inputs or values supplied to a document | `"err.type == 'inputs'"` | no |

Handlers 1, 2, 4, 6, and 7 rely on naming conventions, not structure. A
subtype that breaks a convention silently drops out of the handler, so the
conventions must be enforced where the classification enum is defined.

## Weak spots

- **Five handlers rely on string conventions, not on the type.** Stage
  types are broad, so "any missing file" or "any syntax error" cuts across
  them, and only a prefix or suffix rule (`missing-`, `syntax`, `stopped-`,
  `-limit`, `undefined-`) answers it. That is a second, implicit level of
  grouping that nothing in a two-level `type/subtype` enforces.
- **`document` is huge (about 45 subtypes).** It covers frontmatter,
  interpolation, functions, collections, `load_data` options, directives,
  links, headings, and lifecycle handlers. `err.type == 'document'` is too
  coarse to be useful on its own, and subtype names need long qualifiers
  (`document/collection-pattern-mismatch`, `document/data-type-not-a-list`).
- **Who must act is often two people.** A missing step file (`files` or
  `sequence`), `load_data`'s `as` type (`document`, `files`, or `schema`),
  style settings (`inputs`, `setup`, or `document`), `::file set=` (`inputs`
  or `document`), and Darkmatter's iteration limits (`run`, `setup` for the
  flag, or `document` for the runaway `::map`) all needed the tie-break, and
  handler 3 pays for one of them.
- **`run` stretches past Claudine's run.** Shell failures and Darkmatter's
  composition limits happen while `md` composes, not while an agent runs, so
  "the run" means "the work once started" and is not the word an `md`-only
  author would use.
- **`setup` mixes the person at the keyboard with whoever maintains a host
  integration** (`setup/host-trigger-conflict`,
  `setup/incomplete-host-metadata`), and `files` mixes the author's bad
  paths with machine trouble (`files/permission-denied`,
  `files/network-unreachable`), so "who must act" holds only for the type,
  not for every subtype in it.
- **The count is ten types, one more than the aim**, because `internal` has
  to sit somewhere and folding it into `setup` would tell the author a
  defect is theirs to fix.
