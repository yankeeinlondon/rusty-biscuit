# Variant B: problem first

One of several alternative classification mappings, drafted for comparison.
It places every current code (221: 148 Darkmatter and SimplifiedSchema codes,
73 Claudine catalog codes, as of 2026-11-30) under a `type/subtype` built
from the kind of problem first.

## Premise

- **A type is the kind of problem**, recognizable wherever it happened: a
  name with no definition is `undefined` whether it was in body text, a
  condition, or a function call. The author should be able to say "it's
  a … problem" without knowing which part of the tool noticed.
- **A subtype is the thing the problem is in, named by one shared noun**:
  `input`, `sequence`, `directive`, `schema`, `style`, `file`, `option`, and
  so on. The same noun is reused across types (`missing/input`,
  `invalid/input`, `undefined/input`), so `err.subtype == 'input'` catches
  every problem with a document's inputs, and `err.type == 'missing'` catches
  everything missing.
- **A new subtype only when the author fixes or handles it differently.**
  Which directive, which option, which file construct (`::file`, a step file,
  a link, an image) are detail, not subtypes.
- **Tie-break 1, `syntax` versus `invalid`:** `syntax` when the text cannot be
  read at all (YAML, an interpolation span, directive markup, a template type
  string). Once it parses, a wrong type, shape, or range is `invalid`.
- **Tie-break 2, a problem with what came back from the agent is always
  `result`**, even when it is also "missing" or "invalid"; a limit is
  `quota` when the provider account enforces it and `limit` otherwise. A
  code that still fits two types goes to the one whose handler would
  retry or recover the same way.
- **Account limits go in their own type, `quota`.** They are a limit, but
  the author handles them unlike every other limit: nothing in the document
  or run settings is wrong, and the remedy is to wait, switch provider, or
  pay. Folding them into `limit` would make "the provider hit an account
  limit" a list of codes; folding them into `provider` would mix them with
  crashes, which are retried at once.

Tool labels: **md** is the Darkmatter library (reached by `md` and by
Claudine when it composes); **md CLI** is only the `md` command;
**DMLS** is only the language server; **Claudine dry run** marks catalog
rows reported by the passive dry-run check (a real run reports the same
condition under the error that stops it); **Claudine run** marks rows only a
real run raises. Severity is shown where it is established; Claudine rows
default to error. Flags: **dup** (another code reports the same mistake),
**info**, **not author-facing**, **?** (placement unsure).

## Mapping

### syntax

Something I wrote cannot be read at all: the YAML does not parse, a value
span is malformed, a directive is not closed. The fix is always in the text,
at the location shown.

#### syntax/frontmatter

The frontmatter block is not valid YAML.

- `dm.frontmatter.yaml_parse`: md, dup
- `composition.frontmatter_parse`: Claudine run, error, dup

#### syntax/interpolation

A value span in body text does not parse. The same three codes fire for a
condition today; under this scheme the condition surface becomes
`syntax/condition`.

- `dm.expression.parse_failure`: md, dup (also conditions)
- `dm.expression.malformed`: DMLS, dup
- `composition.expression_invalid`: Claudine run, error, dup, detail is free text

#### syntax/condition

A `when=` or `when:` test does not parse. No code of its own today: it is
split out of the three codes above by where the span sits.

#### syntax/directive

A `::` directive's markup cannot be read: unclosed, an `::end` with no
opening, a malformed disclosure or `::map` region. The form is detail.

- `dm.directive.parse_failure`: md, dup (an unclosed `::block` in `md`)
- `dm.directive.unclosed_block`: DMLS, dup
- `dm.directive.unmatched_end`: DMLS
- `dm.directive.malformed_disclosure`: DMLS
- `dm.collection.malformed`: md

#### syntax/callback

A `::map` or `::filter` callback does not parse, or binds a protected name.

- `dm.expression.invalid_callback`: md

#### syntax/schema

A schema file does not parse.

- `composition.schema_parse`: Claudine run, error

#### syntax/template-type

A template type in a schema is not written correctly.

- `dm.schema.slot_syntax`: md

#### syntax/data

A data file loaded with `load_data` does not parse in its format.

- `dm.data.malformed`: md

#### syntax/shell

A frontmatter `$( … )` value has a suffix that cannot be read.

- `dm.shell.invalid_suffix`: DMLS

#### syntax/link

