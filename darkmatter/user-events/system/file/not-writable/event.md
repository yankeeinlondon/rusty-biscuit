---
title: '{{ err.detail.stream ? "Approval Prompt Could Not Be Written" : err.detail.reason == "approval_not_saved" ? "Approval Was Not Saved" : err.detail.path ? "File Could Not Be Written: " + err.detail.path : "File Could Not Be Written" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(effect_write, edit_io, policy_io, approval_not_saved, remote_cache_io, config_write, atomic_write, inline_rollback, inline_baseline, linking_failed, permission_denied_write, io_write_failed, io_permission_denied, system_prompt_file) -> which write failed, as a token a lifecycle handler can match
        operation: string -> the file operation that failed, such as `write` or `create`
        path: string -> the file that could not be written
        rule: enum(link_command_not_on_path, link_source_outside_root, link_source_is_root, link_destination_without_parent, link_source_without_parent, link_no_entrypoint, link_frontmatter_not_mapping, link_frontmatter_unclosed, link_frontmatter_layout) -> why a shared resource could not be linked
        root: string -> the folder of shared resources the linked path must sit under
        stream: enum(stdin, stderr) -> the terminal stream an approval prompt could not use
        save_failure: enum(invalid_policy, excluded, no_home, not_portable, not_a_file, block_moved, invalid_edit, write) -> why an "always allow" approval could not be saved
        write_failure: enum(path_resolution, lock_timeout, io, changed, unsupported_edit, validation_failed, replacement_failed, layout, conflicting_changes) -> why the configuration writer saved nothing
        io_kind: string -> the operating system's error kind, as a snake_case token such as `permission_denied`
        os_error: string -> the operating system's own message, quoted
        provider: string -> the provider that reported the failure
        provider_message: string -> the provider's own account of the failure, quoted
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: system/file/not-writable
    origin: environment
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: effect_write
        operation: write
        path: notes/log.md
        io_kind: permission_denied
        os_error: 'Permission denied (os error 13)'
        certain: true
---

::block when="err.detail.stream"
The approval prompt could not be written to {{ err.detail.stream }}, so no approval could be asked for. Run where the terminal can show prompts, or approve the command ahead of the run in `permissions.shell-commands`.
::end-block

::block when="err.detail.reason == 'approval_not_saved'"
The "always allow" approval applies to this run only: it could not be saved{{ err.detail.path ? " to `" + err.detail.path + "`" : "" }}{{ err.detail.save_failure ? ", because " : "" }}{{ err.detail.save_failure == "invalid_policy" ? "the configuration's permissions are invalid" : err.detail.save_failure == "excluded" ? "a `!` entry still excludes the approved item" : err.detail.save_failure == "no_home" ? "there is no home directory to hold the user configuration" : err.detail.save_failure == "not_portable" ? "the file has no portable spelling" : err.detail.save_failure == "not_a_file" ? "the target is not a single file" : err.detail.save_failure == "block_moved" ? "the `permissions` block changed since the configuration was read" : err.detail.save_failure == "invalid_edit" ? "the entry cannot be added in place" : err.detail.save_failure == "write" ? "the configuration file could not be written" : "" }}. Add the entry to the configuration yourself to keep the approval.
::end-block

::block when="err.detail.reason == 'remote_cache_io'"
A fetched document could not be stored in the remote cache, so it will be fetched again next time. The run's result is not affected; check that the cache folder can be written.
::end-block

::block when="err.detail.reason == 'config_write'"
The configuration{{ err.detail.path ? " `" + err.detail.path + "`" : "" }} was not saved, because {{ err.detail.write_failure == "path_resolution" ? "its path does not name a file that can be written" : err.detail.write_failure == "lock_timeout" ? "another writer held the file for too long" : err.detail.write_failure == "changed" ? "the file changed after it was read" : err.detail.write_failure == "unsupported_edit" ? "the edit cannot be made in place" : err.detail.write_failure == "validation_failed" ? "the edited configuration would be invalid" : err.detail.write_failure == "replacement_failed" ? "the file could not be replaced" : err.detail.write_failure == "layout" ? "the new configuration could not be laid out" : err.detail.write_failure == "conflicting_changes" ? "one save named the file twice with different expectations" : "the file could not be read or locked" }}. Nothing was changed; correct the cause, then run again.
::end-block

::block when="err.detail.reason == 'inline_rollback'"
{{ err.detail.path ? "`" + err.detail.path + "`" : "The document" }} could not be restored to what it held before the run, so it may hold a partial result. Check its contents before running again.
::end-block

::block when="err.detail.rule == 'link_command_not_on_path'"
The command `{{ err.detail.path }}` is not on `PATH`, so it cannot be run. Install it, or write its full path.
::end-block

::block when="err.detail.rule == 'link_source_outside_root'"
`{{ err.detail.path }}` is not inside the shared folder `{{ err.detail.root }}`, so it cannot be linked. Move it into that folder.
::end-block

::block when="err.detail.rule == 'link_source_is_root'"
`{{ err.detail.path }}` is the shared folder `{{ err.detail.root }}` itself, not a resource inside it. Link a skill, command, or agent beneath it.
::end-block

::block when="err.detail.rule == 'link_destination_without_parent'"
The place a shared resource would be linked has no parent folder. Check the provider's configuration folder.
::end-block

::block when="err.detail.rule == 'link_source_without_parent'"
`{{ err.detail.path }}` has no parent folder, so it cannot be linked. Keep the shared resource inside a folder.
::end-block

::block when="err.detail.rule == 'link_no_entrypoint'"
The shared resource at `{{ err.detail.path }}` has no Markdown entry file. Add its entry file, such as `SKILL.md` for a skill.
::end-block

::block when="err.detail.rule == 'link_frontmatter_not_mapping'"
The frontmatter of a shared resource is not a YAML mapping. Write it as `key: value` pairs.
::end-block

::block when="err.detail.rule == 'link_frontmatter_unclosed'"
The frontmatter of a shared resource has no closing `---` line. Add it.
::end-block

::block when="err.detail.rule == 'link_frontmatter_layout'"
The frontmatter of `{{ err.detail.path }}` could not be written back as YAML. Simplify its values, then run again.
::end-block

::block when="!err.detail.stream && err.detail.reason != 'approval_not_saved' && err.detail.reason != 'remote_cache_io' && err.detail.reason != 'config_write' && err.detail.reason != 'inline_rollback' && err.detail.reason != 'linking_failed'"
{{ err.detail.path ? "`" + err.detail.path + "`" : "A file" }} could not be {{ err.detail.operation == "create" ? "created" : "written" }}. {{ err.detail.io_kind == "permission_denied" || err.detail.reason == "permission_denied_write" || err.detail.reason == "io_permission_denied" ? "Grant this user write permission on it, then run again." : "Check that its folder exists and can be written, then run again." }}
::end-block

::block when="err.detail.os_error"
The operating system reported: `{{ err.detail.os_error }}`
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: {{ err.detail.provider_message }}
::end-block

::code {{ err.location }}
