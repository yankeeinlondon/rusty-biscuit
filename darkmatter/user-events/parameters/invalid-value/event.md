---
title: 'Invalid Value for Parameter{{ err.detail.name ? ": " + err.detail.name : err.detail.property ? ": " + err.detail.property : err.detail.option ? ": " + err.detail.option : "" }}'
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
        reason: enum(constraint_violation, kind_check, parameter_binding, setter_number, index_out_of_range, path_missing, removal_conflict, malformed_stored_hash, effect_invalid_key, shell_value_embedded_nul, shell_value_guard_refinement, empty_agent_list, unsupported_interactive_schema, autocomplete_over_cap, invalid_timeout, invalid_model, argument_rejected, selection_key_as_data, composed_setter; required) -> what was wrong, as a token a lifecycle handler can match
        property: string -> the property whose value is refused
        via: enum(with, setter, directive_set, lifecycle_set, lifecycle_action, parent, state, default, data, caller, schema-default, frontmatter, file, body, condition, composition, environment, config) -> where the value came from
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        edit_path: string -> the property path an edit command was asked to set, when the edit was refused
        consequence: enum(dropped, replaced) -> what the run did with the value instead of failing
        stage: enum(pre_validation, composition, post_shell_expansion) -> the point in the run where the optional value was discarded
        value: any -> the value as written or passed
        name: string -> the placeholder a shell command fills
        command: string -> the shell command as authored
        expected_type: string -> the type a shell placeholder declares
        actual_type: string -> the shape the interactive prompt cannot collect
        option: string -> the command-line option the provider rejected
        provider: string -> the provider that rejected the value
        exit_code: number(integer) -> the provider's exit code
        native_line: string -> the provider's own message line
        line_shown: boolean -> the provider's own message already appeared in its output
        forwarded: boolean -> the rejected argument was one the caller passed through to the provider
        variable: string -> the environment variable that chose the model
        suggestions: string[] -> values the provider offered instead
        limit: number(integer) -> the most candidates a query may match
        length: number(integer) -> how many items the list a setter path indexes holds
        reference: string -> the query or reference as typed
        file: string -> the document holding the value or a setter path could not be applied to, the task file whose `with:` should choose the provider or model, or the configuration file that chose the model
        placement: enum(composed_document, task_with, referenced_task_with, child_with, unread) -> where a step's provider or model selection belongs
        minimum: number -> the least value the declaration allows
        minimum_items: number(integer) -> the fewest items the declaration allows
        pattern: string -> the pattern the value must match
        missing_key: string -> the key every type-compatible alternative requires
        validator_message: string -> the schema validator's own wording
        pointer: string -> for a refusal inside the property's value, the JSON pointer of the refused part
        keyword: >-
            { rule: enum(integer_magnitude, url_scheme, match_arm, datetime_format, time_format, declaration_unparsed, declaration_form, declaration_not_required, declaration_not_container, declaration_not_mapping, declaration_missing_property, error_record), allowed: string[], expected: string[], found: string, name: string, arm: number(integer), actual_type: string, grammar: enum(unexpected, unclosed, missing, argument_count, no_arguments, missing_arguments, unknown_option, option_not_valid, option_order, invalid_argument, duplicate, conflict, required_after_optional, not_last, optional_not_allowed, union_not_allowed, not_allowed, nesting_limit, invalid_value, slot_position, removed, built_in_type, invalid_expression, wrong_shape, narrows_returns, narrows_unknown_parameter, narrows_rest_parameter, narrows_family, narrows_missing_overload, narrows_differing_overloads), construct: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern), inner: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern), type_name: string, option: string, other: string, count: number(integer), limit: number(integer), position: enum(property_type, tuple_element, tuple_spread, function_parameter, function_return, function_narrows, property_declaration, root, root_union_arm, property_key, pattern_key, import_path, type_name) }
            -> the SimplifiedSchema keyword rule the value breaks, or the grammar verdict on a value that must be a declaration
        hash_failure: enum(value_type, unknown_kind, field_type, ignored_entry_type, missing_field, detailed_shape, component_count, not_a_hash, section_level, shape_mismatch) -> for `malformed_stored_hash`, the rule the stored hash breaks
        hash_field: string -> the field inside the stored hash the rule is about
        hash_value: string -> the offending text as stored
        hash_kind: string -> the hash kind the stored value was read as
        expected_count: number(integer) -> how many `-`-joined components the hash kind takes
        count: number(integer) -> how many components the stored hash holds
        parser_message: string -> the JSON reader's own words for a detailed stored hash it could not decode, quoted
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
    code: parameters/invalid-value
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: constraint_violation
        property: /count
        via: frontmatter
        minimum: 1
        certain: true
