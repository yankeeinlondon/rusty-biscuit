---
title: 'Malformed Path for Transclusion{{ err.detail.reference ? ": " + err.detail.reference : err.detail.targets ? ": " + first(err.detail.targets) : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(malformed, invalid_reference, unsupported_reference_type, unresolved_target, invalid_syntax, foreign_absolute_path, unsupported_scheme, repository_escape, boundary_escape, relative_tree_escape, relative_path; required) -> what was wrong with the reference, as a token a lifecycle handler can match
        reference: string -> the reference as written
        construct: string -> the construct that wrote the reference, such as `::file` or `prologue:`
        name: string -> the function that read the reference
        expression: string -> the expression that made the call
        via: enum(body, frontmatter, condition) -> where the expression was written, in the document body, a frontmatter value, or a `when=` condition
        list:
            $constraints: {closed: true}
            key: string -> the list key whose template holds the call
            row: number(integer) -> the list row being rendered
            id: string -> that row's identifier
        property: string -> the authored path that holds the expression, such as a frontmatter key
        directive: string -> the directive that names the target, such as `file`
        failure: enum(invalid-reference, missing-context, no-match, io, unsupported-remote) -> the resolver's class of failure, such as `invalid-reference`
        targets: string[] -> every alternative the directive tried, in order
        scheme: string -> the unsupported scheme the reference names
        supplier: enum(caller, setter, directive_set, with, lifecycle_action, lifecycle_set, parent, state, default, data) -> the operation that supplied the value, when the document did not write it
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: transclude/malformed-path
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: invalid_reference
        reference: '@'
        directive: file
        certain: true
---

::block when="err.detail.reference"
The reference `{{ err.detail.reference }}`{{ err.detail.construct ? " in " + err.detail.construct : err.detail.directive ? " in ::" + err.detail.directive : err.detail.name ? " read by " + err.detail.name + "()" : "" }} cannot name a file.
::end-block

::block when="!err.detail.reference"
The reference{{ err.detail.construct ? " in " + err.detail.construct : err.detail.directive ? " in ::" + err.detail.directive : err.detail.name ? " read by " + err.detail.name + "()" : "" }} cannot name a file.
::end-block

::block when="err.detail.reason == 'malformed' || err.detail.reason == 'invalid_reference' || err.detail.reason == 'invalid_syntax' || err.detail.reason == 'unsupported_reference_type'"
Its syntax is not a file reference. Write a relative path such as `./notes.md`, a repository path such as `/docs/notes.md`, or another supported reference form.
::end-block

::block when="err.detail.reason == 'foreign_absolute_path'"
It is an absolute path of another operating system, which this host cannot locate. Write it relative to the document or to the repository.
::end-block

::block when="err.detail.reason == 'unsupported_scheme'"
The `{{ err.detail.scheme }}` scheme is not a supported reference scheme. Use a local path or an `http`/`https` URL.
::end-block

::block when="err.detail.reason == 'repository_escape' || err.detail.reason == 'boundary_escape' || err.detail.reason == 'relative_tree_escape' || err.detail.reason == 'relative_path'"
It leaves the file tree it is allowed to read. Name a file inside the repository or the document's folder.
::end-block

::block when="err.detail.reason == 'unresolved_target'"
None of its alternatives resolved: the resolver reported `{{ err.detail.failure }}`.

::map err.detail.targets
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.supplier"
The reference came from {{ err.detail.supplier == "lifecycle_action" ? "the `" + err.detail.supplier_action + "` action's `with." + err.detail.supplier_key + "`" : err.detail.supplier == "lifecycle_set" ? (err.detail.supplier_event ? "a `set` action in the `" + err.detail.supplier_event + "` event" : "a lifecycle `set` earlier in the run") : err.detail.supplier == "directive_set" ? "the including directive's `set` option" : err.detail.supplier == "data" ? "data the caller supplied" : err.detail.supplier == "with" ? (err.detail.supplier_key ? "the task's `with." + err.detail.supplier_key + "`" : "a task's `with:` values") : err.detail.supplier == "setter" ? (err.detail.setter_argument ? "the setter `" + err.detail.setter_argument + "`" : "a setter") : err.detail.supplier == "parent" ? "the including document" : err.detail.supplier == "state" ? "the composition state" : err.detail.supplier == "default" ? "a default the caller supplied" : "the caller" }}, not from the document.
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
