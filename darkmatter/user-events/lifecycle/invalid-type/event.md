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
        rule: enum(cancelled_null, action_type, action_verb_count, set_flag, stack_type, loop_when, loop_gate_mixed, loop_gate_empty, item_type, conditional_depth, branch_empty, branch_type, when_type, long_form_among_several, item_empty, branch_without_when, flag_beside_branches, sibling_beside_then, else_without_then, when_without_action, dictionary_branch_key, flag_without_action, duplicate_flag, flag_type, invalid_value, set_shell_in_task, missing_parameter, unknown_parameter, no_overload, loop_type, missing_authored_source, bootstrap_shell) -> which lifecycle grammar rule the value breaks
        subject: string -> the key, verb, branch, or operand path the rule is about
        parameters: string[] -> the parameter names the rule lists
        count: number(integer) -> how many verbs or nesting levels were written
        maximum: number(integer) -> the most the rule admits
        accepted: string -> the forms the action accepts, as the grammar displays them
        value: string -> the frontmatter command the rule refuses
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

::block when="err.detail.reason == 'stack_invalid_shape' && !err.detail.rule"
This lifecycle list, item, or branch does not have a shape the lifecycle grammar accepts. Rewrite it as a list of actions, each one a dictionary of verbs or a guarded `when:`/`then:` item.
::end-block

::block when="err.detail.reason == 'action_invalid_long_form' && err.detail.action == 'set' && !err.detail.rule"
A value of this `set` action cannot be used as written. Correct the value as the reported rule says.
::end-block

::block when="err.detail.reason == 'action_invalid_long_form' && err.detail.action != 'set' && !err.detail.rule"
The long form of the `{{ err.detail.action }}` action has a parameter it does not accept, a value of the wrong type, or a missing required parameter. Correct its named parameters, or use the short form `{{ err.detail.action }}: value`.
::end-block

::block when="err.detail.rule == 'cancelled_null'"
`cancelled` is written `null`, and it must be a list of actions. Write `cancelled: []` to opt in to cancellation with no actions, or list the cleanup actions.
::end-block

::block when="err.detail.rule == 'action_type'"
This entry must be a dictionary holding one action verb, and a {{ err.detail.actual_type }} is written. Write it as `verb: value`.
::end-block

::block when="err.detail.rule == 'action_verb_count'"
This entry holds {{ err.detail.count }} action verbs, and it takes exactly one. Keep one verb here and move the others to their own entries.
::end-block

::block when="err.detail.rule == 'set_flag'"
`no_error` is written on a `set` action, which takes no flag: a `set` that fails always stops the list. Remove `no_error`.
::end-block

::block when="err.detail.rule == 'stack_type'"
A lifecycle event takes a list of actions or a dictionary of verbs, and a {{ err.detail.actual_type }} is written. Write the event as a list, one action per item, for example `- say: "done"`.
::end-block

::block when="err.detail.rule == 'loop_when'"
`when` is written directly under `loop:`, where it guards nothing. Put the condition on an item of `gate:`, as `- when: …`.
::end-block

::block when="err.detail.rule == 'loop_gate_mixed'"
`{{ err.detail.subject }}` is written beside `gate:`. A loop writes its lifecycle actions either as verb keys or as a `gate:` list, not both; move `{{ err.detail.subject }}` into the `gate:` list.
::end-block

::block when="err.detail.rule == 'loop_gate_empty'"
`gate:` is written as {{ err.detail.actual_type == "null" ? "`null`" : "an empty dictionary" }}. Write `gate: []` for a gate with no actions, or remove the key.
::end-block

::block when="err.detail.rule == 'item_type'"
A list item must be a verb name or a dictionary, and a {{ err.detail.actual_type }} is written. Write the item as `- verb: value`.
::end-block

::block when="err.detail.rule == 'conditional_depth'"
This `when` is nested {{ err.detail.count }} levels deep, and conditionals nest at most {{ err.detail.maximum }}. Flatten the conditions, for example by combining them with `&&`.
::end-block

::block when="err.detail.rule == 'branch_empty'"
`{{ err.detail.subject }}` is written with no action in it. Add at least one action, or remove `{{ err.detail.subject }}`.
::end-block

::block when="err.detail.rule == 'branch_type'"
`{{ err.detail.subject }}` takes a list of actions or a dictionary of verbs, and a {{ err.detail.actual_type }} is written. Write the branch as a list, one action per item.
::end-block