---

::block when="err.detail.reason == 'constraint_violation'"
`{{ err.detail.property ? err.detail.property : "/" }}` breaks a rule its declaration sets{{ err.detail.pattern ? ": it must match the pattern " + err.detail.pattern : "" }}{{ is_number(err.detail.minimum) ? ": the least value allowed is " : "" }}{{ err.detail.minimum }}{{ is_number(err.detail.minimum_items) ? ": the fewest items allowed is " : "" }}{{ err.detail.minimum_items }}{{ err.detail.missing_key ? ": every alternative of its type requires the key " + err.detail.missing_key : "" }}. Change the value so it meets the rule.

::block when="err.detail.validator_message"
The validator reported: `{{ err.detail.validator_message }}`
::end-block
::end-block

::block when="err.detail.keyword.rule == 'integer_magnitude'"
The number is too large for `number(integer)`: an integer's magnitude must be below 2^64. Write a smaller number.
::end-block

::block when="err.detail.keyword.rule == 'url_scheme'"
The URL's scheme is not one the declaration allows. Use one of these:

::map err.detail.keyword.allowed
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.keyword.rule == 'match_arm'"
The file name is outside every `match(...)` group of the schema alternative it was checked against. Name a file one of these matches:

::map err.detail.keyword.allowed
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.keyword.rule == 'datetime_format'"
The value is not an ISO 8601 date and time. Write one such as `2026-01-31T09:30:00Z`.
::end-block

::block when="err.detail.keyword.rule == 'time_format'"
The value is not an ISO 8601 time. Write one such as `09:30:00`.
::end-block

::block when="err.detail.keyword.rule == 'declaration_unparsed'"
The value could not be read as a SimplifiedSchema declaration. Write a type string or a schema mapping.
::end-block

::block when="err.detail.keyword.rule == 'declaration_form'"
{{ err.detail.keyword.name ? "The declaration of `" + err.detail.keyword.name + "`" : "The definition" }}{{ is_number(err.detail.keyword.arm) ? " (root-union alternative " + err.detail.keyword.arm + ")" : "" }} must use one of the forms listed below{{ err.detail.keyword.found ? "; `" + err.detail.keyword.found + "` does not denote non-empty strings" : "" }}.

::map err.detail.keyword.expected
- `{{ i }}(...)`
::end-map
::end-block

::block when="err.detail.keyword.rule == 'declaration_not_required'"
{{ err.detail.keyword.name ? "The declaration of `" + err.detail.keyword.name + "`" : "The definition" }}{{ is_number(err.detail.keyword.arm) ? " (root-union alternative " + err.detail.keyword.arm + ")" : "" }} must be declared `required`, with no alternative that admits null. Add `required`, and remove any `| null`.
::end-block

::block when="err.detail.keyword.rule == 'declaration_not_container'"
{{ err.detail.keyword.name ? "The declaration of `" + err.detail.keyword.name + "`" : "The definition" }}{{ is_number(err.detail.keyword.arm) ? " (root-union alternative " + err.detail.keyword.arm + ")" : "" }} must denote a container (an array, tuple, object, or dictionary, optionally `| null`), and `{{ err.detail.keyword.found }}` does not. Declare a container type.
::end-block

::block when="err.detail.keyword.rule == 'declaration_not_mapping'"
The declaration must be a mapping, and a {{ err.detail.keyword.actual_type }} is written. Write a mapping of names to declarations.
::end-block

