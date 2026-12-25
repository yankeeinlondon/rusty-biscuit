---
title: Session Timed Out
severity: error
detail-usage:
    reason: lifecycle
    model: lifecycle
    session_id: lifecycle
    exit_code: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(timeout, step_timeout, step_silence, stalled_generation, session_time_limit_reached, timeout_step_silence, timeout_wall_clock; required) -> which limit the session passed, as a token a lifecycle handler can match
        provider: string -> the provider that ran
        model: string -> the model that ran
        session_id: string -> the provider session
        exit_code: number(integer) -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
        line_shown: boolean -> the provider's own message was already shown in its output
        limit_ms: number(integer) -> the session's time limit, in milliseconds
example:
    code: session/timed-out/silence
    origin: provider
    disposition: transient
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: step_timeout
        provider: gemini
---

::block when="err.code == 'session/timed-out/silence'"
The session was stopped because {{ err.detail.provider ? err.detail.provider : "the provider" }} went silent for longer than the step timeout allows. Run again, or raise the limit with `--step-timeout` if the work needs longer pauses.
::end-block

::block when="err.code == 'session/timed-out/wall-clock'"
The session was stopped because it ran longer than its time limit{{ err.detail.limit_ms ? " of " + err.detail.limit_ms + " ms" : "" }}. Run again, or raise the limit with `--timeout` if the work needs longer.
::end-block

::block when="err.code == 'session/timed-out'"
The session was stopped because it passed a time limit. Check what the provider was doing and the limit that applies before running again.
::end-block

::block when="err.detail.line_shown"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported the problem in its output above.
::end-block

::block when="err.detail.provider_message && !err.detail.line_shown"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: `{{ err.detail.provider_message }}`.
::end-block
