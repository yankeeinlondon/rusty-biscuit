---
title: '{{ err.detail.reason == "completion_schema" ? "Document Does Not Satisfy Its Schema" : err.detail.reason == "agent_frontmatter_rejected" ? "Agent Frontmatter Edit Cannot Be Saved" : err.detail.reason == "output_invalid" ? "Agent Output Does Not Satisfy Its Contract" : "Output Cannot Be Rendered" }}'
severity: error
detail-usage:
    problems[].keyword.expected: report
    problems[].keyword.found: report
    problems[].keyword.name: report
    problems[].keyword.arm: report
    problems[].keyword.actual_type: report
    problems[].keyword.construct: report
    problems[].keyword.inner: report
    problems[].keyword.type_name: report
    problems[].keyword.option: report
    problems[].keyword.other: report
    problems[].keyword.count: report
    problems[].keyword.limit: report
    problems[].keyword.position: report
    certain: lifecycle
    model: lifecycle
    session_id: lifecycle
    exit_code: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(output_invalid, completion_schema, agent_frontmatter_rejected, render_unsupported, render_lossy, feature_unresolved, feature_head_required; required) -> what failed, as a token a lifecycle handler can match
        problems: "{ property: string(required), kind: enum(missing, invalid; required), reason: enum(missing_required, type_mismatch, constraint_violation, kind_check, unknown_key, near_miss_key, removed_key, invalid_file_reference; required), minimum: number, minimum_items: number(integer), pattern: string, suggestions: string[], replacement: string, validator_message: string, keyword: { rule: enum(integer_magnitude, url_scheme, match_arm, datetime_format, time_format, declaration_unparsed, declaration_form, declaration_not_required, declaration_not_container, declaration_not_mapping, declaration_missing_property, error_record), allowed: string[], expected: string[], found: string, name: string, arm: number(integer), actual_type: string, grammar: enum(unexpected, unclosed, missing, argument_count, no_arguments, missing_arguments, unknown_option, option_not_valid, option_order, invalid_argument, duplicate, conflict, required_after_optional, not_last, optional_not_allowed, union_not_allowed, not_allowed, nesting_limit, invalid_value, slot_position, removed, built_in_type, invalid_expression, wrong_shape, narrows_returns, narrows_unknown_parameter, narrows_rest_parameter, narrows_family, narrows_missing_overload, narrows_differing_overloads), construct: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern), inner: enum(type_expression, type_name, union, group, list, tuple, tuple_spread, function, parameters, rest_parameter, returns, narrows, category, operands, example, inline_example, inline_object, composition, extends, pattern_key, description, constraint_list, alphanumeric_options, enum_members, literal, default, argument_list, import, slot, property_declaration, suggest, quoted_string, name, root, root_union, property_union, property_value, property_map, property_name, types_table, object_description, removed_declaration, advise_unknown_keys, key_advice_scope, constraints_block, schema_object, overload, pattern), type_name: string, option: string, other: string, count: number(integer), limit: number(integer), position: enum(property_type, tuple_element, tuple_spread, function_parameter, function_return, function_narrows, property_declaration, root, root_union_arm, property_key, pattern_key, import_path, type_name) } }[] -> each property the completed document fails, in schema declaration order"
        cause: enum(missing_closing_fence, malformed_structure, unlocated_literal, literal_changes_values, duplicate_key, not_a_mapping, invalid_yaml) -> why the agent's frontmatter cannot be saved
        property: string -> the frontmatter property at fault
        key: string -> the key the agent wrote twice
        form: enum(double_quoted, single_quoted, flow_sequence, flow_mapping, block_scalar, anchor, tag, sequence_entry, complex_key, mapping_value, structure) -> the YAML form an agent-written value starts but does not complete
        failure: enum(missing, not_a_scalar, node_properties, unsupported_shape) -> why an agent-written value cannot be stored as a literal token
        agent_edit: boolean -> whether the agent wrote the line at fault during this run
        parser_message: string -> the YAML parser's own message, quoted
        label: string -> the renderer's label for the content it cannot render
        renderer_message: string -> the renderer's own account of the information a conversion would lose, quoted
        feature: string -> the page feature that could not be placed
        target: string -> the render target
        provider: string -> the provider that ran
        model: string -> the model that ran
        session_id: string -> the provider session
        exit_code: number(integer) -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
        certain: boolean -> whether the problem is proven rather than inferred
example:
    code: output/invalid-value
    origin: provider
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    location: {file: notes/plan.md}
    detail:
        reason: completion_schema
        problems:
            - {property: researched_by, kind: missing, reason: missing_required}
            - {property: price, kind: invalid, reason: constraint_violation, minimum: 0}
        certain: true
---

::block when="err.detail.reason == 'output_invalid'"
The agent's output does not satisfy the document or completion contract the task requires. Revise the output before accepting it.
::end-block

::block when="err.detail.reason == 'completion_schema'"
When the run finished, `{{ err.location.file }}` did not satisfy the schema it is checked against:

