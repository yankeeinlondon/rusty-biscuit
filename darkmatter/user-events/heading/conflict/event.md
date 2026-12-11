---
title: 'Conflicting Headings{{ err.detail.slug ? ": #" + err.detail.slug : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(multiple_h1, duplicate_slug; required) -> the failure, as a token a lifecycle handler can match
        count: number(integer) -> how many H1 headings the document has
        name: string -> the heading's title
        slug: string -> the anchor slug the headings share
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: heading/conflict
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: guide.md
    detail:
        reason: multiple_h1
        count: 2
        certain: true
---

::block when="err.detail.reason == 'multiple_h1'"
The document has {{ err.detail.count }} H1 headings, and its structure allows one. Keep one H1 as the title, and make the others H2 or deeper.
::end-block

::block when="err.detail.reason == 'duplicate_slug'"
The heading `{{ err.detail.name }}` gives the anchor `#{{ err.detail.slug }}`, which another heading in this document also gives. Links reach the later headings as `#{{ err.detail.slug }}-1`, `#{{ err.detail.slug }}-2`, and so on; rename one heading if a link should reach it by its own title.
::end-block

::code {{ err.location }}