A structured link title cannot be read.

- `dm.link.malformed_structured_title`: md

### undefined

I used a name that nothing defines: a value, a function, an input key, a
directive, a provider. The fix is to spell it correctly or define it.

#### undefined/value

A bare name, in text, a condition, or a lifecycle string, with no frontmatter
key, schema property, namespace, or function behind it. Where it appeared is
detail.

- `dm.expression.undeclared_property`: md and DMLS, warning

#### undefined/member

`a.b` where `a` is known but its type has no `b`. Fixed in `a`'s type, not
in the frontmatter.

- `dm.expression.undeclared_member`: md, warning

#### undefined/context-value

A `ctx.*` name the tool does not provide. It cannot be defined, only
corrected.

- `dm.expression.unknown_context_variable`: md, warning

#### undefined/function

A call to a function that does not exist.

- `dm.expression.unknown_function`: md, dup
- `composition.unknown_function`: Claudine run, error, dup

#### undefined/input

A key supplied to a document that its schema does not declare. A near-miss
suggestion is detail.

- `dm.schema.unknown_key`: md
- `dm.schema.near_miss_key`: md

#### undefined/style

A `style:` key that does not exist.

- `dm.style.unknown_key`: md and DMLS

#### undefined/option

An option a directive does not recognize.

- `dm.directive.malformed_option`: DMLS

#### undefined/directive

A `::name` that is not a directive.

- `dm.directive.unknown`: DMLS

#### undefined/provider

An agent provider name Claudine does not know.

- `composition.provider_unknown`: Claudine dry run, error

#### undefined/code-language

A fenced code block names a language no grammar knows.

- `dm.fence.unknown_language`: DMLS

### missing

Something my document points at or needs is not there: a file, an anchor, a
required input, the steps of a sequence. The fix is to supply it or correct
the pointer.

#### missing/file

A file the document refers to does not exist: a `::file` or `::code` target,
a sequence step's document, a link target, an image, a `$schema` file. Which
construct referred to it is detail.

- `dm.reference.missing_transclusion`: md, dup
- `dm.transclusion.broken_path`: DMLS, dup
- `composition.invalid_file_reference`: Claudine run, error, dup; its `failure` detail also covers syntax and permission failures, which split out to `syntax/*` and `environment/permission-denied`
- `dm.reference.missing_document`: md (a sequence step file)
- `dm.reference.missing_hyperlink`: md, dup
- `dm.links.broken_path`: DMLS, dup
- `dm.reference.missing_image`: md
- `dm.schema.prepare`: md, dup, ? ("could not resolve `$schema` reference"; may cover other preparation failures)
- `composition.schema_load`: Claudine run, error, dup

#### missing/anchor

A link points at a heading anchor that does not exist.

- `dm.links.missing_anchor`: DMLS

#### missing/input

A value the document's schema requires was not supplied.

- `dm.schema.missing_required`: md, dup
- `composition.missing_properties`: Claudine dry run, error, dup

#### missing/target

A `::file` target comes from a value that may be null, or from a section not
yet filled when the target is needed.

- `dm.transclusion.nullable_target`: DMLS
- `dm.transclusion.pending_section_target`: md

#### missing/list-type

A `::map` or `::filter` source has no declaration saying it is a list, so it
cannot be checked. Which directive is detail.

- `dm.collection.untyped_map_source`: md
- `dm.collection.untyped_filter_source`: md

#### missing/sequence

A sequence declares no steps, or a step has nothing to run.

- `composition.sequence_undefined`: Claudine dry run, error
- `composition.no_executable`: Claudine dry run, error

#### missing/provider

No agent provider was chosen.

- `composition.provider_unresolved`: Claudine dry run, error

#### missing/model

The chosen provider needs a model and none was given.

- `composition.model_required`: Claudine dry run, error

#### missing/source-file

`::file-links` was used in a document that has no file of its own (read from
standard input).

- `dm.file_links.missing_source`: md

#### missing/body

The composed document has no body: every `::block` was excluded, or there was
none.

- `dm.compose.empty_body`: md

### invalid

What I wrote parses, but a value has the wrong type, shape, or range: an
input of the wrong type, an option out of range, a schema that is the wrong
shape. The fix is to change the value.

#### invalid/input

A value supplied to a document fails its schema: wrong type, out of range,
wrong pattern, or a `file(...)` value that does not resolve. The constraint is
detail. Severity differs by surface (md fails, Claudine drops the value).

