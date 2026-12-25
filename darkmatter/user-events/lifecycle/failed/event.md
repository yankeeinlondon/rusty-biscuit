---
title: '{{ err.detail.reason == "authored_error" || err.detail.reason == "loop_gate_failed" ? "Lifecycle Error Raised" : err.detail.property ? "Lifecycle Action Failed: " + err.detail.property : err.detail.action ? "Lifecycle Action Failed: " + err.detail.action : "Lifecycle Action Failed" }}'
severity: error
detail-usage:
    certain: lifecycle
    failure: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(authored_error, action_failed, prep_failed, edit_failed, proxy_bootstrap_failed, initialize_failed, loop_gate_failed, requeue_failed; required) -> which lifecycle step failed, as a token a lifecycle handler can match
        property: string -> the authored path of the failing action
        action: string -> the failing action verb
        target: string -> the document or file the action worked on
        edit_failure: enum(occupied, not_regular_file, url_refused, no_local_target, structured_output, parallel_group_member, stdin_reserved, stdin_not_terminal, stdout_not_terminal, stderr_not_terminal, not_foreground, no_display_session, surface_busy) -> why `edit` refused before opening an editor, when no classified cause says so
        editor: string -> the editor the refusal concerns
        event: string -> the lifecycle event whose stack raised the authored `error`, as the host names it
        iteration: number(integer) -> the 1-based loop pass the gate followed
        authored_message: string -> the text the document's own `error` action gave, quoted
        action_failure: enum(not_side_effect, command_not_approved, command_unresolved, interrupted, cancelled_before_edit, cancelled_during_edit, no_local_target, recursive_unmatched, blank_path, path_type, missing_argument, unknown_effect, no_recovery, output_write, output_open, file_reference, reserved_key, declaration_key, child_failed, cleanup_failed, operating_system) -> why the action failed, when no classified cause says so
        command: string -> the command the action would have run, as authored
        reference: string -> the file reference the action could not use, as authored
        actual_type: string -> the type of the value given where a path was needed
        failure: enum(invalid-reference, missing-context, no-match, io, unsupported-remote) -> for a refused file reference, the resolver's failure class
        reference_failure: enum(invalid_syntax, unsupported_scheme, foreign_absolute_path, missing_environment_variable, current_directory, git, bare_repository, vault_not_configured, unsupported_user_home, missing_home_context, outside_repository, repository_escape, boundary_escape, repository_root_not_containing_source, cwd_outside_base_dir, resolution_unavailable, relative_context_directory, base_dir_not_repository_root, relative_tree_escape, relative_path, io, remote_not_local, invalid_url) -> for a refused file reference, the rule it breaks
        variable: string -> the environment variable a file reference reads that is not set
        scheme: string -> the URL scheme a file reference uses that is not supported
        name: string -> the side effect the action named, or the property `set` may not write
        declaration: string -> the host declaration a `set` property would replace
        os_error: string -> the operating system's or the viewer's words, quoted
        exit_code: number(integer) -> the non-zero status a `prep` target ended with, when it raised no error
        stage: enum(bootstrap_read, stabilized_reread) -> for a `proxy` target that could not be prepared, the read that produced no lifecycle events
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: lifecycle/failed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: authored_error
        action: error
        event: start
        authored_message: the release notes are missing
        certain: true
---

::block when="err.detail.reason == 'authored_error' && err.detail.authored_message"
The document's {{ err.detail.event ? err.detail.event + " event" : "lifecycle" }} raised an `error`: {{ err.detail.authored_message }}
::end-block

::block when="err.detail.reason == 'authored_error' && !err.detail.authored_message"
The document's {{ err.detail.event ? err.detail.event + " event" : "lifecycle" }} raised an `error`, which fails the run.
::end-block

::block when="err.detail.reason == 'action_failed' && !err.detail.action_failure"
The `{{ err.detail.action }}` lifecycle action could not complete. Check what the action needs, then run the document again.
::end-block

::block when="err.detail.action_failure == 'command_not_approved'"
The `{{ err.detail.action }}` action runs `{{ err.detail.command }}`, which the pre-flight check approved neither as written nor by its shape, so it did not run. Approve the command, or add a rule that covers it.
::end-block

::block when="err.detail.action_failure == 'command_unresolved'"
The `{{ err.detail.action }}` action runs a command that the pre-flight check never resolved or approved, so it did not run. Write the command so that it can be resolved before the run starts.
::end-block

