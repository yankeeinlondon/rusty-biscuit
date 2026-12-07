---
title: '{{ err.detail.property ? "Invalid Lifecycle Value: " + err.detail.property : "Invalid Lifecycle Value" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(invalid_property, empty_action, set_empty_key, set_dynamic_key, with_whole_mapping, with_dynamic_key, lifecycle_expression, evaluation_failed, with_evaluation_failed, cancellation_recovery, loop_invalid, rate_limit_policy_not_accepted, invalid_loop_action; required) -> what is wrong with the value, as a token a lifecycle handler can match
        property: string -> the authored path of the invalid value
        name: string -> the key as written
        expression: string -> the authored interpolation given in place of a mapping
        event: string -> the lifecycle event whose evaluation failed
        target: string -> the document a `with` overlay was evaluated for
        action: string -> the recovery action a cancellation refused
        owner: enum(group, sequence) -> the container that owns the loop
        iteration: number -> the 1-based loop pass that ran the action
        action_index: number -> the 1-based position of the loop action
        total_actions: number -> how many loop actions the pass held
        description: string -> the lifecycle grammar's or runtime's own wording of the rule, quoted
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

::block when="err.detail.reason == 'invalid_property'"
This lifecycle property does not have a value the lifecycle grammar accepts. Correct the value at this property.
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

::block when="err.detail.reason == 'lifecycle_expression'"
A lifecycle value could not be used where it was written: a control action received an argument of the wrong shape, or a `proxy` overlay holds template syntax. Correct the value.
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

::block when="err.detail.reason == 'loop_invalid'"
This `loop` definition is not valid. Correct the loop key it names.
::end-block

::block when="err.detail.reason == 'rate_limit_policy_not_accepted'"
`on_rate_limit` is not accepted on a {{ err.detail.owner }} loop. Only a document loop has a provider that reports rate limits; move the policy to the looping document, or remove it.
::end-block

::block when="err.detail.reason == 'invalid_loop_action'"
Loop action {{ err.detail.action_index }} of {{ err.detail.total_actions }} failed in pass {{ err.detail.iteration }}. Correct the action so it fits the values it reads and writes.
::end-block

::block when="err.detail.description"
The reported rule: {{ err.detail.description }}
::end-block


::code {{ err.location }}
