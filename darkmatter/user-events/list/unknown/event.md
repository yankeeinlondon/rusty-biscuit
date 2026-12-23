---
title: 'Unknown List Key{{ err.detail.property ? ": " + err.detail.property : "" }}'
severity: error
detail-usage:
    certain: lifecycle
    data_location.file: report
    data_location.pointer: report
    data_location.line: report
    data_location.column: report
    data_location.byte_offset: report
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(unknown_key, wrong_rows_key; required) -> the failure, as a token a lifecycle handler can match
        property: string -> the JSON Pointer of the failing value in the list
        file: string -> the list document
        key: string -> the key involved
        suggestion: string -> the rows property the list kind keeps its rows under
        certain: boolean -> whether the failure is proven rather than inferred
        data_location:
            $constraints: {closed: true}
            file: string(required)
            pointer: string
            line: number(integer)
            column: number(integer)
            byte_offset: number(integer)
example:
    code: list/unknown
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: lists/tasks.yaml
        line: 4
    detail:
        reason: unknown_key
        property: /task
        file: lists/tasks.yaml
        key: task
        certain: true
---

::block when="err.detail.reason == 'unknown_key'"
`{{ err.detail.key }}` at `{{ err.detail.property }}` is not a key this list declares. Remove it, or correct its spelling.
::end-block

::block when="err.detail.reason == 'wrong_rows_key'"
The rows at `{{ err.detail.property }}` are written under the built-in `list:` key, but this list kind keeps its rows under `{{ err.detail.suggestion }}:`. Rename `list:` to `{{ err.detail.suggestion }}:`, or set `kind: list` when the file is a data list.
::end-block

::block when="err.detail.file"
The list is `{{ err.detail.file }}`.
::end-block

::code {{ err.location }}
