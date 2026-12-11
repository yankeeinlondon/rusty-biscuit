---
title: 'Invalid Heading Level{{ err.detail.name ? ": " + err.detail.name : "" }}'
severity: error
detail-usage:
    position: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(hierarchy_violation, skipped_level, level_overflow, transclusion_overflow, relevel_failed; required) -> the failure, as a token a lifecycle handler can match
        name: string -> the heading's title, or the deepest heading's for a re-leveling
        position: number(integer) -> the heading's one-based line
        level: number(integer) -> the heading's level, 1 for H1
        root_level: number(integer) -> the level of the document's first heading
        previous_level: number(integer) -> the level of the heading before it
        target: number(integer) -> the level normalization was asked to start from
        count: number(integer) -> how many headings re-leveling would push past H6
        would_become: number(integer) -> the level the deepest heading would reach
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: heading/invalid-value
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: guide.md
        line: 9
    detail:
        reason: skipped_level
        name: Options
        position: 9
        level: 4
        previous_level: 2
        certain: true
---

::block when="err.detail.reason == 'hierarchy_violation'"
The heading `{{ err.detail.name }}` is H{{ err.detail.level }}, shallower than the document's first heading (H{{ err.detail.root_level }}), which sets its root level. Make it H{{ err.detail.root_level }} or deeper.
::end-block

::block when="err.detail.reason == 'skipped_level'"
The heading `{{ err.detail.name }}` is H{{ err.detail.level }}, but the heading before it is H{{ err.detail.previous_level }}, so the levels in between are skipped. Make it H{{ err.detail.previous_level + 1 }}, or add the missing levels above it.
::end-block

::block when="err.detail.reason == 'level_overflow' && is_number(err.detail.would_become)"
Re-leveling the document to start at H{{ err.detail.target }} would push {{ err.detail.count }} heading{{ err.detail.count == 1 ? "" : "s" }} past H6: `{{ err.detail.name }}` would become H{{ err.detail.would_become }}. Start from a shallower level, or flatten the deepest headings.
::end-block

::block when="err.detail.reason == 'level_overflow' && !is_number(err.detail.would_become)"
The heading `{{ err.detail.name }}` would go past H6 when the document is re-leveled. Flatten the deepest headings.
::end-block

::block when="err.detail.reason == 'transclusion_overflow'"
Transcluding this content re-levels the heading `{{ err.detail.name }}` to H{{ err.detail.would_become }}, past H6, so it is written as bold text instead. Transclude at a shallower level, or flatten the source's deepest headings.
::end-block

::block when="err.detail.reason == 'relevel_failed'"
The transcluded content's headings could not be re-leveled. Check the source's heading structure.
::end-block

::code {{ err.location }}