- `dm.schema.type_mismatch`: md, dup
- `composition.optional_dropped`: Claudine dry run, warning, dup
- `dm.schema.constraint`: md
- `dm.schema.invalid_file_reference`: md

#### invalid/function-call

A function is called with arguments that do not fit, may not fit, or make it
always false.

- `dm.expression.incompatible_call`: md, error
- `dm.expression.uncertain_call`: md, warning
- `dm.expression.always_false_call`: md, warning

#### invalid/spread

`...x` where `x` is not an object or null.

- `dm.expression.invalid_spread_operand`: md, error

#### invalid/option

A directive option has a value of the wrong type or range. The directive and
option are detail.

- `dm.directive.invalid_option_value`: DMLS
- `dm.toc_linking.invalid_level`: md
- `dm.toc_linking.invalid_cleanup`: md
- `dm.toc_linking.invalid_filter`: md
- `dm.file_links.invalid_depth`: md
- `dm.file_links.invalid_glob`: md
- `dm.file_links.not_a_directory`: md
- `dm.data.invalid_options`: md
- `dm.transclusion.invalid_frontmatter_assignment`: md (a `set=` on `::file`)
- `dm.collection.invalid_sort_key`: md

#### invalid/data

Loaded data does not fit the type named by `as`, or `as` names no list type.

- `dm.data.contract_mismatch`: md
- `dm.data.not_a_container`: md, error

#### invalid/list

A `::map` or `::filter` source is not a list, or its items do not fit the
destructuring.

- `dm.collection.invalid_source`: md
- `dm.collection.pattern_mismatch`: md

#### invalid/schema

A schema parses but is the wrong shape: a bad `$schema` value, a malformed
schema document, a bad type definition, trigger, suggestion, or catalog.

- `dm.schema.invalid_schema_shape`: DMLS
- `dm.schema.document_malformed`: DMLS
- `dm.schema.missing_simplified_envelope`: md (advisory)
- `dm.schema.invalid_type_definition`: DMLS, ? (covers unknown names and cycles, which would move to `undefined` and `cycle`)
- `dm.schema.invalid_suggestion`: DMLS
- `dm.schema.kind_check`: md
- `dm.schema.invalid_trigger`: md, warning
- `dm.schema.callable_catalog`: md

#### invalid/template-type

A template type in a schema reads correctly but produces something unusable:
the wrong shape, nothing, a value its pattern rejects, not a type.

- `dm.schema.slot_wrong_shape`: md
- `dm.schema.slot_empty`: md
- `dm.schema.slot_pattern_rejected`: md
- `dm.schema.slot_not_a_type`: md
- `dm.schema.slot_invalid_expansion`: md

#### invalid/style

A style value or style file is wrong: a bad value, a file that is not a
mapping, or an empty file.

- `dm.style.invalid_value`: md
- `dm.style.invalid_root`: md
- `dm.style.empty_file`: md

#### invalid/command-line

Something typed on the command line is wrong: an argument, a `name=value`
setter, a `style.*` setter, a width.

- `composition.invalid_arguments`: Claudine dry run, error, dup
- `usage.invalid_argument`: Claudine run, error, dup
- `dm.setter.invalid`: md
- `dm.style.invalid_setter`: md
- `dm.compose.parameter_binding`: md, ? (also reached by a library caller, not only a setter)
- `dm.output.fractional_width`: md CLI, warning

#### invalid/config

A Claudine or Darkmatter configuration file is wrong or unreadable.

- `dm.config.invalid`: md, dup
- `config.invalid`: Claudine run, error, dup
- `config.mcp_invalid`: Claudine run, error
- `config.provider_default_unreadable`: Claudine run, info
- `dm.config.reference`: md
- `dm.schema.baseline`: md CLI (the `md schema validate` baseline)

#### invalid/sequence

A sequence or step has the wrong shape: not a list, a bad target, bad
`default-values`, or a step naming a document of the wrong kind.

- `composition.sequence_shape`: Claudine dry run, error
- `composition.task_target_invalid`: Claudine dry run, error
- `composition.default_values_invalid`: Claudine dry run, error
- `composition.operation_mismatch`: Claudine dry run, error

#### invalid/lifecycle

A lifecycle handler is written wrongly.

