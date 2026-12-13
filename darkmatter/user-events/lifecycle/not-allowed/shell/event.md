---
title: 'Shell Not Allowed in Initialize{{ err.detail.property ? ": " + err.detail.property : "" }}'
severity: error
detail-usage:
    certain: lifecycle
    reason: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(action_placement, action_order, with_unsupported, function_key_values_unsupported, before_preflight, break_outside_loop, prep_unavailable, edit_unsupported, cancellation_recovery, no_live_session, setup_recovery_unsupported, defer_unsupported, proxy_without_coordinator, misplaced_when, loop_write_refused, resume_incompatible, initialize_shell, resume_setting_unsupported, late_bound_shell_call; required) -> always initialize_shell for this classification
        property: string -> the authored path of the refused action
        action: string -> the refused action verb, `shell`
        event: string -> the lifecycle event holding the action, `initialize`
        certain: boolean -> whether the refusal is proven rather than inferred
example:
    code: lifecycle/not-allowed/shell
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: initialize_shell
        property: initialize[0].shell
        action: shell
        event: initialize
        certain: true
---

The `{{ err.detail.action }}` action at `{{ err.detail.property }}` runs in the `{{ err.detail.event }}` event. Initialization is shell-free: it runs before the shell preflight approves any command, so no approval or whitelist can let a command run there.

Move the command to `start` or a later event.

If a `proxy` overlay installed the action, change the overlay in the document that wrote it; the location below names that document.

::code {{ err.location }}
