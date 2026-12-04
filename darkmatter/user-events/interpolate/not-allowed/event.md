---
title: 'Unavailable Host Value: {{ detail.name }}'
severity: warn
$schema:
    detail:
        $constraints: {closed: true}
        hint: string
        notes: string[]
        context: any
        name: string(required)
        host: string(required)
        reason: string(required)
        reference_details:
            $constraints: {closed: true}
            reason: string
            construct: string
            reference: string
            failure: string
            base: string
            resolved: string
            searched: string[]
            suggestions: string[]
example:
    code: interpolate/not-allowed
    origin: caller
    disposition: correctable
    at: '2026-11-30T09:35:00Z'
    detail:
        name: agent.model
        host: claudine
        reason: the host runtime is not running
---

While substituting values into the document, Darkmatter could not read
{{ detail.name }} from {{ detail.host }} because {{ detail.reason }}.

Run the document through the host that supplies this value, or supply a
value that is available in this composition.
