---
title: 'Malformed Schema{{ err.detail.name ? ": " + err.detail.name : err.detail.property ? ": " + err.detail.property : err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    refusals[].keyword.expected: report
    refusals[].keyword.found: report
    refusals[].keyword.name: report
    refusals[].keyword.arm: report
    refusals[].keyword.actual_type: report
    refusals[].keyword.construct: report
    refusals[].keyword.inner: report
    refusals[].keyword.type_name: report
    refusals[].keyword.option: report
    refusals[].keyword.other: report
    refusals[].keyword.count: report
    refusals[].keyword.limit: report
    refusals[].keyword.position: report
    certain: lifecycle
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
        reason: enum(grammar, convert, slot_inadmissible, slot_pattern_rejected, slot_not_a_type, slot_nested, slot_reachable, slot_local_reference, slot_invalid_expansion, slot_result, not_a_schema_document, unsupported_json_dialect, invalid_json_schema, schema_document, callable_catalog, baseline, build_validator, frontmatter_shape, invalid_composition_target, invalid_example, trigger_match, kind_reserved, kind_unavailable, trigger_renamed, trigger_envelope_yaml, trigger_vacuous_match, embedded_bundle, trigger_payload_not_mergeable, trigger_payload_compile, invalid_default, invalid_template, missing_simplified_envelope, invalid_suggestion, baseline_yaml, schema_parse, sequence_state_schema, default_preparation_failed, blank_category_name, blank_category_description; required) -> the failure, as a token a lifecycle handler can match
        property: string -> the authored path of the failing declaration
        name: string -> the named type, kind, function, or trigger label involved
        reference: string -> the reference as written
        file: string -> the schema file involved, when it is not the location itself
        key: string -> the list key that declares this schema
        expression: string -> the slot expression as written
        schema_path: string -> the JSON Pointer of the failing keyword in the lowered schema
        field: string -> the place in the trigger, written from `match` down
        value: string -> the rejected value as written
        suggestion: string -> the spelling to use instead
        rule: enum(unknown_keys, missing_key, wrong_shape, null_value, empty, non_string_key, invalid_name, count_out_of_range, path_pattern, type_expression, union_not_allowed, duplicate_name, invalid_value, additive_payload) -> which rule of the trigger grammar a `trigger_match` failure broke
        additive: enum(closed, required, default, mutation) -> for `additive_payload`, what the additive trigger's payload declares that an additive layer may not
        keys: string[] -> the keys the trigger does not declare
        allowed: string[] -> the keys, or for `invalid_value` the values, that may be written there
        missing_key: string -> the required key that is absent
        expected_type: string -> the YAML kind the trigger grammar expects at the field
        actual_type: string -> the YAML kind written there
        count: number(integer) -> the `min-match` count as written
        children: number(integer) -> how many conditions the `min-match` lists
        failure: enum(no_positive_pattern, environment_variable, magic_root, vault_root, prefix, glob) -> why a trigger may not use the `$path` pattern
        glob_error: string -> the glob compiler's own words, quoted
        others: string[] -> the other trigger files that declare the same name
        cause: enum(types_only, no_schema_property, not_a_mapping, json_missing_dialect, selected_by_kind, namespace_catalog, callable_catalog, trigger_envelope, root_union_import, reference_import, function_type) -> why the file is not a schema here, or why a declaration cannot become a JSON Schema
        catalog: enum(not_a_catalog, missing_categories, categories_shape, category_entry_shape, category_description, category_blank, duplicate_category, types_shape, no_callable, mixed_types, invalid_call_name, built_in_name, folded_name, missing_category, undeclared_category, differing_categories, template_slot, foreign_reference, callable_as_type, undeclared_reference, mutation_narrows, duplicate_overload, function_valued, untranslatable, invalid_fact, example, grammar, registration) -> which rule of callable catalogs the catalog broke
        callable: string -> the `types` entry or category the catalog rule is about
        callable_other: string -> the second name the catalog rule involves, such as a category, a referenced type, a colliding built-in or callable, or the expected `kind`
        grammar: enum(unexpected, unclosed, missing, argument_count, no_arguments, missing_arguments, unknown_option, option_not_valid, option_order, invalid_argument, duplicate, conflict, required_after_optional, not_last, optional_not_allowed, union_not_allowed, not_allowed, nesting_limit, invalid_value, slot_position, removed, built_in_type, invalid_expression, wrong_shape, narrows_returns, narrows_unknown_parameter, narrows_rest_parameter, narrows_family, narrows_missing_overload, narrows_differing_overloads) -> which rule of the SimplifiedSchema type grammar a type string or declaration broke
        construct: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern) -> the part of the type grammar the failure is in
        inner: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern) -> what that part does not take
        type_name: string -> the type keyword the rule is about
        option: string -> the constraint or keyword the rule is about
        other: string -> the type that owns the option
        expected: string[] -> what the grammar takes at the failing place
        found: string -> the rejected text as written
        limit: number(integer) -> how many the grammar takes
        position: enum(property_type, tuple_element, tuple_spread, function_parameter, function_return, function_narrows, property_declaration, root, root_union_arm, property_key, pattern_key, import_path, type_name) -> where a refused template slot stands
        parser_message: string -> the YAML or JSON parser's own words, quoted
        validator_message: string -> the JSON Schema validator's own words, quoted
        refusals: "{ validator_message: string, keyword: { rule: enum(integer_magnitude, url_scheme, match_arm, datetime_format, time_format, declaration_unparsed, declaration_form, declaration_not_required, declaration_not_container, declaration_not_mapping, declaration_missing_property, error_record), allowed: string[], expected: string[], found: string, name: string, arm: number(integer), actual_type: string, grammar: enum(unexpected, unclosed, missing, argument_count, no_arguments, missing_arguments, unknown_option, option_not_valid, option_order, invalid_argument, duplicate, conflict, required_after_optional, not_last, optional_not_allowed, union_not_allowed, not_allowed, nesting_limit, invalid_value, slot_position, removed, built_in_type, invalid_expression, wrong_shape, narrows_returns, narrows_unknown_parameter, narrows_rest_parameter, narrows_family, narrows_missing_overload, narrows_differing_overloads), construct: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern), inner: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern), type_name: string, option: string, other: string, count: number(integer), limit: number(integer), position: enum(property_type, tuple_element, tuple_spread, function_parameter, function_return, function_narrows, property_declaration, root, root_union_arm, property_key, pattern_key, import_path, type_name) } }[] -> each refusal of a default its definition refuses more than once"
        keyword: >-
            { rule: enum(integer_magnitude, url_scheme, match_arm, datetime_format, time_format, declaration_unparsed, declaration_form, declaration_not_required, declaration_not_container, declaration_not_mapping, declaration_missing_property, error_record), allowed: string[], expected: string[], found: string, name: string, arm: number(integer), actual_type: string, grammar: enum(unexpected, unclosed, missing, argument_count, no_arguments, missing_arguments, unknown_option, option_not_valid, option_order, invalid_argument, duplicate, conflict, required_after_optional, not_last, optional_not_allowed, union_not_allowed, not_allowed, nesting_limit, invalid_value, slot_position, removed, built_in_type, invalid_expression, wrong_shape, narrows_returns, narrows_unknown_parameter, narrows_rest_parameter, narrows_family, narrows_missing_overload, narrows_differing_overloads), construct: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern), inner: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern), type_name: string, option: string, other: string, count: number(integer), limit: number(integer), position: enum(property_type, tuple_element, tuple_spread, function_parameter, function_return, function_narrows, property_declaration, root, root_union_arm, property_key, pattern_key, import_path, type_name) }
            -> the SimplifiedSchema keyword rule the value breaks, or the grammar verdict on a value that must be a declaration
        via: enum(with, setter, directive_set, lifecycle_set, lifecycle_action, parent, state, default, data, caller, schema-default, frontmatter, body, condition, composition, environment, config) -> the operation that judged the value
        importer: string -> the registered bundle member that imports the failing library
        certain: boolean -> whether the failure is proven rather than inferred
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
    code: schema/malformed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: schemas/task.yaml
        line: 3
    detail:
        reason: grammar
        property: count
        grammar: unknown_option
        option: mni
        type_name: number
        certain: true
