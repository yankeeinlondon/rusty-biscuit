# Mapping A: construct first

Variant A of the classification, for comparison with the other variants. It is
built from the inventory in `../classification.md` (every current code, as of
2026-11-30) and changes nothing there.

## Premise

- **type** is the construct the author wrote (`interpolate`, `transclude`,
  `directive`, `sequence`, `schema`, …) or the outside thing involved
  (`provider`, `guard`, `file`, `command`, …).
- **subtype** is what went wrong, and **the same mistake gets the same
  subtype name in every type**: `syntax`, `missing-file`, `undefined-value`,
  `not-approved`, `unknown-key`, `deprecated`, `cycle`. A handler can then
  catch one kind of mistake everywhere with one `err.subtype` test, or
  everything about one construct with one `err.type` test.
- Severity is not part of the classification; it comes from context.

### Changes from the inventory

To follow the premise consistently, this variant changes these inventory
classifications (each moved row says `inventory: …` in its notes):

| inventory | here | why |
|---|---|---|
| `permission/shell-refused` | `shell/not-approved` | no `permission` type: approval is a subtype of the construct that needed it |
| `permission/remote-read` | `transclude/not-approved` | as above |
| `permission/schema-read`, `permission/schema-read-denied`, `permission/network-denied` | `schema/not-approved` | as above; denied versus not asked is detail (`reason`) |
| `interpolate/undefined-member`, `interpolate/unknown-context-value` | `interpolate/undefined-value` | the author sees the same empty value and makes the same fix |
| `host/value-only-at-run-time` | `host/undefined-value` | shared subtype |
| `sequence/missing-step-file`, `link/missing-target`, `link/missing-image` | `sequence/missing-file`, `link/missing-file` | shared subtype; image versus document is detail |
| `link/legacy-title`, `input/removed-key` | `link/deprecated`, `input/deprecated` | shared with `style/deprecated` |
| `data/unreadable-content`, `shell/invalid-suffix`, `schema/template-syntax`, `command/invalid-arguments` | `data/syntax`, `shell/syntax`, `schema/syntax`, `command/syntax` | shared subtype |
| `schema/template-cycle` | `schema/cycle` | shared with `transclude/cycle` |

The `permission` type is gone, leaving 25 types. Placements the inventory left
open ("X or Y") use its first choice, noted in the row.

## Mapping

One section per type.
Under each subtype, `raised by` names where the code reaches an author:
`md` (the Darkmatter CLI and library), `DMLS` (the editor), `Claudine dry`
(`--dry-run`) or `Claudine real` (a real run). It is computed from where
the code is defined and from the gallery, so treat it as a lead, not a
guarantee. Flags in notes: **catch-all**, **dup** (another code reports
the same mistake), **info** (a notice, not a problem), **not
author-facing**, and `?` (not established).

### interpolate

You put a value into your text with double braces, and the value could not be found, read, or written out the way you wrote it. These are about the values in your prose and frontmatter strings.

#### interpolate/undefined-value

You used a name in double braces that has no value: your document neither declares nor receives it (`nmae`), its parent value has no such field (`author.nmae`), or it is an unknown `ctx.` value. It was left empty. It may be a typo, or a value you meant to be optional.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.expression.undeclared_property` | md, DMLS, Claudine dry | warning | a bare name with no frontmatter key, schema property, namespace, or function. Also fires inside conditions: `condition/undefined-value` if the author wants them apart |
| `dm.expression.undeclared_member` | md, DMLS | warning | inventory: `interpolate/undefined-member`. `a.b` where `a`'s known type has no `b` |
| `dm.expression.unknown_context_variable` | md | warning | inventory: `interpolate/unknown-context-value`. an unknown `ctx.*` name |

#### interpolate/unavailable-here

You read a value that does not exist at this point, such as `err` outside a failure handler. Your editor flags it.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.expression.unavailable_global` | DMLS |  | DMLS: `err` read outside an error event |

#### interpolate/syntax

A value in double braces could not be read as written, for example an unclosed call. Today the same codes also cover a broken `when=` condition (gallery case 07), which belongs under `condition/syntax`.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.expression.parse_failure` | md, Claudine dry |  | proposal: `interpolate/syntax` or `condition/syntax`, split by surface: gallery cases 02 (text) and 07 (`when=`) share this code today. **dup** of `dm.expression.malformed` and `composition.expression_invalid` |
| `dm.expression.malformed` | DMLS |  | proposal: as `dm.expression.parse_failure`, split by surface. DMLS's name for the same parse failure. **dup** |
| `composition.expression_invalid` | Claudine real | error | proposal: as `dm.expression.parse_failure`, split by surface. Claudine's name for it. **dup**, and detail is free text (`message`) |

#### interpolate/evaluation-failed

A value in double braces was read correctly but could not be worked out when the document ran. What an author does to cause this is not yet established.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.expression.evaluation_failure` | md, DMLS |  | ? "lenient evaluation failure": what an author did to cause it is not established. Likely **catch-all** |

#### interpolate/inside-quoted-text

You put a double-brace value inside quoted text in a lifecycle handler, where it is never filled in and will appear literally. Your editor flags it.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.expression.nested_span_in_literal` | DMLS |  | DMLS: an interpolation span inside a quoted lifecycle string, never interpolated |

#### interpolate/invalid-spread

You spread a value with `...x`, but `x` is not an object, so there is nothing to spread.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.expression.invalid_spread_operand` | md, DMLS | error | `...x` where `x` is not an object or null |

### condition

You wrote a test that decides whether something happens: a `when=` on a `::block`, or a `when:` on a lifecycle handler. The test itself could not be read or does not work as written. A condition that reads an undefined value may later get its own `condition/undefined-value`; today it shares `interpolate/undefined-value`.

