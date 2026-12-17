---
title: 'Unknown Blast-Radius Symbol: {{ err.detail.entry }}'
severity: error
$schema:
    detail:
        $constraints: {closed: true}
        entry: string(required) -> the entry as written, or a rendering of a value that is not a string
        path: string -> the repository-relative file named before `#`, when the entry is written `path#Name`
example:
    code: blast-radius/missing-symbol
    origin: author
    disposition: correctable
    at: '2026-12-17T09:34:00Z'
    location:
        file: docs/guide.md
        line: 4
        column: 5
    detail:
        entry: UserEvnt
---

The `blast-radius` entry `{{ err.detail.entry }}` names no declaration {{ err.detail.path ? "in `" + err.detail.path + "`" : "in the document's package area" }}, at the base or in the working tree. Correct the name{{ err.detail.path ? "" : ", write it as `path#Name` when the declaration is outside the document's package area" }}, or remove the entry.

::code {{ err.location }}
