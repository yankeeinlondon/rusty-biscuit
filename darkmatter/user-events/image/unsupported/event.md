---
title: 'Unsupported Image Source{{ err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(unsupported_scheme, invalid_reference; required) -> why the source is unsupported, as a token a lifecycle handler can match
        reference: string -> the source as written
        construct: enum(hyperlink, image, <video>, <audio>, <source>, <iframe>, ::file, ::code, ::url, ::toc-linking, ::file-links, prologue:, epilogue:, <link>, <script>, <style>, CSS @import, CSS @font-face, <meta>, wiki link, wiki path) -> the construct that wrote the image, such as `image` or `<video>`
        failure: enum(invalid-reference, missing-context, no-match, io, unsupported-remote) -> the resolver's class of failure, `unsupported-remote`
        certain: boolean -> whether the finding is proven rather than inferred
example:
    code: image/unsupported
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: unsupported_scheme
        reference: ftp://example.com/logo.png
        construct: image
        certain: true
---

The {{ err.detail.construct ? err.detail.construct : "image" }} source `{{ err.detail.reference }}` {{ err.detail.reason == "unsupported_scheme" ? "uses a scheme that cannot be checked" : "is a remote address that cannot be resolved as a file" }}{{ err.detail.failure ? " (the resolver reported " + err.detail.failure + ")" : "" }}. Use a local path, or an `http` or `https` URL.

::code {{ err.location }}
