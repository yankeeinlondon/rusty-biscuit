---
title: '{{ err.detail.reason == "unknown_verb" ? "Unknown Lifecycle Action: " + err.detail.action : err.detail.reason == "unknown_effect" ? "Unknown Sound Effect: " + err.detail.name : err.detail.reason == "host_not_identified" ? "Lifecycle Event of Another Host: " + err.detail.event : err.detail.name ? "Unknown Lifecycle Key: " + err.detail.name : "Unknown Lifecycle Key" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(unknown_field, unknown_verb, unknown_effect, host_not_identified; required) -> what was not recognized, as a token a lifecycle handler can match
        property: string -> the authored path of the unrecognized key or action
        name: string -> the unrecognized key or sound effect, as written
        action: string -> the unrecognized action verb, as written
        suggestion: string -> the known action closest to the one written
        expected: string[] -> the keys accepted where the unknown one was written
        event: string -> the lifecycle event that holds the action, or the root key a registered host would read as an event
        host: string -> the registered host whose lifecycle event the root key names
        certain: boolean -> whether the problem is proven rather than predicted by the editor
example:
    code: lifecycle/unknown
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: unknown_verb
        property: start[0].seet
        action: seet
        suggestion: set
        certain: true
---

::block when="err.detail.reason == 'unknown_field'"
`{{ err.detail.name }}` is not a key that `{{ err.detail.property }}` accepts. Remove it, or rename it to an accepted key.
::end-block

::block when="err.detail.reason == 'unknown_field' && err.detail.expected"
Accepted keys:

::map err.detail.expected
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.reason == 'unknown_verb'"
`{{ err.detail.action }}` is not a lifecycle action. Check its spelling against the actions the document's host supports.
::end-block

::block when="err.detail.reason == 'unknown_verb' && err.detail.suggestion"
Did you mean `{{ err.detail.suggestion }}`?
::end-block

::block when="err.detail.reason == 'unknown_effect'"
`{{ err.detail.name }}` is not a sound effect this host can play, so the `effect` action{{ err.detail.event ? " in the " + err.detail.event + " event" : "" }} cannot run. Use the name of an available sound effect.
::end-block

::block when="err.detail.reason == 'host_not_identified'"
`{{ err.detail.event }}` is a lifecycle event of the registered host `{{ err.detail.host }}`, but `{{ err.detail.host }}` does not identify this document, so `{{ err.detail.event }}` is read as ordinary data and never runs. Make the document one that `{{ err.detail.host }}` identifies, or rename the key if it is meant as data.
::end-block


::code {{ err.location }}