- `composition.lifecycle_invalid`: Claudine run, error, ? (free text; may be a catch-all)

#### invalid/heading

The headings after composition break a structure rule.

- `dm.normalization.validation_failed`: md, ? (may cover several rules)

#### invalid/host

A host registration (an integration such as Claudine) is wrong or
incomplete. Faces the integrator, not the document author.

- `dm.host.registration`: md, ? (many causes)
- `dm.expression.incomplete_analysis`: md, not author-facing

### unsupported

What I wrote is valid on its own, but not here, not in this combination, or
not any more: `err` outside an error event, `Name@this` where only shared
types work, an option a step cannot take, a removed key.

#### unsupported/out-of-scope

A name that exists but has no value at this place: `err` outside an error
event, a host's value or event outside that host.

- `dm.expression.unavailable_global`: DMLS
- `dm.host.runtime_only`: md
- `dm.lifecycle.unknown_host`: DMLS

#### unsupported/interpolation

A value span inside quoted text, which is never interpolated.

- `dm.expression.nested_span_in_literal`: DMLS

#### unsupported/template-type

A template type uses something template types may not: a forbidden value or
function, nesting, a template that imports a template, or a place that
forbids templates.

- `dm.schema.slot_forbidden_binding`: md
- `dm.schema.slot_forbidden_function`: md
- `dm.schema.slot_nested`: md
- `dm.schema.slot_reachable`: md
- `dm.schema.slot_not_allowed_in_baseline`: md
- `dm.schema.slot_not_allowed_in_kind`: md

#### unsupported/local-type

A local type (`Name@this`) where only a shared type works: in `as`, or in a
template type.

- `dm.data.this_import_rejected`: md
- `dm.schema.slot_local_reference`: md

#### unsupported/data

`load_data` was given a format it does not read.

- `dm.data.unsupported_format`: md

#### unsupported/sequence

A step uses an option it cannot take, or a step-level `agent:` or `model:`
that is read as data.

- `composition.task_option_invalid`: Claudine dry run, error
- `composition.selection_key_as_data`: Claudine dry run, error

#### unsupported/command-line

A combination the command cannot run: provider arguments it cannot pass,
interactive with inline compose or with a timeout, the wrong command for the
document, a mode the provider has no way to support.

- `composition.provider_tail_mismatch`: Claudine dry run, error
- `composition.inline_interactive_unsupported`: Claudine dry run, error
- `composition.interactive_timeout_conflict`: Claudine dry run, error
- `composition.inline_sequence_mismatch`: Claudine dry run, error
- `usage.unsupported`: Claudine run, error
- `provider.overlay_unsupported`: Claudine run, error

#### unsupported/input

A frontmatter key that was removed from the schema.

- `dm.schema.removed_key`: md

#### unsupported/style

A deprecated style key.

- `dm.style.deprecated`: md, dup
- `dm.style.deprecated_key`: DMLS, dup

#### unsupported/link

A structured link title in the legacy form.

- `dm.link.legacy_structured_title`: md

#### unsupported/symlink

A file symlink whose target lies outside the tree, skipped by a glob.

- `dm.glob.skipped_symlink`: md, warning

### conflict

Two things claim the same place, or one thing matches more than one: a key
set twice, two headings with one anchor, two files that both match. The fix
is to pick one.

#### conflict/style

Two spellings of the same style field.

- `dm.style.conflict`: md

#### conflict/option

A `set=` property is assigned twice on one `::file`; the rightmost wins.

- `dm.transclusion.reassigned_frontmatter_property`: md

#### conflict/anchor

Two headings produce the same anchor.

- `dm.links.duplicate_heading`: DMLS

#### conflict/reserved-name

A frontmatter key uses a name the tool reserves, and the tool's value
replaced it.

- `dm.context.ctx_override`: md

#### conflict/sequence

A step names more than one thing to run.

- `composition.multiple_executables`: Claudine dry run, error

#### conflict/data

`as` cannot pick one row shape for CSV or TSV data.

- `dm.data.row_shape_conflict`: md

#### conflict/template-type

Two template types expand to the same suffix.

- `dm.schema.slot_suffix_conflict`: md

#### conflict/file

More than one file matches a `file(...)` input; a real run would ask which.

- `composition.file_choice_pending`: Claudine dry run, warning

#### conflict/host

Two host registrations claim the same document, trigger, or too much.

