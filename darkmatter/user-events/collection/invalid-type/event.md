---
title: 'Collection Pattern Does Not Fit Its Items'
severity: error
detail-usage:
    certain: lifecycle
    reason: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(pattern_mismatch; required) -> what is wrong with the collection, as a token a lifecycle handler can match
        description: string -> the collection engine's own wording, quoted
        certain: boolean -> whether the problem is proven rather than predicted by the editor
example:
    code: collection/invalid-type
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 6
    detail:
        reason: pattern_mismatch
        description: 'the entry `string` declares no field `title`'
        certain: true
---

A collection callback destructures its items with a pattern that the items cannot satisfy. Use a plain parameter name, or destructure only fields that every item declares.

::block when="err.detail.description"
The collection check reported: {{ err.detail.description }}
::end-block

::code {{ err.location }}
