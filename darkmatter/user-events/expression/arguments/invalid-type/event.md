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
        arguments: "{ signature: string, parameter: string, position: number(required), expected_type: string, actual_type: string, problem: enum(source_excluded, null_not_admitted, conversion) }[] -> each argument that does not fit, in order"
        property: string -> the authored path that holds the call
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> whether the expression sits in the document body, a frontmatter value, or a `when=` condition
        certain: boolean -> whether the problem is proven rather than predicted by the editor
        list:
            $constraints: {closed: true}
            key: string -> the list key whose template holds the expression
            row: number -> the list row being rendered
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
