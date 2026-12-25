---
title: 'Missing File for Parameter{{ err.detail.consequence == "dropped" && err.detail.pointer ? ": " + err.detail.pointer : err.detail.property ? ": " + err.detail.property : err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    certain: lifecycle
    schema_path: report
    schema_default.path: report
    data_location.line: report
    data_location.column: report
    data_location.byte_offset: report
    validation_problems[].code: lifecycle
    validation_problems[].origin: lifecycle
    validation_problems[].schema_path: report
    validation_problems[].location.file: report
    validation_problems[].location.line: report
    validation_problems[].location.column: report
    validation_problems[].location.section: report
    validation_problems[].arm_index: report
    validation_problems[].union_rules[].arm: report
    validation_problems[].union_rules[].kind: report
    validation_problems[].union_rules[].expected_type: report
    validation_problems[].union_rules[].minimum: report
    validation_problems[].union_rules[].pattern: report
    validation_problems[].schema_default.path: report
    validation_problems[].description: report
    failure: report
    resolution.kind: report
    resolution.effective_kind: report
    resolution.repository_root: report
    resolution.resolved: report
    resolution.candidates[].path: report
    resolution.candidates[].provenance: report
    resolution.candidates[].disposition: report
    validation_problems[].keyword.expected: report
    validation_problems[].keyword.found: report
    validation_problems[].keyword.name: report
    validation_problems[].keyword.arm: report
    validation_problems[].keyword.actual_type: report
    validation_problems[].keyword.construct: report
    validation_problems[].keyword.inner: report
    validation_problems[].keyword.type_name: report
    validation_problems[].keyword.option: report
    validation_problems[].keyword.other: report
    validation_problems[].keyword.count: report
    validation_problems[].keyword.limit: report
    validation_problems[].keyword.position: report
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(invalid_file_reference, missing_document, document_argument, system_prompt_file_not_found, system_prompt_file_unresolvable, path_resolution_failed, file_reference_unresolvable, file_not_found, file_reference_no_match; required) -> what was wrong, as a token a lifecycle handler can match
        property: string -> the property or argument that names the file
        reference: string -> the path or reference as written
        failure: enum(invalid-reference, missing-context, no-match, io, unsupported-remote, invalid_syntax, missing_context, no_match, unsupported_remote, permission_io) -> the resolver's class of failure
        resolver: enum(missing_environment_variable) -> the resolver rule that refused a command-line argument, where the failure class alone does not name the repair
        variable: string -> the environment variable the reference reads
        via: enum(with, setter, directive_set, lifecycle_set, lifecycle_action, parent, state, default, data, caller, schema-default, frontmatter, body, condition, composition, environment, config) -> where the value came from
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        edit_path: string -> the property path an edit command was asked to set, when the edit was refused
        consequence: enum(dropped, replaced) -> what the run did with the value instead of failing
        stage: enum(pre_validation, composition, post_shell_expansion) -> the point in the run where the optional value was discarded
        pointer: string -> for a discarded optional value, the JSON pointer of the member that names the file
        suggestions: string[] -> files nearby with a similar name
        payload: string -> the path an `@` reference names, without its sigil
        searched: "{ tier: enum(standard, configured; required), path: string(required) }[] -> the directories an `@` reference searched, in order; `configured` marks one this context adds to the standard `@` roots"
        choice: enum(not_interactive, no_matches, too_many) -> why a real run cannot ask which file a partial name means
        literal_glob: boolean -> the reference holds a glob character, which a file reference reads literally
        setter: string -> the style setter the argument looks like a misspelling of
        resolution: >-
            { kind: enum(explicit_relative, implicit_relative, absolute, magic, repository_root, repository_scoped, home, vault, url), effective_kind: enum(explicit_relative, implicit_relative, absolute, magic, repository_root, repository_scoped, home, vault, url), base_dir: string, repository_root: string,
            candidates: { path: string(required), provenance: enum(repository, source, package_root, package_area, home, magic, vault, absolute, local_root; required), disposition: enum(missing, non_file, matched, io, search_root; required) }[], resolved: string }
            -> the resolver's probe: where it looked, in order
        certain: boolean -> whether the problem is proven rather than inferred
        schema_path: string -> where the failing rule sits in the compiled schema
        schema_default:
            $constraints: {closed: true}
            path: string(required)
            schema_location: string(required)
            schema_file: string
        data_location:
            $constraints: {closed: true}
            file: string(required) -> the data file that holds the failing value
            pointer: string -> the value's JSON pointer inside that file
            line: number(integer)
            column: number(integer)
            byte_offset: number(integer)
        validation_problems: >-
            { code: enum(parameters/invalid-type, parameters/invalid-value, parameters/malformed-path, parameters/missing-file, parameters/missing, parameters/removed, parameters/unknown, schema/malformed, system/file/not-readable; required), reason: enum(missing_required, type_mismatch, constraint_violation, kind_check, unknown_key, near_miss_key, removed_key, invalid_file_reference, default_preparation_failed; required),
            property: string(required), via: enum(with, setter, directive_set, lifecycle_set, lifecycle_action, parent, state, default, data, caller, schema-default, frontmatter, body, condition, composition, environment, config), origin: enum(author, caller, provider, environment, internal),
            schema_path: string, location: { file: string(required), line: number(integer), column: number(integer), section: string },
            arm_index: number(integer), description: string, validator_message: string, replacement: string,
            keyword: { rule: enum(integer_magnitude, url_scheme, match_arm, datetime_format, time_format, declaration_unparsed, declaration_form, declaration_not_required, declaration_not_container, declaration_not_mapping, declaration_missing_property, error_record), allowed: string[], expected: string[], found: string, name: string, arm: number(integer), actual_type: string, grammar: enum(unexpected, unclosed, missing, argument_count, no_arguments, missing_arguments, unknown_option, option_not_valid, option_order, invalid_argument, duplicate, conflict, required_after_optional, not_last, optional_not_allowed, union_not_allowed, not_allowed, nesting_limit, invalid_value, slot_position, removed, built_in_type, invalid_expression, wrong_shape, narrows_returns, narrows_unknown_parameter, narrows_rest_parameter, narrows_family, narrows_missing_overload, narrows_differing_overloads), construct: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern), inner: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern), type_name: string, option: string, other: string, count: number(integer), limit: number(integer), position: enum(property_type, tuple_element, tuple_spread, function_parameter, function_return, function_narrows, property_declaration, root, root_union_arm, property_key, pattern_key, import_path, type_name) },
            offending_properties: string[], suggestions: string[], reference: string, failure: enum(invalid-reference, missing-context, no-match, io, unsupported-remote),
            minimum_items: number(integer), minimum: number, pattern: string, missing_key: string, union_type_mismatch: boolean,
            union_rules: { arm: number(integer; required), kind: enum(type, minimum, pattern; required),
            expected_type: string, minimum: number, pattern: string }[],
            schema_default: { path: string(required), schema_location: string(required), schema_file: string } }[]
            -> every problem the schema check found, in order, when it found more than one
