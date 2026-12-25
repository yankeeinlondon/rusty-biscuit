---
title: 'Malformed URL for Link{{ err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(invalid_url, unsupported_scheme, invalid_reference, broken_path; required) -> what was wrong with the URL, as a token a lifecycle handler can match
        reference: string -> the link's destination as written
        construct: enum(hyperlink, image, <video>, <audio>, <source>, <iframe>, ::file, ::code, ::url, ::toc-linking, ::file-links, prologue:, epilogue:, <link>, <script>, <style>, CSS @import, CSS @font-face, <meta>, wiki link, wiki path) -> the construct that wrote the link, such as `hyperlink` or `<iframe>`
        failure: enum(invalid-reference, missing-context, no-match, io, unsupported-remote) -> the resolver's class of failure, such as `unsupported-remote`
        parser_message: string -> the URL parser's own words, quoted
        certain: boolean -> whether the finding is proven rather than inferred
example:
    code: link/malformed-url
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: invalid_url
        reference: 'https://exa mple.com'
        construct: hyperlink
        parser_message: invalid domain character
        certain: true
---

The {{ err.detail.construct ? err.detail.construct : "link" }} destination `{{ err.detail.reference }}` {{ err.detail.reason == "unsupported_scheme" ? "uses a scheme that cannot be checked" : err.detail.reason == "invalid_url" ? "is not a valid URL" : "is a remote address that cannot be resolved as a file" }}.

::block when="err.detail.reason == 'invalid_url'"
Correct the URL's spelling.
::end-block

::block when="err.detail.reason == 'unsupported_scheme'"
Use an `http` or `https` URL, or a local path, if the link should be checked.
::end-block

::block when="err.detail.reason == 'invalid_reference' || err.detail.reason == 'broken_path'"
Link to the file by a local path, or write a complete `http` or `https` URL{{ err.detail.failure ? " (the resolver reported " + err.detail.failure + ")" : "" }}.
::end-block

::block when="err.detail.parser_message"
The URL parser reported: {{ err.detail.parser_message }}
::end-block

::code {{ err.location }}
