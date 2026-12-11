---
title: '{{ err.detail.reason == "inline_compose_sequence" ? "Document Is a Sequence" : err.detail.option ? "Invalid Command Argument: " + err.detail.option : "Invalid Command Argument" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(parent_not_container, index_out_of_range, number_under_missing_parent, path_missing, removal_conflict, properties_not_found, no_input, outside_repository, style_stdin, style_inline_value, style_offset_incomplete, style_offset_invalid, inline_compose_sequence, autocomplete_not_interactive, config_creation_unsupported, mcp_unsupported, policy_query_unsupported, policy_mutation_unsupported, switch_before_file, separator_before_file, non_utf8_argument, repo_scope_required, timeout_with_interactive, timeout_needs_non_interactive, invalid_duration, zero_duration, empty_setter_key, missing_file, reserved_argv, ambiguous_switch, contested_setter, tail_mismatch, interactive_terminal_required, direct_yolo, interactive_prompt_conflict, approval_mode_conflict, inline_system_prompt_too_large, flag_setter_conflict; required) -> which argument was refused, as a token a lifecycle handler can match
        command: string -> the command that refused the argument
        option: string -> the command-line option at fault
        value: string -> the option's value as given, with credentials masked
        property: string -> the property path or parameter the argument names
        properties: string[] -> the property paths the argument names
        actual_type: string -> what the value at the path holds
        count: number(integer) -> how many items the array holds, how many bytes the argument holds, or how many values were forwarded
        minimum: number(integer) -> the fewest values the provider's switch takes
        maximum: number(integer) -> the most bytes the argument may hold
        position: number(integer) -> the argument's position after the file
        reference: string -> the argument as written
        key: string -> the frontmatter key that decides how the document runs
        kind: enum(inline_sequence) -> how the document is configured
        provider: string -> the provider involved
        provider_command: string -> the provider's subcommand the switch belongs to, absent for its root command
        failure: enum(missing_value, extra_value, too_few_values, attached_only) -> how the forwarded value does not fit the provider's switch
        readings: "{ provider: string(required), accepts: enum(none, one_value, optional_value, number, values, unknown; required), takes_word: boolean(required) }[] -> how each candidate provider types the switch and reads the word after it"
        parser_message: string -> the parser's own message, quoted
        duration_fault: enum(empty, no_number, missing_unit, invalid_number, unknown_unit) -> the rule of the duration grammar the value breaks
        unit: string -> the duration's unit as written, when the grammar does not define it
        rule: enum(no_mcp, no_config_path, export_not_implemented, local_override_target, operation) -> why the provider cannot do what was asked
        certain: boolean -> whether the problem is proven rather than inferred
example:
    code: command/invalid-value
    origin: caller
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    location: {file: plan.md, line: 4, column: 1}
    detail:
        reason: inline_compose_sequence
        command: inline-compose
        kind: inline_sequence
        key: sequence
        certain: true
---

::block when="err.detail.reason == 'parent_not_container'"
`{{ err.detail.property }}` holds {{ err.detail.actual_type }}, so it cannot hold a child. Name a property whose parent is a mapping or a list.
::end-block

::block when="err.detail.reason == 'index_out_of_range'"
`{{ err.detail.property }}` is past the end of its list, which holds {{ err.detail.count }} item(s). Use an index below {{ err.detail.count }}.
::end-block

::block when="err.detail.reason == 'number_under_missing_parent'"
`{{ err.detail.property }}` puts a number under a parent that does not exist, so it could mean a list index or a key. Create the parent first, or quote the key.
::end-block

::block when="err.detail.reason == 'path_missing'"
`{{ err.detail.property }}` does not exist in the frontmatter. Check the path.
::end-block

::block when="err.detail.reason == 'removal_conflict'"
These paths name the same value, or one contains the other, so they cannot both be removed: {{ as_csv(err.detail.properties) }}. Remove the outer one only.
::end-block

::block when="err.detail.reason == 'properties_not_found'"
These properties are not in the frontmatter, so nothing was removed: {{ as_csv(err.detail.properties) }}. Check the paths.
::end-block

::block when="err.detail.reason == 'no_input'"
No document was given. Name a Markdown file, pass `-` to read standard input, or pipe the document in.
::end-block

::block when="err.detail.reason == 'outside_repository'"
`{{ err.detail.command }}` needs a document inside a repository, and `{{ err.detail.reference }}` is outside one. Run it on a document in a repository.
::end-block

