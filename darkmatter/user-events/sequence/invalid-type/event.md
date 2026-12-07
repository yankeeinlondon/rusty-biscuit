---
title: Invalid Sequence Value Type
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(operation_mismatch, source_shape, source_not_a_list, retired_list_key, external_wrong_type, step_name_wrong_type, default_values_not_mapping, offset_not_a_list, operator_item_not_object, null_item, declaration_shape, group_invalid, task_timeout_invalid, side_effect_not_effect, sequence_invalid, group_catalog_not_object; required) -> what has the wrong shape, as a token a lifecycle handler can match
        property: string -> the authored path of the value
        executable: string -> the executable key the task declares
        reference: string -> the target reference as written
        target: string -> the file the reference resolved to
        class: string -> the class of the target document
        actual_type: string -> the type the value has
        step: number -> the one-based position of the step
        offset: string -> the `->` offset path as written
        operator: string -> the sequence source operator
        item: number -> the one-based position of the item
        group: string -> the group's name
        catalog: string -> the group catalog that holds the entry
        task: string -> the task's name
        value: string -> the value as written
        description: string -> Claudine's account of the rule the value breaks
        certain: boolean -> whether the problem is proven rather than inferred
example:
    code: sequence/invalid-type
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: seq.yaml
        line: 4
    detail:
        reason: offset_not_a_list
        property: sequence
        offset: steps.first
        actual_type: object
        certain: true
---

::block when="err.detail.reason == 'operation_mismatch'"
`{{ err.detail.executable }}:` cannot run `{{ err.detail.reference }}`: it is {{ err.detail.class ? "a document of the " + err.detail.class + " class" : "not a Markdown document" }}.
::end-block

::block when="err.detail.reason == 'operation_mismatch' && err.detail.class == 'compose'"
Run it with `compose:`, or with `prompt:` to choose the operation from the document's class.
::end-block

::block when="err.detail.reason == 'operation_mismatch' && err.detail.class == 'inline-compose'"
Run it with `inline-compose:`, or with `prompt:` to choose the operation from the document's class.
::end-block

::block when="err.detail.reason == 'operation_mismatch' && err.detail.class && err.detail.class != 'compose' && err.detail.class != 'inline-compose'"
Run a sequence document or a data file with `sequence:`.
::end-block

::block when="err.detail.reason == 'operation_mismatch' && !err.detail.class"
Point `{{ err.detail.executable }}:` at a Markdown document.
::end-block

::block when="err.detail.reason == 'source_shape'"
`{{ err.detail.property ? err.detail.property : "sequence" }}` is {{ err.detail.actual_type }}, but a sequence source must be a list of tasks, a file reference, an expression, or a shell expansion. Write it as a list of tasks, or give it a reference, expression, or shell expansion that produces a list.
::end-block

::block when="err.detail.reason == 'source_not_a_list'"
The referenced document's `sequence:` is {{ err.detail.actual_type }}, but a whole referenced document must provide a list. Write its `sequence:` as a list of tasks.
::end-block

::block when="err.detail.reason == 'retired_list_key'"
`{{ err.detail.target }}` keeps its steps under the retired `list:` key. Rename `list:` to `sequence:` to run the steps, or set `kind: list` to read the file as a data list.
::end-block

::block when="err.detail.reason == 'external_wrong_type'"
`{{ err.detail.target }}` does not have the structure of a sequence file. Give the file a root `sequence:` list, make its root a list, or select a list in it with a `-> offset` path.
::end-block

::block when="err.detail.reason == 'step_name_wrong_type'"
Step {{ err.detail.step }} has a `name` of type {{ err.detail.actual_type }}. Write the step's `name` as a string.
::end-block

::block when="err.detail.reason == 'default_values_not_mapping'"
`default-values` is not a mapping. Write it as a mapping of property names to their fallback values.
::end-block

::block when="err.detail.reason == 'offset_not_a_list'"
The sequence offset `{{ err.detail.offset }}` selects {{ err.detail.actual_type }}, not a list. Point the `->` path at a list.
::end-block

::block when="err.detail.reason == 'operator_item_not_object'"
The sequence operator `{{ err.detail.operator }}` reads fields of each item, but item {{ err.detail.item }} is {{ err.detail.actual_type }}. Apply `{{ err.detail.operator }}` only to a list of objects, or remove it.
::end-block

::block when="err.detail.reason == 'null_item'"
Sequence item {{ err.detail.item }} is `null`. Replace it with a name or an object, or remove it.
::end-block

::block when="err.detail.reason == 'declaration_shape'"
The sequence declaration `{{ err.detail.property }}` has a shape its key does not accept: {{ err.detail.description }}. Correct the declaration.
::end-block

::block when="err.detail.reason == 'group_invalid' && err.detail.group"
The group `{{ err.detail.group }}` is invalid: {{ err.detail.description }}. Correct the group.
::end-block

::block when="err.detail.reason == 'group_invalid' && !err.detail.group"
The group is invalid: {{ err.detail.description }}. Correct the group.
::end-block

::block when="err.detail.reason == 'task_timeout_invalid'"
This task's `timeout` is `{{ err.detail.value }}`, which is not a duration. Write it with a unit, such as `30s` or `5m`; a bare number and a zero duration are not accepted.
::end-block

::block when="err.detail.reason == 'side_effect_not_effect'"
The `side_effect` of the task `{{ err.detail.task }}` is not a side-effect action: {{ err.detail.description }}. Use a side-effect action there, or move this action to a lifecycle event.
::end-block

::block when="err.detail.reason == 'sequence_invalid'"
The sequence definition is not valid: {{ err.detail.description }}. A sequence is a list of steps, a file reference, an expression, or a shell expansion.
::end-block

::block when="err.detail.reason == 'group_catalog_not_object'"
The catalog `{{ err.detail.catalog }}` has an entry named `{{ err.detail.group }}`, but it is not a group object. Write the entry as a group object.
::end-block

::code {{ err.location }}
