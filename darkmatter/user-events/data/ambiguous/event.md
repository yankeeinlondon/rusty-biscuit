---
title: 'Contract Cannot Describe Table Rows{{ err.detail.contract ? ": " + err.detail.contract : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(mixed_rows, not_a_row, not_tabular, no_row_mode, headerless_object_rows, named_list_rows; required) -> why the contract cannot describe CSV or TSV rows, as a token a lifecycle handler can match
        property: string -> the authored path that holds the expression
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> where the expression was written, in the document body, a frontmatter value, or a `when=` condition
        supplier: enum(caller, setter, directive_set, with, lifecycle_action, lifecycle_set, parent, state, default, data) -> the operation that supplied the value, when the document did not write it
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
        contract: string(required) -> the `as` contract as written
        name: string -> the function whose call was checked before it ran
        object_arm: string -> the first arm that reads rows as objects
        list_arm: string -> the first arm that reads rows as lists
        element: string -> the element type that is not a row
        arm: string -> the arm that is not a collection of rows
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: data/ambiguous
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: report.md
        line: 4
    detail:
        reason: mixed_rows
        contract: '{ name: string }[] | string[][]'
        object_arm: '{ name: string }[]'
        list_arm: 'string[][]'
        certain: true
---

CSV and TSV data is read as rows, and the contract `{{ err.detail.contract }}` must say whether each row is an object (named columns) or a list (columns by position).

::block when="err.detail.reason == 'mixed_rows'"
Its arm `{{ err.detail.object_arm }}` reads rows as objects, but `{{ err.detail.list_arm }}` reads them as lists. Keep arms of one row shape.
::end-block

::block when="err.detail.reason == 'not_a_row'"
Its element `{{ err.detail.element }}` is not a row: a row is an object or a list. Write the element as an object such as `{ <string>: string }`, or as a `tuple([…])`.
::end-block

::block when="err.detail.reason == 'not_tabular'"
Its arm `{{ err.detail.arm }}` is not a collection of rows. Write the arm as an array of rows, such as `{ <string>: string }[]`.
::end-block

::block when="err.detail.reason == 'no_row_mode'"
No arm selects a row shape. Describe the rows, such as `{ <string>: string }[]` for object rows or `tuple([string, number])[]` for list rows.
::end-block

::block when="err.detail.reason == 'headerless_object_rows'"
`header: false` reads rows by position, but this contract describes rows as objects, which need header names. Use a `tuple([…])[]` contract, or read data that has a header row.
::end-block

::block when="err.detail.reason == 'named_list_rows'"
A `header` list names the columns, so rows are objects, but this contract describes rows as lists. Use an object-row contract such as `{ <string>: string }[]`, or `header: false` to read rows by position.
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
