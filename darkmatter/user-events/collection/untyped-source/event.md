---
title: 'Untyped Collection Source: {{ err.detail.reference }}'
severity: warn
detail-usage:
    certain: lifecycle
    reason: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(untyped_source; required) -> what is wrong with the collection, as a token a lifecycle handler can match
        directive: enum(map, filter; required) -> the collection directive
        reference: string(required) -> the collection source as authored
        certain: boolean -> whether the problem is proven rather than predicted by the editor
example:
    code: collection/untyped-source
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 6
    detail:
        reason: untyped_source
        directive: map
        reference: fm.items
        certain: true
---

The `::{{ err.detail.directive }}` source `{{ err.detail.reference }}` has no declared iterable type, so its items cannot be checked before the document runs. Declare the source in the document's `$schema` as a list (for example `items: string[]`) or an object.

::code {{ err.location }}
