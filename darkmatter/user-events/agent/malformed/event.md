---
title: Invalid Agent Response
severity: error
detail-usage:
    model: lifecycle
    session_id: lifecycle
    exit_code: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(repeated_stream_error, provider_stream_error, adapter; required) -> what could not be understood, as a token a lifecycle handler can match
        provider: string -> the provider that ran
        model: string -> the model that ran
        session_id: string -> the provider session
        exit_code: number -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
        count: number -> how many stream errors arrived in a row
example:
    code: agent/malformed
    origin: provider
    disposition: transient
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: repeated_stream_error
        provider: gemini
        count: 4
---

::block when="err.detail.reason == 'adapter'"
Claudine could not read or write the provider's hook data in the form the provider uses.
::end-block

::block when="err.detail.reason != 'adapter'"
{{ err.detail.provider ? err.detail.provider : "The provider" }} kept returning stream errors, so its response could not be understood.
::end-block

::block when="err.detail.count"
The stream failed {{ err.detail.count }} times in a row.
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: `{{ err.detail.provider_message }}`.
::end-block

Retry. If the response stays invalid, check the provider's version and report the response to the provider.
