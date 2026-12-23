---
title: '{{ err.detail.reason == "editor_non_zero_exit" ? "Editor Exited With an Error" : err.detail.reason == "no_editor_found" || err.detail.reason == "no_matching_editor" ? "No Editor Is Available" : err.detail.editor ? "Program Could Not Start: " + err.detail.editor : "Program Could Not Start" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(no_editor_found, configured_editor_missing, configured_editor_cannot_wait, no_matching_editor, editor_non_zero_exit, editor_launch_failed, editor_io) -> why the program did not run to completion, as a token a lifecycle handler can match
        operation: string -> what the program was started for, such as `edit`
        step: string -> the step of the editor workflow that failed, as a snake_case token
        variable: string -> the environment variable that names the program
        command: string -> the command line that was attempted, or the configured value
        editor: string -> the editor that was chosen
        requested: enum(any, terminal, gui) -> the kind of editor the action asked for
        exit_code: number(integer) -> the status the program exited with
        path: string -> the file the program was opened on
        io_kind: string -> the operating system's error kind, as a snake_case token such as `not_found`
        os_error: string -> the operating system's own message, quoted
        provider: string -> the provider that reported the failure
        provider_message: string -> the provider's own account of the failure, quoted
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: system/program/launch-failed
    origin: environment
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: configured_editor_missing
        operation: edit
        variable: EDITOR
        command: nvmi
        certain: true
---

::block when="err.detail.reason == 'no_editor_found'"
No editor was found. Set `$EDITOR` or `$VISUAL` to an editor that waits for the file to close, or install one such as `nvim`, `vim`, `code`, or `nano`.
::end-block

::block when="err.detail.reason == 'configured_editor_missing'"
`${{ err.detail.variable }}` names `{{ err.detail.command }}`, which was not found. Correct the variable, or unset it to use another editor.
::end-block

::block when="err.detail.reason == 'configured_editor_cannot_wait'"
`${{ err.detail.variable }}` names `{{ err.detail.command }}`, which returns before the file is closed. Set the variable to an editor that waits, or unset it.
::end-block

::block when="err.detail.reason == 'no_matching_editor'"
No {{ err.detail.requested == "gui" ? "GUI editor" : err.detail.requested == "terminal" ? "terminal editor" : "usable editor" }} was found among `$EDITOR`, `$VISUAL`, and the installed editors. {{ err.detail.requested == "gui" ? "Install a GUI editor, or remove `gui: true`." : err.detail.requested == "terminal" ? "Install a terminal editor, or set `gui: true`." : "Install an editor that waits for the file to close." }}
::end-block

::block when="err.detail.reason == 'editor_non_zero_exit'"
The editor{{ err.detail.editor ? " `" + err.detail.editor + "`" : "" }} exited with {{ is_number(err.detail.exit_code) ? "status " : "a failure status" }}{{ err.detail.exit_code }}{{ err.detail.path ? " while editing `" + err.detail.path + "`" : "" }}, so the edit was not accepted. Run the edit again and close the editor normally.
::end-block

::block when="err.detail.reason == 'editor_launch_failed'"
The editor{{ err.detail.editor ? " `" + err.detail.editor + "`" : "" }} could not be started{{ err.detail.command ? " with `" + err.detail.command + "`" : "" }}. Check that it is installed and can be executed.
::end-block

::block when="err.detail.reason == 'editor_io'"
The editor workflow failed{{ err.detail.step ? " at the `" + err.detail.step + "` step" : "" }}, so the edit did not complete. Run it again from an interactive terminal.
::end-block

::block when="!err.detail.reason"
{{ err.detail.command ? "`" + err.detail.command + "`" : "A required program" }} could not be started{{ err.detail.operation ? " for the " + err.detail.operation + " operation" : "" }}. Check that it is installed and can be executed.
::end-block

::block when="err.detail.os_error"
The operating system reported: `{{ err.detail.os_error }}`{{ err.detail.io_kind == "permission_denied" ? " The program file is not executable by this user." : "" }}
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: {{ err.detail.provider_message }}
::end-block

::code {{ err.location }}
