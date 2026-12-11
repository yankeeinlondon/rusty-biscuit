---
title: '{{ err.detail.reason == "blank_reference" || err.detail.reason == "not_a_file_reference" || err.detail.reason == "remote_reference" || err.detail.reason == "recursive_reference" || err.detail.reason == "reference_outside_repository" ? "Malformed Permissions Reference" : err.detail.reason == "invalid_property_path" ? "Malformed Configuration Path" : "Permissions Reference Cannot Be Followed" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(blank_reference, not_a_file_reference, remote_reference, recursive_reference, reference_outside_repository, target_unresolvable, target_missing, target_outside_repository, target_not_a_file, target_links_refused, target_committed_unreadable, target_chained_reference, target_without_block, target_invalid_block, target_needs_repository, invalid_property_path, schema_violation; required) -> the check that refused the reference
        revision: enum(user, repository_head, repository_worktree) -> which observation of the configuration declares the reference
        property: string -> the JSON pointer of the setting holding the reference
        value: string -> the reference as written, for a refusal of its spelling
        path: string -> the property path as written, for `invalid_property_path`
        path_fault: enum(empty_segment) -> the rule of the property-path grammar the path breaks
        position: number(integer) -> the zero-based position of the path's empty segment
        reference: string -> the reference as written, for a refusal of its target
        target: string -> the file the reference resolved to
        next: string -> the further reference the target's `permissions` holds
        git_error: string -> Git's own message about the commit it could not read, quoted
        link_failure: enum(cycle, too_many, not_utf8) -> why the committed symbolic links to the target cannot be followed
        link: string -> the committed path of the symbolic link the walk stopped at
        validator_message: string -> the schema validator's own message, quoted
        keyword: >-
            { rule: enum(integer_magnitude, url_scheme, match_arm, datetime_format, time_format, declaration_unparsed, declaration_form, declaration_not_required, declaration_not_container, declaration_not_mapping, declaration_missing_property, error_record), allowed: string[], expected: string[], found: string, name: string, arm: number(integer), actual_type: string, grammar: enum(unexpected, unclosed, missing, argument_count, no_arguments, missing_arguments, unknown_option, option_not_valid, option_order, invalid_argument, duplicate, conflict, required_after_optional, not_last, optional_not_allowed, union_not_allowed, not_allowed, nesting_limit, invalid_value, slot_position, removed, built_in_type, invalid_expression, wrong_shape, narrows_returns, narrows_unknown_parameter, narrows_rest_parameter, narrows_family, narrows_missing_overload, narrows_differing_overloads), construct: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern), inner: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern), type_name: string, option: string, other: string, count: number(integer), limit: number(integer), position: enum(property_type, tuple_element, tuple_spread, function_parameter, function_return, function_narrows, property_declaration, root, root_union_arm, property_key, pattern_key, import_path, type_name) }
            -> the SimplifiedSchema keyword rule the value breaks, or the grammar verdict on a value that must be a declaration
        real_run: enum(refuses_permission, refuses_file) -> what a real run does about this refusal, reported by a dry run
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: config/malformed-path
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: remote_reference
        revision: repository_worktree
        property: /permissions
        value: https://example.com/policy.yaml
        certain: true
---

::block when="err.detail.reason == 'blank_reference'"
The `permissions` setting is an empty reference. Write the path of the file that holds the `permissions` mapping, or write the mapping inline.
::end-block

::block when="err.detail.reason == 'not_a_file_reference'"
`{{ err.detail.value }}` is not a file reference. Write a relative path, or one starting with `~/`, `&`, or `^`.
::end-block

::block when="err.detail.reason == 'remote_reference'"
`{{ err.detail.value }}` is a URL, but the `permissions` block must be a local file. Copy the block into a local file and reference that file.
::end-block

::block when="err.detail.reason == 'recursive_reference'"
`{{ err.detail.value }}` is a search across several files, but a `permissions` reference must name exactly one file.
::end-block

