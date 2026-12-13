---
title: '{{ err.detail.property ? "Invalid Lifecycle Value: " + err.detail.property : "Invalid Lifecycle Value" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(invalid_property, empty_action, set_empty_key, set_dynamic_key, with_whole_mapping, with_dynamic_key, lifecycle_expression, evaluation_failed, with_evaluation_failed, cancellation_recovery, loop_invalid, rate_limit_policy_not_accepted, invalid_loop_action, malformed, non_positive, out_of_range, call_shape, set_destination; required) -> what is wrong with the value, as a token a lifecycle handler can match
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
    code: lifecycle/invalid-value
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: set_dynamic_key
        property: start[0].set
        name: '{{ key }}'
        certain: true
---

::block when="err.detail.reason == 'invalid_property' && !err.detail.rule"
This lifecycle property does not have a value the lifecycle grammar accepts. Correct the value at this property.
::end-block

::block when="err.detail.rule == 'loop_type'"
`loop` takes a mapping of loop settings, and a {{ err.detail.actual_type }} is written. Write the settings as keys under `loop:`.
::end-block

::block when="err.detail.rule == 'missing_authored_source'"
Darkmatter lost track of where this lifecycle value was written, so it could not check the value for nested interpolation. This is a defect in Darkmatter rather than in the document; report it with the document that caused it.
::end-block

::block when="err.detail.reason == 'empty_action'"
This action item names no action. Write the action's verb, or remove the empty item.
::end-block

::block when="err.detail.reason == 'set_empty_key'"
`set` has an empty destination key. Name the property to write, as in `set: {property: value}`.
::end-block

::block when="err.detail.reason == 'set_dynamic_key'"
`set` has the destination key `{{ err.detail.name }}`, which is computed rather than written out. Destination keys are literal property names; write the key itself, as in `set: {property: value}`.
::end-block

::block when="err.detail.reason == 'with_whole_mapping'"
`with` was given the single interpolation `{{ err.detail.expression }}` instead of a mapping. Write each property of the overlay as its own key; a value may still be an interpolation.
::end-block

::block when="err.detail.reason == 'with_dynamic_key'"
`with` has the key `{{ err.detail.name }}`, which is computed rather than written out. Each key names a property of the target document, so write it as a plain string.
::end-block

::block when="err.detail.reason == 'lifecycle_expression' && !err.detail.value_rule"
A lifecycle value could not be used where it was written: a control action received an argument of the wrong shape, or a `proxy` overlay holds template syntax. Correct the value.
::end-block

::block when="err.detail.value_rule == 'shell_value_outside_set'"
`{{ err.detail.value }}` is a shell value, and only a `set` action runs one. Move it into a `set` action, and read the key it sets here.
::end-block

::block when="err.detail.value_rule == 'not_a_number' || err.detail.value_rule == 'not_a_whole_number'"
This control argument takes a whole number of zero or more, and it evaluated to `{{ err.detail.value }}`{{ err.detail.value_rule == "not_a_number" ? ", which is not a number" : "" }}. Write a whole number, or an expression that evaluates to one.
::end-block

::block when="err.detail.value_rule == 'not_a_string'"
This control argument takes text, such as a delay written as `"30s"`, and it evaluated to `{{ err.detail.value }}`. Write the value as text, or an expression that evaluates to text.
::end-block

::block when="err.detail.value_rule == 'template_in_configuration'"
The value of `{{ err.detail.name }}` holds `{{ err.detail.found }}`. `{{ err.detail.name }}` becomes the target's lifecycle configuration, where template syntax would run as an instruction. Remove the template syntax from the value.
::end-block

::block when="err.detail.reason == 'evaluation_failed'"
An expression in the {{ err.detail.event ? err.detail.event + " event" : "lifecycle" }} could not be evaluated when the event ran. Correct the expression, or guard it with `when:` so it runs only when its inputs exist.
::end-block

::block when="err.detail.reason == 'with_evaluation_failed'"
A value of this `with` overlay could not be evaluated{{ err.detail.target ? " for " + err.detail.target : "" }}. Correct the expression in the overlay.
::end-block

::block when="err.detail.reason == 'cancellation_recovery'"
The run was cancelled, and the `{{ err.detail.action }}` action would start it again or hand it on. Only cleanup actions run after a cancellation; remove the recovery from the cancellation handler.
::end-block

::block when="err.detail.rule == 'loop_condition_conflict'"
This `loop` has both `while` and `until`, and a loop takes one condition. Keep one of them.
::end-block

::block when="err.detail.rule == 'loop_condition_missing'"
This `loop` has no condition, so it could never end on its own. Add `until:` with the expression that ends the loop, or `while:` with the one that keeps it running.
::end-block

::block when="err.detail.rule == 'loop_condition_empty'"
The loop condition is empty. Write the expression to test, for example `until: "done"`.
::end-block

::block when="err.detail.rule == 'loop_condition_type'"
A loop condition is an expression written as a string, and a {{ err.detail.actual_type }} is written. Quote the condition, as in `until: "count >= 3"`.
::end-block

::block when="err.detail.rule == 'loop_action_aliases'"
This `loop` has both `action` and `actions`, which are two names for the same key. Keep one and put every action in it.
::end-block

::block when="err.detail.rule == 'loop_actions_type'"
The loop actions take one action or a list of actions, and a {{ err.detail.actual_type }} is written. Write a list, for example `actions: ["increment(count)"]`.
::end-block

::block when="err.detail.rule == 'loop_action_type'"
A loop action is a string such as `increment(count)` or a mapping with `op` and `prop`, and a {{ err.detail.actual_type }} is written. Rewrite this action in one of those forms.
::end-block