- `dm.host.ambiguous`: md
- `dm.host.trigger_conflict`: md
- `dm.host.identify_too_broad`: md, warning

### cycle

Something includes itself, directly or through others. The fix is to break
the loop.

#### cycle/transclusion

A `::file` chain leads back to a file already being included.

- `dm.transclusion.cycle`: DMLS

#### cycle/template-type

Template types in a schema depend on each other in a loop.

- `dm.schema.slot_cycle`: md

### not-approved

My document did something that needs an approval, and the approval was not
given: declined, blocked, or nobody could be asked. The fix is in the
document or in the approval configuration.

#### not-approved/shell

A shell command was not approved. Why (declined, blocked, no handler, dry
run) is detail.

- `composition.shell_approval`: Claudine dry run, error, dup
- `dm.security.disallowed_command`: DMLS, dup

#### not-approved/remote-file

Reading remote content was not approved.

- `dm.transclusion.remote_needs_approval`: md

#### not-approved/template-type

A template type needed to read a file that was not approved, or was refused.
Refused versus not asked is detail.

- `dm.schema.slot_approval_required`: md
- `dm.schema.slot_denied`: md

#### not-approved/network

Network access was refused.

- `dm.schema.slot_network_denied`: md

### failed

Something my document ran, a shell command, a lifecycle edit, a callback,
ran and did not succeed. What I wrote was fine; what it did failed.

#### failed/shell

A shell command exited with a failure.

- `composition.shell_expansion`: Claudine run, error

#### failed/lifecycle

A lifecycle `edit` action failed.

- `composition.lifecycle_edit_failed`: Claudine run, error

#### failed/callback

A `::map` or `::filter` callback failed on an item. The underlying cause is
carried with it.

- `dm.collection.callback_failed`: md

#### failed/group

A group leg was cancelled because another leg failed.

- `composition.cancelled`: Claudine run, warning

### limit

A limit on how much work may be done stopped or cut it short: a timeout, too
much output, too many expansions, headings deeper than H6, a full context
window. The fix is to raise the limit or do less.

#### limit/visits

Iteration visited more items than allowed.

- `dm.iteration.visit_limit`: md

#### limit/expansion

Expansion produced more output than allowed.

- `dm.iteration.expansion_limit`: md

#### limit/heading-level

A heading went past H6 and became bold text.

- `dm.transclusion.heading_overflow`: md, dup
- `dm.normalization.level_overflow`: md, dup

#### limit/shell-time

A shell command timed out and was replaced by empty text.

- `dm.shell.timeout_recovered`: md, warning

#### limit/run-time

A run went past its wall-clock limit.

- `timeout.wall_clock`: Claudine run, error

#### limit/silence

The agent was silent longer than allowed.

- `timeout.step_silence`: Claudine run, error

#### limit/output-volume

The agent produced more output than allowed.

- `runaway.volume`: Claudine run, error

#### limit/repetition

The agent kept repeating itself.

- `runaway.repetition`: Claudine run, error

#### limit/exit-condition

The run's own exit condition matched and stopped it.

- `runaway.exit_expression`: Claudine run, error

#### limit/context-window

The agent's context window is nearly full.

- `provider.context_pressure`: Claudine run, warning

### quota

My provider account will not run more right now: a rate limit, a plan's
usage cap, a billing problem. Nothing in the document is wrong; wait, switch
provider, or pay.

#### quota/rate

The provider's rate limit was hit.

- `cap.rate_limit`: Claudine run, error

#### quota/plan

The plan's usage cap was hit. Weekly versus five-hour is detail.

- `cap.plan_limit`: Claudine run, error

#### quota/billing

The account has a billing problem.

- `cap.billing`: Claudine run, error

### provider

The agent CLI itself misbehaved or refused me: it failed to start, crashed,
was interrupted, sent output that cannot be read, or says I am not signed in.
Retry, sign in, or switch provider.

#### provider/launch-failed

The provider could not be started.

- `provider.launch_failed`: Claudine run, error

#### provider/exited

The provider exited unexpectedly.

- `provider.exited`: Claudine run, error

#### provider/interrupted

The run was interrupted.

- `provider.interrupted`: Claudine run, error

#### provider/unreadable-output

The provider's output stream could not be read.

- `provider.stream_error`: Claudine run, error, ? (carries `raw`; may be a catch-all)