::block when="err.detail.keyword.rule == 'declaration_missing_property'"
The schema{{ is_number(err.detail.keyword.arm) ? " (root-union alternative " + err.detail.keyword.arm + ")" : "" }} must declare `{{ err.detail.keyword.name }}`. Add that property.
::end-block

::block when="err.detail.keyword.rule == 'error_record'"
The value is not a complete error record. Write every field the event with its `code` records, with the types that event declares.
::end-block

::block when="err.detail.keyword.grammar"
The value is not a valid SimplifiedSchema declaration.
::end-block

::block when="err.detail.keyword.grammar == 'unexpected'"
{{ err.detail.keyword.found ? "`" + err.detail.keyword.found + "` is not what the grammar takes at that place." : "The text ends before it is complete." }}
::end-block

::block when="err.detail.keyword.grammar == 'unclosed'"
A delimiter is opened and never closed. Add the closing delimiter.
::end-block

::block when="err.detail.keyword.grammar == 'missing'"
A part the grammar needs there is absent. Add it.
::end-block

::block when="err.detail.keyword.grammar == 'argument_count'"
`{{ err.detail.keyword.option }}` takes {{ err.detail.keyword.limit }} argument{{ err.detail.keyword.limit == 1 ? "" : "s" }}{{ is_number(err.detail.keyword.count) ? ", and " + err.detail.keyword.count + " are written" : ", and more are written" }}. Write exactly that many.
::end-block

::block when="err.detail.keyword.grammar == 'no_arguments'"
`{{ err.detail.keyword.option }}` is a flag and takes no arguments. Write it without parentheses.
::end-block

::block when="err.detail.keyword.grammar == 'missing_arguments'"
`{{ err.detail.keyword.option }}` needs at least one argument. Write its value inside parentheses.
::end-block

::block when="err.detail.keyword.grammar == 'unknown_option'"
`{{ err.detail.keyword.option }}` is not a constraint{{ err.detail.keyword.type_name ? " of `" + err.detail.keyword.type_name + "`" : "" }}. Correct its spelling or remove it.
::end-block

::block when="err.detail.keyword.grammar == 'option_not_valid'"
`{{ err.detail.keyword.option }}` does not apply{{ err.detail.keyword.type_name ? " to `" + err.detail.keyword.type_name + "`" : " to this type" }}{{ err.detail.keyword.construct == "list" ? " at the list level" : "" }}{{ err.detail.keyword.other ? "; it is an option of `" + err.detail.keyword.other + "`" : "" }}. Remove it, or change the type to one that takes it.
::end-block

::block when="err.detail.keyword.grammar == 'option_order'"
`{{ err.detail.keyword.option }}` is an `alphanumeric` option, and options are written before the first `;`. Move it in front of the constraints.
::end-block

::block when="err.detail.keyword.grammar == 'invalid_argument'"
{{ err.detail.keyword.found ? "`" + err.detail.keyword.found + "`" : "The value written" }} is not an argument `{{ err.detail.keyword.option }}` takes{{ err.detail.keyword.type_name ? " on `" + err.detail.keyword.type_name + "`" : "" }}{{ err.detail.keyword.name ? " for `" + err.detail.keyword.name + "`" : "" }}. Correct the argument.
::end-block

::block when="err.detail.keyword.grammar == 'duplicate'"
{{ err.detail.keyword.name ? "`" + err.detail.keyword.name + "`" : err.detail.keyword.option ? "`" + err.detail.keyword.option + "`" : "An entry" }} is written more than once where the grammar takes it once. Keep one.
::end-block

::block when="err.detail.keyword.grammar == 'conflict'"
`{{ err.detail.keyword.option }}` cannot be combined with the other entries written beside it. Write it alone, or remove it.
::end-block

::block when="err.detail.keyword.grammar == 'required_after_optional'"
A required entry follows an optional one. Move every optional entry after the required ones.
::end-block

