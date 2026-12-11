---
title: Required Sequence Value Is Missing
severity: error
detail-usage:
    property: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(empty, step_name_missing, offset_missing, operator_missing_field, operator_empty_name, sequence_undefined, step_not_executable, markdown_sequence_without_action, group_catalog_missing, no_executable; required) -> what is missing, as a token a lifecycle handler can match
        property: string -> the authored path where the value is missing
        step: number(integer) -> the one-based position of the step
        task: string -> the step's name
        offset: string -> the `->` offset path as written
        failed_at: string -> the part of the offset path that is not present
        actual_type: string -> the type of the value the missing part was looked up on
        operator: string -> the sequence source operator
        field: string -> the item field the operator reads
        item: number(integer) -> the one-based position of the item
        expression: string -> the `template(...)` expression as written
        document: string -> the document whose body or prompt source is missing
        yaml_source: boolean -> the document is a YAML file, which has no body
        group: string -> the group the reference names
        catalog: string -> the group catalog searched
        suggestions: string[] -> the groups the catalog does define
        certain: boolean -> whether the problem is proven rather than inferred
example:
    code: sequence/missing
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: seq.yaml
        line: 2
    detail:
        reason: step_name_missing
        property: sequence[1]
        step: 2
        certain: true
---

::block when="err.detail.reason == 'empty'"
The sequence list is empty. Add at least one step to it.
::end-block

::block when="err.detail.reason == 'step_name_missing'"
Step {{ err.detail.step }} has no `name`. Add a `name:` to the step.
::end-block

::block when="err.detail.reason == 'offset_missing'"
The sequence offset `{{ err.detail.offset }}` does not exist: `{{ err.detail.failed_at }}` is not present in the {{ err.detail.actual_type }} it was looked up on. Correct the `->` path.
::end-block

::block when="err.detail.reason == 'operator_missing_field'"
The sequence operator `{{ err.detail.operator }}` reads `{{ err.detail.field }}`, but item {{ err.detail.item }} does not have it. Add `{{ err.detail.field }}` to the item, or read a field every item has.
::end-block

::block when="err.detail.reason == 'operator_empty_name'"
`template({{ err.detail.expression }})` produced an empty name for item {{ err.detail.item }}. Make the expression produce a non-empty string for every item.
::end-block

::block when="err.detail.reason == 'sequence_undefined'"
This file has no `sequence` property, so it is not a sequence document. Add a `sequence:` list of tasks, or run the document with `claudine compose`.
::end-block

::block when="err.detail.reason == 'step_not_executable'"
Step {{ err.detail.step }} (`{{ err.detail.task }}`) has nothing to run: `{{ err.detail.document }}` composed to an empty body, and the step declares no executable. Give the step an executable such as `prompt: ./step.md`, or give the document a body.
::end-block

::block when="err.detail.reason == 'no_executable'"
This task declares no executable, so it would compose the body of `{{ err.detail.document }}`, and {{ err.detail.yaml_source ? "a YAML file has no body" : "its body is empty" }}. Add an executable that names a document: `compose:`, `inline-compose:`, or `prompt:`.
::end-block

::block when="err.detail.reason == 'markdown_sequence_without_action'"
This Markdown sequence has nothing to run for its rows. Add a body, a prologue, an epilogue, or an inline prompt to run for each row.
::end-block

::block when="err.detail.reason == 'group_catalog_missing'"
The catalog `{{ err.detail.catalog }}` does not define the group `{{ err.detail.group }}`.
::end-block

::block when="err.detail.reason == 'group_catalog_missing' && err.detail.suggestions"
Use one of the groups it defines:

::map err.detail.suggestions
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.reason == 'group_catalog_missing' && !err.detail.suggestions"
Add a group named `{{ err.detail.group }}` to the catalog.
::end-block

::code {{ err.location }}
