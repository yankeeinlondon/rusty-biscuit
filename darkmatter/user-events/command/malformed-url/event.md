---
title: '{{ err.detail.reason == "unsupported_scheme" ? "Unsupported URL Scheme: " + err.detail.scheme : "Malformed URL" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(invalid_url, unsupported_scheme; required) -> why the URL was refused, as a token a lifecycle handler can match
        scheme: string -> the URL scheme the request does not support
        url: string -> the URL as given
        operation: enum(post) -> the effect that used the URL
        parser_message: string -> the URL parser's own message, quoted
        certain: boolean -> whether the problem is proven rather than inferred
example:
    code: command/malformed-url
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: unsupported_scheme
        scheme: ftp
        url: ftp://example.com/hook
        operation: post
        certain: true
---

::block when="err.detail.reason == 'invalid_url'"
{{ err.detail.operation == "post" ? "The URL of a post effect" : "A URL" }} cannot be read. The URL parser reported: `{{ err.detail.parser_message }}`. Write a complete URL such as `https://example.com/hook`.
::end-block

::block when="err.detail.reason == 'unsupported_scheme'"
{{ err.detail.operation == "post" ? "A post effect" : "This request" }} cannot send to `{{ err.detail.url }}`: only `http` and `https` URLs are supported, not `{{ err.detail.scheme }}`. Use an HTTP or HTTPS URL.
::end-block

::code {{ err.location }}
