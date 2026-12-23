---
title: 'Unavailable Host Value: {{ err.detail.name }}'
severity: warn
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(host_unavailable; required) -> why the value could not be read, as a token a lifecycle handler can match
        name: string(required) -> the value as written
        host: string(required) -> the host that supplies the value
        certain: boolean -> whether the problem is proven rather than predicted by the editor
example:
    code: interpolate/not-allowed
    origin: caller
    disposition: correctable
    at: '2026-11-30T09:35:00Z'
    detail:
        reason: host_unavailable
        name: agent.model
        host: claudine
        certain: true
---

::block when="err.detail.reason == 'host_unavailable'"
`{{ err.detail.name }}` is supplied by the `{{ err.detail.host }}` host, which is not running this composition{{ err.detail.certain ? "" : " as far as the editor can tell" }}, so the value could not be substituted. Run the document through `{{ err.detail.host }}`, or supply a value that is available here.
::end-block
