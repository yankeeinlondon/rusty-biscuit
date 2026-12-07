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
        actual_type: string -> the source's declared type, or the kind of value it held when reached
        declared: boolean -> whether the schema declaration proves it, rather than the value reached at run time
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
        actual_type: string
        declared: false
        certain: true
---

The `::{{ err.detail.directive }}` source `{{ err.detail.reference }}` is not a list or an object, so there is nothing to iterate.

::block when="err.detail.declared"
Its schema declares it as `{{ err.detail.actual_type }}`, which can never be iterated. Point the directive at a list or object property, or change the declaration.
::end-block

::block when="!err.detail.declared"
When the directive ran, the value was {{ err.detail.actual_type ? "a " + err.detail.actual_type : "a scalar" }}. Point the directive at a list or object value, or supply one for `{{ err.detail.reference }}`.
::end-block

::code {{ err.location }}