---

::block when="err.detail.reason == 'grammar'"
The type declared{{ err.detail.property ? " for `" + err.detail.property + "`" : "" }} does not parse.
::end-block

::block when="err.detail.grammar == 'unexpected'"
{{ err.detail.found ? "`" + err.detail.found + "` is not what the grammar takes at that place." : "The text ends before it is complete." }}
::end-block

::block when="err.detail.grammar == 'unclosed'"
A delimiter is opened and never closed. Add the closing delimiter.
::end-block

::block when="err.detail.grammar == 'missing'"
A part the grammar needs there is absent. Add it.
::end-block

::block when="err.detail.grammar == 'argument_count'"
`{{ err.detail.option }}` takes {{ err.detail.limit }} argument{{ err.detail.limit == 1 ? "" : "s" }}{{ is_number(err.detail.count) ? ", and " + err.detail.count + " are written" : ", and more are written" }}. Write exactly that many.
::end-block

::block when="err.detail.grammar == 'no_arguments'"
`{{ err.detail.option }}` is a flag and takes no arguments. Write it without parentheses.
::end-block

::block when="err.detail.grammar == 'missing_arguments'"
`{{ err.detail.option }}` needs at least one argument. Write its value inside parentheses.
::end-block

::block when="err.detail.grammar == 'unknown_option'"
`{{ err.detail.option }}` is not a constraint{{ err.detail.type_name ? " of `" + err.detail.type_name + "`" : "" }}. Correct its spelling or remove it.
::end-block

::block when="err.detail.grammar == 'option_not_valid'"
`{{ err.detail.option }}` does not apply{{ err.detail.type_name ? " to `" + err.detail.type_name + "`" : " to this type" }}{{ err.detail.construct == "list" ? " at the list level" : "" }}{{ err.detail.other ? "; it is an option of `" + err.detail.other + "`" : "" }}. Remove it, or change the type to one that takes it.
::end-block

::block when="err.detail.grammar == 'option_order'"
`{{ err.detail.option }}` is an `alphanumeric` option, and options are written before the first `;`. Move it in front of the constraints.
::end-block