::block when="err.detail.rule == 'when_type'"
`when` takes an expression written as a string, and a {{ err.detail.actual_type }} is written. Quote the condition, as in `when: "count > 0"`.
::end-block

::block when="err.detail.rule == 'long_form_among_several'"
`{{ err.detail.subject }}` is written with named parameters in a dictionary that holds several verbs, which allows them only for a single verb. Write the actions as a list, one verb per item.
::end-block

::block when="err.detail.rule == 'item_empty'"
This list item is empty. Write an action in it, or remove the item.
::end-block

::block when="err.detail.rule == 'branch_without_when'"
`{{ err.detail.subject }}` is written on an item that has no `when`. Add the `when:` condition this branch belongs to, or remove `{{ err.detail.subject }}`.
::end-block

::block when="err.detail.rule == 'flag_beside_branches'"
`no_error` is written beside `then`/`else`, where it applies to nothing. Put it on the actions inside the branch.
::end-block

::block when="err.detail.rule == 'sibling_beside_then'"
`{{ err.detail.subject }}` is written beside `then` on a `when` item. Move it into `then`.
::end-block

::block when="err.detail.rule == 'else_without_then'"
`else` is written on a `when` item that has no `then`. Write the true branch under `then:`.
::end-block

::block when="err.detail.rule == 'when_without_action'"
This `when` item guards nothing. Add `then:`, or write the guarded actions beside `when`.
::end-block

::block when="err.detail.rule == 'dictionary_branch_key'"
`{{ err.detail.subject }}` is written in a dictionary of verbs, which is never conditional. Write a guarded list item instead, as `- when: …`.
::end-block

::block when="err.detail.rule == 'flag_without_action'"
`no_error` is written with no action beside it. Add the action it applies to, or remove it.
::end-block

::block when="err.detail.rule == 'duplicate_flag'"
`no_error` is written both beside `{{ err.detail.subject }}` and inside it. Keep one.
::end-block

::block when="err.detail.rule == 'flag_type'"
`{{ err.detail.subject }}` is a true-or-false flag, and a {{ err.detail.actual_type }} is written. Write `true` or `false`.
::end-block

::block when="err.detail.rule == 'invalid_value'"
`{{ err.detail.subject }}` holds a value an action cannot take: `null`, a list or mapping, or a number it cannot represent. Write a string, a number, a boolean, or a whole-value interpolation.
::end-block

::block when="err.detail.rule == 'set_shell_in_task'"
`{{ err.detail.subject }}` is assigned a whole-value `$( … )` command, and the `set` of a `side_effect:` task cannot run one. Use a `shell:` task, or assign it with `set` in the task's `setup:`/`teardown:` or in the task document's own lifecycle.
::end-block

::block when="err.detail.rule == 'missing_parameter'"
The `{{ err.detail.action }}` action is missing a required parameter. Add:
::end-block

::block when="err.detail.rule == 'unknown_parameter'"
The `{{ err.detail.action }}` action does not take every parameter written. Remove or rename:
::end-block

::block when="err.detail.rule == 'no_overload'"
No form of the `{{ err.detail.action }}` action takes these parameters together. Keep the parameters of one form:
::end-block

::map err.detail.parameters
- `{{ i }}`
::end-map

::block when="err.detail.accepted"
It accepts: `{{ err.detail.accepted }}`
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

::block when="err.detail.reason == 'invalid_property' && !err.detail.rule"
This lifecycle property does not have a value the lifecycle grammar accepts. Correct the value at this property.
::end-block

::block when="err.detail.reason == 'empty_action'"
This action item names no action. Write the action's verb, or remove the empty item.
::end-block

::block when="err.detail.rule == 'loop_type'"
`loop` takes a mapping of loop settings, and a {{ err.detail.actual_type }} is written. Write the settings as keys under `loop:`.
::end-block

::block when="err.detail.rule == 'missing_authored_source'"
The place this lifecycle value was written was lost, so the value could not be checked for nested interpolation. This is a defect in the tool rather than in the document; report it with the document that caused it.
::end-block

::block when="err.detail.rule == 'bootstrap_shell'"
A frontmatter value runs the command `{{ err.detail.value }}`, and this document has an `initialize` event, which runs before any command is approved. Move the command into a `set` action of `start` or a later event, and read the key it sets.
::end-block

::code {{ err.location }}