#### condition/syntax

A `when=` or `when:` test could not be read as written. No code of its own today: these are reported under the codes listed in `interpolate/syntax`.

No code of its own today.

### function

You called a function inside a value, such as `upper(name)` or `file_exists(…)`, and the call is wrong: the function does not exist, or what you passed it does not fit.

#### function/unknown

You called a function that does not exist, perhaps a typo of one that does.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.expression.unknown_function` | md, DMLS |  | **dup** of `composition.unknown_function` |
| `composition.unknown_function` | Claudine real | error | **dup** |

#### function/wrong-arguments

You called a real function with arguments of the wrong type or number, so the document is rejected.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.expression.incompatible_call` | md, DMLS | error | wrong argument type or count, or ambiguous overload |

#### function/argument-may-not-fit

You passed a function a value that might not fit, for example one that may be empty. It runs, but may fail or misbehave.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.expression.uncertain_call` | md, DMLS | warning | an argument that might not bind |

#### function/always-false

You wrote a call that can never be true, such as checking whether a malformed path exists, so whatever depends on it never happens.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.expression.always_false_call` | md, DMLS | warning | e.g. `file_exists("https://")` |

### data

You loaded a data file (YAML, JSON, CSV, …) with `load_data`, and the file or the shape you said it has does not work.

#### data/unsupported-format

You loaded a file whose extension names no data format Darkmatter reads.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.data.unsupported_format` | md |  |  |

#### data/syntax

You loaded a data file whose content is not valid in its own format, for example broken YAML.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.data.malformed` | md, DMLS |  | inventory: `data/unreadable-content`. the file does not parse in its format |

#### data/wrong-shape

The data loaded, but does not match the type you said it has with `as`.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.data.contract_mismatch` | md |  | parsed data does not satisfy `as` |

#### data/as-not-a-list

The type you gave with `as` is not a list or mapping, so the data cannot be loaded into it.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.data.not_a_container` | md, DMLS | error | `as` names no container type |

#### data/ambiguous-rows

The type you gave a CSV or TSV file with `as` could describe its rows in more than one way, so the rows cannot be read.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.data.row_shape_conflict` | md |  | `as` cannot pick one CSV/TSV row shape |

#### data/local-type-not-allowed

You described the data with a type from this document (`Name@this`), which a data file cannot use.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.data.this_import_rejected` | md |  | `as` names `Name@this` |

#### data/invalid-option

You gave `load_data` an option it cannot use, such as a bad delimiter, or a table option on a format that is not a table.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.data.invalid_options` | md |  | delimiter or tabular option problems |

### collection

You repeated part of your document over a list with `::map` or `::filter`, and the list, or what you asked to do with each item, does not work.

#### collection/invalid-callback

The expression you gave `::map` or `::filter` to run for each item cannot be read, or reuses a name that is reserved.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.expression.invalid_callback` | md, DMLS |  | callback that does not parse or binds a protected name |

#### collection/syntax

The `::map` or `::filter` block itself is written wrong: its region, header, or options.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.collection.malformed` | md |  | invalid region, header, or options |

#### collection/untyped-source

You repeated over a value whose type does not say it is a list, so Darkmatter cannot check what each item is.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.collection.untyped_map_source` | md, DMLS |  | `::map` source with no iterable declaration; detail `directive` separates map and filter |
| `dm.collection.untyped_filter_source` | md, DMLS |  | as above |

#### collection/not-iterable

You repeated over something that is not a list, such as a single value.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.collection.invalid_source` | md, DMLS |  |  |

#### collection/pattern-mismatch

The names you gave each item's parts do not fit what the items actually are.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.collection.pattern_mismatch` | md, DMLS |  | destructuring does not fit |

#### collection/invalid-sort-key

You sorted by something that is not a number or a string, or that mixes the two.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.collection.invalid_sort_key` | md, DMLS |  |  |

#### collection/callback-failed

The expression run for each item failed on one of them.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.collection.callback_failed` | md |  | carries an underlying typed cause; may be better reported as that cause |

### transclude

You pulled another file into this one: `::file`, `::code`, a `prologue` or `epilogue`, or remote content. The file could not be found, was not approved for reading, or could not be included as written.

#### transclude/missing-file

You pulled in a file (`::file`, `::code`, a `prologue` or `epilogue`) that does not exist where you said it is. Gallery cases 03 and 04.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.reference.missing_transclusion` | md, Claudine dry |  | gallery cases 03 and 04. **dup** of `dm.transclusion.broken_path` and `composition.invalid_file_reference` |
| `dm.transclusion.broken_path` | DMLS |  | DMLS's name. **dup** |
| `composition.invalid_file_reference` | Claudine real | error | proposal: `transclude/missing-file`, or by `failure` detail. one code for every file reference in Claudine (proxy, expressions, schemas, transclusion); its `failure` detail (`invalid_syntax`, `missing_context`, `no_match`, `permission_io`, `unsupported_remote`) is effectively the subtype. **dup**, and needs splitting by surface too |

#### transclude/cycle

Files you pulled in end up pulling in each other, so including them would never end.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.transclusion.cycle` | DMLS |  |  |

#### transclude/target-may-be-null

The file you pull in comes from a value that may be empty when the document runs. Your editor flags it.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.transclusion.nullable_target` | DMLS |  | DMLS |

#### transclude/section-not-ready

You pulled in a section of a file that does not exist yet, because it is produced by a command in the frontmatter that has not run.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.transclusion.pending_section_target` | md |  | a section cannot supply a target before a frontmatter command runs |

#### transclude/not-approved

You pulled in remote content from a site that needs your approval, and none was given.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.transclusion.remote_needs_approval` | md |  | inventory: `permission/remote-read`. |

#### transclude/invalid-set

A `set=` on a `::file` line could not be applied, so it was skipped while the others still applied.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.transclusion.invalid_frontmatter_assignment` | md |  | an invalid `set=` on `::file`, skipped |

