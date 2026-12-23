---
title: '{{ err.detail.reason == "edited_file_empty" ? "Edited File Is Empty" : "Agent Output Is Empty" }}'
severity: error
detail-usage:
    certain: lifecycle
    model: lifecycle
    session_id: lifecycle
    exit_code: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(output_empty, body_empty, edited_file_empty; required) -> what was left empty, as a token a lifecycle handler can match
        provider: string -> the provider that ran
        model: string -> the model that ran
        session_id: string -> the provider session
        exit_code: number(integer) -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
        certain: boolean -> whether the problem is proven rather than inferred
example:
    code: output/empty
    origin: provider
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    location: {file: notes/plan.md}
    detail:
        reason: body_empty
---

::block when="err.detail.reason == 'output_empty'"
The agent finished, but its output is empty. Ask it again for the required content before accepting the result.
::end-block

::block when="err.detail.reason == 'body_empty'"
The agent left the body of `{{ err.location.file }}` empty, so nothing was saved and the document keeps its earlier content. Ask the agent to write the body, or check that the prompt asks for it.
::end-block

::block when="err.detail.reason == 'edited_file_empty'"
`{{ err.location.file }}` is empty after editing, so there is nothing to save. Edit it again and write its content.
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: `{{ err.detail.provider_message }}`.
::end-block
