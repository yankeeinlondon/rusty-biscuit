---
title: 'Closing Directive Without an Opener{{ err.detail.directive ? ": ::" + err.detail.directive : err.detail.name ? ": " + err.detail.name : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(unmatched_end, unopened; required) -> the failure, as a token a lifecycle handler can match
        directive: enum(end-block) -> the closing directive found
        property: string -> the event template's field that holds the closer
        name: string -> the event template's closing directive
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: directive/unopened
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: guide.md
        line: 18
    detail:
        reason: unmatched_end
        directive: end-block
        certain: true
---

::block when="err.detail.reason == 'unmatched_end'"
This `::{{ err.detail.directive }}` closes no open region: every `::block` above it is already closed. Remove it, or add the `::block when="…"` it was meant to close.
::end-block

::block when="err.detail.reason == 'unopened'"
The `{{ err.detail.name }}` in this event template's `{{ err.detail.property }}` closes no open region. Remove it, or add the directive it was meant to close.
::end-block

::code {{ err.location }}
