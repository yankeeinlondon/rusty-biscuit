---
title: 'Empty Style File'
severity: error
detail-usage:
    reason: lifecycle
    certain: lifecycle
    property: report
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(empty_file; required) -> the failure, as a token a lifecycle handler can match
        property: string(required) -> the style value judged, `style` for the whole file
        via: enum(file) -> where the style was written
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: style/empty
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: themes/print.yaml
    detail:
        reason: empty_file
        property: style
        via: file
        certain: true
---

This style file{{ err.detail.via == 'file' ? ", passed with --style," : "" }} sets no style value once unknown keys and `null` values are removed, so it changes nothing. Add the style keys it is meant to set, or stop passing it.

::code {{ err.location }}