#### provider/abandoned-subagents

The agent abandoned subagent work.

- `provider.incomplete_subagents`: Claudine run, error

#### provider/mode-setup-failed

A requested mode (`--repo`, `--mcp`) could not be set up.

- `provider.overlay_failed`: Claudine run, error

#### provider/not-signed-in

The provider says the account is not signed in.

- `auth.invalid`: Claudine run, error

#### provider/not-permitted

The provider says the account may not do this.

- `auth.permission`: Claudine run, error

### result

The agent ran, but what came back is not what the document asked for: no
change, no or wrong frontmatter, an empty document, unexpected commits. Retry
or resume the agent.

#### result/unchanged

The agent was asked to write the document and did not change it.

- `composition.body_unchanged`: Claudine run, error

#### result/invalid-frontmatter

The written document's frontmatter fails its completion schema.

- `composition.completion_schema`: Claudine run, error, dup
- `document.invalid_frontmatter`: Claudine run, error, dup

#### result/missing-frontmatter

The written document has no frontmatter.

- `document.missing_frontmatter`: Claudine run, error

#### result/empty-document

The written document is empty.

- `document.empty`: Claudine run, error

#### result/unexpected-changes

The agent left changed files it should not have.

- `vcs.unexpected_dirty_files`: Claudine run, error

#### result/unexpected-commits

The agent made commits it should not have.

- `vcs.unexpected_commits`: Claudine run, error

#### result/no-changes

The agent was expected to change files and did not.

- `vcs.missing_dirty_files`: Claudine run, error

### environment

This machine stopped it: a file cannot be read or written, access is denied,
the network is down, a provider is not installed. Nothing in the document
needs to change.

#### environment/unreadable

A file could not be read.

- `io.read_failed`: Claudine run, error, dup
- `dm.input.read_failure`: md, dup

#### environment/not-writable

A file could not be written: an output file, or the configuration an approval is saved to.

- `io.write_failed`: Claudine run, error
- `dm.output.open_failed`: md CLI
- `dm.config.not_saved`: md (an approval could not be saved to configuration)

#### environment/permission-denied

The operating system denied access.

- `io.permission_denied`: Claudine run, error

#### environment/network

The network could not be reached.

- `io.network`: Claudine run, error

#### environment/cache

The remote-content cache could not be used.

- `dm.remote_cache.io_failure`: md

#### environment/workspace

The editor could not work out where the document's references resolve from.

- `dm.context.build_failure`: DMLS

#### environment/not-installed

The chosen provider is not installed.

- `composition.provider_not_installed`: Claudine dry run, error, dup
- `provider.unavailable`: Claudine run, error, dup

### internal

The tool has a defect. Nothing I can fix; report it.

#### internal/bug

- `internal.bug`: Claudine run, error, not author-facing

#### internal/serialization

- `internal.serialization`: Claudine run, error, not author-facing
- `dm.output.serialization_failed`: md CLI, not author-facing

## Catch-alls

None of these gets a classification. Each is split, and its sites take the
classification of what actually happened.

| code | splits into |
|---|---|
| `dm.compose.failure` | whatever its producer meant; each site needs its own code |
| `dm.compose.warning` | as above, for warnings |
| `composition.failed` | per site; gallery case 12 (a step with no `name`) becomes `missing/sequence` |
| `dm.reference.failure` | `missing/file`, `syntax/*`, `not-approved/remote-file`, `environment/*` by cause |
| `dm.transclusion.failure` | `missing/file`, `cycle/transclusion`, `environment/*` by cause |
| `dm.shell.failure` | `failed/shell`, `limit/shell-time`, `not-approved/shell` |
| `dm.lifecycle.failure` | the classification of the event's own failure |
| `dm.schema.slot_failed` | the template-type classifications above |
| `composition.schema_slot_failed` | surfaces the wrapped template code's classification |
| `composition.schema_validation` | one entry per problem: `missing/input`, `invalid/input`, `undefined/input`, `unsupported/input` |
| `dm.expression.evaluation_failure` | file-reference failures of read-side functions go to `missing/file` and friends; the rest is not established |

## Not codes

Strings that look like codes but are never reported:

- `dm.collection.untyped`: a policy selector prefix
- `dm.expression.rewrite_concatenation`: a DMLS code-action discriminator
- `dm.test.first`, `dm.test.warned`: test fixtures in non-test files

