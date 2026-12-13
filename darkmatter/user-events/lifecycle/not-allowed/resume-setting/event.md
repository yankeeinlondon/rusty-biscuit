---
title: Resume Refused for an Unsupported Launch Setting
severity: error
detail-usage:
    certain: lifecycle
    reason: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(action_placement, action_order, with_unsupported, function_key_values_unsupported, before_preflight, break_outside_loop, prep_unavailable, edit_unsupported, cancellation_recovery, no_live_session, setup_recovery_unsupported, defer_unsupported, proxy_without_coordinator, misplaced_when, loop_write_refused, resume_incompatible, initialize_shell, resume_setting_unsupported, late_bound_shell_call; required) -> always resume_setting_unsupported for this classification
        property: string -> the authored path of the `resume` action, when known
        action: string -> the refused action verb, `resume`
        event: string -> the lifecycle event holding the action, when known
        certain: boolean -> whether the refusal is proven rather than inferred
        provider: string(required) -> the provider whose session would continue
        settings: string[](required; not-empty) -> the launch settings the provider cannot keep on resume, sorted and without repeats
example:
    code: lifecycle/not-allowed/resume-setting
    origin: author
    disposition: correctable
    at: '2026-12-09T09:34:00Z'
    app: claudine
    detail:
        reason: resume_setting_unsupported
        action: resume
        provider: opencode
        settings:
            - system_prompt
        certain: true
---

`resume` was refused: {{ err.detail.provider }} cannot keep these launch settings when it continues a session:

::map err.detail.settings
- {{ i == "system_prompt" ? "the system prompt" : i == "permission_mode" ? "the permission mode" : i == "model" ? "the model" : "the provider setting " + i }}
::end-map

Continuing the session without them would run it under different settings than it was opened with. Use `retry` instead of `resume` to open a new session with the original settings.

::block when="err.detail.property"
The `{{ err.detail.action ? err.detail.action : "resume" }}` action is at `{{ err.detail.property }}`{{ err.detail.event ? " in the `" + err.detail.event + "` event" : "" }}.
::end-block

::code {{ err.location }}
