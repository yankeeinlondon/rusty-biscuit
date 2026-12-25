---
title: 'Wrong Type for Schema{{ err.detail.name ? ": " + err.detail.name : err.detail.property ? ": " + err.detail.property : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(slot_wrong_shape, invalid_detail_usage_shape, invalid_consumer_type, schema_validation; required) -> the failure, as a token a lifecycle handler can match
        property: string -> the authored path of the failing declaration
        name: string -> the named type, kind, function, or trigger label involved
        file: string -> the schema file involved, when it is not the location itself
        key: string -> the list key that declares this schema
        expression: string -> the slot expression as written
        expected_type: string -> the shape the slot position takes
        actual_type: string -> the shape the slot produced
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: schema/invalid-type
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: schemas/task.yaml
        line: 3
    detail:
        reason: slot_wrong_shape
        expression: shape("status")
        property: status
        expected_type: string
        actual_type: array
        certain: true
---

::block when="err.detail.reason == 'slot_wrong_shape'"
The slot `{{ err.detail.expression }}`{{ err.detail.property ? " at " + err.detail.property + "" : "" }} produced {{ err.detail.actual_type ? "a " + err.detail.actual_type + "" : "a value" }}, but its position takes {{ err.detail.expected_type ? "a " + err.detail.expected_type + "" : "another shape" }}. Change the slot so its value has that shape.
::end-block

::block when="err.detail.reason == 'invalid_detail_usage_shape'"
This event template's `detail-usage` must be a mapping from detail paths to their consumer (`lifecycle` or `report`).
::end-block

::block when="err.detail.reason == 'invalid_consumer_type'"
The `detail-usage` entry `{{ err.detail.property }}`{{ err.detail.name ? " (" + err.detail.name + ")" : "" }} must name its consumer as `lifecycle` or `report`.
::end-block

::block when="err.detail.reason == 'schema_validation'"
The document's values do not satisfy its `$schema`. Correct the values the schema refuses, or the schema if it is wrong.
::end-block

::block when="err.detail.file"
The schema file involved is `{{ err.detail.file }}`.
::end-block

::block when="err.detail.key"
The list declares this schema under its `{{ err.detail.key }}` key.
::end-block

::code {{ err.location }}
