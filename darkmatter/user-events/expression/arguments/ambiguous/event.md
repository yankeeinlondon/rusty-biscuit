---
title: 'Ambiguous Function Call{{ err.detail.name ? ": " + err.detail.name : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(ambiguous_overload, ambiguous, invalid_arguments; required) -> which check refused the call, as a token a lifecycle handler can match
        name: string -> the function called
        signatures: string[] -> the signatures that accept the arguments equally well
        exact: boolean -> whether they all accept the arguments unchanged, rather than after conversion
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
    code: expression/arguments/ambiguous
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: ambiguous_overload
        name: pick
        exact: true
        signatures:
            - 'pick(a: string, b: string): string'
            - 'pick(a: string, b: string | number): string'
        certain: true
---

::block when="err.detail.reason == 'ambiguous_overload' || err.detail.reason == 'ambiguous'"
More than one signature of `{{ err.detail.name }}` accepts these arguments{{ err.detail.exact ? " unchanged" : err.detail.reason == 'ambiguous_overload' ? " after conversion" : "" }}, so the call cannot choose between them. Convert an argument to the exact type of the signature you mean.
::end-block

::block when="err.detail.reason == 'invalid_arguments'"
The template's call to `{{ err.detail.name }}` matches more than one signature. Correct the call in the template.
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
