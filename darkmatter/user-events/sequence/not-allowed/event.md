---
title: Sequence Option Is Not Allowed Here
severity: error
detail-usage:
    source: report
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(default_values_reserved_key, reserved_template_key, task_option_invalid, task_target_invalid, reserved_state_key, unknown_task_field, source_offset_without_path, source_missing_reference, source_operator_form, source_unclosed_operator, source_extra_operator, source_trailing_text, unknown_operator, operator_arity, offset_unsupported, declaration_misplaced, reference_invalid, nested_sequence, markdown_row_action, markdown_row_option, list_not_runnable, unsupported_construct, with_reserved_key, task_unsupported, interactive_rejected, remote_reference; required) -> what is not allowed, as a token a lifecycle handler can match
        property: string -> the authored path of the refused construct
        key: string -> the refused key
        step: number(integer) -> the one-based position of the step
        option: string -> the task option as written
        executable: string -> the executable key the task declares
        inline: boolean -> the executable is an inline `sequence:` list
        allowed: string[] -> the fields or options the task accepts
        suggestion: string -> the accepted field the key looks like a misspelling of
        reference: string -> the reference or sequence source as written
        operator: string -> the sequence source operator
        value: string -> the text after the operator
        expected_count: number(integer) -> how many arguments the operator takes
        argument_count: number(integer) -> how many arguments were given
        target: string -> the file the reference names
        format: enum(JSONL, NDJSON) -> the line-delimited format of the file
        rule: enum(loop_on_inline_group, loop_on_group_reference, loop_on_sequence_reference, loop_on_prompt, loop_on_task_reference, loop_on_leaf_task, loop_on_body_step, when_on_body_step, option_on_body_step, option_on_task_reference, option_not_read, option_on_sequence_call, declaration_root_not_list, declaration_on_sequence_reference, declaration_on_group, declaration_on_task_reference, declaration_on_leaf_task, declaration_on_body_step, declaration_on_group_object, declaration_from_setter, target_not_string, target_type, shell_type, shell_entry_type, kind_mismatch, kind_type, kind_missing, catalog_groups_type, task_without_executable, task_many_executables, root_type, document_without_folder, direct_group, direct_task, container_recovery, proxy_target_unapproved, no_prompt_runner) -> the sequence rule that refuses it, sent with the reasons that cover several rules
        subject: string -> the name the rule is about
        other: string -> the document kind the file was read as
        actual_type: string -> the type the value has
        document: string -> the Markdown sequence, or the document that holds the reference
        source: string -> the file that contributes the row, or the list document
        row: number(integer) -> the one-based position of the Markdown sequence row
        name: string -> the row's name
        task: string -> the task's name
        certain: boolean -> whether the refusal is proven rather than inferred
example:
    code: sequence/not-allowed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: seq.yaml
        line: 4
    detail:
        reason: unknown_operator
        property: sequence
        operator: sort
        certain: true
---

::block when="err.detail.reason == 'default_values_reserved_key'"
`default-values` names `{{ err.detail.key }}`, which sequences reserve, so it cannot be given a fallback value. Remove `{{ err.detail.key }}` from `default-values`.
::end-block

::block when="err.detail.reason == 'reserved_template_key'"
The sequence `template` names `{{ err.detail.key }}`, which sequences reserve. Remove `{{ err.detail.key }}` from `template`; Claudine generates or reserves it.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && err.detail.executable && err.detail.inline"
An inline `sequence:` task does not take `{{ err.detail.option }}`.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && err.detail.executable && !err.detail.inline"
A `{{ err.detail.executable }}:` task does not take `{{ err.detail.option }}`.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && !err.detail.executable"
A step that runs the document's body takes no `{{ err.detail.option }}`.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && err.detail.rule == 'loop_on_inline_group'"
A group's loop belongs to the group. Move `loop:` inside the `group:` object, beside its `tasks:`.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && err.detail.rule == 'loop_on_group_reference'"
This task references a group. Put `loop:` in that group file's object, beside its `tasks:`.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && err.detail.rule == 'loop_on_sequence_reference'"
This task references a sequence document. Put `loop:` at that document's root, beside its `sequence:`.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && err.detail.rule == 'loop_on_prompt'"
A prompt task repeats through its document's own lifecycle or inside a looping container. Wrap the task in an inline `sequence:` and put `loop:` beside that.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && err.detail.rule == 'loop_on_task_reference'"
This task references a task file. Wrap it in an inline `sequence:` and put `loop:` beside that.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && err.detail.rule == 'loop_on_leaf_task'"
Shell and side-effect tasks repeat only inside a looping container. Wrap the task in an inline `sequence:` and put `loop:` beside that.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && err.detail.rule == 'loop_on_body_step'"
Put `loop:` at the sequence document's root, or on an inline `sequence:` or a `group:` object.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && err.detail.rule == 'when_on_body_step'"
`when` guards a task and goes beside its executable. Give the step an executable, or remove `when`.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && err.detail.rule == 'option_on_body_step'"
Give the step an executable that takes it, or move the value into the document.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && err.detail.rule == 'option_on_task_reference'"
A `task:` reference takes only `name` and `when`. Write the other options inside the referenced task file.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && err.detail.rule == 'option_not_read'"
Move it to a task whose executable reads it. This task takes {{ as_csv(err.detail.allowed) }}.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && err.detail.rule == 'option_on_sequence_call'"
It applies to a prompt that calls a single document, and this `prompt:` calls a sequence. Remove it, or set it on the tasks of the called sequence.
::end-block

