---
title: 'Outdated Blast-Radius Entry: {{ err.detail.entry }}'
severity: warn
detail-usage:
    side: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        entry: string(required) -> the entry as written, or a rendering of a value that is not a string
        path: string -> the repository-relative file the entry names, when it names one
        side: enum(base; required) -> the only side the entry matches
example:
    code: blast-radius/outdated-entry
    origin: author
    disposition: correctable
    at: '2026-12-17T09:34:00Z'
    location:
        file: docs/guide.md
        line: 6
        column: 5
    detail:
        entry: LegacyEvent
        path: lib/src/user_events/legacy.rs
        side: base
---

The `blast-radius` entry `{{ err.detail.entry }}` matches {{ err.detail.path ? "`" + err.detail.path + "`" : "its target" }} only at the base: the change removed or moved it. Review the document for the change, then update or remove the entry.

::code {{ err.location }}
