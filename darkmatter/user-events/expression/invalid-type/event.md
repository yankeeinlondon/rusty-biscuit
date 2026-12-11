---
title: 'Wrong Type in Expression{{ err.detail.name ? ": " + err.detail.name : err.detail.property ? ": " + err.detail.property : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(arithmetic, invalid_spread_operand, with_evaluation, task_when_evaluation, loop_evaluation, lifecycle_evaluation, break_without_loop, task_value, provider_evaluation; required) -> which operation received the wrong type, as a token a lifecycle handler can match
        name: string -> the operator, or the `with:` target, involved
        expected_type: string -> the type the operation accepts
        actual_type: string -> the type it received
        property: string -> the authored path that holds the expression
        expression: string -> the expression as authored
        event: string -> the lifecycle event the expression runs in
        task: string -> the sequence task that holds the expression
        via: enum(body, frontmatter, condition) -> whether the expression sits in the document body, a frontmatter value, or a `when=` condition
        supplier: enum(caller, setter, directive_set, with, lifecycle_action, lifecycle_set, parent, state, default, data) -> the operation that supplied the value, when the document did not write it
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
        certain: boolean -> whether the problem is proven rather than predicted by the editor
        list:
            $constraints: {closed: true}
            key: string -> the list key whose template holds the expression
            row: number(integer) -> the list row being rendered
            id: string -> that row's identifier
example:
    code: expression/invalid-type
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: arithmetic
        name: Multiplication
        expected_type: number
        expression: 'true * 2'
        certain: true
---

::block when="err.detail.reason == 'arithmetic'"
{{ err.detail.name }} needs {{ err.detail.expected_type }} operands, and one operand is not a number. Convert the operand first, for example with `number(value, 0)`.
::end-block

::block when="err.detail.reason == 'invalid_spread_operand'"
An object spread (`...value`) needs {{ err.detail.expected_type }}, but the operand is {{ err.detail.actual_type }}. Spread only an object, or guard the operand so it is `null` when it is not one.
::end-block

::block when="err.detail.reason == 'with_evaluation'"
The `with:` value for `{{ err.detail.name }}` at `{{ err.detail.property }}` could not be evaluated. Correct the expression so it produces a value of the type the target accepts.
::end-block

::block when="err.detail.reason == 'task_when_evaluation' || err.detail.reason == 'loop_evaluation' || err.detail.reason == 'lifecycle_evaluation' || err.detail.reason == 'task_value' || err.detail.reason == 'provider_evaluation'"
The expression at `{{ err.detail.property }}`{{ err.detail.event ? " in the `" + err.detail.event + "` event" : "" }}{{ err.detail.task ? " of " + err.detail.task : "" }} could not be evaluated. Correct the expression so every value it reads exists and has the type it is used as.
::end-block

::block when="err.detail.reason == 'break_without_loop'"
`{{ err.detail.property }}` in the `{{ err.detail.event }}` event runs `break`, but the document is not looping. Use `break` only in a document that declares `loop:`.
::end-block

::block when="err.detail.actual_type && err.detail.reason != 'invalid_spread_operand'"
The value has the type {{ err.detail.actual_type }}.
::end-block

::block when="err.detail.expression"
The expression is `{{ err.detail.expression }}`.
::end-block

::block when="err.detail.supplier"
The value of `{{ err.detail.property }}` came from {{ err.detail.supplier == "lifecycle_action" ? "the `" + err.detail.supplier_action + "` action's `with." + err.detail.supplier_key + "`" : err.detail.supplier == "lifecycle_set" ? (err.detail.supplier_event ? "a `set` action in the `" + err.detail.supplier_event + "` event" : "a lifecycle `set` earlier in the run") : err.detail.supplier == "directive_set" ? "the including directive's `set` option" : err.detail.supplier == "data" ? "data the caller supplied" : err.detail.supplier == "with" ? (err.detail.supplier_key ? "the task's `with." + err.detail.supplier_key + "`" : "a task's `with:` values") : err.detail.supplier == "setter" ? (err.detail.setter_argument ? "the setter `" + err.detail.setter_argument + "`" : "a setter") : err.detail.supplier == "parent" ? "the including document" : err.detail.supplier == "state" ? "the composition state" : err.detail.supplier == "default" ? "a default the caller supplied" : "the caller" }}, not from the document.
::end-block

::block when="err.detail.via == 'condition'"
The expression is the condition of a `when=` option.
::end-block

::block when="err.detail.list"
The expression is in the template of the list key `{{ err.detail.list.key }}`{{ err.detail.list.id ? ", in the row `" + err.detail.list.id + "`" : "" }}.

::block when="err.detail.list.row"
The failing row is number {{ err.detail.list.row }}.
::end-block
::end-block

::code {{ err.location }}
