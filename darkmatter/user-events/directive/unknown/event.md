---
title: 'Unknown Directive{{ err.detail.name ? ": " + err.detail.name : "" }}'
severity: error
detail-usage:
    reason: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(unknown_directive; required) -> the failure, as a token a lifecycle handler can match
        name: string(required) -> the directive keyword as written
        property: string -> the event template's field that holds the directive
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: directive/unknown
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: guide.md
        line: 7
    detail:
        reason: unknown_directive
        name: '::fiel'
        certain: true
---

::block when="!err.detail.property"
`{{ err.detail.name }}` is not a directive Darkmatter knows. Correct its spelling (such as `::file`, `::code`, `::block`, or `::map`), or escape the line if it is meant as text.
::end-block

::block when="err.detail.property"
`{{ err.detail.name }}` in this event template's `{{ err.detail.property }}` is not a directive an event template can use. A template body admits only `::block`, `::map`, and `::code`.
::end-block

::code {{ err.location }}
