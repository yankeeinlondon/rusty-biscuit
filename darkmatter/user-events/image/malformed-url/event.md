---
title: 'Malformed Image Source{{ err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(invalid_url, invalid_reference; required) -> what was wrong with the source, as a token a lifecycle handler can match
        reference: string -> the source as written
        construct: enum(hyperlink, image, <video>, <audio>, <source>, <iframe>, ::file, ::code, ::url, ::toc-linking, ::file-links, prologue:, epilogue:, <link>, <script>, <style>, CSS @import, CSS @font-face, <meta>, wiki link, wiki path) -> the construct that wrote the image, such as `image` or `<video>`
        failure: enum(invalid-reference, missing-context, no-match, io, unsupported-remote) -> the resolver's class of failure, such as `invalid-reference`
        parser_message: string -> the URL parser's own words, quoted
        certain: boolean -> whether the finding is proven rather than inferred
example:
    code: image/malformed-url
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: invalid_url
        reference: 'https://exa mple.com/logo.png'
        construct: image
        parser_message: invalid domain character
        certain: true
---

The {{ err.detail.construct ? err.detail.construct : "image" }} source `{{ err.detail.reference }}` {{ err.detail.reason == "invalid_url" ? "is not a valid URL. Correct its spelling." : "is not a file reference that can resolve. Write a relative path such as ./logo.png, or a complete URL." }}

::block when="err.detail.failure == 'missing-context'"
The source needs context this run does not have, such as the folder of a document that has no file.
::end-block

::block when="err.detail.parser_message"
The URL parser reported: {{ err.detail.parser_message }}
::end-block

::code {{ err.location }}
