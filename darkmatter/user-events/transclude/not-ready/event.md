---
title: 'Transclusion Not Ready{{ err.detail.reference ? ": " + err.detail.reference : err.detail.property ? ": " + err.detail.property : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(pending_section_target, missing_source_context, unresolved_target, missing_environment_variable, vault_not_configured, missing_home_context, outside_repository, unsupported_user_home, repository_root_not_containing_source, cwd_outside_base_dir, relative_context_directory, base_dir_not_repository_root, bare_repository, resolution_unavailable, git; required) -> what the reference still needs, as a token a lifecycle handler can match
        reference: string -> the reference as written
        property: string -> the section key whose target is not known yet, or the authored path that holds the expression
        name: string -> the value the target depends on
        expression: string -> the expression that made the call
        via: enum(body, frontmatter, condition) -> where the expression was written, in the document body, a frontmatter value, or a `when=` condition
        supplier: enum(caller, setter, directive_set, with, lifecycle_action, lifecycle_set, parent, state, default, data) -> the operation that supplied the value, when the document did not write it
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
        list:
            $constraints: {closed: true}
            key: string -> the list key whose template holds the call
            row: number(integer) -> the list row being rendered
            id: string -> that row's identifier
        directive: string -> the directive that names the target, such as `file-links`
        failure: enum(invalid-reference, missing-context, no-match, io, unsupported-remote) -> the resolver's class of failure, `missing-context`
        targets: string[] -> every alternative the directive tried, in order
        variable: string -> the unset environment variable the reference names
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: transclude/not-ready
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: missing_environment_variable
        variable: DOCS_HOME
        certain: true
---

::block when="err.detail.reason == 'pending_section_target'"
The `{{ err.detail.property }}:` target depends on `{{ err.detail.name }}`, whose command output is not available before approval, so its contents cannot be checked in advance. Write a static file reference in `{{ err.detail.property }}:`.
::end-block

::block when="err.detail.reason == 'missing_source_context'"
{{ err.detail.reference ? "The reference " + err.detail.reference : "The ::" + err.detail.directive + " directive" }} needs the folder of the document that wrote it, and this document has no file. Compose it from a file, or write an absolute reference.
::end-block

::block when="err.detail.reason == 'unresolved_target'"
A target of `::{{ err.detail.directive }}` needs context this run does not have; the resolver reported `{{ err.detail.failure }}` for:

::map err.detail.targets
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.reason == 'missing_environment_variable'"
The reference names the environment variable `{{ err.detail.variable }}`, which is not set. Set it, or write the path without it.
::end-block

::block when="err.detail.reason == 'vault_not_configured'"
The reference names a vault, and no vault root is configured. Configure the vault, or write a relative path.
::end-block

::block when="err.detail.reason == 'missing_home_context' || err.detail.reason == 'unsupported_user_home'"
The reference starts at a home directory this run cannot use. Write the path relative to the document or the repository.
::end-block

::block when="err.detail.reason == 'outside_repository' || err.detail.reason == 'repository_root_not_containing_source' || err.detail.reason == 'bare_repository' || err.detail.reason == 'git' || err.detail.reason == 'base_dir_not_repository_root'"
The reference is relative to the repository, and no usable repository contains this document. Run inside the repository, or write a path relative to the document.
::end-block

::block when="err.detail.reason == 'cwd_outside_base_dir' || err.detail.reason == 'relative_context_directory' || err.detail.reason == 'resolution_unavailable'"
The reference cannot be resolved where this run started. Run from inside the document's file tree, or write an absolute reference.
::end-block

::block when="err.detail.supplier"
The value of `{{ err.detail.property }}` came from {{ err.detail.supplier == "lifecycle_action" ? "the `" + err.detail.supplier_action + "` action's `with." + err.detail.supplier_key + "`" : err.detail.supplier == "lifecycle_set" ? (err.detail.supplier_event ? "a `set` action in the `" + err.detail.supplier_event + "` event" : "a lifecycle `set` earlier in the run") : err.detail.supplier == "directive_set" ? "the including directive's `set` option" : err.detail.supplier == "data" ? "data the caller supplied" : err.detail.supplier == "with" ? (err.detail.supplier_key ? "the task's `with." + err.detail.supplier_key + "`" : "a task's `with:` values") : err.detail.supplier == "setter" ? (err.detail.setter_argument ? "the setter `" + err.detail.setter_argument + "`" : "a setter") : err.detail.supplier == "parent" ? "the including document" : err.detail.supplier == "state" ? "the composition state" : err.detail.supplier == "default" ? "a default the caller supplied" : "the caller" }}, not from the document.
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
