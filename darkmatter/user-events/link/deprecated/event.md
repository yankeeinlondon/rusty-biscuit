---
title: 'Deprecated Link Title{{ err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: warn
detail-usage:
    reason: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(legacy_title; required) -> the deprecated form, as a token a lifecycle handler can match
        reference: string -> the link's destination
        certain: boolean -> whether the finding is proven rather than inferred
example:
    code: link/deprecated
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: legacy_title
        reference: ./guide.md
        certain: true
---

The link{{ err.detail.reference ? " to " + err.detail.reference : "" }} has a title in the removed `key=value` form, so it is read as plain text and none of its attributes apply.

Run `md clean` to rewrite the title as a JSON5 object, such as `{ class: "button" }`.

::code {{ err.location }}
