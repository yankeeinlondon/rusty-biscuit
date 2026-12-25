---
title: Network Request Failed
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(request_failed, body_read_failed, client_build, provider_overloaded, retries_exhausted, capacity_limit, api_failure) -> which step of the request failed, as a token a lifecycle handler can match
        url: string -> the URL that was requested
        host: string -> the host that was contacted, when no URL is known
        operation: string -> the request's purpose, such as `post`, `fetch`, or `check`
        construct: string -> the construct that wrote the URL
        status_code: number(integer) -> the HTTP status, when a response arrived
        attempts: number(integer) -> how many times the request was tried
        exit_code: number(integer) -> the exit code of the provider whose request failed
        provider: string -> the provider that reported the failure
        provider_message: string -> the provider's own account of the failure, quoted
        line_shown: boolean -> the provider's own message was already shown in its output
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: system/network/failed
    origin: environment
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: body_read_failed
        url: https://example.com/guide.md
        operation: fetch
        certain: true
---

::block when="err.detail.reason == 'body_read_failed'"
{{ err.detail.operation == "post" ? "A post effect's request" : "A request" }}{{ err.detail.url ? " to `" + err.detail.url + "`" : err.detail.host ? " to `" + err.detail.host + "`" : "" }} was answered, but the response ended before its body was read. Try again; if it keeps failing, check the service.
::end-block

::block when="err.detail.reason == 'client_build'"
No request could be sent{{ err.detail.url ? " to `" + err.detail.url + "`" : "" }}: the HTTP client could not be set up on this machine. Check the system's TLS and proxy settings.
::end-block

::block when="err.detail.reason == 'provider_overloaded' || err.detail.reason == 'retries_exhausted' || err.detail.reason == 'capacity_limit' || err.detail.reason == 'api_failure'"
{{ err.detail.provider ? err.detail.provider + "'s service" : "The provider's service" }} {{ err.detail.reason == "retries_exhausted" ? "kept failing until the retries ran out" : err.detail.reason == "api_failure" ? "failed to answer the request" : "is at capacity and did not answer the request" }}{{ is_number(err.detail.attempts) ? " (attempts: " : "" }}{{ err.detail.attempts }}{{ is_number(err.detail.attempts) ? ")" : "" }}. Try again later.
::end-block

::block when="err.detail.reason != 'body_read_failed' && err.detail.reason != 'client_build' && err.detail.reason != 'provider_overloaded' && err.detail.reason != 'retries_exhausted' && err.detail.reason != 'capacity_limit' && err.detail.reason != 'api_failure'"
{{ err.detail.operation == "post" ? "A post effect's request" : err.detail.construct ? "The request for the " + err.detail.construct + " URL" : "A request" }}{{ err.detail.url ? " to `" + err.detail.url + "`" : err.detail.host ? " to `" + err.detail.host + "`" : "" }} failed before a complete response arrived{{ is_number(err.detail.status_code) ? " (HTTP status " : "" }}{{ err.detail.status_code }}{{ is_number(err.detail.status_code) ? ")" : "" }}{{ is_number(err.detail.attempts) ? " (attempts: " : "" }}{{ err.detail.attempts }}{{ is_number(err.detail.attempts) ? ")" : "" }}. It was neither a timeout nor a refused connection; check the URL, then try again.
::end-block

::block when="is_number(err.detail.exit_code)"
{{ err.detail.provider ? err.detail.provider : "The provider" }} exited with code {{ err.detail.exit_code }}.
::end-block

::block when="err.detail.line_shown"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported the problem in its output above.
::end-block

::block when="err.detail.provider_message && !err.detail.line_shown"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: {{ err.detail.provider_message }}
::end-block

::code {{ err.location }}
