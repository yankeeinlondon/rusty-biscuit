---
title: Session Context Is Low
severity: warn
detail-usage:
    reason: lifecycle
    model: lifecycle
    session_id: lifecycle
    exit_code: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(context_pressure, provider_context_pressure; required) -> the provider's verdict, as a token a lifecycle handler can match
        provider: string -> the provider that ran
        model: string -> the model that ran
        session_id: string -> the provider session
        exit_code: number(integer) -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
example:
    code: session/context/low
    origin: provider
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: context_pressure
        provider: claude
---

{{ err.detail.provider ? err.detail.provider : "The provider" }} reported that the session has little context left. Have the agent summarize its progress, or start a fresh session, before more work uses up the rest.

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: `{{ err.detail.provider_message }}`.
::end-block
