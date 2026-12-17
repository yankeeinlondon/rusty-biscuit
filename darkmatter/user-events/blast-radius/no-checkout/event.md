---
title: No Git Checkout
severity: error
$schema:
    detail:
        $constraints: {closed: true}
        path: string(required) -> the directory the report was requested for
example:
    code: blast-radius/no-checkout
    origin: author
    disposition: correctable
    at: '2026-12-17T09:34:00Z'
    detail:
        path: /tmp/notes
---

No Git checkout contains `{{ err.detail.path }}`, so no blast-radius report can be made. Run the report from inside a Git working tree.
