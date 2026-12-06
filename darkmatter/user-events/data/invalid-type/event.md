---
title: 'Data Does Not Match Its Contract{{ err.detail.contract ? ": " + err.detail.contract : "" }}'
severity: error
detail-usage:
    certain: lifecycle
    data_location.file: report
    data_location.column: report
    data_location.byte_offset: report
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(not_a_container, contract_mismatch; required) -> the failure, as a token a lifecycle handler can match
        property: string -> the authored path that holds the expression
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> where the expression was written, in the document body, a frontmatter value, or a `when=` condition
        contract: string(required) -> the `as` contract as written
        name: string -> the function whose call was checked before it ran
        file: string -> the data file, local path or URL, as the read set names it
        format: enum(yaml, json, json5, jsonl, toml, csv, tsv, markdown, pdf, text) -> the format the file was read as
        expected_type: string -> the type the contract expects at the failing value
        actual_type: string -> what the data holds there
        certain: boolean -> whether the failure is proven rather than inferred
        data_location:
            $constraints: {closed: true}
            file: string(required)
            pointer: string
            line: number
            column: number
            byte_offset: number
example:
    code: data/invalid-type
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: report.md
        line: 4
    detail:
        reason: contract_mismatch
        contract: '{ name: string, age: number }[]'
        file: data/people.yaml
        format: yaml
        expected_type: number
        actual_type: string
        certain: true
        data_location:
            file: data/people.yaml
            pointer: /1/age
            line: 5
            column: 8
---

::block when="err.detail.reason == 'not_a_container'"
The contract `{{ err.detail.contract }}` does not describe a container. `load_data()` returns an array, a tuple, an object, or a dictionary, so write its `as` contract as one, such as `string[]` or `{ <string>: number }`.
::end-block

::block when="err.detail.reason == 'contract_mismatch' && err.detail.expected_type"
`{{ err.detail.file }}` does not match its contract `{{ err.detail.contract }}`: the contract expects {{ err.detail.expected_type }}{{ err.detail.data_location.pointer ? " at " + err.detail.data_location.pointer : "" }}, and the data holds {{ err.detail.actual_type == 'missing' ? "no value" : err.detail.actual_type }}{{ is_number(err.detail.data_location.line) ? " (line " : "" }}{{ err.detail.data_location.line }}{{ is_number(err.detail.data_location.line) ? " of the file)" : "" }}. Correct the data, or the contract, so they agree.
::end-block

::block when="err.detail.reason == 'contract_mismatch' && !err.detail.expected_type"
`{{ err.detail.file }}` has more values that do not match its contract `{{ err.detail.contract }}` than are listed. Correct the listed values first, then check again.
::end-block

::block when="err.detail.format"
The file was read as {{ err.detail.format }}.
::end-block

::block when="err.detail.name"
The call was checked before `{{ err.detail.name }}()` ran.
::end-block

::block when="err.detail.expression && err.detail.via == 'frontmatter'"
The call is in `{{ err.detail.expression }}`, the value of `{{ err.detail.property }}`.
::end-block

::block when="err.detail.expression && err.detail.via == 'condition'"
The call is in the `when=` condition `{{ err.detail.expression }}`.
::end-block

::block when="err.detail.expression && err.detail.via == 'body'"
The call is in `{{ err.detail.expression }}`.
::end-block

::code {{ err.location }}
