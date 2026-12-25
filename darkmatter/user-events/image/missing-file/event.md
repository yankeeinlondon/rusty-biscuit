---
title: 'Missing File for Image{{ err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    reason: lifecycle
    certain: lifecycle
    failure: lifecycle
    base: lifecycle
    resolved: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(missing_local_target, invalid_reference; required) -> the failure, as a token a lifecycle handler can match
        reference: string -> the source as written
        construct: enum(hyperlink, image, <video>, <audio>, <source>, <iframe>, ::file, ::code, ::url, ::toc-linking, ::file-links, prologue:, epilogue:, <link>, <script>, <style>, CSS @import, CSS @font-face, <meta>, wiki link, wiki path) -> the construct that wrote the image, such as `image` or `<video>`
        failure: enum(invalid-reference, missing-context, no-match, io, unsupported-remote) -> the resolver's class of failure, `no-match`
        literal_glob: boolean -> the source holds a glob character, which an image source reads literally
        base: string -> the directory the source was resolved from
        resolved: string -> the path the source resolved to
        searched: string[] -> every location the resolver checked, in its order
        suggestions: string[] -> files nearby with a similar name
        certain: boolean -> whether the finding is proven rather than inferred
example:
    code: image/missing-file
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: missing_local_target
        reference: ./img/logo.png
        construct: image
        failure: no-match
        base: /work/docs
        resolved: /work/docs/img/logo.png
        certain: true
---

No file exists at the {{ err.detail.construct ? err.detail.construct : "image" }} source `{{ err.detail.reference }}`. Add the image file, or correct the source.

::block when="err.detail.searched"
Locations searched, in order:

::map err.detail.searched
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.suggestions"
Files with a similar name:

::map err.detail.suggestions
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.literal_glob"
An image source reads `*`, `?`, and `[` literally. Name one file.
::end-block

::code {{ err.location }}
