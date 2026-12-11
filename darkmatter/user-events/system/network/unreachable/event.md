---
title: Network Service Is Unreachable
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(connect_failed, remote_unreachable) -> how the connection failed, as a token a lifecycle handler can match
        url: string -> the URL that was requested
        host: string -> the host that could not be reached, when no URL is known
        operation: string -> the request's purpose, such as `post`, `fetch`, or `check`
        construct: string -> the construct that wrote the URL
        via: enum(with, setter, directive_set, lifecycle_set, lifecycle_action, parent, state, default, data, caller, schema-default, frontmatter, body, condition, composition, environment, config) -> where the URL came from
        attempts: number(integer) -> how many times the connection was tried
        provider: string -> the provider that reported the failure
        provider_message: string -> the provider's own account of the failure, quoted
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: system/network/unreachable
    origin: environment
    disposition: transient
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: connect_failed
        url: https://example.invalid/guide.md
        operation: check
        certain: true
---

{{ err.detail.operation == "post" ? "A post effect" : err.detail.construct ? "The request for the " + err.detail.construct + " URL" : "A request" }} could not connect to {{ err.detail.url ? "`" + err.detail.url + "`" : err.detail.host ? "`" + err.detail.host + "`" : "the service" }}{{ is_number(err.detail.attempts) ? " (attempts: " : "" }}{{ err.detail.attempts }}{{ is_number(err.detail.attempts) ? ")" : "" }}{{ err.detail.reason == "remote_unreachable" ? ", so the link could not be checked" : "" }}. Check the address and the network connection, then try again.

::block when="err.detail.via"
The URL comes from {{ err.detail.via }}.
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: {{ err.detail.provider_message }}
::end-block

::code {{ err.location }}
