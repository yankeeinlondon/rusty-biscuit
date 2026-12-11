---
title: 'Unreadable Schema{{ err.detail.name ? ": " + err.detail.name : err.detail.property ? ": " + err.detail.property : err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(unresolved, io, kind_root_unreadable, unreadable, permission_io, baseline_unreadable; required) -> the failure, as a token a lifecycle handler can match
        reference: string -> the reference as written
        property: string -> the authored path of the failing declaration
        name: string -> the named type, kind, function, or trigger label involved
        file: string -> the schema file involved, when it is not the location itself
        key: string -> the list key that declares this schema
        os_error: string -> the operating system's own words, quoted
        event: string -> the lifecycle event holding the reference
        certain: boolean -> whether the failure is proven rather than inferred
        resolution:
            $constraints: {closed: true}
            kind: enum(explicit_relative, implicit_relative, absolute, magic, repository_root, repository_scoped, home, vault, url) -> how the reference was read
            effective_kind: enum(explicit_relative, implicit_relative, absolute, magic, repository_root, repository_scoped, home, vault, url) -> how it was resolved after any fallback
            base_dir: string -> the directory a relative reference is resolved from
            repository_root: string -> the repository root, when one was found
            candidates: "{ path: string(required), provenance: enum(repository, source, package_root, package_area, home, magic, vault, absolute, local_root; required), disposition: enum(missing, non_file, matched, io, search_root; required) }[]"
            resolved: string -> the path the reference resolved to
example:
    code: schema/not-readable
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: task.md
        line: 3
    detail:
        reason: io
        file: schemas/task.yaml
        os_error: Permission denied (os error 13)
        certain: true
---

::block when="err.detail.reason == 'unresolved' || err.detail.reason == 'unreadable' || err.detail.reason == 'permission_io'"
The schema reference `{{ err.detail.reference }}`{{ err.detail.property ? " at " + err.detail.property + "" : "" }} names a file that exists but cannot be read. Check the file's permissions.
::end-block

::block when="err.detail.reason == 'io'"
The schema file `{{ err.detail.file }}` cannot be read. The operating system reported: `{{ err.detail.os_error }}`
::end-block

::block when="err.detail.reason == 'kind_root_unreadable'"
No schema can be selected for `kind: {{ err.detail.name }}`: the schema root `{{ err.detail.file }}` cannot be read. Check that folder's permissions.
::end-block

::block when="err.detail.reason == 'baseline_unreadable'"
The baseline schema file cannot be read. The operating system reported: `{{ err.detail.os_error }}`
::end-block

::block when="err.detail.name && err.detail.reason != 'kind_root_unreadable'"
The reference was read by `{{ err.detail.name }}`.
::end-block

::block when="err.detail.event"
The reference is used by the `{{ err.detail.event }}` event.
::end-block

::block when="err.detail.resolution"
The reference was read as a {{ err.detail.resolution.kind }} reference{{ err.detail.resolution.effective_kind ? " and resolved as " + err.detail.resolution.effective_kind : "" }}{{ err.detail.resolution.base_dir ? " from " + err.detail.resolution.base_dir + "" : "" }}{{ err.detail.resolution.repository_root ? " in the repository at " + err.detail.resolution.repository_root + "" : "" }}{{ err.detail.resolution.resolved ? ", reaching " + err.detail.resolution.resolved + "" : "" }}.

::map err.detail.resolution.candidates
- `{{ i.path }}` ({{ i.provenance }}): {{ i.disposition }}
::end-map
::end-block

::block when="err.detail.file && err.detail.reason != 'io' && err.detail.reason != 'kind_root_unreadable'"
The schema file involved is `{{ err.detail.file }}`.
::end-block

::block when="err.detail.key"
The list declares this schema under its `{{ err.detail.key }}` key.
::end-block

::code {{ err.location }}
