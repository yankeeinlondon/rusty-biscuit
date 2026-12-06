---
title: 'Invalid load_data Option{{ err.detail.option ? ": " + err.detail.option : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(empty_header, header_item_type, empty_column_name, repeated_column, not_an_object, unknown_format, wrong_type, unknown_option, invalid_delimiter, tsv_delimiter, not_tabular; required) -> why the option cannot apply, as a token a lifecycle handler can match
        property: string -> the authored path that holds the expression
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> where the expression was written, in the document body, a frontmatter value, or a `when=` condition
        option: enum(options, format, delimiter, header; required) -> the option refused, or `options` for the whole options object
        name: string -> the function whose call was checked before it ran
        value: string -> the authored format name, option key, or column name
        item: number -> the one-based item of a `header` list
        expected_type: string -> the type the option accepts
        actual_type: string -> the type the call supplied
        format: enum(yaml, json, json5, jsonl, toml, csv, tsv, markdown, pdf, text) -> the format the call reads
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: data/invalid-option
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: report.md
        line: 4
    detail:
        reason: not_tabular
        option: delimiter
        name: load_data
        format: json
        certain: true
---

::block when="err.detail.reason == 'empty_header'"
The `header` list of this `load_data()` call names no column. List the column names, or omit `header` (or write `true` or `false`).
::end-block

::block when="err.detail.reason == 'header_item_type'"
Item {{ err.detail.item }} of the `header` list is a {{ err.detail.actual_type }}, not a column name. Write every item as a string, or use `true` or `false`.
::end-block

::block when="err.detail.reason == 'empty_column_name'"
Item {{ err.detail.item }} of the `header` list is an empty column name. Give every column a name.
::end-block

::block when="err.detail.reason == 'repeated_column'"
The `header` list names the column `{{ err.detail.value }}` more than once. Give each column its own name.
::end-block

::block when="err.detail.reason == 'not_an_object'"
The third argument of `load_data()` is a {{ err.detail.actual_type }}; options are written as an object such as `{format: "csv"}`. Pass an object, or omit the argument.
::end-block

::block when="err.detail.reason == 'unknown_format'"
`{{ err.detail.value }}` is not a format `load_data()` reads. Use one of `yaml`, `yml`, `json`, `jsonl`, `ndjson`, `csv`, `tsv`, `toml`, or `json5`.
::end-block

::block when="err.detail.reason == 'wrong_type'"
The `{{ err.detail.option }}` option takes {{ err.detail.expected_type == 'string' ? "a string" : "a boolean or a list of column names" }}, but this call gives it a {{ err.detail.actual_type }}. Correct the value.
::end-block

::block when="err.detail.reason == 'unknown_option'"
`{{ err.detail.value }}` is not a `load_data()` option. Use `format`, `delimiter`, or `header`, or remove the key.
::end-block

::block when="err.detail.reason == 'invalid_delimiter'"
A `delimiter` is one ASCII character other than a double quote, CR, or LF. Write a tab as `"\t"`.
::end-block

::block when="err.detail.reason == 'tsv_delimiter'"
TSV data is separated by tabs, so its only `delimiter` is `"\t"`. To read data separated by another character, use `format: "csv"` with that `delimiter`.
::end-block

::block when="err.detail.reason == 'not_tabular'"
The `{{ err.detail.option }}` option applies only to CSV and TSV data, but this call reads {{ err.detail.format }}. Remove the option, or select `format: "csv"` or `format: "tsv"`.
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
