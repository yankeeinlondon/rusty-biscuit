---
title: '{{ err.detail.property ? "Invalid Lifecycle Shape: " + err.detail.property : "Invalid Lifecycle Shape" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(stack_invalid_shape, action_invalid_long_form, object_data_positional, object_data_parameter, set_not_mapping, with_not_mapping, invalid_property, empty_action; required) -> what has the wrong shape, as a token a lifecycle handler can match
        property: string -> the authored path of the value with the wrong shape
        action: string -> the action verb whose value has the wrong shape
        name: string -> the action parameter that received an object
        actual_type: string -> the type or form that was written
        description: string -> the lifecycle grammar's own wording of the shape rule, quoted
        certain: boolean -> whether the problem is proven rather than inferred
example:
    code: lifecycle/invalid-type
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: set_not_mapping
        property: start[0].set
        actual_type: number
        certain: true
---

::block when="err.detail.reason == 'stack_invalid_shape'"
This lifecycle list, item, or branch does not have a shape the lifecycle grammar accepts. Rewrite it as a list of actions, each one a dictionary of verbs or a guarded `when:`/`then:` item.
::end-block

::block when="err.detail.reason == 'action_invalid_long_form' && err.detail.action == 'set'"
A value of this `set` action cannot be used as written. Correct the value as the reported rule says.
::end-block

::block when="err.detail.reason == 'action_invalid_long_form' && err.detail.action != 'set'"
The long form of the `{{ err.detail.action }}` action has a parameter it does not accept, a value of the wrong type, or a missing required parameter. Correct its named parameters, or use the short form `{{ err.detail.action }}: value`.
::end-block

::block when="err.detail.reason == 'object_data_positional'"
The `{{ err.detail.action }}` action received a YAML mapping where it expects a scalar or a list. Pass object data through a whole-value `{{{ … }}}` interpolation instead.
::end-block

::block when="err.detail.reason == 'object_data_parameter'"
The `{{ err.detail.name }}` parameter of the `{{ err.detail.action }}` action received a YAML mapping where it expects a scalar. Pass object data through a whole-value `{{{ … }}}` interpolation instead.
::end-block

::block when="err.detail.reason == 'set_not_mapping'"
`set` takes a mapping of property names to values, but this one was written as {{ err.detail.actual_type }}. Write it as `set: {property: value}`.
::end-block

::block when="err.detail.reason == 'with_not_mapping'"
`with` takes a mapping of property names to values, but this one was written as {{ err.detail.actual_type }}. Write it as `with: {property: value}`.
::end-block

::block when="err.detail.reason == 'invalid_property'"
This lifecycle property does not have a value the lifecycle grammar accepts. Correct the value at this property.
::end-block

::block when="err.detail.reason == 'empty_action'"
This action item names no action. Write the action's verb, or remove the empty item.
::end-block

::block when="err.detail.description"
The reported rule: {{ err.detail.description }}
::end-block


::code {{ err.location }}
