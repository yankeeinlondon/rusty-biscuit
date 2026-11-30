# Classification inventory (draft)

A first pass at mapping every current error and warning code onto an
author-facing `type/subtype`. It is a working draft for the author to edit:
the type list is a proposal, and every row can move.

Sources, as of 2026-11-30 (commit `5ff8d0044` plus the working tree):

- `dm.*` codes: every string constant in non-test code under `darkmatter/`
  (library, CLI, DMLS) and `simplified-schema/` — 152 strings, of which 4 are
  not codes (see [Not codes](#not-codes)), leaving **148**.
- Claudine codes: the 73 rows of `claudine/lib/src/diagnostics/registry/codes.rs`.

Severity is filled in where the code's own documentation or catalog row
states it; blank means it varies by site or was not established. Claudine rows
without a severity override default to `error`.

## Rules for a type and subtype

- **type** is the activity the author recognizes doing when it went wrong:
  interpolating a value, transcluding a file, writing a schema, running a
  sequence step. Never where the check happens to run.
- **subtype** says what went wrong during that activity, as an outcome
  ("undefined-value", "missing-file"), not an internal state
  ("undeclared_property", "parse_failure").
- Both halves are kebab-case and carry no package prefix. Which package raised
  it is `origin`, not part of the name.
- Use the author's vocabulary only: never `dm`, `expression`, `runtime`,
  `composition`, `slot` where a plainer word exists.
- One classification per thing an author would **handle differently**. Two
  mistakes that get the same fix share a classification and differ in detail
  (`directive/invalid-option` with `directive` and `option` detail, not one
  code per directive).
- The same mistake has the same classification on every surface: `md`,
  DMLS, Claudine's dry run, and Claudine's real run.
- A catch-all is never a classification. Where today's code is a catch-all,
  the inventory splits it, or marks what must be found out to split it.

## Proposed types

| type | the author was… |
|---|---|
| `interpolate` | putting a value into text with an interpolation span |
| `condition` | writing a `when=` / `when:` test |
| `function` | calling a function (`upper(…)`, `load_data(…)`, `file_exists(…)`) |
| `data` | loading a data file with `load_data` |
| `collection` | iterating with `::map` / `::filter` |
| `transclude` | including another file: `::file`, `::code`, `prologue`, `epilogue`, remote content |
| `link` | linking: Markdown links, images, anchors, headings they point at |
| `directive` | writing `::` directive syntax and options |
| `heading` | heading levels and structure after composition |
| `frontmatter` | writing the YAML block itself |
| `input` | supplying values that a `$schema` checks: missing, wrong type, unknown key |
| `schema` | writing a schema: `$schema`, type definitions, template types, triggers |
| `style` | writing `style:` settings or style files |
| `shell` | running a command with `$( … )`, `::shell`, `::shell-block` |
| `permission` | doing something that needs an approval: shell, network, remote reads |
| `lifecycle` | writing lifecycle handlers (`failure:`, `success:`, `edit`, …) |
| `sequence` | writing a sequence and its steps |
| `provider` | choosing or running the agent CLI, including its account limits |
| `guard` | hitting a limit Claudine enforces on a run: timeouts, runaway output |
| `result` | expecting something of the agent's output that did not happen |
| `limit` | hitting a work limit Darkmatter enforces while composing |
| `command` | typing the command line: arguments, `name=value` setters, flags |
| `config` | writing a Claudine or Darkmatter configuration file |
| `host` | registering a host (an integration such as Claudine) with Darkmatter |
| `file` | reading or writing a file, or reaching the network, failed in the environment |
| `internal` | nothing: a defect in the tool |

Open: whether `input` and `schema` should be one type, whether `permission`
is a type or a subtype under each activity, and whether `guard` and `limit`
merge. See [Questions](#questions-for-the-author).

## Mapping

Flags in the notes column: **catch-all** (must be split before it gets a
classification), **dup** (another code reports the same mistake),
**not author-facing**, **info** (a notice, not a problem).

### Values in text, conditions, and functions

| current code | proposed | sev | notes |
|---|---|---|---|
| `dm.expression.undeclared_property` | `interpolate/undefined-value` | warning | a bare name with no frontmatter key, schema property, namespace, or function. Also fires inside conditions: `condition/undefined-value` if the author wants them apart |
| `dm.expression.undeclared_member` | `interpolate/undefined-member` | warning | `a.b` where `a`'s known type has no `b` |
| `dm.expression.unknown_context_variable` | `interpolate/unknown-context-value` | warning | an unknown `ctx.*` name |
| `dm.expression.unavailable_global` | `interpolate/unavailable-here` | | DMLS: `err` read outside an error event |
| `dm.expression.parse_failure` | `interpolate/syntax` or `condition/syntax` | | split by surface: gallery cases 02 (text) and 07 (`when=`) share this code today. **dup** of `dm.expression.malformed` and `composition.expression_invalid` |
| `dm.expression.malformed` | same as above | | DMLS's name for the same parse failure. **dup** |
| `composition.expression_invalid` | same as above | error | Claudine's name for it. **dup**, and detail is free text (`message`) |
| `dm.expression.evaluation_failure` | `interpolate/evaluation-failed` | | ? "lenient evaluation failure": what an author did to cause it is not established. Likely **catch-all** |
| `dm.expression.nested_span_in_literal` | `interpolate/inside-quoted-text` | | DMLS: an interpolation span inside a quoted lifecycle string, never interpolated |
| `dm.expression.invalid_spread_operand` | `interpolate/invalid-spread` | error | `...x` where `x` is not an object or null |
| `dm.expression.unknown_function` | `function/unknown` | | **dup** of `composition.unknown_function` |
| `composition.unknown_function` | `function/unknown` | error | **dup** |
| `dm.expression.incompatible_call` | `function/wrong-arguments` | error | wrong argument type or count, or ambiguous overload |
| `dm.expression.uncertain_call` | `function/argument-may-not-fit` | warning | an argument that might not bind |
| `dm.expression.always_false_call` | `function/always-false` | warning | e.g. `file_exists("https://")` |
| `dm.expression.incomplete_analysis` | `host/incomplete-function-metadata` | | **not author-facing** to a document author: a host function's metadata is incomplete |
| `dm.expression.invalid_callback` | `collection/invalid-callback` | | callback that does not parse or binds a protected name |

### Data and collections

| current code | proposed | sev | notes |
|---|---|---|---|
| `dm.data.unsupported_format` | `data/unsupported-format` | | |
| `dm.data.malformed` | `data/unreadable-content` | | the file does not parse in its format |
| `dm.data.contract_mismatch` | `data/wrong-shape` | | parsed data does not satisfy `as` |
| `dm.data.not_a_container` | `data/as-not-a-list` | error | `as` names no container type |
| `dm.data.row_shape_conflict` | `data/ambiguous-rows` | | `as` cannot pick one CSV/TSV row shape |
| `dm.data.this_import_rejected` | `data/local-type-not-allowed` | | `as` names `Name@this` |
| `dm.data.invalid_options` | `data/invalid-option` | | delimiter or tabular option problems |
| `dm.collection.malformed` | `collection/syntax` | | invalid region, header, or options |
| `dm.collection.untyped_map_source` | `collection/untyped-source` | | `::map` source with no iterable declaration; detail `directive` separates map and filter |
| `dm.collection.untyped_filter_source` | `collection/untyped-source` | | as above |
| `dm.collection.invalid_source` | `collection/not-iterable` | | |
| `dm.collection.pattern_mismatch` | `collection/pattern-mismatch` | | destructuring does not fit |
| `dm.collection.invalid_sort_key` | `collection/invalid-sort-key` | | |
| `dm.collection.callback_failed` | `collection/callback-failed` | | carries an underlying typed cause; may be better reported as that cause |
| `dm.iteration.visit_limit` | `limit/visits` | | |
| `dm.iteration.expansion_limit` | `limit/expansion-size` | | |

### Transclusion, links, directives, headings

| current code | proposed | sev | notes |
|---|---|---|---|
| `dm.reference.missing_transclusion` | `transclude/missing-file` | | gallery cases 03 and 04. **dup** of `dm.transclusion.broken_path` and `composition.invalid_file_reference` |
| `dm.transclusion.broken_path` | `transclude/missing-file` | | DMLS's name. **dup** |
| `composition.invalid_file_reference` | `transclude/missing-file`, or by `failure` detail | error | one code for every file reference in Claudine (proxy, expressions, schemas, transclusion); its `failure` detail (`invalid_syntax`, `missing_context`, `no_match`, `permission_io`, `unsupported_remote`) is effectively the subtype. **dup**, and needs splitting by surface too |
| `dm.reference.failure` | | | **catch-all**: "a file reference failed to resolve" |
| `dm.reference.missing_document` | `sequence/missing-step-file` | | gallery case 10; a Claudine `prompt:`/`task:`/`group:`/`sequence:` target |
| `dm.transclusion.failure` | | | **catch-all**: "failed for a reason other than its content's own error" |
| `dm.transclusion.cycle` | `transclude/cycle` | | |
| `dm.transclusion.nullable_target` | `transclude/target-may-be-null` | | DMLS |
| `dm.transclusion.pending_section_target` | `transclude/section-not-ready` | | a section cannot supply a target before a frontmatter command runs |
| `dm.transclusion.remote_needs_approval` | `permission/remote-read` | | |
| `dm.transclusion.invalid_frontmatter_assignment` | `transclude/invalid-set` | | an invalid `set=` on `::file`, skipped |
| `dm.transclusion.reassigned_frontmatter_property` | `transclude/set-twice` | | rightmost wins |
| `dm.transclusion.heading_overflow` | `heading/too-deep` | | a transcluded heading past H6 became bold text. **dup** with `dm.normalization.level_overflow` from the author's seat |
| `dm.normalization.level_overflow` | `heading/too-deep` | | |
| `dm.normalization.validation_failed` | `heading/structure` | | "a heading structure rule was violated": possibly a **catch-all** over several rules |
| `dm.reference.missing_hyperlink` | `link/missing-target` | | **dup** of `dm.links.broken_path` |
| `dm.links.broken_path` | `link/missing-target` | | DMLS. **dup** |
| `dm.reference.missing_image` | `link/missing-image` | | |
| `dm.links.missing_anchor` | `link/missing-anchor` | | |
| `dm.links.duplicate_heading` | `link/duplicate-anchor` | | two headings with one slug |
| `dm.link.malformed_structured_title` | `link/malformed-title` | | |
| `dm.link.legacy_structured_title` | `link/legacy-title` | | |
| `dm.directive.parse_failure` | `directive/syntax`, or the split below | | gallery case 06 (an unclosed `::block`) gets this in `md` but `unclosed_block` in DMLS. **dup** and should split |
| `dm.directive.unclosed_block` | `directive/unclosed` | | DMLS |
| `dm.directive.unmatched_end` | `directive/unmatched-end` | | DMLS |
| `dm.directive.unknown` | `directive/unknown` | | DMLS |
| `dm.directive.malformed_option` | `directive/unknown-option` | | DMLS: "an option key a directive does not recognize" |
| `dm.directive.invalid_option_value` | `directive/invalid-option` | | DMLS |
| `dm.directive.malformed_disclosure` | `directive/syntax` | | |
| `dm.toc_linking.invalid_level` | `directive/invalid-option` | | detail: `directive: toc-linking`, `option: level` |
| `dm.toc_linking.invalid_cleanup` | `directive/invalid-option` | | as above |
| `dm.toc_linking.invalid_filter` | `directive/invalid-option` | | as above |
| `dm.file_links.invalid_depth` | `directive/invalid-option` | | as above |
| `dm.file_links.invalid_glob` | `directive/invalid-option` | | as above |
| `dm.file_links.not_a_directory` | `directive/invalid-option` | | as above, or `transclude/not-a-directory` |
| `dm.file_links.missing_source` | `directive/needs-a-file` | | `::file-links` in a document with no source file |
| `dm.glob.skipped_symlink` | `transclude/skipped-symlink` | warning | shared by `find_files()` and `::file-links` |
| `dm.fence.unknown_language` | `link/unknown-code-language`? | | ? DMLS: fenced-code info string no grammar recognizes. No good type yet |

### Frontmatter, inputs, schemas

| current code | proposed | sev | notes |
|---|---|---|---|
| `dm.frontmatter.yaml_parse` | `frontmatter/syntax` | | gallery case 05. **dup** of `composition.frontmatter_parse` |
| `composition.frontmatter_parse` | `frontmatter/syntax` | error | **dup** |
| `dm.context.ctx_override` | `frontmatter/reserved-key` | | a non-object `ctx` value replaced by the run's context |
| `dm.schema.missing_required` | `input/missing-required` | | gallery case 08. Built by `simplified-schema` validation of the document. **dup**: Claudine's dry run builds its own `composition.missing_properties` in `claudine/lib/src/composition/schema/classify.rs`, a separate check |
| `composition.missing_properties` | `input/missing-required` | error | **dup** |
| `dm.schema.type_mismatch` | `input/wrong-type` | | gallery case 09: `md` fails |
| `composition.optional_dropped` | `input/wrong-type` | warning | gallery case 09: Claudine drops the value and runs. Same mistake, different code and severity |
| `composition.schema_validation` | split into the `input/*` rows | error | **catch-all** over a `problems` list; probably the gallery case 11 real-run message ("frontmatter did not satisfy the schema", never names `topic`) — not verified |
| `dm.schema.constraint` | `input/out-of-range` | | any non-type constraint: range, length, pattern, enum. Maybe split |
| `dm.schema.unknown_key` | `input/unknown-key` | | |
| `dm.schema.near_miss_key` | `input/possible-typo` | | an undeclared key resembling a declared one. Gallery case 11's `topc` gets nothing (see below) |
| `dm.schema.removed_key` | `input/removed-key` | | |
| `dm.schema.invalid_file_reference` | `input/invalid-file` | | a `file(...)` value that does not parse, resolve, or match |
| `composition.file_choice_pending` | `input/file-choice-needed` | warning | dry run: a real run would ask which file |
| `dm.schema.prepare` | `schema/unresolvable` | | e.g. "could not resolve `$schema` reference". **dup** of `composition.schema_load` |
| `composition.schema_load` | `schema/unresolvable` | error | **dup** |
| `composition.schema_parse` | `schema/syntax` | error | |
| `dm.schema.invalid_schema_shape` | `schema/syntax` | | `$schema` value is not a valid shape |
| `dm.schema.invalid_type_definition` | `schema/invalid-type` | | unknown name, conflict, cycle, bad composition target: maybe split |
| `dm.schema.document_malformed` | `schema/malformed-document` | | standalone schema envelope |
| `dm.schema.missing_simplified_envelope` | `schema/missing-envelope` | | advisory |
| `dm.schema.invalid_suggestion` | `schema/invalid-suggestion` | | |
| `dm.schema.kind_check` | `schema/kind-rule` | | a document-kind check beyond its definition |
| `dm.schema.invalid_trigger` | `schema/invalid-trigger` | warning | discovery skipped the trigger |
| `dm.schema.callable_catalog` | `schema/callable-catalog` | | |
| `dm.schema.baseline` | `config/invalid-baseline-schema` | | `md schema validate` baseline load |
| `dm.schema.slot_syntax` | `schema/template-syntax` | | the 21 `slot_*` codes concern template types in a schema. "slot" is internal vocabulary; proposed `template-*` |
| `dm.schema.slot_forbidden_binding` | `schema/template-forbidden-value` | | |
| `dm.schema.slot_forbidden_function` | `schema/template-forbidden-function` | | |
| `dm.schema.slot_wrong_shape` | `schema/template-wrong-shape` | | |
| `dm.schema.slot_empty` | `schema/template-empty` | | |
| `dm.schema.slot_pattern_rejected` | `schema/template-invalid-pattern` | | |
| `dm.schema.slot_approval_required` | `permission/schema-read` | | |
| `dm.schema.slot_denied` | `permission/schema-read-denied` | | |
| `dm.schema.slot_network_denied` | `permission/network-denied` | | shared with any other network denial |
| `dm.schema.slot_cycle` | `schema/template-cycle` | | |
| `dm.schema.slot_pending` | | | **not author-facing**? slots not resolved for this run |
| `dm.schema.slot_failed` | | | **catch-all**: "failed with no more specific code" |
| `composition.schema_slot_failed` | | error | **catch-all**, wraps a `slot_code`; should surface that code's classification instead |
| `dm.schema.slot_canceled` | | | **not author-facing**: a newer editor request superseded it |
| `dm.schema.slot_not_allowed_in_baseline` | `schema/template-not-allowed-here` | | |
| `dm.schema.slot_not_allowed_in_kind` | `schema/template-not-allowed-here` | | |
| `dm.schema.slot_not_a_type` | `schema/template-not-a-type` | | |
| `dm.schema.slot_nested` | `schema/template-nested` | | |
| `dm.schema.slot_reachable` | `schema/template-imports-template` | | |
| `dm.schema.slot_local_reference` | `schema/template-local-type` | | |
| `dm.schema.slot_suffix_conflict` | `schema/template-suffix-conflict` | | |
| `dm.schema.slot_invalid_expansion` | `schema/template-invalid-expansion` | | |

### Style

| current code | proposed | sev | notes |
|---|---|---|---|
| `dm.style.unknown_key` | `style/unknown-key` | | |
| `dm.style.deprecated` | `style/deprecated` | | **dup** of `dm.style.deprecated_key` |
| `dm.style.deprecated_key` | `style/deprecated` | | DMLS. **dup** |
| `dm.style.invalid_value` | `style/invalid-value` | | |
| `dm.style.conflict` | `style/conflict` | | two spellings of one field |
| `dm.style.empty_file` | `style/empty-file` | | |
| `dm.style.invalid_root` | `style/not-a-mapping` | | |
| `dm.style.invalid_setter` | `command/invalid-style-setter` | | a `style.*` setter on the command line |

### Shell and permissions

| current code | proposed | sev | notes |
|---|---|---|---|
| `dm.shell.failure` | `shell/failed`, `shell/timed-out`, `permission/shell-refused` | | **catch-all**: "failed, timed out, or was refused" |
| `dm.shell.timeout_recovered` | `shell/timed-out` | warning | replaced by an empty string |
| `dm.shell.invalid_suffix` | `shell/invalid-suffix` | | DMLS: frontmatter `$( … )` suffix |
| `composition.shell_expansion` | `shell/failed` | error | ? check it is the same failure as `dm.shell.failure` |
| `composition.shell_approval` | `permission/shell-refused` | error | its `reason` (declined, blacklisted, no handler, dry run) is detail. **dup** of `dm.security.disallowed_command` |
| `dm.security.disallowed_command` | `permission/shell-refused` | | DMLS. **dup** |

### Lifecycle and sequences

| current code | proposed | sev | notes |
|---|---|---|---|
| `dm.lifecycle.failure` | | | **catch-all**: "a lifecycle event failed" |
| `dm.lifecycle.unknown_host` | `lifecycle/not-an-event-here` | | a host-only event name used where the host does not apply, so it is data |
| `composition.lifecycle_invalid` | `lifecycle/syntax` | error | free-text `message`; possibly a **catch-all** |
| `composition.lifecycle_edit_failed` | `lifecycle/edit-failed` | error | |
| `composition.cancelled` | `lifecycle/cancelled` | warning | a group leg cancelled |
| `composition.sequence_undefined` | `sequence/no-steps-declared` | error | |
| `composition.sequence_shape` | `sequence/not-a-list` | error | |
| `composition.no_executable` | `sequence/step-does-nothing` | error | |
| `composition.multiple_executables` | `sequence/step-does-too-much` | error | |
| `composition.operation_mismatch` | `sequence/wrong-document-kind` | error | |
| `composition.task_option_invalid` | `sequence/option-not-allowed` | error | |
| `composition.task_target_invalid` | `sequence/invalid-target` | error | |
| `composition.default_values_invalid` | `sequence/invalid-default-values` | error | |
| `composition.selection_key_as_data` | `sequence/agent-key-ignored` | error | a step-level `agent:`/`model:` read as data |
| `composition.inline_sequence_mismatch` | `command/wrong-command-for-document` | error | |
| `composition.failed` | | error | **catch-all**. Gallery case 12 (a step with no `name`) lands here; needs e.g. `sequence/unnamed-step` |
| `dm.check.not_checked` | — | info | **info**: a check that could not run. Belongs to the report, not the taxonomy? |

### Provider, guards, results

| current code | proposed | sev | notes |
|---|---|---|---|
| `composition.provider_unresolved` | `provider/none-chosen` | error | |
| `composition.provider_unknown` | `provider/unknown` | error | |
| `composition.provider_not_installed` | `provider/not-installed` | error | **dup** of `provider.unavailable`? |
| `provider.unavailable` | `provider/not-installed` | error | |
| `composition.model_required` | `provider/model-required` | error | |
| `composition.provider_tail_mismatch` | `command/unsupported-provider-argument` | error | |
| `composition.inline_interactive_unsupported` | `provider/cannot-capture-interactive` | error | |
| `composition.interactive_timeout_conflict` | `command/timeout-with-interactive` | error | |
| `provider.launch_failed` | `provider/launch-failed` | error | |
| `provider.exited` | `provider/exited` | error | |
| `provider.interrupted` | `provider/interrupted` | error | |
| `provider.stream_error` | `provider/unreadable-output` | error | carries `raw`; may be a **catch-all** |
| `provider.context_pressure` | `provider/context-nearly-full` | warning | |
| `provider.incomplete_subagents` | `provider/abandoned-subagents` | error | |
| `provider.overlay_unsupported` | `provider/mode-unsupported` | error | |
| `provider.overlay_failed` | `provider/mode-setup-failed` | error | |
| `auth.invalid` | `provider/not-authenticated` | error | |
| `auth.permission` | `provider/not-permitted` | error | |
| `cap.rate_limit` | `provider/rate-limit` | error | |
| `cap.plan_limit` | `provider/plan-cap` | error | the reference image's example; `limit_kind` detail separates weekly and 5-hour, or they become subtypes (`provider/weekly-cap`, as in `event.md`) |
| `cap.billing` | `provider/billing` | error | |
| `timeout.step_silence` | `guard/silent-too-long` | error | |
| `timeout.wall_clock` | `guard/ran-too-long` | error | |
| `runaway.volume` | `guard/too-much-output` | error | |
| `runaway.repetition` | `guard/repeating` | error | |
| `runaway.exit_expression` | `guard/exit-condition` | error | |
| `dm.compose.empty_body` | `result/empty-prompt`? | | a composed body proven empty: every `::block` excluded, or no body. It is the author's document, so perhaps `directive/everything-excluded`; Claudine renders it as `ComposedBodyEmpty` |
| `composition.body_unchanged` | `result/unchanged` | error | `reason`: `empty` / `unchanged` |
| `composition.completion_schema` | `result/invalid-frontmatter` | error | **dup** from the author's seat with `document.invalid_frontmatter`? |
| `document.missing_frontmatter` | `result/missing-frontmatter` | error | |
| `document.invalid_frontmatter` | `result/invalid-frontmatter` | error | |
| `document.empty` | `result/empty-document` | error | |
| `vcs.unexpected_dirty_files` | `result/unexpected-changes` | error | |
| `vcs.unexpected_commits` | `result/unexpected-commits` | error | |
| `vcs.missing_dirty_files` | `result/no-changes` | error | |

### Command line, configuration, hosts, environment

| current code | proposed | sev | notes |
|---|---|---|---|
| `composition.invalid_arguments` | `command/invalid-arguments` | error | **dup** of `usage.invalid_argument`? |
| `usage.invalid_argument` | `command/invalid-arguments` | error | |
| `usage.unsupported` | `command/unsupported` | error | |
| `dm.setter.invalid` | `command/invalid-setter` | | `name=value` that could not be applied |
| `dm.compose.parameter_binding` | `command/invalid-setter`? | | ? "a caller-supplied value did not bind to its parameter": a setter or a library caller |
| `dm.output.fractional_width` | `command/fractional-width` | warning | |
| `dm.output.open_failed` | `file/cannot-open` | | |
| `dm.output.serialization_failed` | `internal/serialization` | | **not author-facing** |
| `dm.hash.changed` | — | error | **info** really: the result of `md hash` comparing, not a mistake. Keep outside the taxonomy? |
| `dm.hash.no_stored_hash` | — | error | as above |
| `dm.config.invalid` | `config/invalid` | | **dup** of `config.invalid` (different files, same author action) |
| `config.invalid` | `config/invalid` | error | |
| `config.mcp_invalid` | `config/invalid-mcp-server` | error | |
| `config.provider_default_unreadable` | `config/provider-default-unreadable` | info | |
| `dm.config.reference` | `config/invalid-reference` | | |
| `dm.config.not_saved` | `config/not-saved` | | |
| `dm.config.migration` | — | | **info**, temporary conversion notice |
| `dm.config.missing` | — | | **info**: no user config, defaults apply |
| `dm.config.created` | — | | **info**: a default config was written |
| `dm.host.registration` | `host/registration-failed` | | many causes in one code: possibly a **catch-all** |
| `dm.host.ambiguous` | `host/ambiguous` | | |
| `dm.host.trigger_conflict` | `host/trigger-conflict` | | |
| `dm.host.identify_too_broad` | `host/identifies-too-much` | warning | |
| `dm.host.runtime_only` | `host/value-only-at-run-time` | | |
| `dm.host.foreign_document` | — | info | **info**: `md compose` on a document a host owns |
| `dm.context.build_failure` | `file/no-resolution-context` | | DMLS, once per document |
| `dm.input.read_failure` | `file/unreadable` | | **dup** of `io.read_failed` |
| `io.read_failed` | `file/unreadable` | error | |
| `io.write_failed` | `file/not-writable` | error | |
| `io.permission_denied` | `file/permission-denied` | error | |
| `io.network` | `file/network-unreachable` | error | type `file` is a stretch for the network; see questions |
| `dm.remote_cache.io_failure` | `file/cache-unavailable` | | environment, arguably **not author-facing** |
| `internal.bug` | `internal/bug` | error | **not author-facing**: keep as the one honest catch-all for defects |
| `internal.serialization` | `internal/serialization` | error | **not author-facing** |

### Catch-alls

| code | what it hides |
|---|---|
| `dm.compose.failure` | "a composition failure no narrower code classifies" |
| `dm.compose.warning` | "a composition warning whose producer declares no code" |
| `composition.failed` | everything else in Claudine; gallery case 12 |
| `dm.reference.failure` | any unresolved file reference |
| `dm.transclusion.failure` | any non-content transclusion failure |
| `dm.shell.failure` | failed, timed out, or refused |
| `dm.lifecycle.failure` | any lifecycle event failure |
| `dm.schema.slot_failed`, `composition.schema_slot_failed` | template-type failures with no narrower code |
| `composition.schema_validation` | a list of input problems under one code |

Possible catch-alls, to check: `dm.expression.evaluation_failure`,
`dm.normalization.validation_failed`, `dm.host.registration`,
`composition.lifecycle_invalid`, `provider.stream_error`.

### Not codes

Strings that look like codes but are not reported as one:

- `dm.collection.untyped`: a policy selector prefix matching both `untyped_*_source` codes.
- `dm.expression.rewrite_concatenation`: a DMLS code-action discriminator.
- `dm.test.first`, `dm.test.warned`: test fixtures inside non-test files.

## Mistakes with no code

From the gallery corpus:

- **A key typo in a sequence step's `with:`** (`topc` for `topic`, case 11).
  Nothing reports `topc`; only the consequence, a missing `topic`, is
  reported. `input/possible-typo` (today `dm.schema.near_miss_key`) exists for
  frontmatter but is not applied to `with:`.
- **A sequence step with no `name`** (case 12) has no specific code; it
  lands in `composition.failed`.
- **A real Claudine run on a value of the wrong type** (case 9) and **on an
  undefined value** (case 1) launches the provider. The codes exist; the
  disagreement is about severity, not classification.

## Questions for the author

1. **`input` versus `schema`.** Should a value failing a schema
   (`input/missing-required`) be a different type from a schema that is itself
   wrong (`schema/syntax`)? The split matches who must act (the caller or the
   schema's author), but it puts "schema" errors in two places.
2. **Is `permission` a type, or a subtype under each activity?**
   `permission/shell-refused` lets a handler catch every approval problem with
   one `err.type` test; `shell/not-approved` keeps it with the shell's other
   failures.
3. **Do the same mistakes on different surfaces collapse to one
   classification even when severity differs?** `dm.schema.type_mismatch`
   (error in `md`) and `composition.optional_dropped` (warning in Claudine) are
   one mistake today. This inventory assumes yes, with severity in context.
4. **Directive options:** one `directive/invalid-option` with the directive
   and option in its detail, or a type per directive (`toc/invalid-level`)?
5. **Notices** (`dm.check.not_checked`, `dm.config.created`,
   `dm.host.foreign_document`, `dm.hash.*`): are info entries classified too,
   or does the taxonomy cover only problems?
6. **Smaller naming calls:** `guard` and `limit` as one type or two;
   `file` covering the network; `heading` as its own type; and whether "template"
   is the right author word for schema slots.
