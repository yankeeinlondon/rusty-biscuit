---
title: 'Not One Action Call{{ err.detail.property ? ": " + err.detail.property : "" }}'
severity: error
detail-usage:
    certain: lifecycle
    reason: lifecycle
    name: lifecycle
    expression: lifecycle
    target: lifecycle
    action: lifecycle
    owner: lifecycle
    iteration: lifecycle
    action_index: lifecycle
    total_actions: lifecycle
    rule: lifecycle
    actual_type: lifecycle
    value_rule: lifecycle
    value: lifecycle
    found: lifecycle
    subject: lifecycle
    count: lifecycle
    expected_count: lifecycle
    suggestion: lifecycle
    allowed: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(invalid_property, empty_action, set_empty_key, set_dynamic_key, with_whole_mapping, with_dynamic_key, lifecycle_expression, evaluation_failed, with_evaluation_failed, cancellation_recovery, loop_invalid, rate_limit_policy_not_accepted, invalid_loop_action, malformed, non_positive, out_of_range, call_shape, set_destination; required) -> always call_shape for this classification
        property: string -> the authored path of the invalid value
        name: string -> the key as written
        expression: string -> the authored interpolation given in place of a mapping, or the `max` template whose result is refused
        event: string -> the lifecycle event whose evaluation failed
        target: string -> the document a `with` overlay was evaluated for
        action: string -> the recovery action a cancellation refused
        owner: enum(group, sequence) -> the container that owns the loop
        iteration: number(integer) -> the 1-based loop pass that ran the action
        action_index: number(integer) -> the 1-based position of the loop action
        total_actions: number(integer) -> how many loop actions the pass held
        rule: enum(loop_type, missing_authored_source, loop_condition_conflict, loop_condition_missing, loop_condition_empty, loop_condition_type, loop_action_aliases, loop_actions_type, loop_action_type, loop_action_empty, loop_action_syntax, loop_action_unknown_op, loop_action_arity, loop_action_missing_field, loop_action_field_type, loop_action_field_empty, loop_max_type, loop_max_zero, loop_max_too_large, loop_max_unresolved, loop_max_resolved_null, loop_max_resolved_empty, loop_max_resolved_invalid, loop_rate_limit_type, loop_rate_limit_value, loop_unknown_key, loop_merge_value_type, loop_merge_target_type, loop_reserved_property) -> which lifecycle or loop grammar rule the value breaks
        actual_type: string -> the type that was written
        value_rule: enum(shell_value_outside_set, not_a_number, not_a_whole_number, not_a_string, template_in_configuration) -> for `lifecycle_expression`, the rule the evaluated value breaks
        value: string -> the value the rule refuses, as written or as it evaluated
        found: string -> the template syntax found in the value
        subject: string -> the loop key, action operation, action field, or property the rule is about
        count: number(integer) -> how many arguments the loop action was given
        expected_count: number(integer) -> how many arguments the loop action takes
        suggestion: string -> the nearest accepted loop key
        allowed: string[] -> the loop keys accepted here
        certain: boolean -> whether the problem is proven rather than inferred
example:
    code: lifecycle/invalid-value/call-shape
    origin: author
    disposition: correctable
    at: '2026-12-13T09:34:00Z'
    detail:
        reason: call_shape
        property: start[0]
        event: start
        certain: true
---

::block when="template_value(err.location)"
`{{ template_value(err.location) }}` is a valid expression, but it is not one action call.
::end-block

::block when="!template_value(err.location)"
The action{{ err.detail.property ? " at `" + err.detail.property + "`" : "" }} is a valid expression, but it is not one action call.
::end-block

An action written as text is exactly one call, such as `info('done')` or `set_frontmatter(spec, 'status', 'open')`. An operator, a property read, parentheses around the call, or a callback argument makes it a different expression, which names no action to run.

Write the action as one call. To run it only when a condition holds, put the call in the `then:` list of an item that has `when:`, rather than combining the condition into the call.

::block when="err.detail.event"
The action is in the `{{ err.detail.event }}` event.
::end-block

::code {{ err.location }}
