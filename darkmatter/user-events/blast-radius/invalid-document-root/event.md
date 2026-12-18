---
title: 'Invalid Document Root: {{ err.detail.root }}'
severity: error
detail-usage:
    property: lifecycle
    expression: lifecycle
    via: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        root: string(required) -> the document root as written
        reason: enum(not_found, not_a_directory, outside_checkout, read_denied; required) -> why the root cannot be scanned, as a token a lifecycle handler can match
        property: string -> the authored path that holds the call
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> whether the expression sits in the document body, a frontmatter value, or a `when=` condition
        certain: boolean -> whether the problem is proven rather than predicted by the editor
example:
    code: blast-radius/invalid-document-root
    origin: author
    disposition: correctable
    at: '2026-12-17T09:34:00Z'
    detail:
        root: ./handbook
        reason: not_found
---

The document root `{{ err.detail.root }}` cannot be scanned: {{ err.detail.reason == "not_found" ? "it does not exist" : err.detail.reason == "not_a_directory" ? "it is not a directory" : err.detail.reason == "outside_checkout" ? "it is outside the checkout" : "the read policy refused it" }}. Name a directory inside the checkout, or omit `document_roots` to scan the default roots.