::block when="err.detail.action_failure == 'interrupted'"
The run was interrupted{{ err.detail.action == "interrupt" ? "" : " while the `" + err.detail.action + "` action ran" }}.
::end-block

::block when="err.detail.action_failure == 'cancelled_before_edit' || err.detail.action_failure == 'cancelled_during_edit'"
The run was cancelled{{ err.detail.action_failure == "cancelled_before_edit" ? ", so `edit` did not open an editor" : " while an `edit` was open" }}.
::end-block

::block when="err.detail.action_failure == 'no_local_target'"
The `{{ err.detail.action }}` action cannot change `{{ err.detail.reference }}`: the reference names no local file. Name a local file.
::end-block

::block when="err.detail.action_failure == 'recursive_unmatched'"
The `{{ err.detail.action }}` action cannot change `{{ err.detail.reference }}`: the recursive reference matched no file, and a search folder is never a new filename. Name the file's own path.
::end-block

::block when="err.detail.action_failure == 'blank_path' || err.detail.action_failure == 'path_type'"
The `{{ err.detail.action }}` action needs the path of a file{{ err.detail.action_failure == "path_type" ? ", and was given a value of type `" + err.detail.actual_type + "`" : ", and the path it was given is blank" }}. Give it a file path as text.
::end-block

::block when="err.detail.action_failure == 'missing_argument'"
The `{{ err.detail.action }}` action is missing a required argument. Give every argument the action needs.
::end-block

::block when="err.detail.action_failure == 'unknown_effect'"
`{{ err.detail.name }}` is not a side effect this program runs. Check the name.
::end-block

::block when="err.detail.action_failure == 'not_side_effect'"
The `{{ err.detail.action }}` step was given an action that is not a side effect. This is a defect in the program, not in the document; please report it.
::end-block

::block when="err.detail.action_failure == 'no_recovery'"
This program runs no recovery action, so the failure stands.
::end-block

::block when="err.detail.action_failure == 'operating_system'"
The `{{ err.detail.action }}` lifecycle action could not complete. The operating system reported: `{{ err.detail.os_error }}`.
::end-block

::block when="err.detail.action_failure == 'output_write'"
The composed document could not be written to standard output. The operating system reported: `{{ err.detail.os_error }}`.
::end-block

::block when="err.detail.action_failure == 'output_open'"
The composed document could not be opened for viewing{{ err.detail.os_error ? ". The viewer reported: `" + err.detail.os_error + "`" : "" }}. Check that a viewer is available, or run without `--show`.
::end-block

::block when="err.detail.action_failure == 'file_reference'"
The `{{ err.detail.action }}` action cannot use the file reference `{{ err.detail.reference }}`.
::end-block

::block when="err.detail.reference_failure == 'repository_escape' || err.detail.reference_failure == 'boundary_escape' || err.detail.reference_failure == 'relative_tree_escape' || err.detail.reference_failure == 'relative_path' || err.detail.reference_failure == 'outside_repository'"
The reference leaves the file tree the run may reach. Name a file inside the repository or the document's folder.
::end-block

::block when="err.detail.reference_failure == 'unsupported_scheme'"
The `{{ err.detail.scheme }}` scheme is not a supported reference scheme. Use a local path.
::end-block

::block when="err.detail.reference_failure == 'missing_environment_variable'"
The reference reads the environment variable `{{ err.detail.variable }}`, which is not set. Set the variable, or write the path out.
::end-block

::block when="err.detail.reference_failure == 'foreign_absolute_path'"
The reference is an absolute path of another operating system, which this host cannot locate. Write it relative to the document or to the repository.
::end-block

::block when="err.detail.reference_failure == 'unsupported_user_home'"
The reference names another user's home folder, which is not supported. Write the path out.
::end-block

::block when="err.detail.reference_failure == 'invalid_syntax' || err.detail.reference_failure == 'invalid_url'"
Its syntax is not a file reference. Write a relative path such as `./notes.md`, or a repository path such as `/docs/notes.md`.
::end-block

::block when="err.detail.reference_failure == 'remote_not_local'"
The reference names a remote file, and the action changes only local files. Name a local file.
::end-block

::block when="err.detail.reference_failure == 'io'"
The operating system reported `{{ err.detail.os_error }}` while locating the file.
::end-block