#### transclude/set-twice

A `::file` line sets the same value twice; the last one wins.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.transclusion.reassigned_frontmatter_property` | md |  | rightmost wins |

#### transclude/skipped-symlink

A file pattern matched a link that points outside your files, so that file was left out.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.glob.skipped_symlink` | md | warning | shared by `find_files()` and `::file-links` |

### link

You linked to something, such as another document, a heading, or an image, and the link points nowhere or is written in a form that is not understood.

#### link/missing-file

You linked to a document, or showed an image, that does not exist where the link says.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.reference.missing_hyperlink` | md |  | inventory: `link/missing-target`. **dup** of `dm.links.broken_path` |
| `dm.links.broken_path` | DMLS |  | inventory: `link/missing-target`. DMLS. **dup** |
| `dm.reference.missing_image` | md |  | inventory: `link/missing-image`. |

#### link/missing-anchor

You linked to a heading (`#section`) that the target document does not have.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.links.missing_anchor` | DMLS |  |  |

#### link/duplicate-anchor

Two of your headings produce the same link anchor, so a link to one may land on the other.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.links.duplicate_heading` | DMLS |  | two headings with one slug |

#### link/malformed-title

A link's title is written in the structured form but cannot be read, so it is treated as plain text.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.link.malformed_structured_title` | md |  |  |

#### link/deprecated

A link's title uses an older structured form that is no longer preferred.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.link.legacy_structured_title` | md |  | inventory: `link/legacy-title`. |

#### link/unknown-code-language

You labeled a code block with a language that is not recognized. Your editor flags it. The type for this is unsettled.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.fence.unknown_language` | DMLS |  | proposal uncertain (`?`). ? DMLS: fenced-code info string no grammar recognizes. No good type yet |

### directive

You wrote a `::` directive, and its syntax or one of its options is wrong: it is unknown, not closed, or given a value it cannot take.

#### directive/syntax

A `::` directive could not be read as written, for example a block that is never closed (gallery case 06).

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.directive.parse_failure` | md, Claudine dry |  | proposal: `directive/syntax`, or the split into `directive/unclosed` and its siblings. gallery case 06 (an unclosed `::block`) gets this in `md` but `unclosed_block` in DMLS. **dup** and should split |
| `dm.directive.malformed_disclosure` | DMLS |  |  |

#### directive/unclosed

You opened a `::block` (or a similar block) and never closed it. Your editor reports it this way; `md` today reports it as `directive/syntax`.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.directive.unclosed_block` | DMLS |  | DMLS |

#### directive/unmatched-end

You wrote a closing `::end-block` with no block open.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.directive.unmatched_end` | DMLS |  | DMLS |

#### directive/unknown

You wrote a `::` directive name that does not exist, perhaps a typo.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.directive.unknown` | DMLS |  | DMLS |

#### directive/unknown-option

You gave a directive an option it does not have.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.directive.malformed_option` | DMLS |  | DMLS: "an option key a directive does not recognize" |

#### directive/invalid-option

You gave a directive's option a value it cannot take, such as a heading level outside 1–6 or a pattern that does not compile.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.directive.invalid_option_value` | DMLS |  | DMLS |
| `dm.toc_linking.invalid_level` | md |  | detail: `directive: toc-linking`, `option: level` |
| `dm.toc_linking.invalid_cleanup` | md |  | as above |
| `dm.toc_linking.invalid_filter` | md |  | as above |
| `dm.file_links.invalid_depth` | md |  | as above |
| `dm.file_links.invalid_glob` | md |  | as above |
| `dm.file_links.not_a_directory` | md |  | as above, or `transclude/not-a-directory` |

#### directive/needs-a-file

You used `::file-links` in a document that is not a file on disk, so there is no folder to list.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.file_links.missing_source` | md |  | `::file-links` in a document with no source file |

### heading

Your headings, after other files were pulled in and re-leveled, no longer fit: too deep, or not structured the way the document requires.

#### heading/too-deep

A file you pulled in has headings that, once moved under yours, would be deeper than level 6, so they became bold text.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.transclusion.heading_overflow` | md |  | a transcluded heading past H6 became bold text. **dup** with `dm.normalization.level_overflow` from the author's seat |
| `dm.normalization.level_overflow` | md |  |  |

#### heading/structure

Your headings break a structure rule the document requires.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.normalization.validation_failed` | md |  | "a heading structure rule was violated": possibly a **catch-all** over several rules |

### frontmatter

The YAML block at the top of your document could not be read, or uses a key that is reserved.

#### frontmatter/syntax

The YAML at the top of your document is not valid YAML. Gallery case 05.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.frontmatter.yaml_parse` | md, DMLS, Claudine dry |  | gallery case 05. **dup** of `composition.frontmatter_parse` |
| `composition.frontmatter_parse` | Claudine real | error | **dup** |

#### frontmatter/reserved-key

You set `ctx` in your frontmatter, a name that is reserved, so your value was replaced.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.context.ctx_override` | md |  | a non-object `ctx` value replaced by the run's context |

### input

The values your document receives, from its own frontmatter, the command line, or a sequence step, do not satisfy its `$schema`: something required is missing, has the wrong type, or is not declared.

#### input/missing-required

Your document requires a value (for example `topic`) and nothing supplied it. Gallery case 08.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.missing_required` | md, DMLS |  | gallery case 08. Built by `simplified-schema` validation of the document. **dup**: Claudine's dry run builds its own `composition.missing_properties` in `claudine/lib/src/composition/schema/classify.rs`, a separate check |
| `composition.missing_properties` | Claudine dry, Claudine real | error | **dup** |

