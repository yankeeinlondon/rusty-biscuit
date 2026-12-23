---
title: '{{ err.detail.reason == "blacklisted" ? "Shell Command Is Never Allowed" : err.detail.reason == "denied" ? "Shell Command Was Denied" : err.detail.reason == "skipped_in_dry_run" ? "Shell Command Skipped by the Dry Run" : "Shell Command Is Not Approved" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(blacklisted, denied, approval_required, skipped_in_dry_run, approval_changed; required) -> why the command did not run, as a token a lifecycle handler can match
        command: string -> the command as authored, never with filled values
        property: string -> the frontmatter key or lifecycle action that holds the command
        via: enum(body, frontmatter, condition) -> where the command was written, such as `frontmatter`
        suggested_rules: "{ rules: string[](required) }[] -> the `shell-commands` rules that would approve the command; each item is one alternative"
        save_target: string -> the configuration file an approving rule goes in
        approved: string -> the command text that was approved before the run
        resolved: string -> the command text the run arrived at instead
        changed: string[] -> the environment variables and runtime values the command reads whose values changed since the approval
        exclusion:
            $constraints: {closed: true}
            file: string(required) -> the configuration file that holds the `!` entry
            revision: enum(user configuration, repository configuration at HEAD, repository configuration; required) -> which observation of that file holds it
            entry: string(required) -> the `!` entry that removed the command's approval
        provider: string -> the provider whose tool asked to run the command
        provider_message: string -> the provider's own account of the refusal, quoted
        certain: boolean -> whether the refusal is proven rather than inferred
        provider_bypass_requested: boolean -> true when the refusing check already knew the run asked the provider to bypass its own tool permissions (YOLO), which approves no shell command; absent from refusals made before launch settings are known, even under YOLO
example:
    code: shell/not-approved
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: approval_required
        command: git status --short
        suggested_rules:
            - rules: ['exact git status --short']
            - rules: ['prefix git']
        save_target: /home/dev/.darkmatter.yaml
        certain: true
---

::block when="err.detail.reason == 'blacklisted'"
The shell command{{ err.detail.command ? " `" + err.detail.command + "`" : "" }} is on the built-in list of dangerous commands, so it never runs. No setting or approval overrides that list; remove the command, or do the work another way.
::end-block

::block when="err.detail.reason == 'denied'"
The shell command{{ err.detail.command ? " `" + err.detail.command + "`" : "" }} was denied when approval was asked for, so it did not run. Approve it on the next run, or remove the command.
::end-block

::block when="err.detail.reason == 'approval_required'"
The shell command{{ err.detail.command ? " `" + err.detail.command + "`" : "" }} needs approval, and this run could not ask for it, so the command did not run.
::end-block

::block when="err.detail.reason == 'approval_required' && err.detail.provider_bypass_requested == true"
YOLO applies to the provider's tool permissions. Claudine requires separate approval for this command.
::end-block

::block when="err.detail.reason == 'skipped_in_dry_run'"
The shell command{{ err.detail.command ? " `" + err.detail.command + "`" : "" }} was not run, because a dry run never runs commands. Whatever depends on its output is unchecked.
::end-block

::block when="err.detail.reason == 'approval_changed'"
The shell command{{ err.detail.command ? " `" + err.detail.command + "`" : "" }} was approved before the run{{ err.detail.approved ? " as `" + err.detail.approved + "`" : "" }}, but it now reads{{ err.detail.resolved ? " `" + err.detail.resolved + "`" : " differently" }}. An approval covers only the exact text that was approved, so the command did not run. Write the command so that its text is fixed before the run.
::end-block

::block when="err.detail.changed"
These values changed since the approval:
::end-block

::map err.detail.changed
- `{{ i }}`
::end-map

::block when="err.detail.exclusion"
The entry `{{ err.detail.exclusion.entry }}` in `{{ err.detail.exclusion.file }}` ({{ err.detail.exclusion.revision }}) removes this command's approval, and no rule approves it while that entry matches. Remove the entry, or run interactively and approve the command.
::end-block

::block when="err.detail.reason == 'approval_required' && err.detail.suggested_rules && !err.detail.exclusion"
To approve it ahead of the run, add the rules of one of these alternatives to `permissions.shell-commands`{{ err.detail.save_target ? " in `" + err.detail.save_target + "`" : "" }}:

::map err.detail.suggested_rules
- `{{ i.rules[0] }}`{{ i.rules[1] ? " and `" + i.rules[1] + "`" : "" }}{{ i.rules[2] ? " and `" + i.rules[2] + "`" : "" }}{{ i.rules[3] ? " (and the rules for its remaining segments)" : "" }}
::end-map
::end-block

::block when="err.detail.reason == 'approval_required' && !err.detail.suggested_rules && !err.detail.exclusion"
Run interactively to approve the command{{ err.detail.save_target ? ", or add a rule for it to `permissions.shell-commands` in `" + err.detail.save_target + "`" : "" }}.
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: {{ err.detail.provider_message }}
::end-block

::block when="err.detail.property"
The command is {{ err.detail.via == "frontmatter" ? "written in the frontmatter key" : "the value of" }} `{{ err.detail.property }}`.
::end-block

::code {{ err.location }}