::block when="err.detail.keyword.grammar == 'not_last'"
It must be the last entry of its list. Move it to the end.
::end-block

::block when="err.detail.keyword.grammar == 'optional_not_allowed'"
`?` is written where nothing can be optional. Remove it; a property is optional unless it is `required`.
::end-block

::block when="err.detail.keyword.grammar == 'union_not_allowed'"
A `|` union is written where one type is needed. Write a single type, or group the union in parentheses.
::end-block

::block when="err.detail.keyword.grammar == 'not_allowed'"
It does not take {{ err.detail.keyword.inner == "constraint_list" ? "a constraint list" : err.detail.keyword.inner == "list" ? "a second `[]`; group a union of options instead" : err.detail.keyword.inner == "name" ? "a name: its entries are positional" : err.detail.keyword.inner == "inline_example" ? "an inline `example(call => result)`, which only a `function` type takes" : err.detail.keyword.inner == "slot" ? "a template slot" : err.detail.keyword.inner == "description" ? "a `->` description" : err.detail.keyword.inner == "type_name" ? "a named type; write a self-contained type" : err.detail.keyword.inner == "constraints_block" ? "`$constraints`, which belongs inside a declaration's object" : err.detail.keyword.inner == "pattern_key" ? "a pattern key, which belongs inside a declaration's object" : err.detail.keyword.inner == "removed_declaration" ? "a `removed(...)` declaration, which belongs to a property of an object" : err.detail.keyword.inner == "property_name" ? "that key: it applies only to a named property" : "what is written there" }}{{ err.detail.keyword.name ? " (`" + err.detail.keyword.name + "`)" : "" }}{{ err.detail.keyword.type_name ? " on `" + err.detail.keyword.type_name + "`" : "" }}. Remove it.
::end-block

::block when="err.detail.keyword.grammar == 'nesting_limit'"
It nests more than {{ err.detail.keyword.limit }} levels deep. Flatten it, or move an inner level into a named type.
::end-block

::block when="err.detail.keyword.grammar == 'invalid_value'"
{{ err.detail.keyword.found ? "`" + err.detail.keyword.found + "`" : "The value written" }} cannot be written there. Correct it.
::end-block

::block when="err.detail.keyword.grammar == 'slot_position'"
A template slot is written where none is allowed (`{{ err.detail.keyword.position }}`). {{ err.detail.keyword.position == "unquoted" ? "Quote the slot so the YAML reads it as text." : err.detail.keyword.position == "partial_argument" || err.detail.keyword.position == "partial_element" ? "Make the slot the whole argument or list element." : "A template type may be a property's type, a property-level union option, or a tuple element; write the name literally everywhere else." }}
::end-block

::block when="err.detail.keyword.grammar == 'removed'"
`{{ err.detail.keyword.option }}` is no longer part of the language. Use one of the replacements listed below.
::end-block

::block when="err.detail.keyword.grammar == 'built_in_type'"
`{{ err.detail.keyword.type_name }}` is a built-in type, which has no members to compose. Write `{{ err.detail.keyword.type_name }}@this` to compose a local type of that name.
::end-block

::block when="err.detail.keyword.grammar == 'invalid_expression'"
{{ err.detail.keyword.found ? "`" + err.detail.keyword.found + "`" : "The expression written there" }} is not a valid expression. Correct it.
::end-block

::block when="err.detail.keyword.grammar == 'wrong_shape'"
The YAML value there is {{ err.detail.keyword.actual_type ? "a `" + err.detail.keyword.actual_type + "`" : "the wrong kind" }}. Write one of the kinds listed below.
::end-block

::block when="err.detail.keyword.grammar == 'narrows_returns'"
`narrows` requires exactly `returns(boolean)`. Change the return type, or remove `narrows`.
::end-block

::block when="err.detail.keyword.grammar == 'narrows_unknown_parameter'"
`narrows` names the parameter `{{ err.detail.keyword.name }}`, which the function does not declare. Name a declared parameter.
::end-block