::block when="err.detail.reference_failure == 'current_directory' || err.detail.reference_failure == 'git' || err.detail.reference_failure == 'bare_repository' || err.detail.reference_failure == 'vault_not_configured' || err.detail.reference_failure == 'missing_home_context' || err.detail.reference_failure == 'repository_root_not_containing_source' || err.detail.reference_failure == 'cwd_outside_base_dir' || err.detail.reference_failure == 'resolution_unavailable' || err.detail.reference_failure == 'relative_context_directory' || err.detail.reference_failure == 'base_dir_not_repository_root'"
This run has no {{ err.detail.reference_failure == "vault_not_configured" ? "configured vault" : err.detail.reference_failure == "missing_home_context" ? "home folder" : "repository or folder" }} to resolve the reference against{{ err.detail.os_error ? ". The operating system reported: " + err.detail.os_error : "" }}. Write the path relative to the document.
::end-block

::block when="err.detail.action_failure == 'reserved_key'"
`set` cannot write `{{ err.detail.name }}`: the program owns that name. Choose another property name.
::end-block

::block when="err.detail.action_failure == 'declaration_key'"
`set` cannot write `{{ err.detail.name }}`: it would replace the document's `{{ err.detail.declaration }}` declaration. Choose another property name.
::end-block

::block when="err.detail.action_failure == 'child_failed'"
The {{ err.detail.action }} failed because one of the documents it ran failed. See that document's own failure.
::end-block

::block when="err.detail.action_failure == 'cleanup_failed'"
The {{ err.detail.action }} failed in its closing events, after its members had finished. Check its `finalize` and outcome events.
::end-block

::block when="err.detail.reason == 'prep_failed' && !err.detail.exit_code"
`prep` could not prepare `{{ err.detail.target }}`, so the event that called it failed. Correct the target document, or the reference to it.
::end-block

::block when="err.detail.reason == 'prep_failed' && err.detail.exit_code"
`prep` ran `{{ err.detail.target }}`, and it exited with status {{ err.detail.exit_code }}, so the event that called it failed. A target reports success by ending with status 0.
::end-block

::block when="err.detail.reason == 'edit_failed' && !err.detail.edit_failure"
The `edit` action could not edit `{{ err.detail.target }}`. Make sure the file can be opened and that an editor is available.
::end-block

::block when="err.detail.edit_failure == 'occupied'"
The `edit` action could not edit `{{ err.detail.target }}`: the name is already taken, and `create_new` requires a new file. Choose another name, or remove `create_new` to open the existing file.
::end-block

::block when="err.detail.edit_failure == 'not_regular_file'"
The `edit` action could not edit `{{ err.detail.target }}`: it is not a regular file. Name a file rather than a directory or another kind of entry.
::end-block

::block when="err.detail.edit_failure == 'url_refused'"
The `edit` action could not edit `{{ err.detail.target }}`: it is a URL, and `edit` opens only local files.
::end-block

::block when="err.detail.edit_failure == 'no_local_target'"
The `edit` action could not edit `{{ err.detail.target }}`: the reference has no local path a file could be created at. Name a local file.
::end-block

::block when="err.detail.edit_failure == 'structured_output'"
The `edit` action could not open `{{ err.detail.target }}`: `{{ err.detail.editor }}` is a terminal editor, and structured output cannot lend it the terminal. Set `gui: true`, or use a Markdown output.
::end-block

::block when="err.detail.edit_failure == 'parallel_group_member'"
The `edit` action could not open `{{ err.detail.target }}`: `{{ err.detail.editor }}` is a terminal editor, and a parallel group member has no interactive terminal. Set `gui: true` to use a GUI editor.
::end-block

::block when="err.detail.edit_failure == 'stdin_reserved' || err.detail.edit_failure == 'stdin_not_terminal' || err.detail.edit_failure == 'stdout_not_terminal' || err.detail.edit_failure == 'stderr_not_terminal' || err.detail.edit_failure == 'not_foreground'"
The `edit` action could not open `{{ err.detail.target }}`: `{{ err.detail.editor }}` is a terminal editor and needs an interactive terminal, but {{ err.detail.edit_failure == 'stdin_reserved' ? "stdin carries the prompt or document" : err.detail.edit_failure == 'stdin_not_terminal' ? "stdin is not a terminal" : err.detail.edit_failure == 'stdout_not_terminal' ? "stdout is not a terminal" : err.detail.edit_failure == 'stderr_not_terminal' ? "stderr, where the editor's output goes, is not a terminal" : "the process is not in the terminal's foreground" }}. Run it from an interactive terminal, or set `gui: true` to use a GUI editor.
::end-block

