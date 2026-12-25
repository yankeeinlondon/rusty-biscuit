---
title: 'Link Has No Portable Destination{{ err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: warn
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(filename_suffix, no_portable_anchor, no_faithful_spelling, no_strategy_matched, unresolvable_input, normalization_unsupported, unrenderable_target; required) -> why no portable destination was written, as a token a lifecycle handler can match
        reference: string(required) -> the destination as written
        consequence: enum(preserved) -> what composition did with the link, `preserved`
        certain: boolean -> whether the finding is proven rather than inferred
example:
    code: link/not-portable
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: no_portable_anchor
        reference: /external/guide.md
        consequence: preserved
        certain: true
---

::block when="err.detail.reason == 'no_portable_anchor'"
No relative, repository, environment, or home reference reaches `{{ err.detail.reference }}`, so the composed document still links to a path tied to this host.
::end-block

::block when="err.detail.reason == 'no_faithful_spelling'"
`{{ err.detail.reference }}` has no faithful portable spelling, and no relative, repository, environment, or home reference reaches it.
::end-block

::block when="err.detail.reason == 'filename_suffix'"
The file URL `{{ err.detail.reference }}` names a file whose name contains link-suffix syntax, so rewriting it as a path would change what it opens.
::end-block

::block when="err.detail.reason == 'no_strategy_matched' || err.detail.reason == 'unresolvable_input' || err.detail.reason == 'normalization_unsupported' || err.detail.reason == 'unrenderable_target'"
`{{ err.detail.reference }}` {{ err.detail.reason == "unresolvable_input" ? "does not resolve to one file" : err.detail.reason == "normalization_unsupported" ? "is a form that is not rewritten" : err.detail.reason == "unrenderable_target" ? "cannot be written faithfully as reference text" : "matches none of the configured portable forms" }}, so no portable destination could be written.
::end-block

{{ err.detail.consequence == "preserved" ? "The link was left exactly as written." : "" }} To make it portable, choose a destination under a repository, home, or portable environment anchor. If the original destination is intentional, keep the link as it is.

::code {{ err.location }}