::map err.detail.problems
- `{{ i.property }}` {{ i.kind == "missing" ? "is required but missing" : i.reason == "type_mismatch" ? "has the wrong type" : i.reason == "unknown_key" || i.reason == "near_miss_key" ? "is not declared by the schema" : i.reason == "removed_key" ? "has been removed from the schema" : i.reason == "invalid_file_reference" ? "names a file that cannot be used" : "breaks a rule of its declaration" }}{{ i.pattern ? "; it must match the pattern " + i.pattern : "" }}{{ is_number(i.minimum) ? "; the least value allowed is " : "" }}{{ i.minimum }}{{ is_number(i.minimum_items) ? "; the fewest items allowed is " : "" }}{{ i.minimum_items }}{{ i.suggestions ? "; did you mean " + first(i.suggestions) + "?" : "" }}{{ i.replacement ? "; the schema says to use instead: " + i.replacement : "" }}{{ i.keyword.rule == "integer_magnitude" ? "; an integer's magnitude must be below 2^64" : i.keyword.rule == "url_scheme" ? "; its URL scheme must be one of " + as_csv(i.keyword.allowed) : i.keyword.rule == "match_arm" ? "; its file name must match " + as_csv(i.keyword.allowed) : i.keyword.rule == "datetime_format" ? "; it must be an ISO 8601 date and time" : i.keyword.rule == "time_format" ? "; it must be an ISO 8601 time" : i.keyword.rule == "error_record" ? "; it is not a complete error record" : i.keyword.rule ? "; it is not the declaration its type requires (" + i.keyword.rule + ")" : i.keyword.grammar ? "; it is not a valid schema declaration (" + i.keyword.grammar + ")" : "" }}{{ i.validator_message ? "; the validator reported: " + i.validator_message : "" }}
::end-map

Ask the agent to supply the missing and corrected values, or relax the schema.
::end-block

::block when="err.detail.reason == 'agent_frontmatter_rejected'"
The agent's edit to the frontmatter of `{{ err.location.file }}` cannot be saved, so the document was rolled back to its content before the run.
::end-block

::block when="err.detail.cause == 'missing_closing_fence'"
The frontmatter has no closing `---` line. Ask the agent to keep the frontmatter fences intact.
::end-block

::block when="err.detail.cause == 'malformed_structure'"
The value of `{{ err.detail.property }}` starts {{ err.detail.form == "double_quoted" ? "a double-quoted string" : err.detail.form == "single_quoted" ? "a single-quoted string" : err.detail.form == "flow_sequence" ? "a flow sequence" : err.detail.form == "flow_mapping" ? "a flow mapping" : err.detail.form == "block_scalar" ? "a block scalar" : err.detail.form == "anchor" ? "an anchor" : err.detail.form == "tag" ? "a tag" : err.detail.form == "sequence_entry" ? "a sequence entry" : err.detail.form == "complex_key" ? "a complex key" : err.detail.form == "mapping_value" ? "a mapping value" : "a YAML structure" }} that is not valid YAML, so it is not saved as text. Complete it, or quote the whole value if it is text.
::end-block

::block when="err.detail.cause == 'unlocated_literal'"
The value of `{{ err.detail.property }}` holds a template or command expansion, so it must be stored as a literal token, but {{ err.detail.failure == "missing" ? "no value exists at that path" : err.detail.failure == "not_a_scalar" ? "it is a mapping or sequence, not a string" : err.detail.failure == "node_properties" ? "it uses an anchor, alias, tag, or merge" : "its YAML layout cannot be edited in place" }}. Write it as a plain string.
::end-block

::block when="err.detail.cause == 'literal_changes_values'"
Storing the agent's values as literal tokens would change other values in the frontmatter. Ask the agent to write those values as plain strings.
::end-block

::block when="err.detail.cause == 'duplicate_key'"
The key `{{ err.detail.key }}` appears more than once. Keep one of them.
::end-block

::block when="err.detail.cause == 'not_a_mapping'"
The frontmatter is not a mapping of `key: value` properties. Ask the agent to keep each property on its own `key: value` line.
::end-block

::block when="err.detail.cause == 'invalid_yaml'"
The frontmatter is not valid YAML. The YAML parser reported: `{{ err.detail.parser_message }}`.
::end-block

::block when="err.detail.agent_edit"
The agent wrote the line at fault during this run.
::end-block

::block when="err.detail.reason == 'render_unsupported'"
The document holds content the strict renderer cannot show: {{ err.detail.label }}. Remove that content, or render without strict mode.
::end-block

::block when="err.detail.reason == 'render_lossy'"
A conversion would lose information, which strict rendering refuses. The renderer reported: `{{ err.detail.renderer_message }}`. Render without strict mode, or remove the content it names.
::end-block

::block when="err.detail.reason == 'feature_unresolved' || err.detail.reason == 'feature_head_required'"
The page feature `{{ err.detail.feature }}` cannot be placed in the {{ err.detail.target }} output: {{ err.detail.reason == "feature_unresolved" ? "nothing produced its assets" : "it needs a document head, and this render produces only a body" }}. Render a full page, or remove the content that needs the feature.
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: `{{ err.detail.provider_message }}`.
::end-block

::code {{ err.location }}