::block when="err.detail.keyword.grammar == 'narrows_rest_parameter'"
`narrows` names `{{ err.detail.keyword.name }}`, a rest parameter. Name a single parameter.
::end-block

::block when="err.detail.keyword.grammar == 'narrows_family'"
A `true-iff` fact needs `null` or the bare type of one value family, and `{{ err.detail.keyword.found }}` is neither. Use `true-implies` for a refinement.
::end-block

::block when="err.detail.keyword.grammar == 'narrows_missing_overload'"
One overload declares `narrows` and another does not. Declare the same fact on every overload.
::end-block

::block when="err.detail.keyword.grammar == 'narrows_differing_overloads'"
Two overloads declare different `narrows` facts. Declare the same fact on every overload.
::end-block

::block when="err.detail.keyword.grammar && err.detail.keyword.expected"
The grammar takes {{ err.detail.keyword.grammar == "removed" ? "these instead" : "one of these there" }}:

::map err.detail.keyword.expected
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.keyword.grammar && err.detail.keyword.construct && err.detail.keyword.construct != 'list'"
The failure is in {{ err.detail.keyword.construct == "type_expression" ? "the type expression itself" : err.detail.keyword.construct == "type_name" ? "a type name" : err.detail.keyword.construct == "union" ? "a `|` union" : err.detail.keyword.construct == "group" ? "a parenthesized group" : err.detail.keyword.construct == "tuple" ? "a `tuple([...])` element list" : err.detail.keyword.construct == "tuple_spread" ? "a tuple spread (`...T[]`)" : err.detail.keyword.construct == "function" ? "a `function(...)` signature" : err.detail.keyword.construct == "parameters" ? "the `parameters(...)` of a function" : err.detail.keyword.construct == "rest_parameter" ? "a rest parameter (`...name`)" : err.detail.keyword.construct == "returns" ? "the `returns(...)` of a function" : err.detail.keyword.construct == "narrows" ? "the `narrows(...)` of a function" : err.detail.keyword.construct == "category" ? "`category(...)`" : err.detail.keyword.construct == "operands" ? "`operands(...)`" : err.detail.keyword.construct == "example" ? "`example(...)`" : err.detail.keyword.construct == "inline_example" ? "an inline `example(call => result)`" : err.detail.keyword.construct == "inline_object" ? "an inline object" : err.detail.keyword.construct == "composition" ? "a composition operand (`...Name`)" : err.detail.keyword.construct == "extends" ? "`$extends`" : err.detail.keyword.construct == "pattern_key" ? "a pattern key" : err.detail.keyword.construct == "description" ? "a `->` description" : err.detail.keyword.construct == "constraint_list" ? "a constraint list" : err.detail.keyword.construct == "alphanumeric_options" ? "the options of `alphanumeric`" : err.detail.keyword.construct == "enum_members" ? "the members of an `enum`" : err.detail.keyword.construct == "literal" ? "a `literal(...)` value" : err.detail.keyword.construct == "default" ? "a `default(...)` value" : err.detail.keyword.construct == "argument_list" ? "an argument list" : err.detail.keyword.construct == "import" ? "an imported type reference (`Name@file`)" : err.detail.keyword.construct == "slot" ? "a template slot" : err.detail.keyword.construct == "property_declaration" ? "`property(...)`" : err.detail.keyword.construct == "suggest" ? "`suggest(...)`" : err.detail.keyword.construct == "quoted_string" ? "a quoted string" : err.detail.keyword.construct == "root" ? "the `$schema` value" : err.detail.keyword.construct == "root_union" ? "a root `$schema` union" : err.detail.keyword.construct == "property_union" ? "a property-level union (a YAML list of options)" : err.detail.keyword.construct == "property_value" ? "a property's value" : err.detail.keyword.construct == "property_map" ? "a mapping of property names to types" : err.detail.keyword.construct == "property_name" ? "a property name" : err.detail.keyword.construct == "types_table" ? "the `types` table" : err.detail.keyword.construct == "object_description" ? "`$description`" : err.detail.keyword.construct == "removed_declaration" ? "a `removed(...)` declaration" : err.detail.keyword.construct == "advise_unknown_keys" ? "`$advise-unknown-keys`" : err.detail.keyword.construct == "key_advice_scope" ? "`$key-advice-scope`" : err.detail.keyword.construct == "constraints_block" ? "`$constraints`" : err.detail.keyword.construct == "schema_object" ? "a nested schema object" : err.detail.keyword.construct == "overload" ? "the overloads of a function" : "a `pattern`" }}.
::end-block