::block when="err.detail.reason == 'style_stdin'"
`--style {{ err.detail.reference }}` cannot read standard input, which holds the Markdown document. Name a style file instead.
::end-block

::block when="err.detail.reason == 'style_inline_value'"
`--style` takes a style file, not an inline value. To set a style inline, use the setter `style="{{ err.detail.reference }}"`.
::end-block

::block when="err.detail.reason == 'style_offset_incomplete' || err.detail.reason == 'style_offset_invalid'"
`--style {{ err.detail.reference }}` {{ err.detail.reason == "style_offset_incomplete" ? "needs both an offset and a file, written offset@file" : "has an offset that is not a property path" }}. {{ err.detail.parser_message ? "The path parser reported: " + err.detail.parser_message + "." : "Write a file whose name holds @ with a leading ./ to read it whole." }}
::end-block

::block when="err.detail.reason == 'inline_compose_sequence'"
`claudine {{ err.detail.command }}` cannot run this document: its `{{ err.detail.key }}` key makes it {{ err.detail.kind == "inline_sequence" ? "an inline sequence, which runs its prompt once for each state" : "a sequence" }}. Run it with `claudine sequence` instead.
::end-block

::block when="err.detail.reason == 'autocomplete_not_interactive'"
Choosing a file from a partial name needs an interactive terminal. Name the file in full, or run the command in a terminal.
::end-block

::block when="err.detail.reason == 'config_creation_unsupported'"
Claudine cannot create a configuration for {{ err.detail.provider }}. Create it with the provider's own tools.
::end-block

::block when="err.detail.reason == 'mcp_unsupported' && err.detail.rule == 'no_mcp'"
{{ err.detail.provider }} has no MCP support, so this MCP operation cannot run for it. Choose another provider.
::end-block

::block when="err.detail.reason == 'mcp_unsupported' && err.detail.rule == 'no_config_path'"
{{ err.detail.provider }} keeps no MCP configuration file for this scope, so this MCP operation cannot run there. Choose another scope or provider.
::end-block

::block when="err.detail.reason == 'mcp_unsupported' && err.detail.rule == 'export_not_implemented'"
Claudine cannot export MCP servers to {{ err.detail.provider }} yet. Add the server with the provider's own tools, or choose another provider.
::end-block

::block when="err.detail.reason == 'policy_query_unsupported'"
This policy query is not supported for {{ err.detail.provider }}. Choose another provider.
::end-block

::block when="err.detail.reason == 'policy_mutation_unsupported' && err.detail.rule == 'local_override_target'"
{{ err.detail.provider }} has no local override file, so a policy change cannot be written there. Write the change to the user or repository scope.
::end-block

::block when="err.detail.reason == 'policy_mutation_unsupported' && err.detail.rule != 'local_override_target'"
{{ err.detail.provider }}'s settings cannot express this policy change. Make the change with the provider's own tools, or choose another provider.
::end-block

::block when="err.detail.reason == 'switch_before_file' || err.detail.reason == 'separator_before_file'"
{{ err.detail.reason == "switch_before_file" ? "The provider switch `" + err.detail.option + "` comes" : "The -- separator comes" }} before the composition file. Name the file first: `claudine {{ err.detail.command }} <file> [key=value ...] [options] -- [agent arguments ...]`.
::end-block

::block when="err.detail.reason == 'non_utf8_argument'"
Argument {{ err.detail.position }} after the composition file is not valid UTF-8. Pass it as UTF-8 text.
::end-block

::block when="err.detail.reason == 'repo_scope_required'"
`{{ err.detail.option }}` works only on a repository. Run `claudine {{ err.detail.command }}` from the repository root.
::end-block

::block when="err.detail.reason == 'timeout_with_interactive' || err.detail.reason == 'timeout_needs_non_interactive'"
`{{ err.detail.option }}` {{ err.detail.reason == "timeout_with_interactive" ? "cannot be combined with `--interactive`" : "applies only to a non-interactive run" }}. {{ err.detail.reason == "timeout_with_interactive" ? "Remove one of them." : "Give a prompt or a composition file, or remove the option." }}
::end-block

::block when="err.detail.reason == 'invalid_duration' || err.detail.reason == 'zero_duration'"
`{{ err.detail.option }} {{ err.detail.value }}` is not a usable duration{{ err.detail.reason == "zero_duration" ? ": it must be greater than zero" : "" }}. {{ err.detail.duration_fault == "empty" ? "Nothing is written. " : err.detail.duration_fault == "no_number" ? "It does not start with a number. " : err.detail.duration_fault == "missing_unit" ? "It has no unit. " : err.detail.duration_fault == "invalid_number" ? "Its number cannot be read. " : err.detail.duration_fault == "unknown_unit" ? "Its unit (" + err.detail.unit + ") is not seconds, minutes, or hours. " : "" }}Write a number with a unit, such as `30s`, `5m`, or `1h`.
::end-block

