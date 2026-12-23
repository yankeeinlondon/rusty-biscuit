---
title: '{{ err.detail.reason == "editor_cancelled" ? "Edit Was Interrupted" : err.detail.reason == "autocomplete_cancelled" ? "File Selection Was Cancelled" : "Session Was Interrupted" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(user_interrupt, editor_cancelled, autocomplete_cancelled, interrupted, provider_interrupted) -> what was interrupted, as a token a lifecycle handler can match
        operation: string -> what was running when the interruption arrived, such as `edit`
        path: string -> the file that was open in the editor
        signal: string -> the signal that interrupted the session, such as `SIGINT`
        exit_code: number(integer) -> the exit code of the provider whose session was interrupted
        provider: string -> the provider whose session was interrupted
        provider_message: string -> the provider's own account of the interruption, quoted
        line_shown: boolean -> the provider's own message was already shown in its output
        certain: boolean -> whether the interruption is proven rather than inferred
example:
    code: session/interrupted
    origin: caller
    disposition: unrecoverable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: user_interrupt
---

::block when="err.detail.reason == 'editor_cancelled'"
The run was cancelled while the editor was open{{ err.detail.path ? " on `" + err.detail.path + "`" : "" }}, so the editor was closed. Whatever it had saved before that is kept; run the edit again to continue.
::end-block

::block when="err.detail.reason == 'autocomplete_cancelled'"
The file picker was closed before a file was chosen, so nothing ran. Run again and choose a file, or name the file on the command line.
::end-block

::block when="err.detail.reason != 'editor_cancelled' && err.detail.reason != 'autocomplete_cancelled'"
{{ err.detail.provider ? "The " + err.detail.provider + " session" : "The run" }} was interrupted{{ err.detail.signal ? " by " + err.detail.signal : err.detail.reason == "user_interrupt" ? " at the user's request" : "" }}{{ err.detail.operation ? " during " + err.detail.operation : "" }} before it finished. Review any partial result, then run again to continue.
::end-block

::block when="is_number(err.detail.exit_code)"
{{ err.detail.provider ? err.detail.provider : "The provider" }} exited with code {{ err.detail.exit_code }}.
::end-block

::block when="err.detail.line_shown"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported the problem in its output above.
::end-block

::block when="err.detail.provider_message && !err.detail.line_shown"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: {{ err.detail.provider_message }}
::end-block
