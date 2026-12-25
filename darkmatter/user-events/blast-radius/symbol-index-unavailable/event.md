---
title: Symbol Index Unavailable
severity: error
detail-usage:
    property: lifecycle
    expression: lifecycle
    via: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(no_database_path, open_failed; required) -> why the symbol index cannot serve, as a token a lifecycle handler can match
        property: string -> the authored path that holds the call
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> whether the expression sits in the document body, a frontmatter value, or a `when=` condition
        certain: boolean -> whether the problem is proven rather than predicted by the editor
example:
    code: blast-radius/symbol-index-unavailable
    origin: author
    disposition: correctable
    at: '2026-12-17T09:34:00Z'
    detail:
        reason: open_failed
---

The symbol index cannot answer: {{ err.detail.reason == "no_database_path" ? "no database location is configured, because `TREE_HUGGER_DB` is empty and there is no home directory" : "its database could not be opened" }}. Set `TREE_HUGGER_DB` to a writable file, or recover the call with `try(…, [])`.
