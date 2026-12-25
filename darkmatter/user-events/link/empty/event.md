---
title: 'Empty Link{{ err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(empty_target, empty_heading; required) -> what is empty, as a token a lifecycle handler can match
        reference: string -> the link's destination as written
        construct: enum(hyperlink, image, <video>, <audio>, <source>, <iframe>, ::file, ::code, ::url, ::toc-linking, ::file-links, prologue:, epilogue:, <link>, <script>, <style>, CSS @import, CSS @font-face, <meta>, wiki link, wiki path) -> the construct that wrote the link, such as `hyperlink` or `wiki link`
        certain: boolean -> whether the finding is proven rather than inferred
example:
    code: link/empty
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: empty_target
        reference: ''
        construct: hyperlink
        certain: true
---

::block when="err.detail.reason == 'empty_target'"
The {{ err.detail.construct ? err.detail.construct : "link" }} names no target. Write the file, heading, or URL it should open, or remove the link.
::end-block

::block when="err.detail.reason == 'empty_heading'"
The {{ err.detail.construct ? err.detail.construct : "link" }} to `{{ err.detail.reference }}` has a `#` with no heading after it. Write the heading to open, or remove the `#`.
::end-block

::code {{ err.location }}