::block when="err.detail.grammar == 'invalid_argument'"
{{ err.detail.found ? "`" + err.detail.found + "`" : "The value written" }} is not an argument `{{ err.detail.option }}` takes{{ err.detail.type_name ? " on `" + err.detail.type_name + "`" : "" }}{{ err.detail.name ? " for `" + err.detail.name + "`" : "" }}. Correct the argument.
::end-block

::block when="err.detail.grammar == 'duplicate'"
{{ err.detail.name ? "`" + err.detail.name + "`" : err.detail.option ? "`" + err.detail.option + "`" : "An entry" }} is written more than once where the grammar takes it once. Keep one.
::end-block

::block when="err.detail.grammar == 'conflict'"
`{{ err.detail.option }}` cannot be combined with the other entries written beside it. Write it alone, or remove it.
::end-block

::block when="err.detail.grammar == 'required_after_optional'"
A required entry follows an optional one. Move every optional entry after the required ones.
::end-block

::block when="err.detail.grammar == 'not_last'"
It must be the last entry of its list. Move it to the end.
::end-block

::block when="err.detail.grammar == 'optional_not_allowed'"
`?` is written where nothing can be optional. Remove it; a property is optional unless it is `required`.
::end-block

::block when="err.detail.grammar == 'union_not_allowed'"
A `|` union is written where one type is needed. Write a single type, or group the union in parentheses.
::end-block

::block when="err.detail.grammar == 'not_allowed'"
It does not take {{ err.detail.inner == "constraint_list" ? "a constraint list" : err.detail.inner == "list" ? "a second `[]`; group a union of options instead" : err.detail.inner == "name" ? "a name: its entries are positional" : err.detail.inner == "inline_example" ? "an inline `example(call => result)`, which only a `function` type takes" : err.detail.inner == "slot" ? "a template slot" : err.detail.inner == "description" ? "a `->` description" : err.detail.inner == "type_name" ? "a named type; write a self-contained type" : err.detail.inner == "constraints_block" ? "`$constraints`, which belongs inside a declaration's object" : err.detail.inner == "pattern_key" ? "a pattern key, which belongs inside a declaration's object" : err.detail.inner == "removed_declaration" ? "a `removed(...)` declaration, which belongs to a property of an object" : err.detail.inner == "property_name" ? "that key: it applies only to a named property" : "what is written there" }}{{ err.detail.name ? " (`" + err.detail.name + "`)" : "" }}{{ err.detail.type_name ? " on `" + err.detail.type_name + "`" : "" }}. Remove it.
::end-block

::block when="err.detail.grammar == 'nesting_limit'"
It nests more than {{ err.detail.limit }} levels deep. Flatten it, or move an inner level into a named type.
::end-block

::block when="err.detail.grammar == 'invalid_value'"
{{ err.detail.found ? "`" + err.detail.found + "`" : "The value written" }} cannot be written there. Correct it.
::end-block

::block when="err.detail.grammar == 'slot_position'"
A template slot is written where none is allowed (`{{ err.detail.position }}`). {{ err.detail.position == "unquoted" ? "Quote the slot so the YAML reads it as text." : err.detail.position == "partial_argument" || err.detail.position == "partial_element" ? "Make the slot the whole argument or list element." : "A template type may be a property's type, a property-level union option, or a tuple element; write the name literally everywhere else." }}
::end-block

::block when="err.detail.grammar == 'removed'"
`{{ err.detail.option }}` is no longer part of the language. Use one of the replacements listed below.
::end-block

::block when="err.detail.grammar == 'built_in_type'"
`{{ err.detail.type_name }}` is a built-in type, which has no members to compose. Write `{{ err.detail.type_name }}@this` to compose a local type of that name.
::end-block

::block when="err.detail.grammar == 'invalid_expression'"
{{ err.detail.found ? "`" + err.detail.found + "`" : "The expression written there" }} is not a valid expression. Correct it.
::end-block

::block when="err.detail.grammar == 'wrong_shape'"
The YAML value there is {{ err.detail.actual_type ? "a `" + err.detail.actual_type + "`" : "the wrong kind" }}. Write one of the kinds listed below.
::end-block

::block when="err.detail.grammar == 'narrows_returns'"
`narrows` requires exactly `returns(boolean)`. Change the return type, or remove `narrows`.
::end-block

::block when="err.detail.grammar == 'narrows_unknown_parameter'"
`narrows` names the parameter `{{ err.detail.name }}`, which the function does not declare. Name a declared parameter.
::end-block

::block when="err.detail.grammar == 'narrows_rest_parameter'"
`narrows` names `{{ err.detail.name }}`, a rest parameter. Name a single parameter.
::end-block

::block when="err.detail.grammar == 'narrows_family'"
A `true-iff` fact needs `null` or the bare type of one value family, and `{{ err.detail.found }}` is neither. Use `true-implies` for a refinement.
::end-block

::block when="err.detail.grammar == 'narrows_missing_overload'"
One overload declares `narrows` and another does not. Declare the same fact on every overload.
::end-block

::block when="err.detail.grammar == 'narrows_differing_overloads'"
Two overloads declare different `narrows` facts. Declare the same fact on every overload.
::end-block

