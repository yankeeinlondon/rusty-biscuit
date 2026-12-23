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
        class: enum(compose, inline-compose, compose-sequence, inline-sequence, data-sequence) -> the class of the target document
        actual_type: string -> the type the value has
        step: number(integer) -> the one-based position of the step
        offset: string -> the `->` offset path as written
        operator: string -> the sequence source operator
        item: number(integer) -> the one-based position of the item
        group: string -> the group's name
        catalog: string -> the group catalog that holds the entry
        task: string -> the task's name
        value: string -> the value as written
        rule: enum(schema_reference_empty, schema_union_empty, schema_union_arm, schema_type, template_type, declaration_null, group_source_type, group_leg_type, group_fail_fast_type, group_max_parallel, group_variables_type, group_variable_reserved, group_tasks_empty, group_tasks_type, group_leg_name_missing, group_leg_name_duplicate, side_effect_control, side_effect_communication, side_effect_shell, side_effect_function, side_effect_edit, side_effect_other, document_without_folder, document_without_file_name, written_before_read, step_type, source_literal_token, source_shell_suffix, nested_source_command, nested_source_type, nested_unapproved_prompt, deferred_target_unapproved, target_resolved_at_turn, target_unresolved, task_list_unreadable, container_source_type, changed_before_preparation, nested_reference_unresolved) -> the sequence rule the value breaks, sent with the reasons that cover several rules
        subject: string -> the name the rule is about
        expression: string -> the sequence source as written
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

::block when="err.detail.reason == 'declaration_shape' && err.detail.rule == 'schema_reference_empty'"
The sequence declaration `{{ err.detail.property }}` is an empty schema reference. Name a schema file, or write a schema mapping.
::end-block

::block when="err.detail.reason == 'declaration_shape' && err.detail.rule == 'schema_union_empty'"
The sequence declaration `{{ err.detail.property }}` is an empty root union. Give it at least one schema mapping or schema file reference.
::end-block

::block when="err.detail.reason == 'declaration_shape' && err.detail.rule == 'schema_union_arm'"
Arm {{ err.detail.item }} of the root union in the sequence declaration `{{ err.detail.property }}` is {{ err.detail.actual_type }}. Write each arm as a schema mapping or a schema file reference.
::end-block

::block when="err.detail.reason == 'declaration_shape' && err.detail.rule == 'schema_type'"
The sequence declaration `{{ err.detail.property }}` is {{ err.detail.actual_type }}. Write it as a schema mapping, a schema file reference, or a root union.
::end-block

::block when="err.detail.reason == 'declaration_shape' && err.detail.rule == 'template_type'"
The sequence declaration `{{ err.detail.property }}` must be a mapping, and its value is of type `{{ err.detail.actual_type }}`. Write it as a mapping of property names to declarations.
::end-block

::block when="err.detail.reason == 'declaration_shape' && err.detail.rule == 'declaration_null'"
The sequence declaration `{{ err.detail.property }}` is `null`. Give it a value, or remove the key to declare nothing.
::end-block

::block when="err.detail.reason == 'group_invalid' && err.detail.rule == 'group_source_type'"
`group:` is {{ err.detail.actual_type }}. Write it as an inline group object or a file reference.
::end-block

::block when="err.detail.reason == 'group_invalid' && err.detail.rule == 'group_leg_type'"
Task {{ err.detail.item }} of the group is {{ err.detail.actual_type }}. Write each entry of the group's `tasks:` as an object.
::end-block

::block when="err.detail.reason == 'group_invalid' && err.detail.rule == 'group_fail_fast_type'"
The group's `fail_fast` is {{ err.detail.actual_type }}. Write it as `true` or `false`.
::end-block

::block when="err.detail.reason == 'group_invalid' && err.detail.rule == 'group_max_parallel'"
The group's `max_parallel` is `{{ err.detail.value }}`. Write it as a whole number of 1 or more.
::end-block

::block when="err.detail.reason == 'group_invalid' && err.detail.rule == 'group_variables_type'"
The group's `variables` is {{ err.detail.actual_type }}. Write it as a mapping of names to values.
::end-block

::block when="err.detail.reason == 'group_invalid' && err.detail.rule == 'group_variable_reserved'"
The group's `variables` names `{{ err.detail.subject }}`, which the executor reserves. Rename `{{ err.detail.subject }}`.
::end-block

::block when="err.detail.reason == 'group_invalid' && err.detail.rule == 'group_tasks_empty'"
The group declares no tasks. Give its `tasks:` at least one task.
::end-block

::block when="err.detail.reason == 'group_invalid' && err.detail.rule == 'group_tasks_type'"
The group's `tasks` is {{ err.detail.actual_type }}. Write it as a list of tasks.
::end-block

::block when="err.detail.reason == 'group_invalid' && err.detail.rule == 'group_leg_name_missing'"
Task {{ err.detail.item }} of the group has no usable `name`: a name is text that is not empty. Give every task of a group a `name`.
::end-block

::block when="err.detail.reason == 'group_invalid' && err.detail.rule == 'group_leg_name_duplicate'"
Task {{ err.detail.item }} of the group repeats the name `{{ err.detail.value }}`. Give each task of a group its own name.
::end-block

::block when="err.detail.reason == 'group_invalid' && err.detail.group"
The group is `{{ err.detail.group }}`.
::end-block

::block when="err.detail.reason == 'task_timeout_invalid'"
This task's `timeout` is `{{ err.detail.value }}`, which is not a duration. Write it with a unit, such as `30s` or `5m`; a bare number and a zero duration are not accepted.
::end-block