#### input/wrong-type

A value does not have the type the schema declares, for example `count: abc` for a number. `md` stops; a Claudine run drops the value and continues. Gallery case 09.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.type_mismatch` | md, DMLS |  | gallery case 09: `md` fails |
| `composition.optional_dropped` | Claudine dry, Claudine real | warning | gallery case 09: Claudine drops the value and runs. Same mistake, different code and severity |

#### input/out-of-range

A value has the right type but breaks a rule the schema sets, such as a range, a length, a pattern, or a list of allowed values.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.constraint` | md, DMLS |  | any non-type constraint: range, length, pattern, enum. Maybe split |

#### input/unknown-key

You supplied a value the schema does not declare.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.unknown_key` | md, DMLS |  |  |

#### input/possible-typo

You supplied a value the schema does not declare, and its name is close to one it does, so it is probably a typo.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.near_miss_key` | md, DMLS |  | an undeclared key resembling a declared one. Gallery case 11's `topc` gets nothing (see below) |

#### input/deprecated

You supplied a value the schema says has been removed.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.removed_key` | md, DMLS |  | inventory: `input/removed-key`. |

#### input/invalid-file

A value declared as a file is not a valid file reference, or names no matching file.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.invalid_file_reference` | md, DMLS |  | a `file(...)` value that does not parse, resolve, or match |

#### input/file-choice-needed

A file name matches several files, and a real run would ask you which one to use. Only the dry run reports it.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.file_choice_pending` | Claudine dry, Claudine real | warning | dry run: a real run would ask which file |

### schema

The schema itself is wrong: your `$schema`, a schema file, a type definition, a template type, or a trigger cannot be read, used, or approved. This is about the rules, not the values checked against them.

#### schema/unresolvable

A schema your document points to could not be found or loaded.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.prepare` | md, DMLS |  | e.g. "could not resolve `$schema` reference". **dup** of `composition.schema_load` |
| `composition.schema_load` | Claudine real | error | **dup** |

#### schema/syntax

Your `$schema`, a property definition, or a template type's expression cannot be read as written.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.schema_parse` | Claudine real | error |  |
| `dm.schema.invalid_schema_shape` | DMLS |  | `$schema` value is not a valid shape |
| `dm.schema.slot_syntax` | md |  | inventory: `schema/template-syntax`. the 21 `slot_*` codes concern template types in a schema. "slot" is internal vocabulary; proposed `template-*` |

#### schema/invalid-type

A type you defined or referred to cannot be used: its name is unknown, it conflicts or refers to itself, or what it combines is not an object.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.invalid_type_definition` | DMLS |  | unknown name, conflict, cycle, bad composition target: maybe split |

#### schema/malformed-document

A standalone schema file is missing its `types` or is otherwise malformed.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.document_malformed` | DMLS |  | standalone schema envelope |

#### schema/missing-envelope

A schema file lacks the header that marks it as a schema.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.missing_simplified_envelope` | md |  | advisory |

#### schema/invalid-suggestion

A `suggest(...)` value in your schema does not itself satisfy the property's type or rules.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.invalid_suggestion` | DMLS |  |  |

#### schema/kind-rule

The document breaks a rule its kind defines beyond the schema's types.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.kind_check` | md, DMLS |  | a document-kind check beyond its definition |

#### schema/invalid-trigger

A schema trigger could not be loaded, so it was skipped and its schema is not applied.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.invalid_trigger` | md, DMLS | warning | discovery skipped the trigger |

#### schema/callable-catalog

A catalog of functions or mutations is written in a form that cannot be used.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.callable_catalog` | md, DMLS |  |  |

#### schema/template-forbidden-value

A template type reads a value a schema may not depend on, such as the document's own frontmatter or the current folder.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.slot_forbidden_binding` | md |  |  |

#### schema/template-forbidden-function

A template type calls a function a schema may never run.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.slot_forbidden_function` | md |  |  |

#### schema/template-wrong-shape

A template type produced a value of the wrong shape for where it stands.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.slot_wrong_shape` | md |  |  |

#### schema/template-empty

A list built from template types produced no members.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.slot_empty` | md |  |  |

#### schema/template-invalid-pattern

A template type produced a pattern that cannot be used.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.slot_pattern_rejected` | md |  |  |

#### schema/not-approved

A template type in your schema reads something that is not approved: no approval covers it, you denied it, or your settings deny network access. Why is in the detail.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.slot_approval_required` | md, DMLS |  | inventory: `permission/schema-read`. |
| `dm.schema.slot_denied` | md |  | inventory: `permission/schema-read-denied`. |
| `dm.schema.slot_network_denied` | md |  | inventory: `permission/network-denied`. shared with any other network denial |

#### schema/cycle

A template type in your schema needs itself to be worked out.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.slot_cycle` | md |  | inventory: `schema/template-cycle`. |

#### schema/template-not-allowed-here

You used a template type where none is allowed: in a baseline schema, an editor layer, or a kind definition.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.slot_not_allowed_in_baseline` | md, DMLS |  |  |
| `dm.schema.slot_not_allowed_in_kind` | md |  |  |

#### schema/template-not-a-type

A template type produced something that is not a type definition.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.slot_not_a_type` | md |  |  |

#### schema/template-nested

A template type produced a definition that holds another template of its own.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.slot_nested` | md |  |  |

#### schema/template-imports-template

A template type produced a definition that imports a type holding a template.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.slot_reachable` | md |  |  |

#### schema/template-local-type

A template type produced a definition naming a type local to its own file.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.slot_local_reference` | md |  |  |

#### schema/template-suffix-conflict

A template type's result conflicts with what you wrote after it.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.slot_suffix_conflict` | md |  |  |

#### schema/template-invalid-expansion