::block when="err.detail.reason == 'kind_check'"
`{{ err.detail.property ? err.detail.property : "/" }}` passes its declaration but fails a check this kind of document adds, such as a valid glob or a declared category. Correct the value.
::end-block

::block when="err.detail.reason == 'parameter_binding'"
The value passed for `{{ err.detail.property ? err.detail.property : "/" }}` cannot be used as a file path. Pass the path of an existing file.
::end-block

::block when="err.detail.reason == 'setter_number'"
The setter for `{{ err.detail.property ? err.detail.property : "/" }}` must be given a number. Pass a numeric value.
::end-block

::block when="err.detail.reason == 'index_out_of_range'"
The setter path `{{ err.detail.property ? err.detail.property : "/" }}` names a list position past the end of the list{{ is_number(err.detail.length) ? ", which holds " : "" }}{{ err.detail.length }}{{ is_number(err.detail.length) ? " items" : "" }}. Use a position the list has, or append to it.
::end-block

::block when="err.detail.reason == 'path_missing'"
The setter path `{{ err.detail.property ? err.detail.property : "/" }}` names a property that does not exist, so there is nothing to change. Check the path.
::end-block

::block when="err.detail.reason == 'removal_conflict'"
The setter for `{{ err.detail.property ? err.detail.property : "/" }}` both removes and sets the same property. Keep one of them.
::end-block

::block when="err.detail.reason == 'malformed_stored_hash'"
The hash stored in `{{ err.detail.property ? err.detail.property : "/" }}` is not in the expected form. Remove the property so the next run records it again.

::block when="err.detail.hash_failure == 'value_type'"
A stored hash is a string or a mapping, and {{ err.detail.actual_type == "null" ? "null" : err.detail.actual_type == "object" ? "an object" : "a " + err.detail.actual_type }} is stored.
::end-block

::block when="err.detail.hash_failure == 'unknown_kind'"
Its `kind`, `{{ err.detail.hash_value }}`, is not a hash kind.
::end-block

::block when="err.detail.hash_failure == 'field_type' || err.detail.hash_failure == 'ignored_entry_type'"
{{ err.detail.hash_failure == "ignored_entry_type" ? "Every entry of" : "Its field" }} `{{ err.detail.hash_field }}` {{ err.detail.hash_failure == "ignored_entry_type" ? "must be a string" : err.detail.hash_field == "ignored" ? "must be a list of strings" : "must be a string" }}, and {{ err.detail.actual_type == "null" ? "null" : err.detail.actual_type == "object" ? "an object" : "a " + err.detail.actual_type }} is stored.
::end-block

::block when="err.detail.hash_failure == 'missing_field'"
It has no `{{ err.detail.hash_field }}` field.
::end-block

::block when="err.detail.hash_failure == 'detailed_shape'"
Its detailed value cannot be decoded.{{ err.detail.parser_message ? " The JSON reader reported: `" + err.detail.parser_message + "`" : "" }}
::end-block

::block when="err.detail.hash_failure == 'component_count'"
{{ err.detail.hash_kind ? "A hash of kind `" + err.detail.hash_kind + "`" : "This hash" }} has {{ err.detail.expected_count }} parts joined by `-`, and {{ err.detail.count }} are stored.
::end-block

::block when="err.detail.hash_failure == 'not_a_hash'"
{{ err.detail.hash_field ? "Its field `" + err.detail.hash_field + "` holds" : "It holds" }} `{{ err.detail.hash_value }}`, which is not a hash of 16 lowercase hexadecimal digits.
::end-block

