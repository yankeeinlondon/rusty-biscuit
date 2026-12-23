---
title: 'Empty Image{{ err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    reason: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(empty_target; required) -> what is empty, as a token a lifecycle handler can match
        construct: enum(hyperlink, image, <video>, <audio>, <source>, <iframe>, ::file, ::code, ::url, ::toc-linking, ::file-links, prologue:, epilogue:, <link>, <script>, <style>, CSS @import, CSS @font-face, <meta>, wiki link, wiki path) -> the construct that wrote the image, such as `image` or `<video>`
        reference: string -> the source as written
        certain: boolean -> whether the finding is proven rather than inferred
example:
    code: image/empty
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: empty_target
        construct: image
        reference: ''
        certain: true
---

The {{ err.detail.construct ? err.detail.construct : "image" }} names no source. Write the path or URL of the image file, or remove the image.

::code {{ err.location }}
