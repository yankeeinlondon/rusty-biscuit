---
title: Network Request Timed Out
severity: error
detail-usage:
    certain: lifecycle
    reason: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(timeout) -> the limit the request exceeded, as a token a lifecycle handler can match
        url: string -> the URL that was requested
        host: string -> the host that was contacted, when no URL is known
        timeout_ms: number(integer) -> the time limit, in milliseconds
        operation: string -> the request's purpose, such as `post`, `fetch`, or `check`
        construct: string -> the construct that wrote the URL
        attempts: number(integer) -> how many times the request was tried
        provider: string -> the provider that reported the timeout
        provider_message: string -> the provider's own account of the timeout, quoted
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: system/network/slow
    origin: environment
    disposition: transient
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: timeout
        url: https://example.com/guide.md
        timeout_ms: 10000
        operation: check
        certain: true
---

{{ err.detail.operation == "post" ? "A post effect's request" : err.detail.construct ? "The request for the " + err.detail.construct + " URL" : "A request" }}{{ err.detail.url ? " to `" + err.detail.url + "`" : err.detail.host ? " to `" + err.detail.host + "`" : "" }} got no answer {{ is_number(err.detail.timeout_ms) ? "within its time limit of " : "within its time limit" }}{{ err.detail.timeout_ms }}{{ is_number(err.detail.timeout_ms) ? " ms" : "" }}{{ is_number(err.detail.attempts) ? " (attempts: " : "" }}{{ err.detail.attempts }}{{ is_number(err.detail.attempts) ? ")" : "" }}. Try again later, or check the connection and that the service is up.

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: {{ err.detail.provider_message }}
::end-block

::code {{ err.location }}
