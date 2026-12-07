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
        certain: true
---

::block when="err.detail.reason == 'empty_shell_rule'"
An entry of `permissions.shell-commands`{{ err.detail.property ? " (at `" + err.detail.property + "`)" : "" }} is empty. Write a rule such as `exact git status` or `prefix git`, or remove the entry.
::end-block

::block when="err.detail.reason == 'invalid_shell_rule'"
The `permissions.shell-commands` entry `{{ err.detail.value }}`{{ err.detail.property ? " (at `" + err.detail.property + "`)" : "" }} is not a rule. Start it with `exact`, `prefix`, or `template`, followed by the command; put `!` in front to exclude a command.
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
