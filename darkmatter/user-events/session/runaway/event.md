---
title: Session Stopped by a Runaway Guard
severity: error
detail-usage:
    reason: lifecycle
    model: lifecycle
    session_id: lifecycle
    exit_code: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(exit_expression, runaway_repetition, runaway_volume, runaway_exit_expression, sequence_task_shell_runaway; required) -> which guard stopped the output, as a token a lifecycle handler can match
        provider: string -> the provider that ran
        model: string -> the model that ran
        session_id: string -> the provider session
        exit_code: number(integer) -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
        pattern: string -> the exit pattern the output matched
        scope: string -> the part of the output the pattern was matched against
        cycle_len: number(integer) -> the length of the repeating cycle, in lines
        repeats: number(integer) -> how many times the cycle repeated
        lines: number(integer) -> how many lines of output were produced
        bytes: number(integer) -> how many bytes of output were produced
        task: string -> the sequence task whose command was stopped
        command: string -> the command that produced the output
        trip: enum(lines, bytes) -> which capture limit the command passed
        observed: number(integer) -> how much output the command had produced
        limit: number(integer) -> the capture limit it passed
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: session/runaway/repeating
    origin: provider
    disposition: unrecoverable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: runaway_repetition
        provider: codex
        cycle_len: 2
        repeats: 30
---

::block when="err.code == 'session/runaway/exit-pattern'"
The session was stopped because its output matched the exit pattern `{{ err.detail.pattern }}`{{ err.detail.scope ? " in the " + err.detail.scope : "" }}. If the match is not a real stop condition, narrow the pattern.
::end-block

::block when="err.code == 'session/runaway/repeating'"
The session was stopped because the agent kept repeating the same output{{ err.detail.repeats ? ": a cycle of length " + err.detail.cycle_len + " repeated " + err.detail.repeats + " times" : "" }}. Start again with a prompt that gives the agent a way forward.
::end-block

::block when="err.code == 'session/runaway/too-much-output'"
The session was stopped because the agent produced more output than the volume guard allows{{ err.detail.lines ? ": " + err.detail.lines + " lines, " + err.detail.bytes + " bytes" : "" }}. Ask for less output, or raise the guard's limit.
::end-block

::block when="err.code == 'session/runaway' && err.detail.command"
The command `{{ err.detail.command }}` in {{ err.detail.task }} was stopped because it produced more output than a task may capture: {{ err.detail.observed }} {{ err.detail.trip }}, over the limit of {{ err.detail.limit }}. Send its output to a file, or make the command quieter.
::end-block

::block when="err.code == 'session/runaway' && !err.detail.command"
A guard stopped the session because its output passed the bounds the guard accepts. Check the output and the guard's settings before running again.
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: `{{ err.detail.provider_message }}`.
::end-block
