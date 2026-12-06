---
title: 'Collection Source Cannot Be Iterated: {{ err.detail.reference }}'
severity: error
detail-usage:
    certain: lifecycle
    reason: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(invalid_source; required) -> what is wrong with the collection, as a token a lifecycle handler can match
        directive: enum(map, filter; required) -> the collection directive
        reference: string(required) -> the collection source as authored
        description: string -> the collection engine's own wording, quoted
        certain: boolean -> whether the problem is proven rather than predicted by the editor
example:
    code: collection/not-iterable
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 6
    detail:
        reason: invalid_source
        directive: map
        reference: fm.title
        description: '`fm.title` is a string, not a list or object'
        certain: true
---

The `::{{ err.detail.directive }}` source `{{ err.detail.reference }}` is not a list or an object, so there is nothing to iterate. Point the directive at a list or object value, or convert the value first.

::block when="err.detail.description"
The collection check reported: {{ err.detail.description }}
::end-block

::code {{ err.location }}
