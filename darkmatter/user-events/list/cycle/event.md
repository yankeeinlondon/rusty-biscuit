---
title: 'Circular List{{ err.detail.property ? ": " + err.detail.property : "" }}'
severity: error
detail-usage:
    certain: lifecycle
    reason: lifecycle
    data_location.file: report
    data_location.pointer: report
    data_location.line: report
    data_location.column: report
    data_location.byte_offset: report
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(cycle; required) -> the failure, as a token a lifecycle handler can match
        property: string -> the JSON Pointer of the failing value in the list
        file: string -> the list document
        key: string -> the key involved
        trail: string[] -> the lists being read, outermost first
        certain: boolean -> whether the failure is proven rather than inferred
        data_location:
            $constraints: {closed: true}
            file: string(required)
            pointer: string
            line: number(integer)
            column: number(integer)
            byte_offset: number(integer)
example:
    code: list/cycle
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: lists/tasks.yaml
        line: 4
    detail:
        reason: cycle
        property: ''
        file: lists/tasks.yaml
        trail:
            - lists/tasks.yaml
            - lists/subtasks.yaml
            - lists/tasks.yaml
        certain: true
---

The list reads itself through `load_data`, directly or through other lists, so it can never finish:

::map err.detail.trail
- `{{ i }}`
::end-map

Remove the read that leads back to a list already being read.

::block when="err.detail.key"
The failing key is `{{ err.detail.key }}`.
::end-block

::block when="err.detail.file"
The list is `{{ err.detail.file }}`.
::end-block

::code {{ err.location }}