example:
    code: parameters/missing-file
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: invalid_file_reference
        property: /source
        reference: notes/missing.md
        failure: no-match
        via: frontmatter
        certain: true
---

::block when="err.detail.reason == 'invalid_file_reference'"
`{{ err.detail.consequence == "dropped" && err.detail.pointer ? err.detail.pointer : err.detail.property ? err.detail.property : "/" }}` names `{{ err.detail.reference }}`, and no file exists there{{ err.detail.resolution.base_dir ? " (resolved from " + err.detail.resolution.base_dir + ")" : "" }}. Create the file, or correct the path.
::end-block

::block when="err.detail.reason == 'missing_document'"
The document `{{ err.detail.reference }}` does not exist. Create it, or pass the path of an existing document.
::end-block

::block when="err.detail.reason == 'document_argument'"
No file exists at `{{ err.detail.reference }}`. Pass the path of an existing file.
::end-block

::block when="err.detail.reason == 'document_argument' && !err.detail.setter && !err.detail.literal_glob"
Check the path, or the sigil it starts with: `@` is a magic path, `&` is the repository root, and `^` is repository-scoped.
::end-block

::block when="err.detail.reason == 'system_prompt_file_not_found' || err.detail.reason == 'system_prompt_file_unresolvable'"
The system prompt file `{{ err.detail.reference }}` does not exist. Create it, or pass the path of an existing file.
::end-block