::block when="err.detail.grammar && err.detail.expected"
The grammar takes {{ err.detail.grammar == "removed" ? "these instead" : "one of these there" }}:

::map err.detail.expected
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.grammar && err.detail.construct && err.detail.construct != 'list'"
The failure is in {{ err.detail.construct == "type_expression" ? "the type expression itself" : err.detail.construct == "type_name" ? "a type name" : err.detail.construct == "union" ? "a `|` union" : err.detail.construct == "group" ? "a parenthesized group" : err.detail.construct == "tuple" ? "a `tuple([...])` element list" : err.detail.construct == "tuple_spread" ? "a tuple spread (`...T[]`)" : err.detail.construct == "function" ? "a `function(...)` signature" : err.detail.construct == "parameters" ? "the `parameters(...)` of a function" : err.detail.construct == "rest_parameter" ? "a rest parameter (`...name`)" : err.detail.construct == "returns" ? "the `returns(...)` of a function" : err.detail.construct == "narrows" ? "the `narrows(...)` of a function" : err.detail.construct == "category" ? "`category(...)`" : err.detail.construct == "operands" ? "`operands(...)`" : err.detail.construct == "example" ? "`example(...)`" : err.detail.construct == "inline_example" ? "an inline `example(call => result)`" : err.detail.construct == "inline_object" ? "an inline object" : err.detail.construct == "composition" ? "a composition operand (`...Name`)" : err.detail.construct == "extends" ? "`$extends`" : err.detail.construct == "pattern_key" ? "a pattern key" : err.detail.construct == "description" ? "a `->` description" : err.detail.construct == "constraint_list" ? "a constraint list" : err.detail.construct == "alphanumeric_options" ? "the options of `alphanumeric`" : err.detail.construct == "enum_members" ? "the members of an `enum`" : err.detail.construct == "literal" ? "a `literal(...)` value" : err.detail.construct == "default" ? "a `default(...)` value" : err.detail.construct == "argument_list" ? "an argument list" : err.detail.construct == "import" ? "an imported type reference (`Name@file`)" : err.detail.construct == "slot" ? "a template slot" : err.detail.construct == "property_declaration" ? "`property(...)`" : err.detail.construct == "suggest" ? "`suggest(...)`" : err.detail.construct == "quoted_string" ? "a quoted string" : err.detail.construct == "root" ? "the `$schema` value" : err.detail.construct == "root_union" ? "a root `$schema` union" : err.detail.construct == "property_union" ? "a property-level union (a YAML list of options)" : err.detail.construct == "property_value" ? "a property's value" : err.detail.construct == "property_map" ? "a mapping of property names to types" : err.detail.construct == "property_name" ? "a property name" : err.detail.construct == "types_table" ? "the `types` table" : err.detail.construct == "object_description" ? "`$description`" : err.detail.construct == "removed_declaration" ? "a `removed(...)` declaration" : err.detail.construct == "advise_unknown_keys" ? "`$advise-unknown-keys`" : err.detail.construct == "key_advice_scope" ? "`$key-advice-scope`" : err.detail.construct == "constraints_block" ? "`$constraints`" : err.detail.construct == "schema_object" ? "a nested schema object" : err.detail.construct == "overload" ? "the overloads of a function" : "a `pattern`" }}.
::end-block

::block when="err.detail.reason == 'convert' && err.detail.cause == 'function_type'"
`{{ err.detail.property }}` is a `function` type, which is description-only: it describes a callable and cannot type a value in a document schema. Declare a value type here instead.
::end-block

::block when="err.detail.reason == 'convert' && err.detail.cause != 'function_type'"
The type string{{ err.detail.property ? " for " + err.detail.property + "" : "" }} parses, but cannot become a JSON Schema: a constraint does not fit its type, or union arms declare different defaults. Correct the declaration shown below.
::end-block

::block when="err.detail.reason == 'slot_inadmissible'"
The slot `{{ err.detail.expression }}` produced a value this position cannot take. Change the slot{{ err.detail.property ? " at " + err.detail.property + "" : "" }} so it returns a definition that fits.
::end-block

::block when="err.detail.reason == 'slot_pattern_rejected'"
The slot `{{ err.detail.expression }}` produced a pattern the schema cannot use. Change the slot{{ err.detail.property ? " at " + err.detail.property + "" : "" }} so it returns a definition that fits.
::end-block

::block when="err.detail.reason == 'slot_not_a_type'"
The slot `{{ err.detail.expression }}` returned something that is not a type definition. Change the slot{{ err.detail.property ? " at " + err.detail.property + "" : "" }} so it returns a definition that fits.
::end-block

::block when="err.detail.reason == 'slot_nested'"
The slot `{{ err.detail.expression }}` returned another slot; a slot's value must be final. Change the slot{{ err.detail.property ? " at " + err.detail.property + "" : "" }} so it returns a definition that fits.
::end-block

::block when="err.detail.reason == 'slot_reachable'"
The slot `{{ err.detail.expression }}` returned a definition that reaches another slot; a slot's value must be final. Change the slot{{ err.detail.property ? " at " + err.detail.property + "" : "" }} so it returns a definition that fits.
::end-block

