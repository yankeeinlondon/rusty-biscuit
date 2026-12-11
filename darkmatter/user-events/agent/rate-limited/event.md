---
title: Agent Request Throttled
severity: error
detail-usage:
    reason: lifecycle
    model: lifecycle
    session_id: lifecycle
    exit_code: lifecycle
    retry_after_ms: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(rate_limited, rate_limit, rate_limit_error, rate_limit_exceeded, too_many_requests, resource_exhausted, cap_rate_limit, loop_rate_limited; required) -> the provider's throttling verdict, as a token a lifecycle handler can match
        provider: string -> the provider that ran
        model: string -> the model that ran
        session_id: string -> the provider session
        exit_code: number(integer) -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
        status_code: number(integer) -> the HTTP status the provider answered with
        reset_at: string -> when the provider says requests are accepted again
        retry_after_ms: number(integer) -> how long the provider asks the caller to wait, in milliseconds
        iteration: number(integer) -> the 1-based loop pass the throttle stopped
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: agent/rate-limited
    origin: provider
    disposition: throttled
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: rate_limited
        provider: claude
        status_code: 429
        retry_after_ms: 5000
---

{{ err.detail.provider ? err.detail.provider : "The provider" }} is throttling requests for now{{ err.detail.status_code ? " (HTTP " + err.detail.status_code + ")" : "" }}. Retry after the delay it asks for. A short throttle like this does not mean the plan's usage allowance is used up.

::block when="err.detail.iteration"
The loop stopped at pass {{ err.detail.iteration }}.
::end-block

::block when="err.detail.reset_at"
The provider says requests are accepted again at {{ err.detail.reset_at }}.
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: `{{ err.detail.provider_message }}`.
::end-block
