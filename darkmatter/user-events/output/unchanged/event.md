---
title: Agent Output Is Unchanged
severity: error
detail-usage:
    certain: lifecycle
    model: lifecycle
    session_id: lifecycle
    exit_code: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(output_unchanged, body_unchanged; required) -> what did not change, as a token a lifecycle handler can match
        provider: string -> the provider that ran
        model: string -> the model that ran
        session_id: string -> the provider session
        exit_code: number(integer) -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
        certain: boolean -> whether the problem is proven rather than inferred
example:
    code: output/unchanged
    origin: provider
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    location: {file: notes/plan.md}
    detail:
        reason: body_unchanged
---

::block when="err.detail.reason == 'output_unchanged'"
The agent finished without changing its output where the task required a change. Check the task and ask the agent again before accepting the result.
::end-block

::block when="err.detail.reason == 'body_unchanged'"
The agent did not change the body of `{{ err.location.file }}`: it is the same as before the run, so nothing was saved. Ask the agent to update the body, or check that the prompt asks for a change.
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: `{{ err.detail.provider_message }}`.
::end-block
