---
title: 'Directive Not Allowed Here{{ err.detail.name ? ": " + err.detail.name : err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    option: lifecycle
    directive: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(rejected_prefix, relative_tree_escape, outside_repository, unresolvable, invalid_context, forbidden_directive, nested_map, map_callback; required) -> the failure, as a token a lifecycle handler can match
        directive: enum(file-links) -> the directive whose glob reference was refused
        option: string -> the directive option that holds the reference
        reference: string -> the glob reference as written
        value: string -> the repository sigil the reference starts with
        base_dir: string -> the directory a relative glob is resolved from
        property: string -> the event template's field that holds the directive
        name: string -> the event template's directive
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: directive/not-allowed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: index.md
        line: 5
    detail:
        reason: relative_tree_escape
        directive: file-links
        option: glob
        reference: ../../outside/*.md
        base_dir: docs
        certain: true
---

::block when="err.detail.reason == 'rejected_prefix'"
The glob reference `{{ err.detail.reference }}` starts with a form a glob cannot search: a remote URL has no local directory to list, and the `%` recursive modifier is redundant because a glob already searches recursively. Write a local pattern without that prefix.
::end-block

::block when="err.detail.reason == 'relative_tree_escape'"
The glob reference `{{ err.detail.reference }}` climbs out of the file tree it is resolved in{{ err.detail.base_dir ? ", " + err.detail.base_dir : "" }}. A relative glob stays below its starting directory: point it at files inside that tree, or start it from the repository root with `&`.
::end-block

::block when="err.detail.reason == 'outside_repository'"
The glob reference `{{ err.detail.reference }}` starts with `{{ err.detail.value }}`, which searches from a repository, but no repository contains this document. Write the pattern relative to the document, or compose it inside a repository.
::end-block

::block when="err.detail.reason == 'unresolvable'"
The glob reference `{{ err.detail.reference }}` cannot be resolved to a directory to search. Check the part of the pattern before its first wildcard.
::end-block

::block when="err.detail.reason == 'invalid_context'"
A glob reference cannot be resolved here, because this document has no file location to search from. Compose the document from a file, or use an absolute pattern.
::end-block

::block when="err.detail.reason == 'forbidden_directive'"
`{{ err.detail.name }}` in this event template's `{{ err.detail.property }}` is a document directive, which an event template cannot run. A template body admits only `::block`, `::map`, and `::code`.
::end-block

::block when="err.detail.reason == 'nested_map'"
This event template's `{{ err.detail.property }}` opens a `::map` inside another `::map`. Map one list at a time; a `::block` inside a `::map` can choose wording per item.
::end-block

::block when="err.detail.reason == 'map_callback'"
A `::map` in an event template's `{{ err.detail.property }}` iterates one declared list and takes no callback. Remove the callback, and read the item through `i`.
::end-block

::code {{ err.location }}