::block when="err.detail.reason == 'slot_local_reference'"
The slot `{{ err.detail.expression }}` returned a definition with a local `$ref`, which would change meaning once placed in this schema. Change the slot{{ err.detail.property ? " at " + err.detail.property + "" : "" }} so it returns a definition that fits.
::end-block

::block when="err.detail.reason == 'slot_invalid_expansion'"
The slot `{{ err.detail.expression }}` returned a value that cannot be expanded in place. Change the slot{{ err.detail.property ? " at " + err.detail.property + "" : "" }} so it returns a definition that fits.
::end-block

::block when="err.detail.reason == 'slot_result'"
The slot `{{ err.detail.expression }}` returned a value that cannot fill its position. Change the slot{{ err.detail.property ? " at " + err.detail.property + "" : "" }} so it returns a definition that fits.
::end-block

::block when="err.detail.reason == 'not_a_schema_document'"
`{{ err.detail.file }}` cannot serve as a schema here: {{ err.detail.cause == "types_only" ? "it declares only named types, no $schema" : err.detail.cause == "no_schema_property" ? "it has no top-level $schema" : err.detail.cause == "not_a_mapping" ? "its top level is not a mapping" : err.detail.cause == "json_missing_dialect" ? "it is JSON without a $schema dialect declaration" : err.detail.cause == "selected_by_kind" ? "its kind selects a document definition, not a schema" : err.detail.cause == "namespace_catalog" ? "it is a namespace catalog" : err.detail.cause == "callable_catalog" ? "it is a callable catalog" : err.detail.cause == "trigger_envelope" ? "it is a schema trigger, which activates by placement and is never referenced" : err.detail.cause == "root_union_import" ? "its root is a union, which cannot supply named imports" : err.detail.cause == "reference_import" ? "its whole schema is a reference, which cannot supply named imports" : "it is not a schema definition" }}. Reference a schema definition instead.
::end-block

::block when="err.detail.reason == 'unsupported_json_dialect'"
`{{ err.detail.file }}` declares the JSON Schema dialect `{{ err.detail.value }}`. Only `https://json-schema.org/draft/2020-12/schema` is supported; declare that dialect.
::end-block

::block when="err.detail.reason == 'invalid_json_schema'"
`{{ err.detail.file }}` is not a valid Draft 2020-12 JSON Schema{{ err.detail.schema_path ? " at `" + err.detail.schema_path + "`" : "" }}. The validator reported: `{{ err.detail.validator_message }}`
::end-block

::block when="err.detail.reason == 'schema_document' && !err.detail.parser_message"
The standalone schema document{{ err.detail.file ? " " + err.detail.file + "" : "" }} is malformed at the place shown below. Correct its envelope or its text so it reads as a schema.
::end-block

::block when="err.detail.reason == 'schema_document' && err.detail.parser_message"
The schema document{{ err.detail.file ? " " + err.detail.file + "" : "" }} does not parse, so it cannot be read as a schema. The parser reported: `{{ err.detail.parser_message }}`
::end-block

::block when="err.detail.reason == 'blank_category_name'"
The `categories:` entry `{{ err.detail.property }}` has a blank name. Write the name, as `Name` or `Name -> description`, or remove the entry.
::end-block

::block when="err.detail.reason == 'blank_category_description'"
The `categories:` entry `{{ err.detail.property }}` has nothing after its `->`. Write the description, or remove the `->`.
::end-block

