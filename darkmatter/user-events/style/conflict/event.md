---
title: 'Conflicting Style Keys{{ err.detail.property ? ": " + err.detail.property : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(spelling_conflict, width_conflict; required) -> the failure, as a token a lifecycle handler can match
        property: string(required) -> the style field both keys set, `style.`-prefixed
        first: string -> the spelling met first, as written
        second: string -> the other spelling, as written
        via: enum(frontmatter, file, caller) -> where the keys were written
        argument: string -> the setter argument that wrote the second key
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: style/conflict
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: guide.md
        line: 6
    detail:
        reason: spelling_conflict
        property: style.page.margin-left
        first: style.ml
        second: style.page.margin-left
        via: frontmatter
        certain: true
---

::block when="err.detail.reason == 'spelling_conflict'"
`{{ err.detail.first }}` and `{{ err.detail.second }}` are two spellings of `{{ err.detail.property }}`, and one style layer sets both. Keep one.
::end-block

::block when="err.detail.reason == 'width_conflict'"
`{{ err.detail.property }}` and its `max-width` sibling are both set in one style layer, but a component takes one width rule. Keep `width` or `max-width`.
::end-block

::block when="err.detail.via == 'file'"
Both keys are written in one `--style` file.
::end-block

::block when="err.detail.argument"
The second key comes from the setter `{{ err.detail.argument }}`.
::end-block

::code {{ err.location }}
