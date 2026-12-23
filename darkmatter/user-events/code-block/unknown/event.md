---
title: 'Unknown Code Block Language{{ err.detail.name ? ": " + err.detail.name : "" }}'
severity: error
detail-usage:
    reason: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(unknown_language; required) -> the failure, as a token a lifecycle handler can match
        name: string(required) -> the language token as written after the opening fence
        suggestions: string[] -> the known language it most likely means
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: code-block/unknown
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: guide.md
        line: 14
    detail:
        reason: unknown_language
        name: rsut
        suggestions: [rust]
        certain: false
---

`{{ err.detail.name }}` is not a language the highlighter knows, so this code block is shown without highlighting. Correct the language after the opening fence, or write `text` for a block with no language.

::block when="err.detail.suggestions"
Did you mean:

::map err.detail.suggestions
- `{{ i }}`
::end-map
::end-block

::code {{ err.location }}
