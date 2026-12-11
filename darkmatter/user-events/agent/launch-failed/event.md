---
title: Agent Could Not Start
severity: error
detail-usage:
    model: lifecycle
    session_id: lifecycle
    exit_code: lifecycle
    activation: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(launch_failed, provider_launch_failed, provider_overlay_failed, sequence_task_prompt_launch; required) -> what failed to start the agent, as a token a lifecycle handler can match
        provider: string -> the provider that ran
        model: string -> the model that ran
        session_id: string -> the provider session
        exit_code: number(integer) -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
        operation: string -> what Claudine was doing to the provider overlay when it failed
        activation: enum(repo_resources, repo_prompt, mcp) -> why the provider overlay was being built
        os_error: string -> the operating system's own error, quoted
        task: string -> the sequence task whose prompt could not be launched
        target: string -> the prompt document that task names
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: agent/launch-failed
    origin: environment
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: provider_overlay_failed
        provider: codex
        operation: write-config
        os_error: 'Permission denied (os error 13)'
---

::block when="err.detail.reason == 'provider_overlay_failed'"
Claudine could not prepare the settings overlay {{ err.detail.provider ? err.detail.provider : "the provider" }} runs with{{ err.detail.operation ? " (" + err.detail.operation + ")" : "" }}, so the agent was not started.
::end-block

::block when="err.detail.reason == 'sequence_task_prompt_launch'"
The prompt `{{ err.detail.target }}` in {{ err.detail.task }} could not be launched, so no agent ran for it.
::end-block

::block when="err.detail.reason == 'launch_failed' || err.detail.reason == 'provider_launch_failed'"
{{ err.detail.provider ? err.detail.provider : "The agent" }} could not be started.
::end-block

::block when="err.detail.os_error"
The operating system reported: `{{ err.detail.os_error }}`.
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: `{{ err.detail.provider_message }}`.
::end-block

Check that the provider's executable runs, that its files can be read and written, and that the launch arguments are valid.