::block when="err.detail.reason == 'reference_outside_repository'"
`{{ err.detail.value }}` names a file outside the repository. A repository configuration may only reference a file inside the repository, written relative to it.
::end-block

::block when="err.detail.reason == 'schema_violation'"
The `permissions` reference does not match the configuration schema. Write the path of one local file.
::end-block

::block when="err.detail.reason == 'schema_violation' && err.detail.validator_message"
The validator reported: `{{ err.detail.validator_message }}`.
::end-block

::block when="err.detail.reason == 'schema_unprepared'"
The configuration cannot be judged because the configuration schema itself failed to load. The file is not at fault; reinstall or update this tool.
::end-block

::block when="err.detail.reason == 'invalid_property_path'"
A configuration value{{ err.detail.property ? " at `" + err.detail.property + "`" : "" }} is not addressed by a valid property path.{{ err.detail.path_fault == "empty_segment" ? " The path written below has an empty segment" : "" }}{{ is_number(err.detail.position) ? " at position " : "" }}{{ err.detail.position }}{{ err.detail.path_fault == "empty_segment" ? " (counted from zero); a name must stand between two dots." : "" }} Correct the setting's name.
::end-block

::block when="err.detail.path"
`{{ err.detail.path }}`
::end-block

::block when="err.detail.reason == 'target_unresolvable' || err.detail.reason == 'target_missing' || err.detail.reason == 'target_outside_repository' || err.detail.reason == 'target_not_a_file' || err.detail.reason == 'target_links_refused' || err.detail.reason == 'target_committed_unreadable' || err.detail.reason == 'target_chained_reference' || err.detail.reason == 'target_without_block' || err.detail.reason == 'target_invalid_block' || err.detail.reason == 'target_needs_repository'"
The `permissions` reference `{{ err.detail.reference }}`{{ err.detail.target ? " names `" + err.detail.target + "`, which" : "" }} {{ err.detail.reason == "target_unresolvable" ? "cannot be resolved to a file" : err.detail.reason == "target_missing" ? "does not exist" : err.detail.reason == "target_outside_repository" ? "lies outside the repository" : err.detail.reason == "target_not_a_file" ? "is not a file" : err.detail.reason == "target_links_refused" ? (err.detail.link_failure == "cycle" ? "is reached through committed symbolic links that lead back to one already followed" + (err.detail.link ? ", at `" + err.detail.link + "`" : "") : err.detail.link_failure == "not_utf8" ? "is reached through the committed symbolic link" + (err.detail.link ? " `" + err.detail.link + "`" : "") + ", whose target is not UTF-8 text" : "is reached through more committed symbolic links than Darkmatter follows") : err.detail.reason == "target_committed_unreadable" ? "cannot be read from the commit at `HEAD`" + (err.detail.git_error ? " (Git reported: `" + err.detail.git_error + "`)" : "") : err.detail.reason == "target_chained_reference" ? "holds another reference (`" + err.detail.next + "`) instead of a `permissions` mapping; references do not chain" : err.detail.reason == "target_without_block" ? "has no `permissions` mapping" : err.detail.reason == "target_invalid_block" ? "holds an invalid `permissions` block" : "needs a repository to resolve in" }}. Fix that file, or point `permissions` at another file{{ err.detail.revision == "user" && err.app == "md" ? ", or run `md init --inline` to write the block back inline" : "" }}{{ err.detail.revision == "user" ? "" : ", or write the block inline in the repository configuration" }}.
::end-block

::block when="err.detail.revision == 'repository_head'"
This reference is declared in the commit at `HEAD`, so commit the correction too: a change only in the working copy leaves it broken.
::end-block

::block when="err.detail.real_run"
This is a dry run: {{ err.detail.real_run == "refuses_permission" ? "a real run refuses every read and command that needs the permission" : "a real run refuses this configuration before it starts" }}.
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

::code {{ err.location }}