::block when="err.detail.reason == 'callable_catalog'"
{{ err.detail.catalog == "not_a_catalog" ? "The file is not a callable catalog of the expected kind" + (err.detail.callable_other ? " (`kind: " + err.detail.callable_other + "`)" : "") + ". Declare that `kind` at its top level." : err.detail.catalog == "missing_categories" ? "The catalog has no `categories:` list. Add one that lists every category its callables name." : err.detail.catalog == "categories_shape" ? "`categories` is not a list. Write it as a list of category entries." : err.detail.catalog == "category_entry_shape" ? "A `categories` entry is not text. Write each entry as `name` or `name -> description`." : err.detail.catalog == "category_description" ? "A `categories` entry ends in `->` with no description. Add the description, or remove the `->`." : err.detail.catalog == "category_blank" ? "A `categories` entry has a blank name. Give the category a name." : err.detail.catalog == "duplicate_category" ? "The category `" + err.detail.callable + "` is listed twice. Keep one entry." : err.detail.catalog == "types_shape" ? "`types` is not a mapping of named types. Write it as a mapping from each name to its type." : err.detail.catalog == "no_callable" ? "`types` declares no callable. Add at least one `function(...)` entry." : err.detail.catalog == "mixed_types" ? "`" + err.detail.callable + "` mixes `function(...)` options with other types. A callable is one `function` or a union of them; move the other types to a helper entry." : err.detail.catalog == "invalid_call_name" ? "`" + err.detail.callable + "` cannot be written as a call name in an expression. Rename it to an identifier." : err.detail.catalog == "built_in_name" ? "`" + err.detail.callable + "` reuses a name the built-in function `" + err.detail.callable_other + "` already owns. Rename it." : err.detail.catalog == "folded_name" ? "`" + err.detail.callable + "` and `" + err.detail.callable_other + "` are the same callable name, because names are matched without regard to ASCII case. Rename one." : err.detail.catalog == "missing_category" ? "No overload of `" + err.detail.callable + "` names a `category(...)`. Add one to at least one overload." : err.detail.catalog == "undeclared_category" ? "`" + err.detail.callable + "` names the category `" + err.detail.callable_other + "`, which `categories:` does not list. List it, or correct the name." : err.detail.catalog == "differing_categories" ? "The overloads of `" + err.detail.callable + "` name different categories. Name one category for all of them." : err.detail.catalog == "template_slot" ? "`" + err.detail.callable + "` holds a template slot. A callable catalog is read passively and resolves no slot; write the type literally." : err.detail.catalog == "foreign_reference" ? "`" + err.detail.callable + "` references `" + err.detail.callable_other + "`, a type of another file. A callable catalog resolves only its own helper types; declare the type in this catalog." : err.detail.catalog == "callable_as_type" ? "`" + err.detail.callable + "` uses the callable `" + err.detail.callable_other + "` as a type. Only helper types can be referenced; reference a helper instead." : err.detail.catalog == "undeclared_reference" ? "`" + err.detail.callable + "` references `" + err.detail.callable_other + "`, which this catalog does not declare. Declare it under `types`, or correct the name." : err.detail.catalog == "mutation_narrows" ? "The mutation `" + err.detail.callable + "` declares `narrows(...)`. Narrowing describes what an expression guard proves; remove it." : err.detail.catalog == "duplicate_overload" ? "Two overloads of `" + err.detail.callable + "` accept exactly the same call. Remove one, or change its parameters." : err.detail.catalog == "function_valued" ? "An overload of `" + err.detail.callable + "` takes or returns a function value, which no call can supply. Use a value type there." : err.detail.catalog == "untranslatable" ? "An overload of `" + err.detail.callable + "` declares a parameter or return type a call cannot be bound to. Simplify that type." : err.detail.catalog == "invalid_fact" ? "The `narrows` facts of `" + err.detail.callable + "`'s overloads do not form one fact. Declare the same fact on every overload." : err.detail.catalog == "example" ? "An example of `" + err.detail.callable + "` cannot be read, or does not fit the signature it sits on. Correct the example." : err.detail.catalog == "grammar" ? "A type string of the catalog does not parse; the rule it breaks follows." : "`" + err.detail.callable + "` breaks a registration rule of callables. Correct the declaration." }}
::end-block

::block when="err.detail.reason == 'baseline'"
The baseline schema is not a simple object schema, so other schemas cannot be layered onto it. Make the baseline a single object of properties.
::end-block

::block when="err.detail.reason == 'build_validator'"
The schema converted, but no validator could be built from it. The validator reported: `{{ err.detail.validator_message }}`
::end-block

::block when="err.detail.reason == 'frontmatter_shape'"
The `$schema` value has an unsupported shape. Write it as a mapping of properties, a list of union arms, or a file reference.
::end-block

::block when="err.detail.reason == 'invalid_composition_target'"
`{{ err.detail.name }}` at `{{ err.detail.property }}` cannot be composed into an object: it is not a single object with declared properties. Compose only object types.
::end-block

::block when="err.detail.reason == 'invalid_example'"
The example file `{{ err.detail.reference }}` is missing, malformed, or does not match its schema. A broken example fails the schema; fix the example or the reference.
::end-block

::block when="err.detail.reason == 'trigger_match' && err.detail.rule == 'unknown_keys'"
This schema-trigger file{{ err.detail.field ? ", at `" + err.detail.field + "`," : "" }} holds keys the trigger grammar does not declare:

::map err.detail.keys
- `{{ i }}`
::end-map

Only these keys may be written there:

::map err.detail.allowed
- `{{ i }}`
::end-map

Remove each unknown key, or correct its spelling.
::end-block

::block when="err.detail.reason == 'trigger_match' && err.detail.rule == 'invalid_value'"
This schema-trigger file{{ err.detail.field ? ", at `" + err.detail.field + "`," : "" }} writes `{{ err.detail.value }}`, which is not an accepted value. Only these values may be written there:

::map err.detail.allowed
- `{{ i }}`
::end-map

Write one of them, or remove the key where it may be omitted.
::end-block

