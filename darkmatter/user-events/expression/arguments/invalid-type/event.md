---
title: 'Wrong Argument Type{{ err.detail.name ? ": " + err.detail.name : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(type, no_overload, nullable_match, uncertain, unknown, incompatible, invalid_arguments; required) -> which check refused the call, as a token a lifecycle handler can match
        name: string -> the function called
        signatures: string[] -> each signature the function declares, as written
        arguments: "{ signature: string, parameter: string, position: number(integer; required), expected_type: string, actual_type: string, problem: enum(source_excluded, null_not_admitted, conversion) }[] -> each argument that does not fit, in order"
        property: string -> the authored path that holds the call
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> whether the expression sits in the document body, a frontmatter value, or a `when=` condition
        supplier: enum(caller, setter, directive_set, with, lifecycle_action, lifecycle_set, parent, state, default, data) -> the operation that supplied the value, when the document did not write it
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
        event: string -> the lifecycle event whose action is the call, when a lifecycle action is written as a call
        certain: boolean -> whether the problem is proven rather than predicted by the editor
        list:
            $constraints: {closed: true}
            key: string -> the list key whose template holds the expression
            row: number(integer) -> the list row being rendered
            id: string -> that row's identifier
example:
    code: expression/arguments/invalid-type
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: type
        name: min
        signatures:
            - 'min(values: number[]): number'
        arguments:
            - signature: 'min(values: number[]): number'
              parameter: values
              position: 1
              expected_type: number[]
              actual_type: string
              problem: conversion
        certain: true
---

::block when="err.detail.reason == 'type' || err.detail.reason == 'incompatible'"
An argument of `{{ err.detail.name }}` has a type the function cannot accept, so the call can never succeed. Convert the value, or pass one of the declared type.
::end-block

::block when="err.detail.reason == 'no_overload'"
No signature of `{{ err.detail.name }}` accepts these argument types. Match one of the declared signatures.
::end-block

::block when="err.detail.reason == 'nullable_match'"
An argument of `{{ err.detail.name }}` fits when it has a value, but it may be `null`, which the parameter does not accept. Supply a fallback, for example with `value ?? default`, or guard the call.
::end-block

::block when="err.detail.reason == 'uncertain'"
An argument of `{{ err.detail.name }}` might not have a type the function accepts: some values of its type convert and others do not. Convert the value explicitly, or declare it more narrowly in the schema.
::end-block

::block when="err.detail.reason == 'unknown'"
The type of an argument of `{{ err.detail.name }}` is not known until the document runs, so the call cannot be checked ahead of time. Declare the value's type in the document's `$schema`.
::end-block

::block when="err.detail.reason == 'invalid_arguments'"
The template calls `{{ err.detail.name }}` with arguments it does not accept. Correct the call in the template.
::end-block

::map err.detail.arguments
- argument {{ i.position }}{{ i.parameter ? " (`" + i.parameter + "`)" : "" }}{{ i.expected_type ? " expects " + i.expected_type : "" }}{{ i.actual_type ? " but is " + i.actual_type : "" }}{{ i.problem == 'source_excluded' ? "; this function does not accept that type here" : i.problem == 'null_not_admitted' ? "; the parameter does not accept null" : i.problem == 'conversion' ? "; the value does not convert" : "" }}{{ i.signature ? " (in `" + i.signature + "`)" : "" }}
::end-map

::block when="err.detail.signatures"
`{{ err.detail.name }}` declares:

::map err.detail.signatures
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.property"
The call is at `{{ err.detail.property }}`.
::end-block

::block when="err.detail.expression"
The expression is `{{ err.detail.expression }}`.
::end-block

::block when="err.detail.supplier"
The value of `{{ err.detail.property }}` came from {{ err.detail.supplier == "lifecycle_action" ? "the `" + err.detail.supplier_action + "` action's `with." + err.detail.supplier_key + "`" : err.detail.supplier == "lifecycle_set" ? (err.detail.supplier_event ? "a `set` action in the `" + err.detail.supplier_event + "` event" : "a lifecycle `set` earlier in the run") : err.detail.supplier == "directive_set" ? "the including directive's `set` option" : err.detail.supplier == "data" ? "data the caller supplied" : err.detail.supplier == "with" ? (err.detail.supplier_key ? "the task's `with." + err.detail.supplier_key + "`" : "a task's `with:` values") : err.detail.supplier == "setter" ? (err.detail.setter_argument ? "the setter `" + err.detail.setter_argument + "`" : "a setter") : err.detail.supplier == "parent" ? "the including document" : err.detail.supplier == "state" ? "the composition state" : err.detail.supplier == "default" ? "a default the caller supplied" : "the caller" }}, not from the document.
::end-block

::block when="err.detail.event"
The call is a lifecycle action in the `{{ err.detail.event }}` event.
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
