---
title: Shell Command Timed Out
severity: error
detail-usage:
    certain: lifecycle
    reason: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(timeout; required) -> the limit the command exceeded, as a token a lifecycle handler can match
        command: string -> the command as authored, never with filled values
        timeout_ms: number(integer) -> the time limit, in milliseconds
        recovery: enum(empty_string) -> what the run used in place of the output when the timeout was tolerated
        property: string -> the frontmatter key or lifecycle action that holds the command
        via: enum(body, frontmatter, condition) -> where the command was written, such as `frontmatter`
        provider: string -> the provider whose tool ran the command
        provider_message: string -> the provider's own account of the timeout, quoted
        certain: boolean -> whether the timeout is proven rather than inferred
example:
    code: shell/timed-out
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: timeout
        command: npm test
        timeout_ms: 30000
        certain: true
---

The shell command{{ err.detail.command ? " `" + err.detail.command + "`" : "" }} was still running {{ is_number(err.detail.timeout_ms) ? "after its time limit of " : "when its time limit ran out" }}{{ err.detail.timeout_ms }}{{ is_number(err.detail.timeout_ms) ? " ms" : "" }}, so it was stopped and its output was not used.

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: {{ err.detail.provider_message }}
::end-block

::block when="err.detail.property"
The command is {{ err.detail.via == "frontmatter" ? "written in the frontmatter key" : "the value of" }} `{{ err.detail.property }}`.
::end-block

::block when="err.detail.recovery == 'empty_string'"
Its value was replaced with an empty string and the run continued. To let the command finish, raise its time limit: a `::timeout:<seconds>` suffix on a `::shell` line or `$(…)` value, `timeout=<seconds>` on a `::shell-block`, or the request's shell timeout.
::end-block

::block when="!err.detail.recovery"
Make the command finish sooner, or raise its time limit.
::end-block

::code {{ err.location }}