::block when="err.detail.reason == 'trigger_match' && err.detail.rule != 'unknown_keys' && err.detail.rule != 'invalid_value'"
A field of this schema-trigger file is malformed{{ err.detail.field ? " (`" + err.detail.field + "`)" : "" }}: {{ err.detail.rule == "missing_key" ? "the required key `" + err.detail.missing_key + "` is absent. Add it" : err.detail.rule == "wrong_shape" ? "it must be a " + err.detail.expected_type + ", and a " + err.detail.actual_type + " is written. Rewrite the value as a " + err.detail.expected_type : err.detail.rule == "null_value" ? "it is written `null`. Remove the key instead" : err.detail.rule == "empty" ? "it is empty. Give it at least one entry, or remove it where it may be omitted" : err.detail.rule == "non_string_key" ? "one of its keys is not a string. Write every key as plain text" : err.detail.rule == "invalid_name" ? "`" + err.detail.value + "` is not a kebab-case name. Use lowercase letters, digits, and single inner dashes, starting with a letter" : err.detail.rule == "count_out_of_range" ? "the count " + err.detail.count + " must be at least 1 and at most the " + err.detail.children + " conditions listed under `of`. Change the count, or list more conditions" : err.detail.rule == "type_expression" ? "a type it declares does not parse; the rule it breaks follows. Correct that type" : err.detail.rule == "union_not_allowed" ? "a match condition needs one shape per property, and a union is written. Write the alternatives as a `group:` of conditions" : err.detail.rule == "duplicate_name" ? "the name `" + err.detail.value + "` is also declared by another trigger file of the same schema source, so every file declaring it is ignored. Rename one of them" : err.detail.rule == "additive_payload" ? (err.detail.additive == "closed" ? "an additive trigger's `$schema` closes its root, and an additive layer must leave every other key to the host. Remove the root `closed` constraint" : "an additive trigger's `$schema` gives `" + err.detail.property + "` " + (err.detail.additive == "required" ? "the `required` constraint" : err.detail.additive == "default" ? "a default" : "a value composition writes (`eager` or `generated`)") + ", and an additive layer only types what the document writes. Remove it") : err.detail.failure == "no_positive_pattern" ? "every `$path` pattern is a `!` exclusion. Add a pattern that selects files" : err.detail.failure == "environment_variable" ? "the `$path` pattern `" + err.detail.value + "` reads a `{{VAR}}` environment variable, and whether a schema applies must not depend on one. Write the path itself" : err.detail.failure == "magic_root" ? "the `$path` pattern `" + err.detail.value + "` starts from `@`, whose roots depend on the launch directory. Start it from a relative path, `&`, `^`, or `~/`" : err.detail.failure == "vault_root" ? "the `$path` pattern `" + err.detail.value + "` starts from `vault:`, whose roots depend on vault configuration. Start it from a relative path, `&`, `^`, or `~/`" : err.detail.failure == "glob" ? "the `$path` pattern `" + err.detail.value + "` is not a valid glob. The glob compiler reported: `" + err.detail.glob_error + "`. Correct the glob syntax" : "the `$path` pattern `" + err.detail.value + "` has a prefix a glob may not use. Remove the prefix" }}.
::end-block

::block when="err.detail.rule == 'duplicate_name'"
The other files are:

::map err.detail.others
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.reason == 'kind_reserved' || err.detail.reason == 'kind_unavailable'"
No schema can be selected for `kind: {{ err.detail.name }}`: the definition that claims it failed. Fix that definition first.
::end-block

::block when="err.detail.reason == 'trigger_renamed'"
`{{ err.detail.field }}` uses `{{ err.detail.value }}`, which was renamed without an alias. Write `{{ err.detail.suggestion }}` instead.
::end-block

::block when="err.detail.reason == 'trigger_envelope_yaml'"
The schema-trigger file is not valid YAML. The YAML parser reported: `{{ err.detail.parser_message }}`
::end-block

::block when="err.detail.reason == 'trigger_vacuous_match'"
The schema-trigger's `match` can be satisfied by a document that has none of its keys. Add a `required` condition or a `$path` predicate outside `none`.
::end-block

::block when="err.detail.reason == 'embedded_bundle'"
The embedded schema bundle `{{ err.detail.name }}` has an unusable name or file list. This is a defect of the program that embeds it; report it.
::end-block

::block when="err.detail.reason == 'trigger_payload_not_mergeable'"
The schema-trigger payload `{{ err.detail.reference }}` is not a single object schema, so it cannot be layered onto a document's schema. Make the payload an object schema.
::end-block

::block when="err.detail.reason == 'trigger_payload_compile'"
The schema-trigger payload `{{ err.detail.reference }}` cannot be compiled into a validator. The validator reported: `{{ err.detail.validator_message }}`
::end-block

::block when="err.detail.reason == 'invalid_default'"
The default of `{{ err.detail.property }}` (schema location `{{ err.detail.schema_path }}`) does not satisfy the property's own definition.{{ err.detail.validator_message ? " The validator reported: `" + err.detail.validator_message + "`" : "" }}
::end-block

::block when="err.detail.refusals"
The definition refuses it more than once:

::map err.detail.refusals
- It is refused{{ i.keyword.rule == "integer_magnitude" ? "; an integer's magnitude must be below 2^64" : i.keyword.rule == "url_scheme" ? "; its URL scheme must be one of " + as_csv(i.keyword.allowed) : i.keyword.rule == "match_arm" ? "; its file name must match " + as_csv(i.keyword.allowed) : i.keyword.rule == "datetime_format" ? "; it must be an ISO 8601 date and time" : i.keyword.rule == "time_format" ? "; it must be an ISO 8601 time" : i.keyword.rule == "error_record" ? "; it is not a complete error record" : i.keyword.rule ? "; it is not the declaration its type requires (" + i.keyword.rule + ")" : i.keyword.grammar ? "; it is not a valid schema declaration (" + i.keyword.grammar + ")" : "" }}{{ i.validator_message ? "; the validator reported: " + i.validator_message : "" }}
::end-map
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

::block when="err.detail.reason == 'invalid_template'"
This event template's frontmatter is malformed at `{{ err.detail.property }}`. Correct that field so the template can be prepared.
::end-block

