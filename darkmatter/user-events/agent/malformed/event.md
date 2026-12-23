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
        exit_code: number(integer) -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
        count: number(integer) -> how many stream errors arrived in a row
        failure: enum(missing_field, invalid_field_type, unknown_event, response_not_supported, unclassified) -> why hook data of reason `adapter` could not be translated
        field: string -> the hook field that is missing or has the wrong type
        expected_type: string -> the type the hook field must have
        event: string -> the hook event involved, as the provider or Claudine names it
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
Claudine could not read or write the provider's hook data in the form the provider uses: {{ err.detail.failure == "missing_field" ? "the required field `" + err.detail.field + "` is absent from the hook's input. Check that the provider's hook is configured to call Claudine, and that Claudine supports this version of the provider" : err.detail.failure == "invalid_field_type" ? "the field `" + err.detail.field + "` is not " + err.detail.expected_type + ". Check that Claudine supports this version of the provider" : err.detail.failure == "unknown_event" ? "`" + err.detail.event + "` is not a hook event Claudine knows. Correct the event name in the hook's configuration" : err.detail.failure == "response_not_supported" ? err.detail.provider + " takes no response to its `" + err.detail.event + "` event. Remove the action that answers it" : "the hook data could not be translated" }}.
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
