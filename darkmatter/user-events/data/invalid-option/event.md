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
        supplier: enum(caller, setter, directive_set, with, lifecycle_action, lifecycle_set, parent, state, default, data) -> the operation that supplied the value, when the document did not write it
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
        option: enum(options, format, delimiter, header; required) -> the option refused, or `options` for the whole options object
        name: string -> the function whose call was checked before it ran
        value: string -> the authored format name, option key, or column name
        item: number(integer) -> the one-based item of a `header` list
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

::block when="err.detail.supplier"
The value of `{{ err.detail.property }}` came from {{ err.detail.supplier == "lifecycle_action" ? "the `" + err.detail.supplier_action + "` action's `with." + err.detail.supplier_key + "`" : err.detail.supplier == "lifecycle_set" ? (err.detail.supplier_event ? "a `set` action in the `" + err.detail.supplier_event + "` event" : "a lifecycle `set` earlier in the run") : err.detail.supplier == "directive_set" ? "the including directive's `set` option" : err.detail.supplier == "data" ? "data the caller supplied" : err.detail.supplier == "with" ? (err.detail.supplier_key ? "the task's `with." + err.detail.supplier_key + "`" : "a task's `with:` values") : err.detail.supplier == "setter" ? (err.detail.setter_argument ? "the setter `" + err.detail.setter_argument + "`" : "a setter") : err.detail.supplier == "parent" ? "the including document" : err.detail.supplier == "state" ? "the composition state" : err.detail.supplier == "default" ? "a default the caller supplied" : "the caller" }}, not from the document.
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