::block when="err.detail.reason == 'task_target_invalid'"
`{{ err.detail.executable }}:` takes a plain file reference, not `{{ err.detail.reference }}`. Select rows with `sequence:` and its `-> offset` or `::operator`; a shell expansion is not a task target.
::end-block

::block when="err.detail.reason == 'reserved_state_key'"
Step {{ err.detail.step }} uses the reserved key `{{ err.detail.key }}` as state; Claudine generates it for every step. Rename `{{ err.detail.key }}`.
::end-block

::block when="err.detail.reason == 'unknown_task_field'"
A `{{ err.detail.executable }}:` task has no field named `{{ err.detail.key }}`.
::end-block

::block when="err.detail.reason == 'unknown_task_field' && err.detail.suggestion"
Did you mean `{{ err.detail.suggestion }}`? Rename `{{ err.detail.key }}`.
::end-block

::block when="err.detail.reason == 'unknown_task_field' && !err.detail.suggestion"
Remove `{{ err.detail.key }}`. This task takes {{ as_csv(err.detail.allowed) }}.
::end-block

::block when="err.detail.reason == 'source_offset_without_path'"
In the sequence source `{{ err.detail.reference }}`, `->` is not followed by an offset path.
::end-block

::block when="err.detail.reason == 'source_missing_reference'"
The sequence source `{{ err.detail.reference }}` has no file reference before its suffix.
::end-block

::block when="err.detail.reason == 'source_operator_form'"
In the sequence source `{{ err.detail.reference }}`, the operator is not written `name(args)`.
::end-block

::block when="err.detail.reason == 'source_unclosed_operator'"
In the sequence source `{{ err.detail.reference }}`, the operator `{{ err.detail.operator }}` is missing its closing `)`.
::end-block

::block when="err.detail.reason == 'source_extra_operator'"
The sequence source `{{ err.detail.reference }}` applies more than one operator; a reference takes one.
::end-block

::block when="err.detail.reason == 'source_trailing_text'"
In the sequence source `{{ err.detail.reference }}`, `{{ err.detail.value }}` follows the operator's closing `)`.
::end-block

::block when="err.detail.reason == 'source_offset_without_path' || err.detail.reason == 'source_missing_reference' || err.detail.reason == 'source_operator_form' || err.detail.reason == 'source_unclosed_operator' || err.detail.reason == 'source_extra_operator' || err.detail.reason == 'source_trailing_text'"
Write the source as a file reference, optionally followed by a `-> offset` path and one `::operator(args)`.
::end-block

::block when="err.detail.reason == 'unknown_operator'"
`{{ err.detail.operator }}` is not a sequence source operator. Use `map`, `name`, or `template`.
::end-block

::block when="err.detail.reason == 'operator_arity'"
The sequence source operator `{{ err.detail.operator }}` takes {{ err.detail.expected_count }} {{ err.detail.expected_count == 1 ? "argument" : "arguments" }}, but {{ err.detail.argument_count }} {{ err.detail.argument_count == 1 ? "was" : "were" }} given. Give it exactly {{ err.detail.expected_count }}.
::end-block

::block when="err.detail.reason == 'offset_unsupported'"
A `->` offset cannot select from `{{ err.detail.target }}`: it is a {{ err.detail.format }} file, whose root is always the list. Remove the `->` offset.
::end-block