::block when="err.detail.reason == 'missing_simplified_envelope'"
The schema file{{ err.detail.file ? " " + err.detail.file + "" : "" }} is read as SimplifiedSchema without the `$schema` envelope it should declare. Wrap its properties under a top-level `$schema`.
::end-block

::block when="err.detail.reason == 'invalid_suggestion'"
The suggestion `{{ err.detail.name }}` is not a valid value for the property it suggests. Correct or remove it.
::end-block

::block when="err.detail.reason == 'baseline_yaml'"
The baseline schema file is not valid YAML. The YAML parser reported: `{{ err.detail.parser_message }}`
::end-block

::block when="err.detail.reason == 'schema_parse'"
The document's `$schema`{{ err.detail.property ? " at " + err.detail.property + "" : "" }} could not be parsed. Correct the declaration shown below.
::end-block

::block when="err.detail.reason == 'sequence_state_schema'"
The sequence's step-state schema could not be prepared. Correct the sequence's `$schema` declaration.
::end-block

::block when="err.detail.reason == 'default_preparation_failed'"
The default for `{{ err.detail.property }}`{{ err.detail.schema_path ? " (schema location " + err.detail.schema_path + ")" : "" }} could not be prepared from its {{ err.detail.via == "schema-default" ? "schema default(...)" : err.detail.via }}. Correct the default so it satisfies its definition.
::end-block

::block when="err.detail.validation_problems"
The schema check found these problems, in order:

::map err.detail.validation_problems
- `{{ i.property ? i.property : "/" }}` {{ i.reason == "missing_required" ? "is required but has no value" : i.reason == "type_mismatch" ? "has the wrong type" : i.reason == "constraint_violation" ? "breaks a rule of its declaration" : i.reason == "kind_check" ? "fails a check this kind of document adds" : i.reason == "unknown_key" ? "holds keys the schema does not declare" : i.reason == "near_miss_key" ? "holds a key the schema does not declare" : i.reason == "removed_key" ? "holds a key the schema has removed" : i.reason == "invalid_file_reference" ? "names a file that cannot be used" : "could not receive its schema default" }}{{ i.offending_properties ? ": " + as_csv(i.offending_properties) : "" }}{{ i.missing_key ? "; it lacks the key " + i.missing_key : "" }}{{ i.pattern ? "; it must match the pattern " + i.pattern : "" }}{{ is_number(i.minimum) ? "; the least value allowed is " : "" }}{{ i.minimum }}{{ is_number(i.minimum_items) ? "; the fewest items allowed is " : "" }}{{ i.minimum_items }}{{ i.union_type_mismatch ? "; no alternative of its declared type accepts a value of this type" : "" }}{{ i.suggestions ? "; did you mean " + first(i.suggestions) + "?" : "" }}{{ i.replacement ? "; the schema says to use instead: " + i.replacement : "" }}{{ i.reference ? "; the reference " + i.reference + " failed with " + i.failure : "" }}{{ i.keyword.rule == "integer_magnitude" ? "; an integer's magnitude must be below 2^64" : i.keyword.rule == "url_scheme" ? "; its URL scheme must be one of " + as_csv(i.keyword.allowed) : i.keyword.rule == "match_arm" ? "; its file name must match " + as_csv(i.keyword.allowed) : i.keyword.rule == "datetime_format" ? "; it must be an ISO 8601 date and time" : i.keyword.rule == "time_format" ? "; it must be an ISO 8601 time" : i.keyword.rule == "error_record" ? "; it is not a complete error record" : i.keyword.rule ? "; it is not the declaration its type requires (" + i.keyword.rule + ")" : i.keyword.grammar ? "; it is not a valid schema declaration (" + i.keyword.grammar + ")" : "" }}{{ i.validator_message ? "; the validator reported: " + i.validator_message : "" }}{{ i.schema_default ? "; the value is the schema default at " + i.schema_default.schema_location : "" }}{{ i.schema_default.schema_file ? " in " + i.schema_default.schema_file : "" }}{{ i.via ? " (from " + (i.via == "caller" ? "the caller" : i.via == "setter" ? "a setter" : i.via == "with" ? "a task's with: values" : i.via == "parent" ? "the parent document" : i.via == "state" ? "a value set while the document ran" : i.via == "default" ? "a default the caller supplied" : i.via == "schema-default" ? "the schema default" : i.via == "frontmatter" ? "the document's frontmatter" : i.via == "file" ? "a style file" : i.via == "composition" ? "composition" : i.via == "environment" ? "the environment" : i.via == "config" ? "the configuration" : i.via) + ")" : "" }}{{ i.description ? ". Its declaration describes it as: " + i.description : "" }}
::end-map
::end-block

::block when="err.detail.importer"
The schema file is a library that the registered bundle member `{{ err.detail.importer }}` imports.
::end-block

::block when="err.detail.file && err.detail.reason != 'not_a_schema_document' && err.detail.reason != 'unsupported_json_dialect' && err.detail.reason != 'invalid_json_schema' && err.detail.reason != 'schema_document' && err.detail.reason != 'missing_simplified_envelope'"
The schema file involved is `{{ err.detail.file }}`.
::end-block

::block when="err.detail.key"
The list declares this schema under its `{{ err.detail.key }}` key.
::end-block

::code {{ err.location }}
