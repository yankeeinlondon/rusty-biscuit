---
title: Resume Refused After Launch Settings Changed
severity: error
detail-usage:
    certain: lifecycle
    reason: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(action_placement, action_order, with_unsupported, function_key_values_unsupported, before_preflight, break_outside_loop, prep_unavailable, edit_unsupported, cancellation_recovery, no_live_session, setup_recovery_unsupported, defer_unsupported, proxy_without_coordinator, misplaced_when, loop_write_refused, resume_incompatible, initialize_shell, resume_setting_unsupported, late_bound_shell_call; required) -> always resume_incompatible for this classification
        property: string -> the authored path of the `resume` action, when known
        action: string -> the refused action verb, `resume`
        event: string -> the lifecycle event holding the action, when known
        certain: boolean -> whether the refusal is proven rather than inferred
        changed: '{ property: string(required), before: string, after: string }[](required; not-empty) -> every launch property that changed, in comparison order; `before`/`after` appear only when the value is safe to show'
example:
    code: lifecycle/not-allowed/resume
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: resume_incompatible
        changed:
            - property: model
              before: claude-sonnet
              after: claude-opus
            - property: system_prompt
        certain: true
---

`resume` was refused: the refreshed document no longer matches the session it would continue, because these launch settings changed:

::map err.detail.changed
::block when="i.before && i.after"
- {{ i.property == "provider" ? "the provider" : i.property == "model" ? "the model" : i.property == "binary" ? "the provider program" : i.property == "resume_protocol" ? "the resume protocol" : i.property == "workspace_cwd" ? "the working directory" : i.property == "permission_mode" ? "the permission mode" : i.property == "interactivity" ? "interactive or non-interactive mode" : i.property == "structured_output" ? "the structured-output mode" : i.property == "system_prompt" ? "the system prompt" : i.property == "mcp_servers" ? "the MCP servers" : i.property == "overlay" ? "the provider overlay" : "the provider setting " + i.property }}: `{{ i.before }}` became `{{ i.after }}`
::end-block
::block when="!(i.before && i.after)"
- {{ i.property == "provider" ? "the provider" : i.property == "model" ? "the model" : i.property == "binary" ? "the provider program" : i.property == "resume_protocol" ? "the resume protocol" : i.property == "workspace_cwd" ? "the working directory" : i.property == "permission_mode" ? "the permission mode" : i.property == "interactivity" ? "interactive or non-interactive mode" : i.property == "structured_output" ? "the structured-output mode" : i.property == "system_prompt" ? "the system prompt" : i.property == "mcp_servers" ? "the MCP servers" : i.property == "overlay" ? "the provider overlay" : "the provider setting " + i.property }}
::end-block
::end-map

A live session keeps the settings it was opened with, so it cannot continue under these. Use `retry` instead of `resume` to start a new session with the refreshed settings.

::block when="err.detail.property"
The `{{ err.detail.action ? err.detail.action : "resume" }}` action is at `{{ err.detail.property }}`{{ err.detail.event ? " in the `" + err.detail.event + "` event" : "" }}.
::end-block

::code {{ err.location }}
