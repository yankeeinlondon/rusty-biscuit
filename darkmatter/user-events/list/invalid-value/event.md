---
title: 'Invalid List Value{{ err.detail.property ? ": " + err.detail.property : "" }}'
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
        reason: enum(missing, null, wrong_type, blank, unknown_key, reserved, generated, execution_only, unresolved, invalid, wrong_rows_key, requirement, state; required) -> the failure, as a token a lifecycle handler can match
        property: string -> the JSON Pointer of the failing value in the list
        file: string -> the list document
        key: string -> the key involved
        row: number -> the one-based row
        id: string -> the row's id
        document: string -> the document that supplied the input
        position: enum(requirements, state) -> whether a caller input or a finished row failed
        validator_message: string -> the JSON Schema validator's own words, quoted
        certain: boolean -> whether the failure is proven rather than inferred
        data_location:
            $constraints: {closed: true}
            file: string(required)
            pointer: string
            line: number
            column: number
            byte_offset: number
example:
    code: list/invalid-value
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: lists/tasks.yaml
        line: 4
    detail:
        reason: invalid
        property: /tasks/0/priority
        file: lists/tasks.yaml
        key: priority
        row: 1
        position: state
        certain: true
---

::block when="err.detail.position == 'requirements'"
A caller input does not satisfy the list's `$schema` requirements.
::end-block

::block when="err.detail.position == 'state'"
A finished row does not satisfy the list's `$state`.
::end-block

::block when="err.detail.reason == 'missing' && err.detail.key"
`{{ err.detail.key }}` is required at `{{ err.detail.property }}`, but has no value. Add it.
::end-block

::block when="err.detail.reason == 'missing' && !err.detail.key"
A required value is missing at `{{ err.detail.property }}`. Add it.
::end-block

::block when="err.detail.reason == 'null'"
The value at `{{ err.detail.property }}` is `null`, which is not allowed here. Write a value, or remove the key.
::end-block

::block when="err.detail.reason == 'wrong_type'"
The value at `{{ err.detail.property }}` has the wrong type for its place. Write a value of the type the list expects.
::end-block

::block when="err.detail.reason == 'blank'"
The value at `{{ err.detail.property }}` is empty or only whitespace. Write a nonblank value.
::end-block

::block when="err.detail.reason == 'unknown_key'"
`{{ err.detail.key }}` at `{{ err.detail.property }}` is not a key this list declares. Remove it, or correct its spelling.
::end-block

::block when="err.detail.reason == 'reserved'"
`{{ err.detail.key }}` at `{{ err.detail.property }}` is reserved by the host or the list kind. Use another key.
::end-block

::block when="err.detail.reason == 'generated'"
`{{ err.detail.key }}` at `{{ err.detail.property }}` is generated for every row, so it cannot be written. Remove it.
::end-block

::block when="err.detail.reason == 'execution_only'"
The `$state` requirement at `{{ err.detail.property }}` reads a value only a runner supplies, so a data read cannot check it. Move the requirement, or read the list where it runs.
::end-block

::block when="err.detail.reason == 'unresolved'"
The reference at `{{ err.detail.property }}` does not resolve. Check the path it names.
::end-block

::block when="err.detail.reason == 'invalid'"
The schema refused the value at `{{ err.detail.property }}`. Correct the value or the declaration so they agree.
::end-block

::block when="err.detail.reason == 'wrong_rows_key'"
The rows at `{{ err.detail.property }}` are written under the built-in `list:` key, but this list kind names its own rows property. Move the rows under that property.
::end-block

::block when="err.detail.reason == 'requirement' || err.detail.reason == 'state'"
The value at `{{ err.detail.property }}` is refused. Correct it to satisfy the declaration.
::end-block

::block when="err.detail.validator_message"
The validator reported: `{{ err.detail.validator_message }}`
::end-block

::block when="err.detail.key"
The failing key is `{{ err.detail.key }}`.
::end-block

::block when="err.detail.row"
This is row {{ err.detail.row }} of the list{{ err.detail.id ? " (id " + err.detail.id + ")" : "" }}.
::end-block

::block when="err.detail.document"
The input came from `{{ err.detail.document }}`.
::end-block

::block when="err.detail.file"
The list is `{{ err.detail.file }}`.
::end-block

::code {{ err.location }}