A template type's result cannot stand where you put it once filled in.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.slot_invalid_expansion` | md |  |  |

**No classification proposed yet** (left for the author):

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.slot_pending` | md, DMLS |  | **not author-facing**? slots not resolved for this run |
| `dm.schema.slot_canceled` | md |  | **not author-facing**: a newer editor request superseded it |

### style

You set how the document looks, with `style:` or a style file, and a setting is unknown, out of date, or has a value that cannot be used.

#### style/unknown-key

You set a `style:` key that does not exist.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.style.unknown_key` | md, DMLS |  |  |

#### style/deprecated

You used a `style:` key or inline style that is out of date; a replacement exists.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.style.deprecated` | md |  | **dup** of `dm.style.deprecated_key` |
| `dm.style.deprecated_key` | DMLS |  | DMLS. **dup** |

#### style/invalid-value

A style setting has a value that cannot be used, such as `max-width: abc`.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.style.invalid_value` | md |  |  |

#### style/conflict

You set the same style twice in two spellings, or two settings that contradict each other.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.style.conflict` | md |  | two spellings of one field |

#### style/empty-file

A style file sets nothing that applies.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.style.empty_file` | md |  |  |

#### style/not-a-mapping

A style file is not a set of keys and values.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.style.invalid_root` | md |  |  |

### shell

You ran a command from your document with `$( … )`, `::shell`, or `::shell-block`, and the command failed, took too long, was not approved to run, or was written in a form that is not accepted.

#### shell/timed-out

A command took too long and was replaced with empty text.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.shell.timeout_recovered` | md | warning | replaced by an empty string |

#### shell/syntax

A `$( … )` in your frontmatter is followed by a suffix that is not recognized or is repeated. Your editor flags it.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.shell.invalid_suffix` | DMLS |  | inventory: `shell/invalid-suffix`. DMLS: frontmatter `$( … )` suffix |

#### shell/failed

A command in your document ran and failed.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.shell_expansion` | Claudine real | error | ? check it is the same failure as `dm.shell.failure` |

#### shell/not-approved

A command in your document was not approved to run: you declined, it is blocked, no one could be asked, or it was a dry run. Why is in the detail.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.shell_approval` | Claudine dry, Claudine real | error | inventory: `permission/shell-refused`. its `reason` (declined, blacklisted, no handler, dry run) is detail. **dup** of `dm.security.disallowed_command` |
| `dm.security.disallowed_command` | DMLS |  | inventory: `permission/shell-refused`. DMLS. **dup** |

### lifecycle

You wrote lifecycle handlers (`failure:`, `success:`, `edit`, and so on), and a handler is written wrong, cannot do what it was asked, or was cancelled.

#### lifecycle/not-an-event-here

You wrote an event name that belongs to a host this document is not run by, so it is treated as plain data. Your editor flags it.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.lifecycle.unknown_host` | DMLS |  | a host-only event name used where the host does not apply, so it is data |

#### lifecycle/syntax

A lifecycle handler is written in a form that cannot be used.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.lifecycle_invalid` | Claudine real | error | free-text `message`; possibly a **catch-all** |

#### lifecycle/edit-failed

An `edit` handler could not open its file: no editor, no terminal, a refused file, or the editor failed.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.lifecycle_edit_failed` | Claudine real | error |  |

#### lifecycle/cancelled

Part of a group was cancelled before it finished.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.cancelled` | Claudine real | warning | a group leg cancelled |

### sequence

You wrote a sequence: a document whose steps each run a prompt or another document. A step, or the sequence as a whole, is not shaped the way a sequence must be.

#### sequence/missing-file

A step in your sequence names a prompt or document that does not exist. Gallery case 10.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.reference.missing_document` | md, Claudine dry |  | inventory: `sequence/missing-step-file`. gallery case 10; a Claudine `prompt:`/`task:`/`group:`/`sequence:` target |

#### sequence/no-steps-declared

You ran a file as a sequence, but it declares no `sequence` list.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.sequence_undefined` | Claudine dry, Claudine real | error |  |

#### sequence/not-a-list

Your `sequence` is neither a list of steps nor a file reference.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.sequence_shape` | Claudine dry, Claudine real | error |  |

#### sequence/step-does-nothing

A step names nothing to run, and its document has no body to run either.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.no_executable` | Claudine dry, Claudine real | error |  |

#### sequence/step-does-too-much

A step names more than one thing to run.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.multiple_executables` | Claudine dry, Claudine real | error |  |

#### sequence/wrong-document-kind

A step runs a document of the wrong kind for how it is called, or a file that is not Markdown.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.operation_mismatch` | Claudine dry, Claudine real | error |  |

#### sequence/option-not-allowed

A step uses an option its form does not take, such as `with:` on a `task:` reference.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.task_option_invalid` | Claudine dry, Claudine real | error |  |

#### sequence/invalid-target

A step's target is not a plain file reference.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.task_target_invalid` | Claudine dry, Claudine real | error |  |

#### sequence/invalid-default-values

A step's `default-values:` is not a set of keys and values, or uses a reserved key.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.default_values_invalid` | Claudine dry, Claudine real | error |  |

#### sequence/agent-key-ignored

You set `agent:` or `model:` on a step where it is read as data and does not choose anything.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.selection_key_as_data` | Claudine dry, Claudine real | error | a step-level `agent:`/`model:` read as data |

**No classification proposed yet** (left for the author):

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.check.not_checked` | md, Claudine dry | info | **info**: a check that could not run. Belongs to the report, not the taxonomy? |

### provider

You asked an agent CLI (Claude Code, Codex, Goose, …) to run your prompt, and choosing it, starting it, or keeping it running went wrong. This includes your account's limits with that provider.

#### provider/none-chosen

