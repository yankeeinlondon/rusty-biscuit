---
title: Agent Plan Limit Reached
severity: error
detail-usage:
    reason: lifecycle
    model: lifecycle
    session_id: lifecycle
    exit_code: lifecycle
    limit_ms: lifecycle
    retry_after_ms: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(usage_capped, quota_exceeded, usage_limit_reached, plan_limit, insufficient_quota, cap_plan_limit; required) -> the provider's usage verdict, as a token a lifecycle handler can match
        provider: string -> the provider that ran
        model: string -> the model that ran
        session_id: string -> the provider session
        exit_code: number(integer) -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
        scope: string -> what the limit covers, either `all` or the one model it applies to
        reset_at: string -> when the provider says the allowance resets
        limit_ms: number(integer) -> the length of the usage window, in milliseconds
        retry_after_ms: number(integer) -> how long the provider asks the caller to wait, in milliseconds
example:
    code: agent/plan-capped
    origin: provider
    disposition: throttled
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: usage_capped
        provider: claude
        scope: all
        limit_ms: 18000000
        reset_at: '2026-11-30T14:00:00+00:00'
---

::block when="err.code == 'agent/plan-capped/5-hour'"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported that the plan's five-hour usage allowance is used up. Wait for the window to reset, or use another provider or plan.
::end-block

::block when="err.code != 'agent/plan-capped/5-hour'"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported that the plan's usage allowance is used up. Wait for the allowance to reset, or use another provider or plan.
::end-block

::block when="err.detail.scope && err.detail.scope != 'all'"
The limit applies to the `{{ err.detail.scope }}` model; another model may still be available.
::end-block

::block when="err.detail.reset_at"
The provider says the allowance resets at {{ err.detail.reset_at }}.
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: `{{ err.detail.provider_message }}`.
::end-block
