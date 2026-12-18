---
title: Git Comparison Failed
severity: error
detail-usage:
    property: lifecycle
    expression: lifecycle
    via: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(bare_repository, merge_conflicts, base_object_unreadable, ownership_unverifiable, backend; required) -> why the comparison could not be observed, as a token a lifecycle handler can match
        property: string -> the authored path that holds the call
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> whether the expression sits in the document body, a frontmatter value, or a `when=` condition
        certain: boolean -> whether the problem is proven rather than predicted by the editor
example:
    code: blast-radius/git-observation-failed
    origin: author
    disposition: correctable
    at: '2026-12-17T09:34:00Z'
    detail:
        reason: merge_conflicts
---

The working tree could not be compared with its base: {{ err.detail.reason == "bare_repository" ? "the repository is bare, so it has no working tree" : err.detail.reason == "merge_conflicts" ? "the index holds unmerged entries" : err.detail.reason == "base_object_unreadable" ? "an object of the base commit could not be read" : err.detail.reason == "ownership_unverifiable" ? "whether a path belongs to the checkout could not be verified" : "the repository could not be read" }}.

::block when="err.detail.reason == 'merge_conflicts'"
Resolve the conflicts, then request the report again.
::end-block

::block when="err.detail.reason == 'bare_repository'"
Run the report from a working tree of the repository.
::end-block