Nothing chose which agent CLI to run: no flag, no setting, no frontmatter.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.provider_unresolved` | Claudine dry, Claudine real | error |  |

#### provider/unknown

You named an agent CLI that Claudine does not know.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.provider_unknown` | Claudine dry, Claudine real | error |  |

#### provider/not-installed

The agent CLI you chose is not installed or not on your `PATH`.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.provider_not_installed` | Claudine dry, Claudine real | error | **dup** of `provider.unavailable`? |
| `provider.unavailable` | Claudine real | error |  |

#### provider/model-required

The agent CLI needs a model for this run and none was given or found.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.model_required` | Claudine dry, Claudine real | error |  |

#### provider/cannot-capture-interactive

This agent CLI cannot run interactively for `inline-compose`, because its final answer cannot be captured.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.inline_interactive_unsupported` | Claudine dry, Claudine real | error |  |

#### provider/launch-failed

The agent CLI could not be started.

| code | raised by | sev | notes |
|---|---|---|---|
| `provider.launch_failed` | Claudine real | error |  |

#### provider/exited

The agent CLI stopped unexpectedly.

| code | raised by | sev | notes |
|---|---|---|---|
| `provider.exited` | Claudine real | error |  |

#### provider/interrupted

The run was interrupted, for example by Ctrl-C.

| code | raised by | sev | notes |
|---|---|---|---|
| `provider.interrupted` | Claudine real | error |  |

#### provider/unreadable-output

The agent CLI's output could not be read.

| code | raised by | sev | notes |
|---|---|---|---|
| `provider.stream_error` | Claudine real | error | carries `raw`; may be a **catch-all** |

#### provider/context-nearly-full

The agent's working memory for this session is nearly full.

| code | raised by | sev | notes |
|---|---|---|---|
| `provider.context_pressure` | Claudine real | warning |  |

#### provider/abandoned-subagents

The agent abandoned work it had handed to sub-agents and then exited.

| code | raised by | sev | notes |
|---|---|---|---|
| `provider.incomplete_subagents` | Claudine real | error |  |

#### provider/mode-unsupported

You asked for a mode, such as a repository or MCP setting, this agent CLI cannot run in.

| code | raised by | sev | notes |
|---|---|---|---|
| `provider.overlay_unsupported` | Claudine real | error |  |

#### provider/mode-setup-failed

Setting up the mode you asked for failed before the agent started.

| code | raised by | sev | notes |
|---|---|---|---|
| `provider.overlay_failed` | Claudine real | error |  |

#### provider/not-authenticated

You are not signed in to the agent's provider, or your credentials are no longer valid.

| code | raised by | sev | notes |
|---|---|---|---|
| `auth.invalid` | Claudine real | error |  |

#### provider/not-permitted

Your account with the provider is not allowed to do what was asked.

| code | raised by | sev | notes |
|---|---|---|---|
| `auth.permission` | Claudine real | error |  |

#### provider/rate-limit

The provider is limiting how fast you can make requests; it tells you when you can try again.

| code | raised by | sev | notes |
|---|---|---|---|
| `cap.rate_limit` | Claudine real | error |  |

#### provider/plan-cap

You reached your plan's usage limit with the provider; it tells you when it resets.

| code | raised by | sev | notes |
|---|---|---|---|
| `cap.plan_limit` | Claudine real | error | the reference image's example; `limit_kind` detail separates weekly and 5-hour, or they become subtypes (`provider/weekly-cap`, as in `event.md`) |

#### provider/billing

The provider refused because of a billing problem on your account.

| code | raised by | sev | notes |
|---|---|---|---|
| `cap.billing` | Claudine real | error |  |

### guard

Claudine stopped the agent on your behalf: it ran too long, went silent, produced too much, repeated itself, or met the exit condition you set.

#### guard/silent-too-long

The agent produced nothing for longer than the step allows, so Claudine stopped it.

| code | raised by | sev | notes |
|---|---|---|---|
| `timeout.step_silence` | Claudine real | error |  |

#### guard/ran-too-long

The agent ran longer than the run allows, so Claudine stopped it.

| code | raised by | sev | notes |
|---|---|---|---|
| `timeout.wall_clock` | Claudine real | error |  |

#### guard/too-much-output

The agent produced more output than allowed, so Claudine stopped it.

| code | raised by | sev | notes |
|---|---|---|---|
| `runaway.volume` | Claudine real | error |  |

#### guard/repeating

The agent kept repeating itself, so Claudine stopped it.

| code | raised by | sev | notes |
|---|---|---|---|
| `runaway.repetition` | Claudine real | error |  |

#### guard/exit-condition

The exit condition you set was met, so Claudine stopped the agent.

| code | raised by | sev | notes |
|---|---|---|---|
| `runaway.exit_expression` | Claudine real | error |  |

### result

You expected the agent's work to leave something behind, such as a written document, frontmatter, or file changes, and it did not.

#### result/empty-prompt

Once composed, your prompt is empty: it has no body, or every block was left out by its condition. The type for this is unsettled.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.compose.empty_body` | md |  | proposal uncertain (`?`). a composed body proven empty: every `::block` excluded, or no body. It is the author's document, so perhaps `directive/everything-excluded`; Claudine renders it as `ComposedBodyEmpty` |

#### result/unchanged

You expected the agent to write the document, and it left it empty or unchanged.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.body_unchanged` | Claudine real | error | `reason`: `empty` / `unchanged` |

#### result/invalid-frontmatter

The document the agent wrote has frontmatter that does not satisfy what you required of it.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.completion_schema` | Claudine real | error | **dup** from the author's seat with `document.invalid_frontmatter`? |
| `document.invalid_frontmatter` | Claudine real | error |  |

#### result/missing-frontmatter

The document the agent wrote lacks frontmatter you required.

