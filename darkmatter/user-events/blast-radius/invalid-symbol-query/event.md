---
title: 'Invalid Symbol Query: {{ err.detail.query }}'
severity: error
detail-usage:
    property: lifecycle
    expression: lifecycle
    via: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        query: string(required) -> the query as written, objects in their JSON spelling
        reason: enum(empty, not_a_query, missing_name, unknown_key, empty_path, empty_name, invalid_name_glob, invalid_path_glob; required) -> why the query selects nothing, as a token a lifecycle handler can match
        property: string -> the authored path that holds the call
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> whether the expression sits in the document body, a frontmatter value, or a `when=` condition
        certain: boolean -> whether the problem is proven rather than predicted by the editor
example:
    code: blast-radius/invalid-symbol-query
    origin: author
    disposition: correctable
    at: '2026-12-17T09:34:00Z'
    detail:
        query: 'src/**#'
        reason: empty_name
---

The symbol query `{{ err.detail.query }}` is not valid: {{ err.detail.reason == "empty" ? "it is empty" : err.detail.reason == "not_a_query" ? "a query is a glob string or an object with one `name` string" : err.detail.reason == "missing_name" ? "the query object has no `name`" : err.detail.reason == "unknown_key" ? "the query object may hold only `name`" : err.detail.reason == "empty_path" ? "nothing precedes the `#` that separates the path glob from the name glob" : err.detail.reason == "empty_name" ? "nothing follows the `#` that separates the path glob from the name glob" : err.detail.reason == "invalid_name_glob" ? "its name glob does not parse" : "its path glob does not parse, or it leaves the checkout" }}.

Write a name glob such as `*Event`, or `path-glob#name-glob` such as `src/**#*Event`.
