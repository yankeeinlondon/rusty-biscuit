---
title: 'Malformed Data File{{ err.detail.file ? ": " + err.detail.file : "" }}'
severity: error
detail-usage:
    certain: lifecycle
    data_location.file: report
    data_location.column: report
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(syntax, not_utf8, not_a_data_format, header_width, header_names; required) -> which rule the data file broke, as a token a lifecycle handler can match
        property: string -> the authored path that holds the expression
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> where the expression was written, in the document body, a frontmatter value, or a `when=` condition
        file: string(required) -> the data file, local path or URL, as the read set names it
        format: enum(yaml, json, json5, jsonl, toml, csv, tsv, markdown, pdf, text; required) -> the format the file was read as
        parser_error: string -> the format parser's own words, quoted
        names: number -> the columns a `header` list names
        fields: number -> the fields of the file's first record
        line: number -> the one-based line of the file's first record
        columns: "{ column: number(required), name: string(required), collides_with: number, key: string }[]"
        certain: boolean -> whether the failure is proven rather than inferred
        data_location:
            $constraints: {closed: true}
            file: string(required)
            pointer: string
            line: number
            column: number
            byte_offset: number
example:
    code: data/malformed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: report.md
        line: 4
    detail:
        reason: syntax
        file: data/people.json
        format: json
        parser_error: expected `,` or `}` at line 3 column 5
        certain: true
        data_location:
            file: data/people.json
            line: 3
            column: 5
---

::block when="err.detail.reason == 'syntax'"
`load_data()` read `{{ err.detail.file }}` as {{ err.detail.format }}, and the file is not valid {{ err.detail.format }}. Correct the file at the place the parser names, or read it with the `format` option that matches its contents.

The {{ err.detail.format }} parser reported: `{{ err.detail.parser_error }}`
::end-block

::block when="err.detail.reason == 'not_utf8'"
`load_data()` read `{{ err.detail.file }}`, but the file is not UTF-8 text{{ is_number(err.detail.data_location.byte_offset) ? " (the first invalid byte is at offset " : "" }}{{ err.detail.data_location.byte_offset }}{{ is_number(err.detail.data_location.byte_offset) ? ")" : "" }}. Save the file as UTF-8.
::end-block

::block when="err.detail.reason == 'not_a_data_format'"
`load_data()` read `{{ err.detail.file }}` as {{ err.detail.format }}, which holds no data. Read a YAML, JSON, JSON5, JSON Lines, TOML, CSV, or TSV file, or name one of those formats with the `format` option.
::end-block

::block when="err.detail.reason == 'header_width'"
The `header` list names {{ err.detail.names }} columns, but the first record of `{{ err.detail.file }}` (line {{ err.detail.line }}) has {{ err.detail.fields }} fields. Name one column for each field.
::end-block

::block when="err.detail.reason == 'header_names'"
The header row of `{{ err.detail.file }}` cannot name the fields of its rows:

::map err.detail.columns
::block when="is_number(i.collides_with)"
- column {{ i.column }} (`{{ i.name }}`) names the field `{{ i.key }}`, as column {{ i.collides_with }} does
::end-block
::block when="!is_number(i.collides_with) && i.name"
- column {{ i.column }} (`{{ i.name }}`) has no letters or digits to name a field
::end-block
::block when="!is_number(i.collides_with) && !i.name"
- column {{ i.column }} has no name
::end-block
::end-map

Rename these columns in the file, name the columns yourself with a `header` list, or read rows by position with `header: false` or a `tuple([…])[]` contract.
::end-block

::block when="err.detail.data_location.pointer"
The failing value is at `{{ err.detail.data_location.pointer }}` in the file.
::end-block

::block when="is_number(err.detail.data_location.line) && err.detail.reason != 'header_width'"
The parser stopped at line {{ err.detail.data_location.line }} of the data file.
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