::block when="err.detail.edit_failure == 'no_display_session'"
The `edit` action could not open `{{ err.detail.target }}`: `{{ err.detail.editor }}` opens a window, and no display session is available. Use a terminal editor, or run where a display is available.
::end-block

::block when="err.detail.edit_failure == 'surface_busy'"
The `edit` action could not open `{{ err.detail.target }}`: `{{ err.detail.editor }}` cannot start while another editor is using the terminal. Wait for that editor to close, or set `gui: true`.
::end-block

::block when="err.detail.reason == 'proxy_bootstrap_failed' && !err.detail.stage"
`proxy` handed the run to `{{ err.detail.target }}`, but that document could not be prepared to take it over. Correct the target document, or hand the run to another one.
::end-block

::block when="err.detail.stage == 'bootstrap_read'"
`proxy` handed the run to `{{ err.detail.target }}`, but the first read of that document produced no lifecycle events to run. This is a defect in the tool rather than in either document; report it with both documents.
::end-block

::block when="err.detail.stage == 'stabilized_reread'"
`proxy` handed the run to `{{ err.detail.target }}`, but the reread of that document after its `initialize` event produced no lifecycle events to run. This is a defect in the tool rather than in either document; report it with both documents.
::end-block

::block when="err.detail.reason == 'initialize_failed'"
The `initialize` event failed, so the run stopped before its first pass.
::end-block

::block when="err.detail.reason == 'loop_gate_failed' && err.detail.authored_message"
The loop's gate raised an `error` after pass {{ err.detail.iteration }}, which ends the loop as failed: {{ err.detail.authored_message }}
::end-block

::block when="err.detail.reason == 'loop_gate_failed' && !err.detail.authored_message"
The loop's gate raised an `error` after pass {{ err.detail.iteration }}, which ends the loop as failed.
::end-block

::block when="err.detail.reason == 'requeue_failed'"
`defer` could not queue the document to run again later. Run it again yourself, or use `retry` to recover within this run.
::end-block

::block when="err.cause.code == 'system/file/not-allowed'"
The file operation was refused{{ err.cause.detail.reason == "outside_mutation_root" ? ": the file is outside the folder this run may change" : "" }}{{ err.cause.detail.reason == "outside_mutation_root" && err.cause.detail.root ? " (`" + err.cause.detail.root + "`)" : "" }}{{ err.cause.detail.os_error ? ". The operating system reported: `" + err.cause.detail.os_error + "`" : "" }}.
::end-block

::block when="err.cause.code == 'system/program/launch-failed'"
The editor could not run{{ err.cause.detail.reason == "no_editor_found" || err.cause.detail.reason == "no_matching_editor" ? ": no usable editor was found" : err.cause.detail.reason == "configured_editor_missing" ? ": the configured editor" + (err.cause.detail.variable ? " (`$" + err.cause.detail.variable + "`)" : "") + " was not found" : err.cause.detail.reason == "configured_editor_cannot_wait" ? ": the configured editor" + (err.cause.detail.variable ? " (`$" + err.cause.detail.variable + "`)" : "") + " does not wait for the file to close" : err.cause.detail.reason == "editor_non_zero_exit" ? ": it exited with " + (is_number(err.cause.detail.exit_code) ? "status " : "a failure status") : "" }}{{ err.cause.detail.exit_code }}{{ err.cause.detail.os_error ? ". The operating system reported: `" + err.cause.detail.os_error + "`" : "" }}.
::end-block

::block when="err.cause.code == 'system/file/not-readable'"
The file could not be read{{ err.cause.detail.reason == "edited_file_missing" ? ": it was deleted while the editor was open" : "" }}{{ err.cause.detail.os_error ? ". The operating system reported: `" + err.cause.detail.os_error + "`" : "" }}.
::end-block

::block when="err.cause.code == 'system/file/not-writable'"
The file could not be written{{ err.cause.detail.os_error ? ". The operating system reported: `" + err.cause.detail.os_error + "`" : "" }}.
::end-block

::block when="err.cause.code == 'session/interrupted'"
The run was interrupted while the editor was open, so the editor was closed.
::end-block

::block when="err.cause.code && err.cause.code != 'system/file/not-allowed' && err.cause.code != 'system/program/launch-failed' && err.cause.code != 'system/file/not-readable' && err.cause.code != 'system/file/not-writable' && err.cause.code != 'session/interrupted'"
The cause, `{{ err.cause.code }}`, says what went wrong underneath.
::end-block

::code {{ err.location }}
