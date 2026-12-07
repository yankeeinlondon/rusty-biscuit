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
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(constraint_violation, kind_check, parameter_binding, setter_number, index_out_of_range, path_missing, removal_conflict, malformed_stored_hash, effect_invalid_key, shell_value_embedded_nul, shell_value_guard_refinement, empty_agent_list, unsupported_interactive_schema, autocomplete_over_cap, invalid_timeout, invalid_model, argument_rejected, selection_key_as_data; required) -> what was wrong, as a token a lifecycle handler can match
        property: string -> the property whose value is refused
        via: string -> where the value came from
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        edit_path: string -> the property path an edit command was asked to set, when the edit was refused
        consequence: string -> what the run did with the value instead of failing
        value: any -> the value as written or passed
        name: string -> the placeholder a shell command fills
        command: string -> the shell command as authored
        expected_type: string -> the type a shell placeholder declares
        actual_type: string -> the shape the interactive prompt cannot collect
        option: string -> the command-line option the provider rejected
        provider: string -> the provider that rejected the value
        exit_code: number -> the provider's exit code
        native_line: string -> the provider's own message line
        line_shown: boolean -> the provider's own message already appeared in its output
        forwarded: boolean -> the rejected argument was one the caller passed through to the provider
        variable: string -> the environment variable that chose the model
        suggestions: string[] -> values the provider offered instead
        limit: number -> the most candidates a query may match
        length: number -> how many items the list a setter path indexes holds
        reference: string -> the query or reference as typed
        file: string -> the document holding the value or a setter path could not be applied to, the task file whose `with:` should choose the provider or model, or the configuration file that chose the model
        placement: enum(composed_document, task_with, referenced_task_with, child_with, unread) -> where a step's provider or model selection belongs
        minimum: number -> the least value the declaration allows
        minimum_items: number -> the fewest items the declaration allows
        pattern: string -> the pattern the value must match
        missing_key: string -> the key every type-compatible alternative requires
        validator_message: string -> the schema validator's own wording
        hash_failure: enum(value_type, unknown_kind, field_type, ignored_entry_type, missing_field, detailed_shape, component_count, not_a_hash, section_level, shape_mismatch) -> for `malformed_stored_hash`, the rule the stored hash breaks
        hash_field: string -> the field inside the stored hash the rule is about
        hash_value: string -> the offending text as stored
        hash_kind: string -> the hash kind the stored value was read as
        expected_count: number -> how many `-`-joined components the hash kind takes
        count: number -> how many components the stored hash holds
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
            line: number
            column: number
            byte_offset: number
        validation_problems: >-
            { code: string(required), reason: enum(missing_required, type_mismatch, constraint_violation, kind_check, unknown_key, near_miss_key, removed_key, invalid_file_reference, default_preparation_failed; required),
            property: string(required), via: string, origin: enum(author, caller, provider, environment, internal),
            schema_path: string, location: { file: string(required), line: number, column: number, section: string },
            arm_index: number, description: string, validator_message: string, replacement: string,
            offending_properties: string[], suggestions: string[], reference: string, failure: string,
            minimum_items: number, minimum: number, pattern: string, missing_key: string, union_type_mismatch: boolean,
            union_rules: { arm: number(required), kind: enum(type, minimum, pattern; required),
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

::block when="err.detail.consequence == 'dropped'"
The run discarded this optional value and goes on without it.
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
- `{{ i.property ? i.property : "/" }}` {{ i.reason == "missing_required" ? "is required but has no value" : i.reason == "type_mismatch" ? "has the wrong type" : i.reason == "constraint_violation" ? "breaks a rule of its declaration" : i.reason == "kind_check" ? "fails a check this kind of document adds" : i.reason == "unknown_key" ? "holds keys the schema does not declare" : i.reason == "near_miss_key" ? "holds a key the schema does not declare" : i.reason == "removed_key" ? "holds a key the schema has removed" : i.reason == "invalid_file_reference" ? "names a file that cannot be used" : "could not receive its schema default" }}{{ i.offending_properties ? ": " + as_csv(i.offending_properties) : "" }}{{ i.missing_key ? "; it lacks the key " + i.missing_key : "" }}{{ i.pattern ? "; it must match the pattern " + i.pattern : "" }}{{ is_number(i.minimum) ? "; the least value allowed is " : "" }}{{ i.minimum }}{{ is_number(i.minimum_items) ? "; the fewest items allowed is " : "" }}{{ i.minimum_items }}{{ i.union_type_mismatch ? "; no alternative of its declared type accepts a value of this type" : "" }}{{ i.suggestions ? "; did you mean " + first(i.suggestions) + "?" : "" }}{{ i.replacement ? "; the schema says to use instead: " + i.replacement : "" }}{{ i.reference ? "; the reference " + i.reference + " failed with " + i.failure : "" }}{{ i.validator_message ? "; the validator reported: " + i.validator_message : "" }}{{ i.schema_default ? "; the value is the schema default at " + i.schema_default.schema_location : "" }}{{ i.schema_default.schema_file ? " in " + i.schema_default.schema_file : "" }}{{ i.via ? " (from " + (i.via == "caller" ? "the caller" : i.via == "setter" ? "a setter" : i.via == "with" ? "a task's with: values" : i.via == "parent" ? "the parent document" : i.via == "state" ? "a value set while the document ran" : i.via == "default" ? "a default the caller supplied" : i.via == "schema-default" ? "the schema default" : i.via == "frontmatter" ? "the document's frontmatter" : i.via == "file" ? "a style file" : i.via == "composition" ? "composition" : i.via == "environment" ? "the environment" : i.via == "config" ? "the configuration" : i.via) + ")" : "" }}
::end-map
::end-block

::code {{ err.location }}

::block when="err.detail.edit_path"
`{{ err.detail.edit_path }}` was not set, and the file is unchanged.
::end-block

::block when="err.detail.setter_argument"
The setter was written as `{{ err.detail.setter_argument }}`.
::end-block
