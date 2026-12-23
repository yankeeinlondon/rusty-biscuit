---
title: 'Unchecked Blast-Radius Entry: {{ err.detail.entry }}'
severity: warn
$schema:
    detail:
        $constraints: {closed: true}
        entry: string(required) -> the entry as written, or a rendering of a value that is not a string
        path: string -> the repository-relative file the entry names, when it names one
        reason: enum(read_denied, read_failed, grammar_unavailable, scope_unavailable, outside_checkout; required) -> why the entry could not be checked, as a token a lifecycle handler can match
example:
    code: blast-radius/uncheckable-entry
    origin: author
    disposition: correctable
    at: '2026-12-17T09:34:00Z'
    location:
        file: docs/guide.md
        line: 7
        column: 5
    detail:
        entry: 'scripts/build.zig#main'
        path: scripts/build.zig
        reason: grammar_unavailable
---

The `blast-radius` entry `{{ err.detail.entry }}` could not be checked{{ err.detail.reason == "read_denied" ? ": the read policy refused a file it needs" : err.detail.reason == "read_failed" ? ": a file it needs could not be read" : err.detail.reason == "grammar_unavailable" ? ": its file's language has no grammar in this build, so its declarations cannot be listed" : err.detail.reason == "scope_unavailable" ? ": the scope it is looked up in has no symbol coverage" : ": it resolves outside the checkout" }}{{ err.detail.path ? " (`" + err.detail.path + "`)" : "" }}, so the report treats it as unchecked.

::block when="err.detail.reason == 'read_denied'"
Allow the read in the `permissions` configuration, or remove the entry.
::end-block

::block when="err.detail.reason == 'grammar_unavailable'"
Name the file alone, without `#Name`, to match it as a path.
::end-block

::block when="err.detail.reason == 'scope_unavailable'"
Write the entry as `path#Name` to name the file that declares it.
::end-block

::block when="err.detail.reason == 'outside_checkout'"
Name a path inside the repository.
::end-block

::code {{ err.location }}
