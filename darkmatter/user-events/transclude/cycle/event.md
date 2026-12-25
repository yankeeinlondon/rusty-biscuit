---
title: 'Circular Transclusion{{ err.detail.chain ? ": " + first(err.detail.chain) : "" }}'
severity: error
detail-usage:
    reason: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(cycle_detected; required) -> the failure, as a token a lifecycle handler can match
        chain: string[] -> the files on the cycle, in inclusion order, relative to the first file's folder
        certain: boolean -> whether the cycle is proven rather than inferred
example:
    code: transclude/cycle
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: guide.md
        line: 3
    detail:
        reason: cycle_detected
        chain: [guide.md, intro.md, guide.md]
        certain: true
---

The transclusion reaches a document that is already being included, so composing it would never finish.

::block when="err.detail.chain"
The documents on the cycle, in inclusion order:

::map err.detail.chain
- `{{ i }}`
::end-map
::end-block

Remove one of these inclusions, or move the shared content into a file that none of them includes.

::code {{ err.location }}
