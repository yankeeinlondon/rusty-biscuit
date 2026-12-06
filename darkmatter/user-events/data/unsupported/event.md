---
title: 'Unsupported Data Format{{ err.detail.extension ? ": ." + err.detail.extension : "" }}'
severity: error
detail-usage:
    reason: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(unsupported_format; required) -> the failure, as a token a lifecycle handler can match
        property: string -> the authored path that holds the expression
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> where the expression was written, in the document body, a frontmatter value, or a `when=` condition
        file: string(required) -> the data file, local path or URL, as the read set names it
        extension: string -> the file's extension, when it has one
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: data/unsupported
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: report.md
        line: 4
    detail:
        reason: unsupported_format
        file: data/people.xlsx
        extension: xlsx
        certain: true
---

::block when="err.detail.extension"
`load_data()` cannot tell how to read `{{ err.detail.file }}`: its extension `.{{ err.detail.extension }}` names no data format.
::end-block

::block when="!err.detail.extension"
`load_data()` cannot tell how to read `{{ err.detail.file }}`: it has no extension.
::end-block

Read a YAML, JSON, JSON5, JSON Lines, TOML, CSV, or TSV file, or name its format with the `format` option, such as `load_data("{{ err.detail.file }}", null, {format: "csv"})`.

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
