---
title: 'Ambiguous Blast-Radius Symbol: {{ err.detail.entry }}'
severity: error
detail-usage:
    candidates[].span.line: report
    candidates[].span.column: report
    candidates[].span.end_line: report
    candidates[].span.end_column: report
$schema:
    detail:
        $constraints: {closed: true}
        entry: string(required) -> the entry as written, or a rendering of a value that is not a string
        path: string -> the repository-relative file named before `#`, when the entry is written `path#Name`
        side: enum(current, base; required) -> where the name is ambiguous, in the working tree (`current`) or at the base
        candidates: >-
            { qualified_name: string(required), kind: string(required), path: string(required),
            span: { line: number(integer; required), column: number(integer; required), end_line: number(integer; required), end_column: number(integer; required) }(required) }[](required)
            -> every declaration the name matches on that side, in report order
example:
    code: blast-radius/ambiguous-symbol
    origin: author
    disposition: correctable
    at: '2026-12-17T09:34:00Z'
    location:
        file: docs/guide.md
        line: 4
        column: 5
    detail:
        entry: Event
        side: current
        candidates:
            - qualified_name: user_events::record::Event
              kind: struct
              path: lib/src/user_events/record.rs
              span: {line: 12, column: 1, end_line: 20, end_column: 2}
            - qualified_name: lifecycle::Event
              kind: enum
              path: lib/src/lifecycle/mod.rs
              span: {line: 40, column: 1, end_line: 52, end_column: 2}
---

The `blast-radius` entry `{{ err.detail.entry }}` matches more than one declaration {{ err.detail.side == "base" ? "at the base" : "in the working tree" }}{{ err.detail.path ? " in `" + err.detail.path + "`" : "" }}:

::map err.detail.candidates
- `{{ i.qualified_name }}` ({{ i.kind }}) in `{{ i.path }}`
::end-map

Write a longer qualified name, or `path#Name`, that selects exactly one of them.

::code {{ err.location }}
