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
        supplier: enum(caller, setter, directive_set, with, lifecycle_action, lifecycle_set, parent, state, default, data) -> the operation that supplied the value, when the document did not write it
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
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
