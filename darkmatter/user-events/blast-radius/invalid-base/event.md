---
title: 'Invalid Blast-Radius Base: {{ err.detail.requested }}'
severity: error
detail-usage:
    property: lifecycle
    expression: lifecycle
    via: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        requested: string(required) -> the base as requested
        reason: enum(unresolved_reference, non_commit_reference, no_upstream, detached_head, unborn_head, missing_base_ref, base_ref_not_symbolic, no_merge_base, incomplete_history, multiple_merge_bases; required) -> why the base selects no local commit, as a token a lifecycle handler can match
        property: string -> the authored path that holds the call
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> whether the expression sits in the document body, a frontmatter value, or a `when=` condition
        certain: boolean -> whether the problem is proven rather than predicted by the editor
example:
    code: blast-radius/invalid-base
    origin: author
    disposition: correctable
    at: '2026-12-17T09:34:00Z'
    detail:
        requested: release-2026
        reason: unresolved_reference
---

The base `{{ err.detail.requested }}` does not select a local commit: {{ err.detail.reason == "unresolved_reference" ? "it names no local object, and nothing is fetched" : err.detail.reason == "non_commit_reference" ? "it names a tree or a blob, not a commit" : err.detail.reason == "no_upstream" ? "the checked-out branch has no configured upstream" : err.detail.reason == "detached_head" ? "`HEAD` is detached, so there is no branch whose upstream to use" : err.detail.reason == "unborn_head" ? "`HEAD` has no commit yet" : err.detail.reason == "missing_base_ref" ? "the tracking ref it needs, or `refs/remotes/origin/HEAD`, is missing locally" : err.detail.reason == "base_ref_not_symbolic" ? "`refs/remotes/origin/HEAD` names an object, not a branch" : err.detail.reason == "no_merge_base" ? "`HEAD` and the selected commit share no history" : err.detail.reason == "incomplete_history" ? "the clone is shallow and lacks the history to find where `HEAD` and the selected commit meet" : "`HEAD` and the selected commit have more than one best common ancestor" }}.

Supply an existing local ref as the base, such as `head`, a local branch, or a commit hash; fetch first when the ref you want lives only on a remote.
