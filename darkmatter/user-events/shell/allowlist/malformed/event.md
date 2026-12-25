---
title: '{{ err.detail.value ? "Invalid Shell Permission Rule: " + err.detail.value : "Invalid Shell Permission Rule" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(empty_shell_rule, invalid_shell_rule, no_command, schema_violation, unknown_setting, unknown_nested_setting; required) -> the check that refused the `shell-commands` setting
        revision: enum(user, repository_head, repository_worktree) -> which observation of the configuration holds the setting
        property: string -> the JSON pointer of the offending value
        target: string -> the file a `permissions` reference resolved to, when the setting is read from it
        value: string -> the rule as written
        failure: enum(unknown_form, template_shape) -> why an `invalid_shell_rule` entry is not a rule
        shape_failure: enum(grammar, invalid_escape, unquoted_character, unescaped_brace, unterminated_placeholder, invalid_type, constraint, annotation, named_type, unsupported_type, unknown) -> which rule of the `template` shape grammar the rule breaks
        grammar: enum(program_word_hole, redirect_hole, pipe, semicolon, background, input_redirect, arbitrary_redirect, command_substitution, unterminated, control_character, interpolation_literal, empty, conditional) -> the shell construct a template shape may not use
        character: string -> the character the shape rule is about
        placeholder_type: string -> the placeholder type as written
        name: string -> the key the configuration does not declare
        validator_message: string -> the schema validator's own message, quoted
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: shell/allowlist/malformed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: .darkmatter.yaml
        line: 4
    detail:
        reason: invalid_shell_rule
        revision: repository_worktree
        property: /permissions/shell-commands/0
        value: prefx git
        failure: unknown_form
        certain: true
---

::block when="err.detail.reason == 'empty_shell_rule'"
An entry of `permissions.shell-commands`{{ err.detail.property ? " (at `" + err.detail.property + "`)" : "" }} is empty. Write a rule such as `exact git status` or `prefix git`, or remove the entry.
::end-block

::block when="err.detail.reason == 'invalid_shell_rule'"
The `permissions.shell-commands` entry `{{ err.detail.value }}`{{ err.detail.property ? " (at `" + err.detail.property + "`)" : "" }} is not a rule. {{ err.detail.failure == "template_shape" ? "Its `template` shape was refused: " + (err.detail.shape_failure == "grammar" ? "it uses a shell construct a template may not use (`" + err.detail.grammar + "`)" : err.detail.shape_failure == "invalid_escape" ? "the character `" + err.detail.character + "` may not follow a backslash in a quoted literal" : err.detail.shape_failure == "unquoted_character" ? "`" + err.detail.character + "` must be written inside a double-quoted literal" : err.detail.shape_failure == "unescaped_brace" ? "the brace `" + err.detail.character + "` inside quotes must be escaped with a backslash" : err.detail.shape_failure == "unterminated_placeholder" ? "a placeholder is opened and never closed" : err.detail.shape_failure == "invalid_type" ? "the placeholder type `" + err.detail.placeholder_type + "` is not a valid type" : err.detail.shape_failure == "constraint" ? "the placeholder type `" + err.detail.placeholder_type + "` carries a constraint, and a rule holds only a type and its options" : err.detail.shape_failure == "annotation" ? "the placeholder type `" + err.detail.placeholder_type + "` carries a description" : err.detail.shape_failure == "named_type" ? "the placeholder type `" + err.detail.placeholder_type + "` names a type the rule cannot resolve" : err.detail.shape_failure == "unsupported_type" ? "the placeholder type `" + err.detail.placeholder_type + "` is not a string-like type" : "the shape cannot be read") + ". Correct the shape after `template`." : "Start it with `exact`, `prefix`, or `template`, followed by the command; put `!` in front to exclude a command." }}
::end-block

::block when="err.detail.reason == 'no_command'"
The `permissions.shell-commands` entry `{{ err.detail.value }}`{{ err.detail.property ? " (at `" + err.detail.property + "`)" : "" }} names no command. Write the command after the rule's kind.
::end-block

::block when="err.detail.reason == 'schema_violation'"
The `permissions.shell-commands` setting{{ err.detail.property ? " (at `" + err.detail.property + "`)" : "" }} has the wrong shape{{ err.detail.validator_message ? ". The schema validator reported: `" + err.detail.validator_message + "`" : "" }}. Write it as a list of rule strings.
::end-block

::block when="err.detail.reason == 'unknown_setting' || err.detail.reason == 'unknown_nested_setting'"
`{{ err.detail.name }}`{{ err.detail.property ? " (at `" + err.detail.property + "`)" : "" }} is not a key the `permissions.shell-commands` setting declares. Remove it, or correct its spelling.
::end-block

No shell command runs while this setting is invalid{{ err.detail.revision == "repository_head" ? "; commit the correction, because this file is read from the commit at `HEAD`" : "" }}.

::block when="err.detail.target"
The setting is read from `{{ err.detail.target }}`, which a `permissions` reference names.
::end-block

::code {{ err.location }}
