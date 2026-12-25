---
title: Session Did Not Finish
severity: error
detail-usage:
    model: lifecycle
    session_id: lifecycle
    exit_code: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(turn_limit_reached, session_tainted, human_input_requested, incomplete_subagents, provider_incomplete_subagents; required) -> why the session stopped short, as a token a lifecycle handler can match
        provider: string -> the provider that ran
        model: string -> the model that ran
        session_id: string -> the provider session
        exit_code: number(integer) -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
        taint: enum(error_result, error_frame) -> how the provider contradicted itself when it gave no message for the error
        limit: number(integer) -> the turn limit the session reached
        prompt: string -> the question the provider asked a person, quoted
        incomplete_count: number(integer) -> how many subagents had not finished
example:
    code: session/incomplete
    origin: provider
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: turn_limit_reached
        provider: claude
        limit: 20
---

::block when="err.detail.reason == 'turn_limit_reached'"
{{ err.detail.provider ? err.detail.provider : "The provider" }} stopped at its turn limit{{ err.detail.limit ? " of " + err.detail.limit + " turns" : "" }} before the work was done. Resume the session to continue, or raise the limit and run again.
::end-block

::block when="err.detail.reason == 'session_tainted'"
The session ended cleanly, but an error earlier in it means its result cannot be trusted. Review what it produced, then run again.
::end-block

::block when="err.detail.taint == 'error_result'"
Its final result reports both success and an error, and gives no message for the error.
::end-block

::block when="err.detail.taint == 'error_frame'"
It sent an error with no message, then reported that it finished.
::end-block

::block when="err.detail.reason == 'human_input_requested'"
{{ err.detail.provider ? err.detail.provider : "The provider" }} stopped to ask a person a question, and this run had no one to answer. Answer it in an interactive session, or give the agent what it needs up front.
::end-block

::block when="err.detail.prompt"
It asked: `{{ err.detail.prompt }}`
::end-block

::block when="err.detail.reason == 'incomplete_subagents' || err.detail.reason == 'provider_incomplete_subagents'"
The session ended while {{ err.detail.incomplete_count ? err.detail.incomplete_count + " of its subagents were" : "some of its subagents were" }} still working, so their results are missing. Review the partial work, then resume or run again.
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: `{{ err.detail.provider_message }}`.
::end-block
