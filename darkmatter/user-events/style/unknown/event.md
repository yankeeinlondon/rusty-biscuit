---
title: 'Unknown Style Key{{ err.detail.property ? ": " + err.detail.property : "" }}'
severity: error
detail-usage:
    reason: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(unknown_key; required) -> the failure, as a token a lifecycle handler can match
        property: string(required) -> the style key as written, `style.`-prefixed
        via: enum(frontmatter, file, setter, caller) -> where the key was written
        argument: string -> the setter argument that wrote it
        suggestions: string[] -> the key it most likely means
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: style/unknown
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: guide.md
        line: 4
    detail:
        reason: unknown_key
        property: style.page.lft-margin
        via: frontmatter
        suggestions: [page.left-margin]
        certain: true
---

`{{ err.detail.property }}` is not a style key, so its value is ignored. Correct its spelling, or remove it.

::block when="err.detail.suggestions"
Did you mean:

::map err.detail.suggestions
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.via == 'file'"
The key is written in a `--style` file.
::end-block

::block when="err.detail.argument"
The key comes from the setter `{{ err.detail.argument }}`.
::end-block

::code {{ err.location }}