| code | raised by | sev | notes |
|---|---|---|---|
| `document.missing_frontmatter` | Claudine real | error |  |

#### result/empty-document

The document the agent wrote is empty.

| code | raised by | sev | notes |
|---|---|---|---|
| `document.empty` | Claudine real | error |  |

#### result/unexpected-changes

The agent left files changed that you did not expect to change.

| code | raised by | sev | notes |
|---|---|---|---|
| `vcs.unexpected_dirty_files` | Claudine real | error |  |

#### result/unexpected-commits

The agent made commits you did not expect.

| code | raised by | sev | notes |
|---|---|---|---|
| `vcs.unexpected_commits` | Claudine real | error |  |

#### result/no-changes

You expected the agent to change files, and it did not.

| code | raised by | sev | notes |
|---|---|---|---|
| `vcs.missing_dirty_files` | Claudine real | error |  |

### limit

Composing your document needed more work than Darkmatter allows in one run, usually a list or expansion that grew too large.

#### limit/visits

Repeating over your lists visited more items than one run allows.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.iteration.visit_limit` | md |  |  |

#### limit/expansion-size

Repeating over your lists produced more text than one run allows.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.iteration.expansion_limit` | md |  |  |

### command

What you typed on the command line, such as an argument, a `name=value` setter, or a flag, is wrong or does not fit this document.

#### command/invalid-style-setter

A `style.…=` setting on the command line could not be applied.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.style.invalid_setter` | md |  | a `style.*` setter on the command line |

#### command/wrong-command-for-document

You ran a document with a command that does not fit it, for example `inline-compose` on a sequence.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.inline_sequence_mismatch` | Claudine dry, Claudine real | error |  |

#### command/unsupported-provider-argument

You passed the agent CLI an argument it does not accept.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.provider_tail_mismatch` | Claudine dry, Claudine real | error |  |

#### command/timeout-with-interactive

You set a timeout on a run that is interactive, where a timeout cannot apply.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.interactive_timeout_conflict` | Claudine dry, Claudine real | error |  |

#### command/syntax

The arguments you typed after the command could not be read.

| code | raised by | sev | notes |
|---|---|---|---|
| `composition.invalid_arguments` | Claudine dry, Claudine real | error | inventory: `command/invalid-arguments`. **dup** of `usage.invalid_argument`? |
| `usage.invalid_argument` | Claudine real | error | inventory: `command/invalid-arguments`. |

#### command/unsupported

You asked for something this command or provider does not support.

| code | raised by | sev | notes |
|---|---|---|---|
| `usage.unsupported` | Claudine real | error |  |

#### command/invalid-setter

A `name=value` you typed on the command line could not be applied to the document.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.setter.invalid` | md |  | `name=value` that could not be applied |
| `dm.compose.parameter_binding` | md |  | proposal uncertain (`?`). ? "a caller-supplied value did not bind to its parameter": a setter or a library caller |

#### command/fractional-width

You gave `--width` a fraction; it was rounded.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.output.fractional_width` | md | warning |  |

**No classification proposed yet** (left for the author):

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.hash.changed` | md | error | **info** really: the result of `md hash` comparing, not a mistake. Keep outside the taxonomy? |
| `dm.hash.no_stored_hash` | md | error | as above |

### config

A Claudine or Darkmatter configuration file is wrong, could not be saved, or was created or changed for you.

#### config/invalid-baseline-schema

The baseline schema `md schema validate` uses could not be loaded.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.schema.baseline` | md |  | `md schema validate` baseline load |

#### config/invalid

A configuration file could not be read, or a setting in it is invalid.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.config.invalid` | md |  | **dup** of `config.invalid` (different files, same author action) |
| `config.invalid` | Claudine real | error |  |

#### config/invalid-mcp-server

An MCP server entry in your Claudine configuration is invalid.

| code | raised by | sev | notes |
|---|---|---|---|
| `config.mcp_invalid` | Claudine real | error |  |

#### config/provider-default-unreadable

The default model a provider is configured with could not be read; Claudine continues without it.

| code | raised by | sev | notes |
|---|---|---|---|
| `config.provider_default_unreadable` | Claudine real | info |  |

#### config/invalid-reference

Your configuration points to a permissions file that is malformed, remote, or missing.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.config.reference` | md |  |  |

#### config/not-saved

An approval you gave could not be saved to your configuration.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.config.not_saved` | md |  |  |

**No classification proposed yet** (left for the author):

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.config.migration` | md, DMLS |  | **info**, temporary conversion notice |
| `dm.config.missing` | md, DMLS |  | **info**: no user config, defaults apply |
| `dm.config.created` | md |  | **info**: a default config was written |

### host

A tool registered with Darkmatter as a host (Claudine is one) has a registration that does not load or conflicts with another, or a document behaves differently outside that host.

#### host/incomplete-function-metadata

A function a host provides lacks the description needed to check calls to it. A defect in the host, not your document.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.expression.incomplete_analysis` | md, DMLS |  | **not author-facing** to a document author: a host function's metadata is incomplete |

#### host/registration-failed

A registered host could not be loaded, so documents are checked without it.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.host.registration` | md, DMLS |  | many causes in one code: possibly a **catch-all** |

#### host/ambiguous

Two registered hosts both claim the same document.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.host.ambiguous` | md |  |  |

#### host/trigger-conflict

Two triggers of one host disagree about the same document.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.host.trigger_conflict` | md, DMLS |  |  |

#### host/identifies-too-much

A host's rule for recognizing its documents is so broad it could claim documents that are not its own.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.host.identify_too_broad` | md | warning |  |

#### host/undefined-value

