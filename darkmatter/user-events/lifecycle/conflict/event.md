---
title: '{{ err.detail.property ? "Conflicting Lifecycle Actions: " + err.detail.property : "Conflicting Lifecycle Actions" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(say_conflict, multiple_flow_controls; required) -> the conflict, as a token a lifecycle handler can match
        property: string -> the authored path of the dictionary that holds the conflicting actions
        certain: boolean -> whether the conflict is proven rather than inferred
example:
    code: lifecycle/conflict
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: say_conflict
        property: success[0]
        certain: true
---

::block when="err.detail.reason == 'say_conflict'"
This lifecycle dictionary holds both `say` and `speak`. They are two names for the same action, and a dictionary may hold each action once; keep one of them.
::end-block

::block when="err.detail.reason == 'multiple_flow_controls'"
This lifecycle dictionary holds more than one flow-control directive, such as `retry`, `proxy`, or `stop`, and a dictionary may hold at most one. Keep one, or move each of the others into its own list item.
::end-block


::code {{ err.location }}
