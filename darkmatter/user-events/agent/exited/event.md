---
title: Agent Exited Unsuccessfully
severity: error
detail-usage:
    reason: lifecycle
    model: lifecycle
    session_id: lifecycle
    exit_reason: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(agent_failure, provider_exited, sequence_task_prompt_failed, loop_iteration_failed; required) -> what reported the exit, as a token a lifecycle handler can match
        provider: string -> the provider that ran
        model: string -> the model that ran
        session_id: string -> the provider session
        exit_code: number(integer) -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
        line_shown: boolean -> the provider's own message was already shown in its output
        task: string -> the sequence task whose prompt ran
        target: string -> the prompt document that task ran
        iteration: number(integer) -> the 1-based loop pass that failed
        exit_reason: string -> the run's own label for the failure, when it is not one Claudine classifies
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: agent/exited
    origin: provider
    disposition: transient
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: agent_failure
        provider: codex
        exit_code: 1
        provider_message: 'stream disconnected before completion'
---

::block when="err.detail.task"
The prompt `{{ err.detail.target }}` in {{ err.detail.task }} ran, but the agent exited unsuccessfully.
::end-block

::block when="err.detail.iteration"
Loop pass {{ err.detail.iteration }} ended because the agent exited unsuccessfully.
::end-block

::block when="!err.detail.task && !err.detail.iteration"
{{ err.detail.provider ? err.detail.provider : "The agent" }} exited unsuccessfully before finishing its work.
::end-block

::block when="err.detail.exit_code"
Its exit code was {{ err.detail.exit_code }}.
::end-block

::block when="err.detail.line_shown"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported the problem in its output above.
::end-block

::block when="err.detail.provider_message && !err.detail.line_shown"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: `{{ err.detail.provider_message }}`.
::end-block

Correct what the provider reported, then run again.