::block when="err.detail.hash_failure == 'section_level'"
`{{ err.detail.hash_field }}` is {{ err.detail.hash_value }}, and a heading level runs from 1 to 6.
::end-block

::block when="err.detail.hash_failure == 'shape_mismatch'"
The stored value's form does not match its hash kind.
::end-block
::end-block

::block when="err.detail.reason == 'effect_invalid_key'"
`{{ err.detail.property ? err.detail.property : "/" }}` cannot be written by an effect: it is not a plain property name. Use a plain name.
::end-block

::block when="err.detail.reason == 'shell_value_embedded_nul'"
A shell command fills `{{ err.detail.name }}` with a value that holds a NUL character, which no command can receive{{ err.detail.command ? ": " + err.detail.command : "" }}. Remove the character from the value.
::end-block

::block when="err.detail.reason == 'shell_value_guard_refinement'"
A shell command fills `{{ err.detail.name }}` with a value its guard does not allow for the declared type `{{ err.detail.expected_type }}`{{ err.detail.command ? ": " + err.detail.command : "" }}. Supply a value the guard accepts.
::end-block

::block when="err.detail.reason == 'empty_agent_list'"
`{{ err.detail.property ? err.detail.property : "/" }}` is an empty list, so no provider can be chosen: an `agent` list needs at least one entry. Name at least one provider.
::end-block

::block when="err.detail.reason == 'unsupported_interactive_schema'"
`{{ err.detail.property ? err.detail.property : "/" }}` has no value, and an interactive run cannot ask for a value of this shape ({{ err.detail.actual_type }}). Pass the value after the file, or give it a default.
::end-block

::block when="err.detail.reason == 'autocomplete_over_cap'"
More than {{ err.detail.limit }} files match `{{ err.detail.reference }}`. Type more of the name to narrow the match.
::end-block

::block when="err.detail.reason == 'invalid_timeout'"
The timeout `{{ err.detail.value }}`{{ err.detail.file ? " in " + err.detail.file : "" }} is not a duration Claudine understands. Write a duration such as `90s` or `5m`.
::end-block

::block when="err.detail.reason == 'invalid_model'"
{{ err.detail.provider ? err.detail.provider : "The provider" }} does not know the model{{ err.detail.via ? " chosen by " + (err.detail.via == "lifecycle_action" ? "the `" + err.detail.supplier_action + "` action's `with." + err.detail.supplier_key + "`" : err.detail.via == "lifecycle_set" ? (err.detail.supplier_event ? "a `set` action in the `" + err.detail.supplier_event + "` event" : "a lifecycle `set` earlier in the run") : err.detail.via == "directive_set" ? "the including directive's `set` option" : err.detail.via == "data" ? "data the caller supplied" : err.detail.via == "caller" ? "the caller" : err.detail.via == "setter" ? "a setter" : err.detail.via == "with" ? (err.detail.supplier_key ? "the task's `with." + err.detail.supplier_key + "`" : "a task's with: values") : err.detail.via == "parent" ? "the parent document" : err.detail.via == "state" ? "a value set while the document ran" : err.detail.via == "default" ? "a default the caller supplied" : err.detail.via == "schema-default" ? "the schema default" : err.detail.via == "frontmatter" ? "the document's frontmatter" : err.detail.via == "file" ? "a style file" : err.detail.via == "composition" ? "composition" : err.detail.via == "environment" ? "the environment" : err.detail.via == "config" ? "the configuration" : err.detail.via) : "" }}{{ is_number(err.detail.exit_code) ? " (exit code " : "" }}{{ err.detail.exit_code }}{{ is_number(err.detail.exit_code) ? ")" : "" }}. Choose a model the provider lists.

::block when="err.detail.variable"
The environment variable `{{ err.detail.variable }}` chose it.
::end-block

::block when="err.detail.file"
The configuration file `{{ err.detail.file }}` chose it.
::end-block

