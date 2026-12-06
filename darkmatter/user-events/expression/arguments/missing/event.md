---
title: 'Missing Function Arguments{{ err.detail.name ? ": " + err.detail.name : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(arity, invalid_arguments; required) -> which check refused the call, as a token a lifecycle handler can match
        name: string -> the function called
        argument_count: number -> how many arguments the call supplied
        minimum: number -> the fewest arguments any signature takes
        maximum: number -> the most arguments any signature takes; absent when a signature takes any number
        signatures: string[] -> each signature the function declares, as written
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
    code: expression/arguments/missing
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: arity
        name: min
        argument_count: 0
        minimum: 1
        signatures:
            - 'min(values: number[]): number'
            - 'min(a: number, b: number, ...rest: number[]): number'
        certain: true
---

::block when="err.detail.reason == 'arity'"
`{{ err.detail.name }}` was called with {{ err.detail.argument_count }} argument{{ err.detail.argument_count == 1 ? "" : "s" }}, fewer than any of its signatures takes. Supply the missing arguments.
::end-block

::block when="err.detail.reason == 'invalid_arguments'"
The template calls `{{ err.detail.name }}` with too few arguments. Correct the call in the template.
::end-block

::block when="err.detail.minimum"
The fewest arguments any signature takes is {{ err.detail.minimum }}.
::end-block

::block when="err.detail.maximum"
The most arguments any signature takes is {{ err.detail.maximum }}.
::end-block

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
