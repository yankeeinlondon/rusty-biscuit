---
title: 'Deprecated Style Key{{ err.detail.property ? ": " + err.detail.property : "" }}'
severity: warn
detail-usage:
    reason: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(deprecated_key; required) -> the failure, as a token a lifecycle handler can match
        property: string(required) -> the deprecated style key as written
        via: enum(frontmatter, file, setter, caller, body) -> where the key was written; `body` is an inline horizontal-rule style
        argument: string -> the setter argument that wrote it
        suggestions: string[] -> the key or value to write instead
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: style/deprecated
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: guide.md
        line: 5
    detail:
        reason: deprecated_key
        property: style.ml
        via: frontmatter
        suggestions: [page.margin-left]
        certain: true
---

`{{ err.detail.property }}` is deprecated. It still works for now, but a later release will drop it.

::block when="err.detail.suggestions"
Write this instead:

::map err.detail.suggestions
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.via == 'body'"
The key is an inline horizontal-rule style in the body (`--- { style: … }`).
::end-block

::block when="err.detail.argument"
The key comes from the setter `{{ err.detail.argument }}`.
::end-block

::code {{ err.location }}
