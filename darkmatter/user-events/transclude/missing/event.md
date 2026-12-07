---
title: 'Missing Transclusion Target{{ err.detail.reference ? ": " + err.detail.reference : err.detail.name ? ": " + err.detail.name : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(empty_target, nullable_target, absent_target, no_matches; required) -> why no target is named or found, as a token a lifecycle handler can match
        reference: string -> the reference as written
        construct: string -> the construct that wrote the reference, such as `::file` or `prologue:`
        name: string -> the parameter whose value may be null
        directive: string -> the directive whose target may be null or matched nothing, such as `file`
        failure: enum(null_target, empty_target) -> whether a skipped directive's target evaluated to null or to an empty string
        supplier: enum(caller, setter, directive_set, with, lifecycle_action, lifecycle_set, parent, state, default, data) -> the operation that supplied the value, when the document did not write it
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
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

::block when="err.detail.reason == 'absent_target'"
The `::{{ err.detail.directive }}` target `{{ err.detail.name }}` evaluated to {{ err.detail.failure == 'empty_target' ? "an empty string" : "null" }}, so the directive included nothing and was skipped. Give `{{ err.detail.name }}` a value, or guard the directive with `::block when="{{ err.detail.name }}"` if skipping it is intended.
::end-block

::block when="err.detail.reason == 'no_matches'"
`::{{ err.detail.directive }}` matched no files for `{{ err.detail.reference }}`, so it produced no links. Correct the path or pattern, or remove the directive.
::end-block

::block when="err.detail.supplier"
The reference came from {{ err.detail.supplier == "lifecycle_action" ? "the `" + err.detail.supplier_action + "` action's `with." + err.detail.supplier_key + "`" : err.detail.supplier == "lifecycle_set" ? (err.detail.supplier_event ? "a `set` action in the `" + err.detail.supplier_event + "` event" : "a lifecycle `set` earlier in the run") : err.detail.supplier == "directive_set" ? "the including directive's `set` option" : err.detail.supplier == "data" ? "data the caller supplied" : err.detail.supplier == "with" ? (err.detail.supplier_key ? "the task's `with." + err.detail.supplier_key + "`" : "a task's `with:` values") : err.detail.supplier == "setter" ? (err.detail.setter_argument ? "the setter `" + err.detail.setter_argument + "`" : "a setter") : err.detail.supplier == "parent" ? "the including document" : err.detail.supplier == "state" ? "the composition state" : err.detail.supplier == "default" ? "a default the caller supplied" : "the caller" }}, not from the document.
::end-block

::code {{ err.location }}