::block when="err.detail.reason == 'declaration_misplaced' && err.detail.rule != 'declaration_from_setter'"
`{{ err.detail.property }}` is a sequence declaration, and it is not accepted here: a declaration goes beside the inline list it describes.
::end-block

::block when="err.detail.reason == 'declaration_misplaced' && err.detail.rule == 'declaration_root_not_list'"
This document's `sequence:` is not an inline list. Write the declaration in the file that holds the list, beside it.
::end-block

::block when="err.detail.reason == 'declaration_misplaced' && err.detail.rule == 'declaration_on_sequence_reference'"
This task references a sequence document. Write the declaration in that document, beside its list.
::end-block

::block when="err.detail.reason == 'declaration_misplaced' && err.detail.rule == 'declaration_on_group'"
Put it on an inline `sequence:` task inside the group's `tasks:`.
::end-block

::block when="err.detail.reason == 'declaration_misplaced' && err.detail.rule == 'declaration_on_task_reference'"
This task references a task file. Put the declaration beside an inline list in that file.
::end-block

::block when="err.detail.reason == 'declaration_misplaced' && err.detail.rule == 'declaration_on_leaf_task'"
This task runs no list of its own. Wrap it in an inline `sequence:` to give it one, or remove the declaration.
::end-block

::block when="err.detail.reason == 'declaration_misplaced' && err.detail.rule == 'declaration_on_body_step'"
A step that runs the document body owns no list. Remove the declaration, or write it at the document's root.
::end-block

::block when="err.detail.reason == 'declaration_misplaced' && err.detail.rule == 'declaration_on_group_object'"
A group object takes no `{{ err.detail.subject }}`. Put it beside an inline `sequence:` list on one of the group's `tasks:`.
::end-block

::block when="err.detail.reason == 'declaration_misplaced' && err.detail.rule == 'declaration_from_setter'"
`{{ err.detail.property }}` would set `{{ err.detail.subject }}`, a sequence declaration, and a setter supplies values, not declarations. Write `{{ err.detail.subject }}` in the document, beside its inline `sequence:` list.
::end-block

::block when="err.detail.reason == 'reference_invalid' && err.detail.rule == 'target_not_string'"
A task target expression in `{{ err.detail.target }}` produced a value that is not a string. Make the expression produce a file reference.
::end-block

::block when="err.detail.reason == 'reference_invalid' && err.detail.rule == 'target_type'"
A task target in `{{ err.detail.target }}` is {{ err.detail.actual_type }}. Write it as a file reference that is not empty.
::end-block

::block when="err.detail.reason == 'reference_invalid' && err.detail.rule == 'shell_type'"
A `shell` task in `{{ err.detail.target }}` is {{ err.detail.actual_type }}. Write `shell` as a string or a list of strings.
::end-block

::block when="err.detail.reason == 'reference_invalid' && err.detail.rule == 'shell_entry_type'"
A `shell` task in `{{ err.detail.target }}` lists an entry that is {{ err.detail.actual_type }}. Write every `shell` entry as a string.
::end-block

::block when="err.detail.reason == 'reference_invalid' && err.detail.rule == 'kind_mismatch'"
`{{ err.detail.target }}` cannot be used: it declares `kind: {{ err.detail.value }}`, but it is referenced as a `kind: {{ err.detail.other }}` document. Reference a `kind: {{ err.detail.other }}` file, or change the reference to match the file.
::end-block

::block when="err.detail.reason == 'reference_invalid' && err.detail.rule == 'kind_type'"
`{{ err.detail.target }}` cannot be used: its `kind` is {{ err.detail.actual_type }}. Write `kind: {{ err.detail.other }}`.
::end-block

::block when="err.detail.reason == 'reference_invalid' && err.detail.rule == 'kind_missing'"
`{{ err.detail.target }}` cannot be used: it is referenced as a `kind: {{ err.detail.other }}` document and does not declare that kind. Add `kind: {{ err.detail.other }}` to the file.
::end-block

::block when="err.detail.reason == 'reference_invalid' && err.detail.rule == 'catalog_groups_type'"
`{{ err.detail.target }}` cannot be used: a group catalog keeps its groups in a `groups:` mapping, and this file has {{ err.detail.actual_type }} there. Write `groups:` as a mapping of names to group objects.
::end-block

