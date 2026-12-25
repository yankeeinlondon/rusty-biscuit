---
title: 'List Nesting Too Deep{{ err.detail.property ? ": " + err.detail.property : "" }}'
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
        reason: enum(depth; required) -> the failure, as a token a lifecycle handler can match
        property: string -> the JSON Pointer of the failing value in the list
        file: string -> the list document
        key: string -> the key involved
        trail: string[] -> the lists being read, outermost first
        limit: number(integer) -> the nesting limit
        certain: boolean -> whether the failure is proven rather than inferred
        data_location:
            $constraints: {closed: true}
            file: string(required)
            pointer: string
            line: number(integer)
            column: number(integer)
            byte_offset: number(integer)
example:
    code: list/runaway
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: lists/tasks.yaml
        line: 4
    detail:
        reason: depth
        property: ''
        file: lists/l9.yaml
        limit: 8
        trail:
            - lists/l1.yaml
            - lists/l9.yaml
        certain: true
---

Lists read other lists more than {{ err.detail.limit }} levels deep:

::map err.detail.trail
- `{{ i }}`
::end-map

Flatten the chain of nested `load_data` reads.

::block when="err.detail.key"
The failing key is `{{ err.detail.key }}`.
::end-block

::block when="err.detail.file"
The list is `{{ err.detail.file }}`.
::end-block

::code {{ err.location }}
