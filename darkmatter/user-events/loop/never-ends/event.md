---
title: 'Loop Reached Its Iteration Limit: {{ err.detail.limit }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(loop_limit_exceeded; required) -> why the loop stopped, as a token a lifecycle handler can match
        limit: number(integer; required) -> the most passes the loop may run
        iteration: number(integer; required) -> the pass at which the loop still wanted another one
        certain: boolean -> whether the limit is proven rather than inferred
example:
    code: loop/never-ends
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: loop_limit_exceeded
        limit: 10
        iteration: 10
        certain: true
---

::block when="err.detail.reason == 'loop_limit_exceeded'"
The loop ran {{ err.detail.iteration }} pass{{ err.detail.iteration == 1 ? "" : "es" }}, its limit of {{ err.detail.limit }}, and its `while` or `until` condition still asked for another, so it stopped without finishing. Check that each pass changes the values the condition reads; raise `loop.max` only when the work needs more passes.
::end-block

::code {{ err.location }}
