---
title: '{{ err.detail.name ? "Removed Lifecycle Syntax: " + err.detail.name : err.detail.property ? "Removed Lifecycle Syntax: " + err.detail.property : "Removed Lifecycle Syntax" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(removed_grammar, set_positional_removed, short_form_removed, renamed_event; required) -> which removed form was written, as a token a lifecycle handler can match
        property: string -> the authored path of the removed spelling
        name: string -> the removed spelling, or the event name as written
        replacement: string -> what replaces the removed spelling, in Darkmatter's or Claudine's own words; for a renamed event, the host's name for it
        authored: string -> the removed call as written
        suggestion: string -> the same action rewritten in the supported form
        certain: boolean -> whether the problem is proven rather than inferred
example:
    code: lifecycle/removed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: renamed_event
        property: composed
        name: composed
        replacement: start
        certain: true
---

::block when="err.detail.reason == 'removed_grammar'"
`{{ err.detail.name }}` has been removed from the lifecycle grammar, and a document that uses it does not run.
::end-block

::block when="err.detail.reason == 'removed_grammar' && err.detail.replacement"
Instead: {{ err.detail.replacement }}.
::end-block

::block when="err.detail.reason == 'set_positional_removed'"
The positional `set: [key, value]` form has been removed. Write `set: {property: value}` instead.
::end-block

::block when="err.detail.reason == 'short_form_removed'"
The call form `{{ err.detail.authored }}` for an action has been removed. Write the action as `verb: value`, or in its long form with named parameters.
::end-block

::block when="err.detail.reason == 'short_form_removed' && err.detail.suggestion"
For example: `{{ err.detail.suggestion }}`
::end-block

::block when="err.detail.reason == 'renamed_event'"
This host names the `{{ err.detail.name }}` event `{{ err.detail.replacement }}`. Write `{{ err.detail.replacement }}:` instead.
::end-block

::block when="err.detail.property && err.detail.property != err.detail.name && err.detail.reason != 'renamed_event'"
It is written at `{{ err.detail.property }}`.
::end-block

::code {{ err.location }}