Codes that report no problem. Under a problem-first scheme a notice has no
kind of problem to name, so these stay outside the taxonomy as notices:

- `dm.check.not_checked`: info, a check that could not run
- `dm.config.migration`: info, a temporary conversion notice
- `dm.config.missing`: info, no user config, defaults apply
- `dm.config.created`: info, a default config was written
- `dm.host.foreign_document`: info, `md compose` on a document a host owns
- `dm.hash.changed`: md CLI, error severity, but it is the outcome `md hash` was asked to check
- `dm.hash.no_stored_hash`: md CLI, error severity, as above

Editor bookkeeping, never shown to an author:

- `dm.schema.slot_pending`: template types not resolved for this run
- `dm.schema.slot_canceled`: a newer editor request superseded this one

## Mistakes with no code

- **A typo in a sequence step's `with:`** (`topc` for `topic`, gallery case
  11) becomes `undefined/input` with a near-miss suggestion, the same
  classification the frontmatter typo gets.
- **A sequence step with no `name`** (gallery case 12) becomes
  `missing/sequence`, with the missing field as detail.
- **A real Claudine run on a value of the wrong type or an undefined value**
  (gallery cases 9 and 1) keeps `invalid/input` and `undefined/value`; only
  severity differs.

## Handlers

| # | scenario | `when:` | note |
|---|---|---|---|
| 1 | any undefined value anywhere | `err.code == 'undefined/value'` | covers text, conditions, and lifecycle strings. Members and `ctx.*` names need `\|\|`: add `err.code == 'undefined/member' \|\| err.code == 'undefined/context-value'` |
| 2 | any missing file anywhere | `err.code == 'missing/file'` | every construct (`::file`, step file, link, image, `$schema`) is detail |
| 3 | anything wrong in a sequence | `err.subtype == 'sequence'` | partial: catches missing, invalid, unsupported, and conflicting steps, but a missing step file is `missing/file`, so it needs `\|\|` with a test on that entry's construct detail |
| 4 | the provider hit an account or usage limit | `err.type == 'quota'` | |
| 5 | anything that needed an approval | `err.type == 'not-approved'` | |
| 6 | any syntax error in anything the author wrote | `err.type == 'syntax'` | |
| 7 | anything Claudine's run guards stopped | `err.code == 'limit/run-time' \|\| err.code == 'limit/silence' \|\| err.code == 'limit/output-volume' \|\| err.code == 'limit/repetition' \|\| err.code == 'limit/exit-condition'` | needs `\|\|`: `err.type == 'limit'` also catches Darkmatter's limits and the context-window warning |
| 8 | any problem with inputs supplied to a document | `err.subtype == 'input'` | catches `missing/input`, `invalid/input`, `undefined/input`, `unsupported/input`. Values typed on the command line are `invalid/command-line` and need `\|\|` |

## Weak spots

- **Some areas scatter across many types.** Template types in a schema land
  in seven (`syntax`, `invalid`, `unsupported`, `conflict`, `cycle`,
  `not-approved`, and the bookkeeping notices), and a sequence's problems in
  four plus `missing/file`. The shared subtype noun recovers most of them
  (`err.subtype == 'template-type'`), but only if every type uses exactly
  that noun; one drift (`template` versus `template-type`) silently breaks a
  handler.
- **Where-versus-what in subtypes is not uniform.** Most subtypes name the
  thing the problem is in (`invalid/input`), but under `missing` and
  `undefined` the subtype is the thing that is missing (`missing/file`,
  `undefined/function`), and `limit`, `provider`, and `result` name the
  specific form (`limit/silence`). So `err.subtype == 'file'` means "a
  missing file" but not "a file that could not be read"
  (`environment/unreadable`). Claudine's run guards need a five-code list
  because their subtypes are forms, not a shared noun.
- **Several boundaries are judgment calls an author must learn.** `syntax`
  versus `invalid` (is a malformed schema envelope unreadable or the wrong
  shape?); `unsupported` versus `invalid` (a step option that is not allowed);
  `failed` versus `environment` (a lifecycle edit that failed because of the
  disk); `provider` is the one type named after a place rather than a kind of
  problem, and auth sits there rather than in `not-approved` or `quota`.
  Notices (the hash check outcomes, the config notices) get no classification at all,
  which a handler on a warning-or-info entry may not expect.
