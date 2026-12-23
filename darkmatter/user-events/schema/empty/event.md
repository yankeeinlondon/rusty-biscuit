---
title: 'Empty Schema{{ err.detail.name ? ": " + err.detail.name : err.detail.property ? ": " + err.detail.property : "" }}'
severity: error
detail-usage:
    certain: lifecycle
    reason: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(slot_empty; required) -> the failure, as a token a lifecycle handler can match
        property: string -> the authored path of the failing declaration
        name: string -> the named type, kind, function, or trigger label involved
        file: string -> the schema file involved, when it is not the location itself
        key: string -> the list key that declares this schema
        expression: string -> the slot expression as written
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: schema/empty
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: schemas/task.yaml
        line: 3
    detail:
        reason: slot_empty
        expression: enum_values("states")
        property: status
        certain: true
---

The slot `{{ err.detail.expression }}`{{ err.detail.property ? " at " + err.detail.property + "" : "" }} produced no element, and the list it fills has no literal element, so the schema would be empty. Make the slot produce at least one element, or write one in the list beside it.

::block when="err.detail.file"
The schema file involved is `{{ err.detail.file }}`.
::end-block

::block when="err.detail.key"
The list declares this schema under its `{{ err.detail.key }}` key.
::end-block

::code {{ err.location }}
