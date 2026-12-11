---
title: 'Missing File for Link{{ err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    certain: lifecycle
    failure: lifecycle
    base: lifecycle
    resolved: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(missing_local_target, invalid_reference, unresolved, broken_path; required) -> the failure, as a token a lifecycle handler can match
        reference: string -> the link's destination as written
        construct: enum(hyperlink, image, <video>, <audio>, <source>, <iframe>, ::file, ::code, ::url, ::toc-linking, ::file-links, prologue:, epilogue:, <link>, <script>, <style>, CSS @import, CSS @font-face, <meta>, wiki link, wiki path) -> the construct that wrote the link, such as `hyperlink` or `wiki link`
        anchor: string -> the heading the wiki link names
        failure: enum(invalid-reference, missing-context, no-match, io, unsupported-remote) -> the resolver's class of failure, `no-match`
        literal_glob: boolean -> the destination holds a glob character, which a link reads literally
        base: string -> the directory the destination was resolved from
        resolved: string -> the path the destination resolved to
        searched: string[] -> every location the resolver checked, in its order
        suggestions: string[] -> files nearby with a similar name
        certain: boolean -> whether the finding is proven rather than inferred
example:
    code: link/missing-file
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: missing_local_target
        reference: ./guide.md
        construct: hyperlink
        failure: no-match
        base: /work/docs
        resolved: /work/docs/guide.md
        suggestions: [/work/docs/guides.md]
        certain: true
---

::block when="err.detail.reason == 'unresolved'"
No file matches the wiki link `[[{{ err.detail.reference }}{{ err.detail.anchor ? "#" + err.detail.anchor : "" }}]]`. Create the file, or correct the link.
::end-block

::block when="err.detail.reason != 'unresolved'"
No file exists at the {{ err.detail.construct ? err.detail.construct : "link" }} destination `{{ err.detail.reference }}`. Create the file, or correct the link.
::end-block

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
A link target reads `*`, `?`, and `[` literally. To link a set of files, use `::file-links`, which accepts a glob.
::end-block

::code {{ err.location }}
