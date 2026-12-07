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
        step: number -> the one-based position of the step
        option: string -> the task option as written
        executable: string -> the executable key the task declares
        inline: boolean -> the executable is an inline `sequence:` list
        allowed: string[] -> the fields or options the task accepts
        suggestion: string -> the accepted field the key looks like a misspelling of
        reference: string -> the reference or sequence source as written
        operator: string -> the sequence source operator
        value: string -> the text after the operator
        expected_count: number -> how many arguments the operator takes
        argument_count: number -> how many arguments were given
        target: string -> the file the reference names
        format: string -> the line-delimited format of the file
        construct: string -> the refused construct, as Claudine names it
        description: string -> Claudine's account of why it is refused
        document: string -> the Markdown sequence, or the document that holds the reference
        source: string -> the file that contributes the row, or the list document
        row: number -> the one-based position of the Markdown sequence row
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
An inline `sequence:` task does not take `{{ err.detail.option }}`{{ err.detail.description ? ": " + err.detail.description : "" }}. It takes {{ as_csv(err.detail.allowed) }}.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && err.detail.executable && !err.detail.inline"
A `{{ err.detail.executable }}:` task does not take `{{ err.detail.option }}`{{ err.detail.description ? ": " + err.detail.description : "" }}. It takes {{ as_csv(err.detail.allowed) }}.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && !err.detail.executable && err.detail.description"
A step that runs the document's body takes no `{{ err.detail.option }}`: {{ err.detail.description }}.
::end-block

::block when="err.detail.reason == 'task_option_invalid' && !err.detail.executable && !err.detail.description"
A step that runs the document's body takes no `{{ err.detail.option }}`. Remove it, or give the step an executable that takes it.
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

::block when="err.detail.reason == 'declaration_misplaced'"
`{{ err.detail.property }}` is not accepted here: {{ err.detail.description }}.
::end-block

::block when="err.detail.reason == 'reference_invalid'"
The {{ err.detail.construct }} `{{ err.detail.target }}` cannot be used: {{ err.detail.description }}. Correct the reference, or the file it names.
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

::block when="err.detail.reason == 'unsupported_construct'"
{{ err.detail.construct }} is not supported: {{ err.detail.description }}.
::end-block

::block when="err.detail.reason == 'with_reserved_key'"
`with.{{ err.detail.key }}` in the task `{{ err.detail.task }}` sets a reserved key. Generated step fields and `seq`, `group`, and `loop` belong to the executor, and the sequence declarations `$state`, `template`, and `default-values` cannot be assigned there. Rename `with.{{ err.detail.key }}`.
::end-block

::block when="err.detail.reason == 'task_unsupported'"
{{ err.detail.construct }} in the task `{{ err.detail.task }}` cannot run yet: {{ err.detail.description }}.
::end-block

::block when="err.detail.reason == 'interactive_rejected'"
A sequence document cannot set `interactive: true`, with or without `--interactive`: a sequence is serial automation. Remove the key, then choose a session mode for each run or each task.
::end-block

::block when="err.detail.reason == 'remote_reference'"
The `{{ err.detail.executable }}:` reference `{{ err.detail.reference }}` names a remote file, which a sequence cannot run. Reference a local file.
::end-block

::code {{ err.location }}