::block when="err.detail.reason == 'empty_setter_key'"
A setter has an empty key. Write each setter as `key=value` after the file.
::end-block

::block when="err.detail.reason == 'missing_file'"
No file was named. Give exactly one file, followed by any `key=value` setters.
::end-block

::block when="err.detail.reason == 'reserved_argv'"
`{{ err.detail.property }}` is reserved for the words after the file and cannot be set by name. Pass the values as bare words after the file instead.
::end-block

::block when="err.detail.reason == 'ambiguous_switch'"
The candidate providers read the word after `{{ err.detail.option }}` differently:

::map err.detail.readings
- {{ i.provider }} {{ i.accepts == "none" ? "takes no value" : i.accepts == "one_value" ? "takes one value" : i.accepts == "optional_value" ? "takes an optional value" : i.accepts == "number" ? "takes a number" : i.accepts == "values" ? "takes a list of values" : "has no established type" }}, so it {{ i.takes_word ? "takes the word as the switch's value" : "leaves the word to Claudine" }}
::end-map

Name the provider (for example `--codex`), or pass provider arguments after `--`.
::end-block

::block when="err.detail.reason == 'contested_setter'"
It is unclear whether `{{ err.detail.property }}=…` after `{{ err.detail.option }}` is a value for the provider or a document parameter, because the document's `$schema` is templated. Put the provider value after `--`, or pass the setter with `--set`.
::end-block

::block when="err.detail.reason == 'tail_mismatch'"
For {{ err.detail.provider }}{{ err.detail.provider_command ? " (its `" + err.detail.provider_command + "` command)" : "" }}, `{{ err.detail.option }}` {{ err.detail.failure == "missing_value" ? "takes a value, and none was forwarded with it" : err.detail.failure == "extra_value" ? "takes no further value, but `" + err.detail.value + "` was forwarded as its value because another candidate provider reads it as one" : err.detail.failure == "too_few_values" ? "needs at least " + err.detail.minimum + " values, and " + err.detail.count + " were forwarded" : "takes its value only attached, as `" + err.detail.option + "=…`, but `" + err.detail.value + "` was forwarded as a separate value" }}.
::end-block

::block when="err.detail.reason == 'tail_mismatch' && err.detail.property"
The `{{ err.detail.property }}` setter after it is a parameter the document declares, so it stays Claudine's and is never the switch's value. Give `{{ err.detail.option }}` a separate provider value, or put provider arguments after `--`.
::end-block

::block when="err.detail.reason == 'tail_mismatch' && !err.detail.property"
Name the provider (for example `--codex`), or pass provider arguments after `--`.
::end-block

::block when="err.detail.reason == 'interactive_terminal_required'"
`{{ err.detail.option }}` needs an interactive terminal. Run the command in a terminal, or remove the option.
::end-block

::block when="err.detail.reason == 'direct_yolo'"
Do not pass `{{ err.detail.option }}` to {{ err.detail.provider }} directly. Use Claudine's `--yolo` or `-y` switch, which works the same way for every agent.
::end-block

::block when="err.detail.reason == 'interactive_prompt_conflict'"
`{{ err.detail.option }}` asks {{ err.detail.provider }} for its interactive prompt mode, which conflicts with Claudine's non-interactive run (`--non-interactive`). Remove `{{ err.detail.option }}` from the provider arguments.
::end-block

::block when="err.detail.reason == 'approval_mode_conflict'"
`--yolo` conflicts with `{{ err.detail.option }} {{ err.detail.value }}` for {{ err.detail.provider }}. Remove one of them.
::end-block

::block when="err.detail.reason == 'inline_system_prompt_too_large'"
The system prompt for `{{ err.detail.option }}` is {{ err.detail.count }} bytes, over the {{ err.detail.maximum }}-byte limit {{ err.detail.provider }} accepts on its command line. Shorten the system prompt, or use `--replace-system-prompt`.
::end-block

::block when="err.detail.reason == 'flag_setter_conflict'"
`{{ err.detail.option }}` and the `{{ err.detail.property }}` setter both choose the same input. Supply it only once.
::end-block

::code {{ err.location }}