::block when="err.detail.rule == 'loop_action_empty'"
This loop action is empty. Write an action such as `increment(count)`, or use `[]` for no actions.
::end-block

::block when="err.detail.rule == 'loop_action_syntax'"
`{{ err.detail.value }}` is not a loop action: an action is an operation followed by its arguments in one balanced pair of parentheses. Write it as `operation(property)` or `operation(property, value)`, and close every quote and bracket.
::end-block

::block when="err.detail.rule == 'loop_action_unknown_op'"
`{{ err.detail.value }}` is not a loop action operation. Use one of `increment`, `decrement`, `set`, `append`, `prepend`, or `merge`.
::end-block

::block when="err.detail.rule == 'loop_action_arity'"
`{{ err.detail.subject }}` was given {{ err.detail.count }} argument{{ err.detail.count == 1 ? "" : "s" }}, and it takes {{ err.detail.expected_count }}.
::end-block

::block when="err.detail.rule == 'loop_action_arity' && err.detail.expected_count == 1"
Write it as `{{ err.detail.subject }}(property)`.
::end-block

::block when="err.detail.rule == 'loop_action_arity' && err.detail.expected_count != 1"
Write it as `{{ err.detail.subject }}(property, value)`.
::end-block

::block when="err.detail.rule == 'loop_action_missing_field'"
This loop action mapping has no `{{ err.detail.subject }}`. Add `{{ err.detail.subject }}:` to it; `increment` and `decrement` take `op` and `prop`, and the other operations also take `value`.
::end-block

::block when="err.detail.rule == 'loop_action_field_type'"
`{{ err.detail.subject }}` of this loop action is text, and a {{ err.detail.actual_type }} is written. Write it as a string.
::end-block

::block when="err.detail.rule == 'loop_action_field_empty'"
`{{ err.detail.subject }}` of this loop action is empty. Name the property the action changes.
::end-block

::block when="err.detail.rule == 'loop_max_type'"
`max` is the most passes the loop may run, a whole number of at least 1, and a {{ err.detail.actual_type }} is written. Write a number such as `max: 10`, or one whole-value interpolation that evaluates to one.
::end-block

::block when="err.detail.rule == 'loop_max_zero'"
`max` {{ err.detail.expression ? "evaluated to 0" : "is 0" }}, and a loop runs at least one pass. Set it to 1 or more.
::end-block

::block when="err.detail.rule == 'loop_max_zero' && err.detail.expression"
It is written as the template `{{ err.detail.expression }}`; correct the value that template reads.
::end-block

::block when="err.detail.rule == 'loop_max_too_large'"
`max` {{ err.detail.expression ? "evaluated to" : "is" }} {{ err.detail.value }}, which is more passes than this platform can count. Use a smaller cap.
::end-block

::block when="err.detail.rule == 'loop_max_unresolved'"
The `max` template `{{ err.detail.expression }}` was still unevaluated when the loop started. This is a defect in the tool rather than in the document; report it with the document, and write `max` as a number meanwhile.
::end-block

::block when="err.detail.rule == 'loop_max_resolved_null'"
The `max` template `{{ err.detail.expression }}` evaluated to nothing. Define the value it reads, or pass it on the command line as `name=value`.
::end-block

::block when="err.detail.rule == 'loop_max_resolved_empty'"
The `max` template `{{ err.detail.expression }}` evaluated to empty text. Give the value it reads a whole number of at least 1.
::end-block

::block when="err.detail.rule == 'loop_max_resolved_invalid'"
The `max` template `{{ err.detail.expression }}` evaluated to `{{ err.detail.value }}`, and a cap is a whole number of at least 1. Correct the value the template reads.
::end-block

::block when="err.detail.rule == 'loop_rate_limit_type'"
`on_rate_limit` names a policy as text, and a {{ err.detail.actual_type }} is written. Write `pause`, `abort`, or `continue`.
::end-block

::block when="err.detail.rule == 'loop_rate_limit_value'"
`{{ err.detail.value }}` is not a rate-limit policy. Write `pause`, `abort`, or `continue`.
::end-block

::block when="err.detail.rule == 'loop_unknown_key'"
`{{ err.detail.subject }}` is not a key a `loop` takes.
::end-block

::block when="err.detail.rule == 'loop_unknown_key' && err.detail.suggestion"
Did you mean `{{ err.detail.suggestion }}`?
::end-block

::block when="err.detail.rule == 'loop_unknown_key'"
Besides `gate` and the lifecycle verbs, a loop here takes:
::end-block

::map err.detail.allowed
- `{{ i }}`
::end-map

::block when="err.detail.reason == 'rate_limit_policy_not_accepted'"
`on_rate_limit` is not accepted on a {{ err.detail.owner }} loop. Only a document loop has a provider that reports rate limits; move the policy to the looping document, or remove it.
::end-block

::block when="err.detail.reason == 'invalid_loop_action'"
Loop action {{ err.detail.action_index }} of {{ err.detail.total_actions }} failed in pass {{ err.detail.iteration }}.
::end-block

::block when="err.detail.rule == 'loop_merge_value_type'"
`merge` adds the keys of a mapping to `{{ err.detail.subject }}`, and the value it was given is a {{ err.detail.actual_type }}. Give `merge` a mapping, or use `set` to replace the property.
::end-block

::block when="err.detail.rule == 'loop_merge_target_type'"
`merge` adds keys to a mapping, and `{{ err.detail.subject }}` holds a {{ err.detail.actual_type }}. Start `{{ err.detail.subject }}` as a mapping or leave it unset, or use `set` to replace it.
::end-block

::block when="err.detail.rule == 'loop_reserved_property'"
`{{ err.detail.subject }}` is a name the run itself maintains, so a loop action cannot write it. Write to a property of your own.
::end-block

::code {{ err.location }}
