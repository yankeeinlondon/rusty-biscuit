---
title: 'Unknown Blast-Radius Path: {{ err.detail.entry }}'
severity: error
$schema:
    detail:
        $constraints: {closed: true}
        entry: string(required) -> the entry as written, or a rendering of a value that is not a string
        path: string -> the repository-relative path the entry resolves to, when it differs from the entry as written
example:
    code: blast-radius/missing-path
    origin: author
    disposition: correctable
    at: '2026-12-17T09:34:00Z'
    location:
        file: docs/guide.md
        line: 5
        column: 5
    detail:
        entry: ./src/old.rs
        path: docs/src/old.rs
---

The `blast-radius` entry `{{ err.detail.entry }}` matches no file at the base or in the working tree{{ err.detail.path ? " (it resolves to `" + err.detail.path + "`)" : "" }}. Correct the path or glob, or remove the entry.

::code {{ err.location }}