::block when="err.detail.reason == 'path_resolution_failed' || err.detail.reason == 'file_reference_unresolvable' || err.detail.reason == 'file_not_found' || err.detail.reason == 'file_reference_no_match'"
No file exists at `{{ err.detail.reference }}`. Create the file, or correct the path.
::end-block

::block when="err.detail.searched"
`{{ err.detail.payload ? err.detail.payload : err.detail.reference }}` was not found under any directory an `@` reference searches:

::map err.detail.searched
- `{{ i.path }}`{{ i.tier == "configured" ? " (*)" : "" }}
::end-map

(*) searched in addition to the standard `@` roots, for this context
::end-block

::block when="err.detail.choice"
A real run stops here: {{ err.detail.choice == "not_interactive" ? "choosing a file from a partial name needs an interactive terminal" : err.detail.choice == "no_matches" ? "no file's name matches the partial name" : "too many files match the partial name to choose from" }}.
::end-block

::block when="err.detail.literal_glob"
A file reference reads `*`, `?`, and `[` literally. To match a set of files, use a form that accepts a glob reference, such as `::file-links`.
::end-block

::block when="err.detail.setter"
To set a style, write the setter `{{ err.detail.setter }}`.
::end-block

::block when="err.detail.suggestions"
Files with a similar name:

::map err.detail.suggestions
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.consequence == 'dropped' && err.detail.pointer"
The run discarded the optional `{{ err.detail.property }}` value that holds it and goes on without it.
::end-block

::block when="err.detail.consequence == 'dropped' && !err.detail.pointer"
The run discarded this optional value and goes on without it.
::end-block

::block when="err.detail.stage"
It was discarded {{ err.detail.stage == "pre_validation" ? "when the launch checked the document against its schema" : err.detail.stage == "composition" ? "while the document was composed" : "after the document's shell commands ran" }}.
::end-block

::block when="err.detail.via"
The value comes from {{ err.detail.via == "lifecycle_action" ? "the `" + err.detail.supplier_action + "` action's `with." + err.detail.supplier_key + "`" : err.detail.via == "lifecycle_set" ? (err.detail.supplier_event ? "a `set` action in the `" + err.detail.supplier_event + "` event" : "a lifecycle `set` earlier in the run") : err.detail.via == "directive_set" ? "the including directive's `set` option" : err.detail.via == "data" ? "data the caller supplied" : err.detail.via == "caller" ? "the caller" : err.detail.via == "setter" ? "a setter" : err.detail.via == "with" ? (err.detail.supplier_key ? "the task's `with." + err.detail.supplier_key + "`" : "a task's with: values") : err.detail.via == "parent" ? "the parent document" : err.detail.via == "state" ? "a value set while the document ran" : err.detail.via == "default" ? "a default the caller supplied" : err.detail.via == "schema-default" ? "the schema default" : err.detail.via == "frontmatter" ? "the document's frontmatter" : err.detail.via == "file" ? "a style file" : err.detail.via == "composition" ? "composition" : err.detail.via == "environment" ? "the environment" : err.detail.via == "config" ? "the configuration" : err.detail.via }}.
::end-block

::block when="err.detail.schema_default"
The value is the schema default declared at `{{ err.detail.schema_default.schema_location }}`{{ err.detail.schema_default.schema_file ? " in " + err.detail.schema_default.schema_file : "" }}. Fix the default in the schema, or supply a value that replaces it.
::end-block

