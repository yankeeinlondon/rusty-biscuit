---
title: 'Missing Heading for Link{{ err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    reason: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(missing_fragment_target, heading_missing, missing_anchor; required) -> the failure, as a token a lifecycle handler can match
        reference: string -> the link's destination as written
        construct: enum(hyperlink, image, <video>, <audio>, <source>, <iframe>, ::file, ::code, ::url, ::toc-linking, ::file-links, prologue:, epilogue:, <link>, <script>, <style>, CSS @import, CSS @font-face, <meta>, wiki link, wiki path) -> the construct that wrote the link, such as `hyperlink` or `wiki link`
        anchor: string -> the heading the link names
        certain: boolean -> whether the finding is proven rather than inferred
example:
    code: link/missing-anchor
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: missing_fragment_target
        reference: ./guide.md#instalation
        construct: hyperlink
        anchor: instalation
        certain: true
---

::block when="err.detail.anchor"
The {{ err.detail.construct ? err.detail.construct : "link" }} `{{ err.detail.reference }}` names the heading `#{{ err.detail.anchor }}`, and no heading of the target matches it.
::end-block

::block when="!err.detail.anchor"
The {{ err.detail.construct ? err.detail.construct : "link" }} `{{ err.detail.reference }}` names a heading, and no heading of the target matches it.
::end-block

Correct the anchor to a heading the target has, or add that heading.

::code {{ err.location }}
