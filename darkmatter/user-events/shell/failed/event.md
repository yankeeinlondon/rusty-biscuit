---
title: '{{ err.detail.reason == "command_not_found" ? "Shell Command Not Found" : err.detail.reason == "spawn_failed" ? "Shell Command Could Not Start" : "Shell Command Failed" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(execution_failed, command_not_found, spawn_failed, wait_failed, isolation_failed, resolution_failed, approval_closed; required) -> how the command failed, as a token a lifecycle handler can match
        command: string -> the command as authored, never with filled values
        exit_code: number(integer) -> the status the command exited with
        stderr: string -> what the command wrote to stderr, quoted
        os_error: string -> the operating system's own message for a command that could not start or be waited for, quoted
        property: string -> the frontmatter key or lifecycle action that holds the command
        via: enum(body, frontmatter, condition) -> where the command was written, such as `frontmatter`
        provider: string -> the provider whose tool ran the command
        provider_message: string -> the provider's own account of the failure, quoted
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: shell/failed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: execution_failed
        command: git describe --tags
        exit_code: 128
        stderr: 'fatal: No names found, cannot describe anything.'
        certain: true
---

::block when="err.detail.reason == 'execution_failed'"
The shell command{{ err.detail.command ? " `" + err.detail.command + "`" : "" }} ran and exited with {{ is_number(err.detail.exit_code) ? "status " : "a failure status" }}{{ err.detail.exit_code }}.
::end-block

::block when="err.detail.reason == 'command_not_found'"
The shell command{{ err.detail.command ? " `" + err.detail.command + "`" : "" }} names a program that was not found, so nothing ran. Install the program, or correct the command.
::end-block

::block when="err.detail.reason == 'spawn_failed'"
The shell command{{ err.detail.command ? " `" + err.detail.command + "`" : "" }} could not be started{{ err.detail.os_error ? ". The operating system reported: `" + err.detail.os_error + "`" : "" }}. Check that its program exists and can be executed.
::end-block

::block when="err.detail.reason == 'wait_failed'"
The shell command{{ err.detail.command ? " `" + err.detail.command + "`" : "" }} started, but waiting for it to finish failed{{ err.detail.os_error ? ". The operating system reported: `" + err.detail.os_error + "`" : "" }}, so its result is not known.
::end-block

::block when="err.detail.reason == 'isolation_failed'"
The shell command{{ err.detail.command ? " `" + err.detail.command + "`" : "" }} could not be given a process group of its own{{ err.detail.os_error ? ". The operating system reported: `" + err.detail.os_error + "`" : "" }}, so it was not run.
::end-block

::block when="err.detail.reason == 'resolution_failed'"
The shell command{{ err.detail.command ? " `" + err.detail.command + "`" : "" }} could not be prepared to run, because it is not the command that was approved before the run or a value it reads could not be filled in. Nothing ran.
::end-block

::block when="err.detail.reason == 'approval_closed'"
The shell command{{ err.detail.command ? " `" + err.detail.command + "`" : "" }} first appeared after sequence approval closed, so no approval covers it and it did not run. Shell commands are approved once, before the first task; write the command where it can be read before the run.
::end-block

::block when="err.detail.stderr"
The command wrote to stderr: {{ err.detail.stderr }}
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: {{ err.detail.provider_message }}
::end-block

::block when="err.detail.property"
The command is {{ err.detail.via == "frontmatter" ? "written in the frontmatter key" : "the value of" }} `{{ err.detail.property }}`.
::end-block

::block when="err.detail.reason == 'execution_failed'"
Run the command yourself to see why it fails, then correct it or the values it reads.
::end-block

::code {{ err.location }}
