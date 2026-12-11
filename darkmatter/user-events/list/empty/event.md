---
title: 'Empty List Value{{ err.detail.property ? ": " + err.detail.property : "" }}'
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
        reason: enum(blank; required) -> the failure, as a token a lifecycle handler can match
        property: string -> the JSON Pointer of the failing value in the list
        file: string -> the list document
        key: string -> the key involved
        row: number(integer) -> the one-based row
        id: string -> the row's id
        certain: boolean -> whether the failure is proven rather than inferred
        data_location:
            $constraints: {closed: true}
            file: string(required)
            pointer: string
            line: number(integer)
            column: number(integer)
            byte_offset: number(integer)
example:
    code: list/empty
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: lists/tasks.yaml
        line: 4
    detail:
        reason: blank
        property: /tasks/0/name
        file: lists/tasks.yaml
        key: name
        row: 1
        certain: true
---

The value at `{{ err.detail.property }}` is empty or only whitespace. Write a nonblank value.

::block when="err.detail.key"
The failing key is `{{ err.detail.key }}`.
::end-block

::block when="err.detail.row"
This is row {{ err.detail.row }} of the list{{ err.detail.id ? " (id " + err.detail.id + ")" : "" }}.
::end-block

::block when="err.detail.file"
The list is `{{ err.detail.file }}`.
::end-block

::code {{ err.location }}
