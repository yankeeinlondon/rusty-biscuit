---
title: 'Missing File for Transclusion{{ err.detail.reference ? ": " + err.detail.reference : err.detail.targets ? ": " + first(err.detail.targets) : "" }}'
severity: error
detail-usage:
    certain: lifecycle
    failure: lifecycle
    base: lifecycle
    resolved: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(target_not_found, missing_local_target, invalid_reference, not_found, found_elsewhere, unresolved_target, path_not_found, io; required) -> the failure, as a token a lifecycle handler can match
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
        directive: string -> the directive that names the target, such as `toc-linking`
        failure: enum(invalid-reference, missing-context, no-match, io, unsupported-remote) -> the resolver's class of failure, `no-match`
        targets: string[] -> every alternative the directive tried, in order
        variable: string -> the unset environment variable the reference names
        os_error: string -> the operating system's own words, quoted
        literal_glob: boolean -> the reference holds a glob character, which a file reference reads literally
        supplier: enum(caller, setter, directive_set, with, lifecycle_action, lifecycle_set, parent, state, default, data) -> the operation that supplied the value, when the document did not write it
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
        base: string -> the directory the reference was resolved from
        resolved: string -> the path the reference resolved to
        searched: string[] -> every location the resolver checked, in its order
        suggestions: string[] -> files nearby with a similar name
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: transclude/missing-file
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: target_not_found
        reference: ./chapters/intro.md
        construct: '::file'
        base: /work/book
        resolved: /work/book/chapters/intro.md
        suggestions: [/work/book/chapters/intro.mdx]
        certain: true
---

::block when="(err.detail.reason == 'target_not_found' || err.detail.reason == 'missing_local_target' || err.detail.reason == 'invalid_reference' || err.detail.reason == 'not_found' || err.detail.reason == 'io') && err.detail.construct"
No file exists at `{{ err.detail.reference }}`, which `{{ err.detail.construct }}` names. Create the file, or correct the reference.
::end-block

::block when="(err.detail.reason == 'target_not_found' || err.detail.reason == 'missing_local_target' || err.detail.reason == 'invalid_reference' || err.detail.reason == 'not_found' || err.detail.reason == 'io') && !err.detail.construct && err.detail.name"
No file exists at `{{ err.detail.reference }}`, which `{{ err.detail.name }}()` reads. Create the file, or correct the reference.
::end-block

::block when="(err.detail.reason == 'target_not_found' || err.detail.reason == 'missing_local_target' || err.detail.reason == 'invalid_reference' || err.detail.reason == 'not_found' || err.detail.reason == 'io') && !err.detail.construct && !err.detail.name"
No file exists at `{{ err.detail.reference }}`. Create the file, or correct the reference.
::end-block

::block when="err.detail.reason == 'found_elsewhere'"
No file exists at `{{ err.detail.reference }}`, but a file of that name exists nearby. Correct the path to the file you meant.
::end-block

::block when="err.detail.reason == 'unresolved_target'"
No file matches the target of `::{{ err.detail.directive }}`. It tried, in order:

::map err.detail.targets
- `{{ i }}`
::end-map

Create one of these files, or correct the directive's target.
::end-block

::block when="err.detail.reason == 'path_not_found'"
The directory `{{ err.detail.reference }}` that `::{{ err.detail.directive }}` lists does not exist. Create it, or correct the directive's target.
::end-block

::block when="err.detail.variable"
The reference names the environment variable `{{ err.detail.variable }}`, which is not set.
::end-block

::block when="err.detail.os_error"
The operating system reported: {{ err.detail.os_error }}
::end-block

::block when="err.detail.searched"
Locations searched, in order:

::map err.detail.searched
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.suggestions"
Files with a similar name:

::map err.detail.suggestions
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.literal_glob"
A file reference reads `*`, `?`, and `[` literally. To include a set of files, use `::file-links`, which accepts a glob.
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
