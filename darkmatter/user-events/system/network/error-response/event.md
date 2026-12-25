---
title: '{{ err.detail.reason == "redirect_blocked" ? "Network Redirect Was Not Followed" : err.detail.reason == "invalid_header" ? "Network Response Header Is Invalid" : "Network Request Was Refused" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(http_status, redirect_blocked, invalid_header, provider_overloaded, retries_exhausted) -> what the response or request was refused for, as a token a lifecycle handler can match
        url: string -> the URL that was requested
        host: string -> the host that answered, when no URL is known
        status_code: number(integer) -> the HTTP status the service returned
        redirect_location: string -> where the service redirected the request
        header: string -> the response header whose value could not be read
        operation: string -> the request's purpose, such as `post`, `fetch`, or `check`
        construct: string -> the construct that wrote the URL
        attempts: number(integer) -> how many times the request was tried
        provider: string -> the provider that reported the response
        provider_message: string -> the provider's own account of the response, quoted
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: system/network/error-response
    origin: environment
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: http_status
        url: https://example.com/hook
        status_code: 503
        operation: post
        certain: true
---

::block when="err.detail.reason == 'provider_overloaded' || err.detail.reason == 'retries_exhausted'"
{{ err.detail.provider ? err.detail.provider + "'s service" : "The provider's service" }} {{ err.detail.reason == "retries_exhausted" ? "kept refusing the request until the retries ran out" : "is overloaded and refused the request" }}{{ is_number(err.detail.status_code) ? " (HTTP status " : "" }}{{ err.detail.status_code }}{{ is_number(err.detail.status_code) ? ")" : "" }}{{ is_number(err.detail.attempts) ? " (attempts: " : "" }}{{ err.detail.attempts }}{{ is_number(err.detail.attempts) ? ")" : "" }}. Try again later.
::end-block

::block when="err.detail.reason != 'redirect_blocked' && err.detail.reason != 'invalid_header' && err.detail.reason != 'provider_overloaded' && err.detail.reason != 'retries_exhausted'"
{{ err.detail.operation == "post" ? "A post effect's request" : err.detail.construct ? "The request for the " + err.detail.construct + " URL" : "A request" }}{{ err.detail.url ? " to `" + err.detail.url + "`" : err.detail.host ? " to `" + err.detail.host + "`" : "" }} was answered with {{ is_number(err.detail.status_code) ? "HTTP status " : "an unsuccessful HTTP status" }}{{ err.detail.status_code }}{{ is_number(err.detail.attempts) ? " (attempts: " : "" }}{{ err.detail.attempts }}{{ is_number(err.detail.attempts) ? ")" : "" }}. Check that the URL is right and that the service accepts the request.
::end-block

::block when="err.detail.reason == 'redirect_blocked'"
The service at {{ err.detail.url ? "`" + err.detail.url + "`" : err.detail.host ? "`" + err.detail.host + "`" : "the requested URL" }} answered with a redirect{{ is_number(err.detail.status_code) ? " (HTTP status " : "" }}{{ err.detail.status_code }}{{ is_number(err.detail.status_code) ? ")" : "" }}{{ err.detail.redirect_location ? " to `" + err.detail.redirect_location + "`" : "" }}, and redirects are never followed. Request the final URL directly.
::end-block

::block when="err.detail.reason == 'invalid_header'"
The service{{ err.detail.url ? " at `" + err.detail.url + "`" : "" }} answered with a header{{ err.detail.header ? " (`" + err.detail.header + "`)" : "" }} whose value cannot be read, so its response was not used. Check the service, or request another URL.
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: {{ err.detail.provider_message }}
::end-block

::code {{ err.location }}
