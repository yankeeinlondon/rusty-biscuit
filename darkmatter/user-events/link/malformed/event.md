---
title: 'Malformed Link{{ err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(invalid_reference, malformed_title, non_portable_link, relative_target, foreign_absolute_target, broken_path, ambiguous, unsupported, invalid_percent_escape, confusing_extension, heading_spelling_conflict, portability_collision, malformed_html_tag, malformed_meta_tag; required) -> what is malformed, as a token a lifecycle handler can match
        reference: string -> the link's destination as written
        construct: enum(hyperlink, image, <video>, <audio>, <source>, <iframe>, ::file, ::code, ::url, ::toc-linking, ::file-links, prologue:, epilogue:, <link>, <script>, <style>, CSS @import, CSS @font-face, <meta>, wiki link, wiki path) -> the construct that wrote the link, such as `hyperlink` or `wiki link`
        failure: enum(invalid-reference, missing-context, no-match, io, unsupported-remote) -> the resolver's class of failure, such as `invalid-reference`
        anchor: string -> the heading the link names
        file: string -> the file the link resolved to
        ignored: string[] -> the title properties whose values were ignored, in title order
        consequence: enum(preserved) -> what composition did with the link, `preserved`
        certain: boolean -> whether the finding is proven rather than inferred
example:
    code: link/malformed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: malformed_title
        reference: ./guide.md
        ignored: [qp.page, qp.tags]
        certain: true
---

::block when="err.detail.reason == 'invalid_reference' || err.detail.reason == 'broken_path'"
The {{ err.detail.construct ? err.detail.construct : "link" }} destination `{{ err.detail.reference }}` is not a file reference that can resolve{{ err.detail.failure == "missing-context" ? ": it needs context this run does not have" : "" }}. Write a relative path such as `./notes.md` or a repository path such as `/docs/notes.md`.
::end-block

::block when="err.detail.reason == 'malformed_title'"
The link{{ err.detail.reference ? " to " + err.detail.reference : "" }} has a title that starts with `{` but {{ err.detail.ignored ? "some of its properties have values a title cannot hold, so they were ignored:" : "is not a JSON5 object, so it is read as plain text." }}

::map err.detail.ignored
- `{{ i }}`
::end-map

Write the title as a JSON5 object whose values are strings, numbers, or booleans.
::end-block

::block when="err.detail.reason == 'non_portable_link'"
The link `{{ err.detail.reference }}` reaches `{{ err.detail.file }}` only by a path tied to this host. Link to it relative to the document or the repository.
::end-block

::block when="err.detail.reason == 'relative_target' || err.detail.reason == 'foreign_absolute_target'"
The destination `{{ err.detail.reference }}` {{ err.detail.reason == "relative_target" ? "is not an absolute path" : "is an absolute path of another operating system" }}, so it cannot be rewritten as a portable link{{ err.detail.consequence == "preserved" ? " and was left exactly as written" : "" }}.
::end-block

::block when="err.detail.reason == 'ambiguous'"
The wiki link `[[{{ err.detail.reference }}]]` matches more than one file. Write more of the path so it names one.
::end-block

::block when="err.detail.reason == 'unsupported'"
This form of wiki link `[[{{ err.detail.reference }}]]` is not supported. Write it as `[[target]]`, `[[target#heading]]`, or `[[target|label]]`.
::end-block

::block when="err.detail.reason == 'invalid_percent_escape'"
The wiki link `[[{{ err.detail.reference }}]]` has an invalid percent escape, which is read literally.
::end-block

::block when="err.detail.reason == 'confusing_extension'"
The wiki link `[[{{ err.detail.reference }}]]` resolved to a file whose name still ends in a Markdown extension. Leave the extension out of the target.
::end-block

::block when="err.detail.reason == 'heading_spelling_conflict'"
The wiki link `[[{{ err.detail.reference }}#{{ err.detail.anchor }}]]` matched a heading by its exact text, while a different heading matches its anchor. Rename one of the headings.
::end-block

::block when="err.detail.reason == 'portability_collision'"
This {{ err.detail.construct }} differs from another file's only by letter case or Unicode normalization, so it may not open the same file on macOS, Windows, and Linux. Rename one of the files.
::end-block

::block when="err.detail.reason == 'malformed_html_tag' || err.detail.reason == 'malformed_meta_tag'"
The {{ err.detail.reason == "malformed_html_tag" ? "HTML tag" : "meta tag" }}{{ err.detail.reference ? " naming " + err.detail.reference : "" }} is missing an attribute it needs, so its destination cannot be checked. Write the tag with the attribute that holds the destination, such as `href` or `src`.
::end-block

::code {{ err.location }}