A value a host supplies only when it runs the document has no value when another tool, such as your editor or `md`, reads it.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.host.runtime_only` | md |  | inventory: `host/value-only-at-run-time`. |

**No classification proposed yet** (left for the author):

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.host.foreign_document` | md | info | **info**: `md compose` on a document a host owns |

### file

Reading or writing a file, or reaching the network, failed because of the machine you are on, not because of what you wrote.

#### file/cannot-open

The result could not be opened in the application meant to show it.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.output.open_failed` | md |  |  |

#### file/no-resolution-context

Your editor does not know where this document lives, so none of its file references can be checked.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.context.build_failure` | DMLS |  | DMLS, once per document |

#### file/unreadable

A file could not be read.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.input.read_failure` | md |  | **dup** of `io.read_failed` |
| `io.read_failed` | Claudine real | error |  |

#### file/not-writable

A file could not be written.

| code | raised by | sev | notes |
|---|---|---|---|
| `io.write_failed` | Claudine real | error |  |

#### file/permission-denied

The operating system refused access to a file.

| code | raised by | sev | notes |
|---|---|---|---|
| `io.permission_denied` | Claudine real | error |  |

#### file/network-unreachable

A network request failed.

| code | raised by | sev | notes |
|---|---|---|---|
| `io.network` | Claudine real | error | type `file` is a stretch for the network; see questions |

#### file/cache-unavailable

The local cache for remote content could not be read or written; the run continues without it.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.remote_cache.io_failure` | md |  | environment, arguably **not author-facing** |

### internal

Nothing you did: the tool has a defect. The message should say so and ask for a bug report.

#### internal/serialization

Output could not be written in the requested format. A defect, not your mistake.

| code | raised by | sev | notes |
|---|---|---|---|
| `dm.output.serialization_failed` | md |  | **not author-facing** |
| `internal.serialization` | Claudine real | error | **not author-facing** |

#### internal/bug

Something went wrong inside the tool.

| code | raised by | sev | notes |
|---|---|---|---|
| `internal.bug` | Claudine real | error | **not author-facing**: keep as the one honest catch-all for defects |

## Catch-alls

These codes hide several different mistakes and get no classification
until they are split. `where it should go` gives the proposal where one exists.

| code | raised by | sev | what it hides | where it should go |
|---|---|---|---|---|
| `dm.compose.failure` | md |  | a composition failure no narrower code classifies |  |
| `dm.compose.warning` | md |  | a composition warning whose producer declares no code |  |
| `dm.reference.failure` | md |  | **catch-all**: "a file reference failed to resolve" |  |
| `dm.transclusion.failure` | md |  | **catch-all**: "failed for a reason other than its content's own error" |  |
| `composition.schema_validation` | Claudine real | error | **catch-all** over a `problems` list; probably the gallery case 11 real-run message ("frontmatter did not satisfy the schema", never names `topic`) — not verified | split into the `input/*` rows |
| `dm.schema.slot_failed` | md |  | **catch-all**: "failed with no more specific code" |  |
| `composition.schema_slot_failed` | Claudine real | error | **catch-all**, wraps a `slot_code`; should surface that code's classification instead |  |
| `dm.shell.failure` | md |  | **catch-all**: "failed, timed out, or was refused" | `shell/failed`, `shell/timed-out`, `shell/not-approved` |
| `dm.lifecycle.failure` | md |  | **catch-all**: "a lifecycle event failed" |  |
| `composition.failed` | Claudine real | error | **catch-all**. Gallery case 12 (a step with no `name`) lands here; needs e.g. `sequence/unnamed-step` |  |

Possible catch-alls, to check (they stay mapped above):
`dm.expression.evaluation_failure`, `dm.normalization.validation_failed`,
`dm.host.registration`, `composition.lifecycle_invalid`, `provider.stream_error`.

## Not codes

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

## Handlers

The eight scenarios as `when:` tests on this variant. "One test" means a
single comparison catches the scenario; otherwise the list is given.

| # | scenario | `when:` | one test? | what it misses or over-catches |
|---|---|---|---|---|
| 1 | any undefined value anywhere | `err.subtype == 'undefined-value'` | yes | `interpolate/unavailable-here` (a value that exists, but not at that point) is separate by design |
| 2 | any missing file anywhere | `err.subtype == 'missing-file'` | yes, mostly | misses `schema/unresolvable` (a schema that could not be found *or* loaded) and `input/invalid-file`; the catch-all `dm.reference.failure` is unclassified |
| 3 | anything wrong in a sequence | `err.type == 'sequence'` | yes, for the sequence's own shape | a step's *values* are `input/*` (gallery case 11) and its prompt's own mistakes keep their construct type; catching "anything during a sequence" needs the trail, not the classification. Case 12 is still the catch-all `composition.failed` |
| 4 | the provider hit an account or usage limit | `err.type == 'provider' && (err.subtype == 'rate-limit' \|\| err.subtype == 'plan-cap' \|\| err.subtype == 'billing')` | **no**: a list of three | a shared subtype (`usage-limit`, with the kind as detail) would make it one test, at the cost of the distinction the reference image draws (`provider/plan-cap`) |
| 5 | anything that needed an approval | `err.subtype == 'not-approved'` | yes | relies on folding `permission` into each construct |
| 6 | any syntax error in anything the author wrote | `err.subtype == 'syntax'` | yes, mostly | also catches `command/syntax` (typed, not written in a document); misses `sequence/not-a-list`, `style/not-a-mapping`, `directive/unclosed` and `directive/unmatched-end`, which are structure mistakes under other names |
| 7 | anything Claudine's run guards stopped | `err.type == 'guard'` | yes | Darkmatter's work limits are `limit/*`, separate |
| 8 | any problem with inputs supplied to a document | `err.type == 'input'` | yes | values a sequence step passes and command-line setters both land here; a setter that cannot be applied at all is `command/invalid-setter` |