::map err.detail.suggestions
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.reason == 'argument_rejected'"
{{ err.detail.provider ? err.detail.provider : "The provider" }} rejected {{ err.detail.option ? "the option " + err.detail.option : "an argument" }}{{ is_number(err.detail.exit_code) ? " (exit code " : "" }}{{ err.detail.exit_code }}{{ is_number(err.detail.exit_code) ? ")" : "" }}. Remove it, or pass a value the provider accepts.

::block when="err.detail.forwarded"
It was among the arguments passed through to the provider.
::end-block
::end-block

::block when="err.detail.reason == 'composed_setter'"
`--composed` checks the values stored in {{ err.detail.file ? "the prompt `" + err.detail.file + "`" : "the prompt" }}, so a setter cannot supply `{{ err.detail.property ? err.detail.property : "/" }}`. Remove the setter, or validate without `--composed` to check the prompt as a caller launches it.
::end-block

::block when="err.detail.reason == 'selection_key_as_data'"
`{{ err.detail.property ? err.detail.property : "/" }}: {{ err.detail.value }}` is step data (read as `seq.{{ err.detail.property ? err.detail.property : "/" }}`), not the task's {{ err.detail.property == "model" ? "model" : "provider" }}.

::block when="err.detail.placement == 'composed_document'"
To choose the {{ err.detail.property == "model" ? "model" : "provider" }}, set `{{ err.detail.property ? err.detail.property : "/" }}:` in the frontmatter of the document this step composes.
::end-block

::block when="err.detail.placement == 'task_with'"
To choose the {{ err.detail.property == "model" ? "model" : "provider" }}, set `{{ err.detail.property ? err.detail.property : "/" }}:` in the task's `with:` or provide a fallback in `default-values:`.
::end-block

::block when="err.detail.placement == 'referenced_task_with' && err.detail.file"
To choose the {{ err.detail.property == "model" ? "model" : "provider" }}, set `{{ err.detail.property ? err.detail.property : "/" }}:` in `with:` beside `prompt:` in `{{ err.detail.file }}`.
::end-block

::block when="err.detail.placement == 'referenced_task_with' && !err.detail.file"
To choose the {{ err.detail.property == "model" ? "model" : "provider" }}, set `{{ err.detail.property ? err.detail.property : "/" }}:` in the task's `with:`.
::end-block

::block when="err.detail.placement == 'child_with'"
To choose the {{ err.detail.property == "model" ? "model" : "provider" }}, put `{{ err.detail.property ? err.detail.property : "/" }}:` in the `with:` of the child prompt task that needs it.
::end-block

::block when="err.detail.placement == 'unread'"
Remove `{{ err.detail.property ? err.detail.property : "/" }}:` if the sequence does not read `seq.{{ err.detail.property ? err.detail.property : "/" }}`.
::end-block
::end-block

::block when="err.detail.native_line && !err.detail.line_shown"
The provider reported: `{{ err.detail.native_line }}`
::end-block

::block when="err.detail.line_shown"
The provider's own message is shown above.
::end-block

::block when="err.detail.pointer"
The refused part of the value is at `{{ err.detail.pointer }}`.
::end-block

::block when="err.detail.consequence == 'dropped'"
The run discarded this optional value and goes on without it.
::end-block

::block when="err.detail.stage"
It was discarded {{ err.detail.stage == "pre_validation" ? "when the launch checked the document against its schema" : err.detail.stage == "composition" ? "while the document was composed" : "after the document's shell commands ran" }}.
::end-block

::block when="err.detail.via == 'setter' && err.detail.file"
The setter was applied to `{{ err.detail.file }}`.
::end-block

::block when="err.detail.value && err.detail.reason != 'invalid_timeout' && err.detail.reason != 'selection_key_as_data'"
The value given was `{{ err.detail.value }}`.
::end-block

::block when="err.detail.via && err.detail.reason != 'invalid_model'"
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

::block when="err.detail.edit_path"
`{{ err.detail.edit_path }}` was not set, and the file is unchanged.
::end-block

::block when="err.detail.setter_argument"
The setter was written as `{{ err.detail.setter_argument }}`.
::end-block