::block when="err.detail.reason == 'reference_invalid' && err.detail.rule == 'task_without_executable'"
`{{ err.detail.target }}` cannot be used: the task declares no executable. Give it exactly one of {{ as_csv(err.detail.allowed) }}.
::end-block

::block when="err.detail.reason == 'reference_invalid' && err.detail.rule == 'task_many_executables'"
`{{ err.detail.target }}` cannot be used: the task declares more than one executable ({{ as_csv(err.detail.allowed) }}). Keep exactly one.
::end-block

::block when="err.detail.reason == 'reference_invalid' && err.detail.rule == 'root_type'"
`{{ err.detail.target }}` cannot be used: its root is {{ err.detail.actual_type }}. Write the file's root as a mapping.
::end-block

::block when="err.detail.reason == 'reference_invalid' && err.detail.rule == 'document_without_folder'"
`{{ err.detail.target }}` cannot be used: its path has no parent folder, so its references have nothing to resolve from. Keep the file inside a folder.
::end-block

::block when="err.detail.reason == 'nested_sequence'"
`{{ err.detail.target }}` declares `sequence:`, but `{{ err.detail.document }}` runs it as a prompt task. Run a sequence document with `sequence:` instead of `prompt:`.
::end-block

::block when="err.detail.reason == 'markdown_row_action' && err.detail.row"
Row {{ err.detail.row }}{{ err.detail.name ? " (" + err.detail.name + ")" : "" }} of this Markdown sequence declares the `{{ err.detail.property }}` action.
::end-block

::block when="err.detail.reason == 'markdown_row_action' && !err.detail.row"
The template of this Markdown sequence declares the `{{ err.detail.property }}` action.
::end-block

::block when="err.detail.reason == 'markdown_row_action'"
Markdown sequence rows supply state fields only. Move the action to a YAML sequence task, and call this Markdown document from a prompt task.
::end-block

::block when="err.detail.reason == 'markdown_row_option'"
`{{ err.detail.property }}` is a task option, but the rows of a Markdown sequence supply state fields only. Move `{{ err.detail.property }}` to a YAML sequence task.
::end-block

::block when="err.detail.reason == 'list_not_runnable'"
A whole `kind: list` document cannot run as an executable: a list supplies data. Read its rows as states with `sequence:` in a Markdown document that has a prompt source.
::end-block

::block when="err.detail.reason == 'unsupported_construct' && err.detail.rule == 'direct_group'"
A `kind: {{ err.detail.subject }}` document cannot be run directly: a group runs only as a sequence task. Reference it from a step's `group:`.
::end-block

::block when="err.detail.reason == 'unsupported_construct' && err.detail.rule == 'direct_task'"
A `kind: {{ err.detail.subject }}` document cannot be run directly: a task runs only inside a sequence or a group. Reference it with `task:`.
::end-block

::block when="err.detail.reason == 'with_reserved_key'"
`with.{{ err.detail.key }}` in the task `{{ err.detail.task }}` sets a reserved key. Generated step fields and `seq`, `group`, and `loop` belong to the executor, and the sequence declarations `$state`, `template`, and `default-values` cannot be assigned there. Rename `with.{{ err.detail.key }}`.
::end-block

::block when="err.detail.reason == 'task_unsupported' && err.detail.rule == 'container_recovery'"
The task `{{ err.detail.task }}` asked a nested container to recover in a way Claudine cannot run yet. Handle the failure in the container's own lifecycle events.
::end-block

::block when="err.detail.reason == 'task_unsupported' && err.detail.rule == 'proxy_target_unapproved'"
The task `{{ err.detail.task }}` proxies to `{{ err.detail.subject }}`, which was not approved when the sequence was checked. Name the target where the sequence can read it before the run starts.
::end-block

::block when="err.detail.reason == 'task_unsupported' && err.detail.rule == 'no_prompt_runner'"
The task `{{ err.detail.task }}` runs a prompt document, and the program running this sequence executes none. Run the sequence with `claudine sequence`.
::end-block

::block when="err.detail.reason == 'interactive_rejected'"
A sequence document cannot set `interactive: true`, with or without `--interactive`: a sequence is serial automation. Remove the key, then choose a session mode for each run or each task.
::end-block

::block when="err.detail.reason == 'remote_reference'"
The `{{ err.detail.executable }}:` reference `{{ err.detail.reference }}` names a remote file, which a sequence cannot run. Reference a local file.
::end-block

::code {{ err.location }}
