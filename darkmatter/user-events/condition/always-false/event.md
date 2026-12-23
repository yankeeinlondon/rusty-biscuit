---
title: Condition Is Always False
severity: warn
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        directive: enum(file, code, url, block, map, filter; required) -> the directive whose `when=` condition is always false
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: condition/always-false
    origin: author
    disposition: correctable
    at: '2026-12-04T09:34:00Z'
    location:
        file: doc.md
        line: 5
        column: 26
    detail:
        directive: file
        certain: true
---

The `{{ err.detail.directive }}` condition is always false, so composition skips the inclusion or region it guards.

::code {{ err.location }}
