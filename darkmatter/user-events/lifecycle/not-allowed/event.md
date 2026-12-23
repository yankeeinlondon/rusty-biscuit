---
title: '{{ err.detail.action ? "Lifecycle Action Not Allowed: " + err.detail.action : "Lifecycle Action Not Allowed" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(action_placement, action_order, with_unsupported, function_key_values_unsupported, before_preflight, break_outside_loop, prep_unavailable, edit_unsupported, cancellation_recovery, no_live_session, setup_recovery_unsupported, defer_unsupported, proxy_without_coordinator, misplaced_when, loop_write_refused, resume_incompatible, initialize_shell, resume_setting_unsupported, late_bound_shell_call; required) -> the refusal, as a token a lifecycle handler can match
        property: string -> the authored path of the refused action
        action: string -> the refused action verb
        event: string -> the lifecycle event holding the action
        certain: boolean -> whether the refusal is proven rather than inferred
example:
    code: lifecycle/not-allowed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: action_placement
        property: start[1].retry
        action: retry
        event: start
        certain: true
---

::block when="err.detail.reason == 'action_placement'"
The `{{ err.detail.action }}` action cannot run in the `{{ err.detail.event }}` event. Each event accepts only some actions; move this one to an event that supports it, such as `failure` for a recovery.
::end-block

::block when="err.detail.reason == 'action_order'"
The `{{ err.detail.property }}` action ends its stack, so no action may follow it. Move it to the end of the list, or remove the actions after it.
::end-block

::block when="err.detail.reason == 'with_unsupported'"
The `{{ err.detail.action }}` action does not accept a `with:` overlay. Set the values in the target document, or use `proxy` with `with:` instead.
::end-block

::block when="err.detail.reason == 'function_key_values_unsupported'"
The `{{ err.detail.action }}` action takes its arguments as a list, not as named values. Write its arguments positionally.
::end-block

::block when="err.detail.reason == 'before_preflight'"
A `shell` command was asked to run before the shell preflight approved any command. Move the command to `{{ err.app == "md" ? "composed" : "start" }}` or a later event.
::end-block

::block when="err.detail.reason == 'break_outside_loop'"
`break` stops a `loop`, but this document is not running inside one. Remove the `break`, or add a `loop` to the document.
::end-block

::block when="err.detail.reason == 'prep_unavailable'"
`prep` cannot run here because this run has no coordinator to prepare another document. Run the document directly, or move the `prep` to a document the coordinator starts.
::end-block

::block when="err.detail.reason == 'edit_unsupported'"
The `{{ err.detail.action ? err.detail.action : "edit" }}` action at `{{ err.detail.property }}` names a file that cannot be edited from a lifecycle event. Edit it from a command instead.
::end-block

::block when="err.detail.reason == 'cancellation_recovery'"
The run was cancelled, and the `{{ err.detail.action }}` action would continue it. Remove the recovery from the cancellation handler; only cleanup actions run after a cancellation.
::end-block

::block when="err.detail.reason == 'no_live_session'"
`resume` needs a live provider session, and this run has none. Use `retry` to start a new session.
::end-block

::block when="err.detail.reason == 'setup_recovery_unsupported'"
The `{{ err.detail.action }}` action cannot recover the `{{ err.detail.event }}` event, which runs before the provider starts. Move the recovery to `failure`, `success`, or `finalize`.
::end-block

::block when="err.detail.reason == 'defer_unsupported'"
`defer` cannot run yet: deferred re-execution, which runs the document again later, is not available. Use `retry` or `resume` to recover within this run.
::end-block

::block when="err.detail.reason == 'proxy_without_coordinator'"
`proxy` hands the run to another document, but nothing in this run can start it. Run the document from a command that coordinates documents, or remove the `proxy` at `{{ err.detail.property }}`.
::end-block

::block when="err.detail.reason == 'misplaced_when'"
A `when:` condition is written where it does not guard an action. Put `when:` beside the action it decides.
::end-block

::block when="err.detail.reason == 'loop_write_refused'"
The `loop` action at `{{ err.detail.property }}` wrote a key the run refuses: a reserved name, or a key that is not a plain property name. Nothing the action wrote was kept; write a plain property name instead.
::end-block

::code {{ err.location }}
