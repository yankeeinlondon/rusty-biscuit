---
title: 'Malformed Blast-Radius Entry{{ err.detail.entry ? ": " + err.detail.entry : "" }}'
severity: error
detail-usage:
    path: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        entry: string(required) -> the entry as written, or a rendering of a value that is not a string
        path: string -> the repository-relative file the entry names, when it names one
        reason: enum(not_a_list, not_a_string, empty, empty_path, empty_name, fragment_on_glob, invalid_glob, invalid_path; required) -> what is wrong with the entry, as a token a lifecycle handler can match
example:
    code: blast-radius/malformed-entry
    origin: author
    disposition: correctable
    at: '2026-12-17T09:34:00Z'
    location:
        file: docs/guide.md
        line: 4
        column: 5
    detail:
        entry: 'src/**/*.rs#Event'
        reason: fragment_on_glob
---

::block when="err.detail.reason == 'not_a_list'"
The `blast-radius` field must be a list of entries, and `{{ err.detail.entry }}` is not a list. Write each symbol, path, or glob as its own list item, or write `[]` to declare none.
::end-block

::block when="err.detail.reason == 'not_a_string'"
The `blast-radius` entry `{{ err.detail.entry }}` is not a string. Write each entry as a symbol name, a path, a glob, or `path#Name`.
::end-block

::block when="err.detail.reason == 'empty'"
A `blast-radius` entry is empty. Write a symbol name, a path, a glob, or `path#Name`, or remove the item.
::end-block

::block when="err.detail.reason == 'empty_path'"
The `blast-radius` entry `{{ err.detail.entry }}` has no file before its `#`. Write the file that declares the name, as in `src/lib.rs#Name`, or drop the `#` to look the name up in the document's package area.
::end-block

::block when="err.detail.reason == 'empty_name'"
The `blast-radius` entry `{{ err.detail.entry }}` names no declaration after its `#`. Write the declaration's name after the `#`, or drop the `#` to name the whole file.
::end-block

::block when="err.detail.reason == 'fragment_on_glob'"
The `blast-radius` entry `{{ err.detail.entry }}` puts a `#` name after a glob, but `path#Name` needs one literal file. Name the file, or drop the `#Name` to match every path the glob selects.
::end-block

::block when="err.detail.reason == 'invalid_glob'"
The `blast-radius` entry `{{ err.detail.entry }}` is not a valid glob. Correct its pattern.
::end-block

::block when="err.detail.reason == 'invalid_path'"
The `blast-radius` entry `{{ err.detail.entry }}` is not a valid file path. Write a repository path, an explicit relative path such as `./guide.md`, a glob, or a symbol name.
::end-block

::code {{ err.location }}
