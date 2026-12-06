---
title: 'Property Assigned Twice on Transclusion{{ err.detail.property ? ": " + err.detail.property : "" }}'
severity: error
detail-usage:
    reason: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(reassigned_property; required) -> the conflict, as a token a lifecycle handler can match
        property: string -> the property the directive assigns more than once
        certain: boolean -> whether the conflict is proven rather than inferred
example:
    code: transclude/conflict
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: reassigned_property
        property: title
        certain: true
---

::block when="err.detail.property"
A `::file` directive assigns the property `{{ err.detail.property }}` more than once with `set.NAME=` or `set=`. Only the rightmost assignment would apply, so the directive is ambiguous.
::end-block

::block when="!err.detail.property"
A `::file` directive assigns a property more than once with `set.NAME=` or `set=`. Only the rightmost assignment would apply, so the directive is ambiguous.
::end-block

Keep one assignment for each property.

::code {{ err.location }}