::block when="err.detail.data_location"
The failing value is in the data file `{{ err.detail.data_location.file }}`{{ err.detail.data_location.pointer ? " at " + err.detail.data_location.pointer : "" }}.
::end-block

::block when="err.detail.validation_problems"
The schema check found these problems, in order:

::map err.detail.validation_problems
- `{{ i.property ? i.property : "/" }}` {{ i.reason == "missing_required" ? "is required but has no value" : i.reason == "type_mismatch" ? "has the wrong type" : i.reason == "constraint_violation" ? "breaks a rule of its declaration" : i.reason == "kind_check" ? "fails a check this kind of document adds" : i.reason == "unknown_key" ? "holds keys the schema does not declare" : i.reason == "near_miss_key" ? "holds a key the schema does not declare" : i.reason == "removed_key" ? "holds a key the schema has removed" : i.reason == "invalid_file_reference" ? "names a file that cannot be used" : "could not receive its schema default" }}{{ i.offending_properties ? ": " + as_csv(i.offending_properties) : "" }}{{ i.missing_key ? "; it lacks the key " + i.missing_key : "" }}{{ i.pattern ? "; it must match the pattern " + i.pattern : "" }}{{ is_number(i.minimum) ? "; the least value allowed is " : "" }}{{ i.minimum }}{{ is_number(i.minimum_items) ? "; the fewest items allowed is " : "" }}{{ i.minimum_items }}{{ i.union_type_mismatch ? "; no alternative of its declared type accepts a value of this type" : "" }}{{ i.suggestions ? "; did you mean " + first(i.suggestions) + "?" : "" }}{{ i.replacement ? "; the schema says to use instead: " + i.replacement : "" }}{{ i.reference ? "; the reference " + i.reference + " failed with " + i.failure : "" }}{{ i.keyword.rule == "integer_magnitude" ? "; an integer's magnitude must be below 2^64" : i.keyword.rule == "url_scheme" ? "; its URL scheme must be one of " + as_csv(i.keyword.allowed) : i.keyword.rule == "match_arm" ? "; its file name must match " + as_csv(i.keyword.allowed) : i.keyword.rule == "datetime_format" ? "; it must be an ISO 8601 date and time" : i.keyword.rule == "time_format" ? "; it must be an ISO 8601 time" : i.keyword.rule == "error_record" ? "; it is not a complete error record" : i.keyword.rule ? "; it is not the declaration its type requires (" + i.keyword.rule + ")" : i.keyword.grammar ? "; it is not a valid schema declaration (" + i.keyword.grammar + ")" : "" }}{{ i.validator_message ? "; the validator reported: " + i.validator_message : "" }}{{ i.schema_default ? "; the value is the schema default at " + i.schema_default.schema_location : "" }}{{ i.schema_default.schema_file ? " in " + i.schema_default.schema_file : "" }}{{ i.via ? " (from " + (i.via == "caller" ? "the caller" : i.via == "setter" ? "a setter" : i.via == "with" ? "a task's with: values" : i.via == "parent" ? "the parent document" : i.via == "state" ? "a value set while the document ran" : i.via == "default" ? "a default the caller supplied" : i.via == "schema-default" ? "the schema default" : i.via == "frontmatter" ? "the document's frontmatter" : i.via == "file" ? "a style file" : i.via == "composition" ? "composition" : i.via == "environment" ? "the environment" : i.via == "config" ? "the configuration" : i.via) + ")" : "" }}
::end-map
::end-block

::code {{ err.location }}

::block when="err.detail.resolver == 'missing_environment_variable'"
The reference reads the environment variable `{{ err.detail.variable }}`, which is not set. Set it, or write the path without it.
::end-block

::block when="err.detail.edit_path"
`{{ err.detail.edit_path }}` was not set, and the file is unchanged.
::end-block

::block when="err.detail.setter_argument"
The setter was written as `{{ err.detail.setter_argument }}`.
::end-block
