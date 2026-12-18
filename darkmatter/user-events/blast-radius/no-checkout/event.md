---
title: No Git Checkout
severity: error
detail-usage:
    property: lifecycle
    expression: lifecycle
    via: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        path: string(required) -> the directory the report was requested for
        property: string -> the authored path that holds the call
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> whether the expression sits in the document body, a frontmatter value, or a `when=` condition
        certain: boolean -> whether the problem is proven rather than predicted by the editor
example:
    code: blast-radius/no-checkout
    origin: author
    disposition: correctable
    at: '2026-12-17T09:34:00Z'
    detail:
        path: /tmp/notes
---

No Git checkout contains `{{ err.detail.path }}`, so no blast-radius report can be made. Run the report from inside a Git working tree.
