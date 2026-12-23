---
title: 'Shell Call Reads a Late Value{{ err.detail.property ? ": " + err.detail.property : "" }}'
severity: error
detail-usage:
    certain: lifecycle
    reason: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(action_placement, action_order, with_unsupported, function_key_values_unsupported, before_preflight, break_outside_loop, prep_unavailable, edit_unsupported, cancellation_recovery, no_live_session, setup_recovery_unsupported, defer_unsupported, proxy_without_coordinator, misplaced_when, loop_write_refused, resume_incompatible, initialize_shell, resume_setting_unsupported, late_bound_shell_call; required) -> always late_bound_shell_call for this classification
        property: string -> the authored path of the refused action
        action: string -> the refused action verb, `shell`
        event: string -> the lifecycle event holding the action
        certain: boolean -> whether the refusal is proven rather than inferred
        name: string -> the value the command reads that has none when commands are approved
example:
    code: lifecycle/not-allowed/shell-call
    origin: author
    disposition: correctable
    at: '2026-12-13T09:34:00Z'
    detail:
        reason: late_bound_shell_call
        property: start[0]
        action: shell
        event: start
        name: seq.index
        certain: true
---

The `{{ err.detail.action }}` call{{ err.detail.property ? " at `" + err.detail.property + "`" : "" }} builds its command from `{{ err.detail.name }}`, which has no value until the {{ err.detail.event ? "`" + err.detail.event + "` event" : "action" }} runs.

A command written as a call is computed once, before anything runs, and the run asks approval for exactly that text. A value known only later cannot be part of it.

::block when="template_value(err.location)"
The call is written as `{{ template_value(err.location) }}`.
::end-block

Write the command in the mapping form, `- shell: "…"`, and read `{{ err.detail.name }}` there through a `{{{ … }}}` placeholder. Its command is approved by its shape, and the placeholder is filled when the action runs.

::code {{ err.location }}
