---
title: 'Missing Transclusion Target{{ err.detail.reference ? ": " + err.detail.reference : err.detail.name ? ": " + err.detail.name : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(empty_target, nullable_target; required) -> why no target is named, as a token a lifecycle handler can match
        reference: string -> the reference as written
        construct: string -> the construct that wrote the reference, such as `::file` or `prologue:`
        name: string -> the parameter whose value may be null
        directive: string -> the directive whose target may be null, such as `file`
        supplier: string -> who supplied the value, when the document did not write it
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: transclude/missing
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: nullable_target
        name: chapter
        directive: file
        certain: false
---

::block when="err.detail.reason == 'empty_target'"
The {{ err.detail.construct ? err.detail.construct + " " : "" }}reference names no file. Write the path of the file to include, or remove the reference.
::end-block

::block when="err.detail.reason == 'nullable_target'"
The `::{{ err.detail.directive }}` target `{{ err.detail.name }}` may be null when the document runs, and a null target includes nothing. Guard the directive with `::block when="file_exists({{ err.detail.name }})"`, give `{{ err.detail.name }}` a value that cannot be null, or make the parameter required.
::end-block

::block when="err.detail.supplier"
The reference came from {{ err.detail.supplier }}, not from the document.
::end-block

::code {{ err.location }}