::block when="err.detail.reason == 'side_effect_not_effect' && err.detail.rule == 'side_effect_control'"
The `side_effect` of {{ err.detail.task }} is `{{ err.detail.subject }}`, a flow-control action. Use a side-effect action there, or move this action to a lifecycle event.
::end-block

::block when="err.detail.reason == 'side_effect_not_effect' && err.detail.rule == 'side_effect_communication'"
The `side_effect` of {{ err.detail.task }} is `{{ err.detail.subject }}`, a communication action. Use a side-effect action there, or move this action to a lifecycle event.
::end-block

::block when="err.detail.reason == 'side_effect_not_effect' && err.detail.rule == 'side_effect_shell'"
The `side_effect` of {{ err.detail.task }} is `{{ err.detail.subject }}`, a shell action. Run the command in a `shell:` task instead.
::end-block

::block when="err.detail.reason == 'side_effect_not_effect' && err.detail.rule == 'side_effect_function'"
The `side_effect` of {{ err.detail.task }} is `{{ err.detail.subject }}`, a read-only expression function, which changes nothing. Use a side-effect action there.
::end-block

::block when="err.detail.reason == 'side_effect_not_effect' && err.detail.rule == 'side_effect_edit'"
The `side_effect` of {{ err.detail.task }} is `{{ err.detail.subject }}`, which opens an editor and cannot run as a task. Use a side-effect action there, or move `edit` to a lifecycle event.
::end-block

::block when="err.detail.reason == 'side_effect_not_effect' && err.detail.rule == 'side_effect_other'"
The `side_effect` of {{ err.detail.task }} is `{{ err.detail.subject }}`, which a task cannot run as its side effect. Use a side-effect action there, or move this action to a lifecycle event.
::end-block

::block when="err.detail.reason == 'sequence_invalid' && err.detail.rule == 'document_without_folder'"
The file that holds this sequence has no parent folder, so its references have nothing to resolve from. Run the sequence from a file inside a folder.
::end-block

::block when="err.detail.reason == 'sequence_invalid' && err.detail.rule == 'document_without_file_name'"
A whole sequence document was referenced by a path that has no file name. Reference the sequence file itself.
::end-block

::block when="err.detail.reason == 'sequence_invalid' && err.detail.rule == 'written_before_read'"
The run's `initialize` event writes this file before the sequence reads its task list from it, so the list cannot be checked before the run. Write the file before the run starts, or read the list from a file `initialize` does not write.
::end-block

::block when="err.detail.reason == 'sequence_invalid' && err.detail.rule == 'step_type'"
Step {{ err.detail.item }} is {{ err.detail.actual_type }}. Write each step as a string or an object.
::end-block

::block when="err.detail.reason == 'sequence_invalid' && err.detail.rule == 'source_literal_token'"
`sequence` holds a stored literal token, which is data. Write the list, file reference, expression, or shell expansion directly.
::end-block

::block when="err.detail.reason == 'sequence_invalid' && err.detail.rule == 'source_shell_suffix'"
The shell source `{{ err.detail.expression }}` is followed by `{{ err.detail.value }}`, which applies only to a frontmatter value. Remove the suffix; a sequence source must produce a list.
::end-block

::block when="err.detail.reason == 'sequence_invalid' && err.detail.rule == 'nested_source_command'"
A task's `sequence` is a command or expression that does not resolve to a file reference. Write it as a list, or make it resolve to a file reference.
::end-block

::block when="err.detail.reason == 'sequence_invalid' && err.detail.rule == 'nested_source_type'"
A task's `sequence` is {{ err.detail.actual_type ? err.detail.actual_type : "neither a list nor a file reference" }}. Write it as a list of tasks or a file reference.
::end-block

::block when="err.detail.reason == 'sequence_invalid' && err.detail.rule == 'nested_unapproved_prompt'"
A nested sequence source produced a prompt document that was not approved before the run. Name the document where the sequence can read it before the run starts.
::end-block

::block when="err.detail.reason == 'sequence_invalid' && err.detail.rule == 'deferred_target_unapproved'"
This task's target is resolved at its turn and needs a command or document approval the run does not hold. Approve it before the run, or write the target as a plain file reference.
::end-block

::block when="err.detail.reason == 'sequence_invalid' && err.detail.rule == 'target_resolved_at_turn'"
This task's target is resolved only at its turn, so it cannot be checked ahead of the run. Write the target as a plain file reference to check it now.
::end-block

::block when="err.detail.reason == 'sequence_invalid' && err.detail.rule == 'target_unresolved'"
This task's target is still unresolved when the task is prepared. Give the task a target that resolves to a file reference.
::end-block

::block when="err.detail.reason == 'sequence_invalid' && err.detail.rule == 'task_list_unreadable'"
The task list could not be read. Correct the sequence so its list is a list of steps, a file reference, an expression, or a shell expansion.
::end-block

::block when="err.detail.reason == 'sequence_invalid' && err.detail.rule == 'container_source_type'"
The file a container reads is neither a mapping nor a list. Write its root as a mapping or a list.
::end-block

::block when="err.detail.reason == 'sequence_invalid' && err.detail.rule == 'changed_before_preparation'"
The `{{ err.detail.subject }}` this task ran was changed or removed in its file after the run was checked. Rerun the sequence so it is checked against the file as it is now.
::end-block

::block when="err.detail.reason == 'sequence_invalid' && err.detail.rule == 'nested_reference_unresolved'"
The nested sequence has no resolved file reference. Give its `sequence:` a list or a file reference.
::end-block

::block when="err.detail.reason == 'group_catalog_not_object'"
The catalog `{{ err.detail.catalog }}` has an entry named `{{ err.detail.group }}`, but it is not a group object. Write the entry as a group object.
::end-block

::code {{ err.location }}
