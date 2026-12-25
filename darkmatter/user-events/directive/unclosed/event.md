---
title: 'Unclosed Directive{{ err.detail.directive ? ": ::" + err.detail.directive : err.detail.name ? ": " + err.detail.name : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(unterminated_block, unclosed; required) -> the failure, as a token a lifecycle handler can match
        directive: enum(block, shell-block) -> the region directive left open
        opening: string -> the opening line as written
        property: string -> the event template's field that holds the region
        name: string -> the event template's directive left open
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: directive/unclosed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: guide.md
        line: 12
    detail:
        reason: unterminated_block
        directive: block
        opening: '::block when="draft"'
        certain: true
---

::block when="err.detail.reason == 'unterminated_block'"
The region opened by `{{ err.detail.opening }}` is never closed, so the document ends inside it. Add `::end-block` where the {{ err.detail.directive == 'shell-block' ? "shell block" : "block" }} should end.
::end-block

::block when="err.detail.reason == 'unclosed'"
The `{{ err.detail.name }}` region in this event template's `{{ err.detail.property }}` is never closed. Add its closing directive (`::end-block` or `::end-map`) where the region should end.
::end-block

::code {{ err.location }}
