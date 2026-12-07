---
title: 'File Operation Is Not Allowed{{ err.detail.path ? ": " + err.detail.path : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(outside_mutation_root, edit_io, io_error, io_permission_denied, insufficient_permissions, system_prompt_file) -> what refused the operation, as a token a lifecycle handler can match
        operation: string -> the file operation that was refused, such as `write` or `edit`
        path: string -> the file the operation named
        root: string -> the folder writes are confined to
        io_kind: string -> the operating system's error kind, as a snake_case token such as `permission_denied`
        os_error: string -> the operating system's own message, quoted
        provider: string -> the provider that reported the refusal
        provider_message: string -> the provider's own account of the refusal, quoted
        certain: boolean -> whether the refusal is proven rather than inferred
example:
    code: system/file/not-allowed
    origin: environment
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: outside_mutation_root
        path: /etc/hosts
        root: /work/project
        certain: true
---

::block when="err.detail.reason == 'outside_mutation_root'"
{{ err.detail.path ? "`" + err.detail.path + "`" : "A file" }} is outside the folder this run may change{{ err.detail.root ? " (`" + err.detail.root + "`)" : "" }}, so nothing was written. Name a file inside that folder.
::end-block

::block when="err.detail.reason != 'outside_mutation_root'"
{{ err.detail.operation ? "The " + err.detail.operation + " operation" : "A file operation" }}{{ err.detail.path ? " on `" + err.detail.path + "`" : "" }} was refused{{ err.detail.os_error ? ". The operating system reported: `" + err.detail.os_error + "`" : "" }}. {{ err.detail.io_kind == "permission_denied" ? "Grant this user permission on the file, then run again." : err.detail.reason == "insufficient_permissions" ? "The run needs to both read and write the file; grant this user both, then run again." : "Check the file and its permissions, then run again." }}
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: {{ err.detail.provider_message }}
::end-block

::code {{ err.location }}
