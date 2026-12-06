---
title: 'Unreadable Transclusion{{ err.detail.reference ? ": " + err.detail.reference : err.detail.file ? ": " + err.detail.file : err.detail.targets ? ": " + first(err.detail.targets) : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(unreadable, transport, infrastructure, remote_fetch_failed, io, current_directory, unresolved_target, unreadable_target, invalid_reference; required) -> why the content could not be read, as a token a lifecycle handler can match
        reference: string -> the reference or URL as written
        construct: string -> the construct that wrote the reference, such as `::file`
        name: string -> the function that read the reference
        expression: string -> the expression that made the call
        via: enum(body, frontmatter, condition) -> where the expression was written, in the document body, a frontmatter value, or a `when=` condition
        list:
            $constraints: {closed: true}
            key: string -> the list key whose template holds the call
            row: number -> the list row being rendered
            id: string -> that row's identifier
        property: string -> the authored path that holds the expression, such as a frontmatter key
        directive: string -> the directive that reads the content, such as `file-links`
        option: string -> the directive option involved, such as `glob`
        file: string -> the file or directory that could not be read
        failure: string -> the resolver's class of failure, `io`
        targets: string[] -> every alternative the directive tried, in order
        os_error: string -> the operating system's own words, quoted
        provider_message: string -> the remote runtime's own words, quoted
        supplier: string -> who supplied the value, when the document did not write it
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: transclude/not-readable
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: unreadable
        reference: ./private/notes.md
        name: frontmatter
        os_error: Permission denied (os error 13)
        certain: true
---

::block when="err.detail.reason == 'transport' || err.detail.reason == 'infrastructure' || err.detail.reason == 'remote_fetch_failed'"
{{ err.detail.reference ? "The URL " + err.detail.reference : "The remote content" }}{{ err.detail.name ? ", read by " + err.detail.name + "()," : "" }} could not be fetched{{ err.detail.reason == "infrastructure" ? ": the remote runtime could not run the request" : "" }}. Check that the URL is reachable and try again.
::end-block

::block when="err.detail.reason == 'unreadable' || err.detail.reason == 'io' || err.detail.reason == 'current_directory' || err.detail.reason == 'unreadable_target' || err.detail.reason == 'invalid_reference'"
{{ err.detail.file ? "The file " + err.detail.file : err.detail.reference ? "The file " + err.detail.reference : "The file" }}{{ err.detail.construct ? ", named in " + err.detail.construct + "," : err.detail.directive ? ", read by ::" + err.detail.directive + (err.detail.option ? " " + err.detail.option + "=" : "") + "," : err.detail.name ? ", read by " + err.detail.name + "()," : "" }} exists or was expected, but could not be read. Check its permissions and that it is a readable file.
::end-block

::block when="err.detail.reason == 'unresolved_target'"
A target of `::{{ err.detail.directive }}` could not be read; the resolver reported `{{ err.detail.failure }}` for:

::map err.detail.targets
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.os_error"
The operating system reported: {{ err.detail.os_error }}
::end-block

::block when="err.detail.provider_message"
The remote runtime reported: {{ err.detail.provider_message }}
::end-block

::block when="err.detail.supplier"
The reference came from {{ err.detail.supplier }}, not from the document.
::end-block

::block when="err.detail.expression && err.detail.via == 'frontmatter'"
The call is in `{{ err.detail.expression }}`, the value of `{{ err.detail.property }}`.
::end-block

::block when="err.detail.expression && err.detail.via == 'condition'"
The call is in the `when=` condition `{{ err.detail.expression }}`.
::end-block

::block when="err.detail.expression && err.detail.via == 'body'"
The call is in `{{ err.detail.expression }}`.
::end-block

::block when="err.detail.list"
The call is in the template of the list key `{{ err.detail.list.key }}`.
::end-block

::block when="err.detail.list.id"
The failing row is `{{ err.detail.list.id }}`.
::end-block

::block when="err.detail.list.row && !err.detail.list.id"
The failing row is number {{ err.detail.list.row }}.
::end-block

::code {{ err.location }}
